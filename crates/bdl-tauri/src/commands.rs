use bdl_core::public_error::{ErrorCode, PublicError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use bdl_core::account::{
    AccountLibraryFolderKind, AccountLibraryPage, QrLoginSession, QrLoginStatus, poll_qr_login,
    start_qr_login,
};
use bdl_core::ids::PartId;
use bdl_core::model::NormalizedSourceTree;
#[cfg(not(target_os = "android"))]
use bdl_core::muxer::{MediaMuxer, MediaMuxerConfig, MuxError};
use bdl_core::planner::streams::{StreamFormat, inspect_streams};
use bdl_core::planner::{
    ArchiveMode, DownloadOptions, DownloadSizeEstimate, estimate_selected_parts_download_size,
};
use bdl_core::queue::{
    DownloadExportTarget, DownloadTask, DuplicateTaskPolicy, QueueLogEntry, QueueLogLevel,
    TaskStatus,
};
use bdl_core::settings::DocumentTreeDirectory;
use bdl_core::{BdlError, BdlResult};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use url::Url;

pub use crate::command_error::{CommandError, CommandResult};
use crate::diagnostic_export::{
    redact_log as redact_log_for_diagnostics, redact_task as redact_task_for_diagnostics,
    redact_url,
};
use crate::events;
pub use crate::events::QueueProgressEntry;
use crate::events::{record_runtime_error, report_runtime_error};
use crate::queue_coordinator::{ManualRetry, QueueAction};
use crate::queue_worker::start as start_queue_worker;
#[cfg(test)]
use crate::selection::download_options_from_request;
pub use crate::selection::{
    BackgroundEnqueueResult, DuplicateTaskMatch, PreparationFailure, SelectionCreateTasksRequest,
    SelectionCreateTasksResult, SelectionEstimateSizeRequest,
};
use crate::selection::{
    estimate_download_options, parse_future_schedule, parse_speed_limit, preset_workflow,
    resolve_download_directory,
};
use crate::state::{AccountSnapshot, AppState, SettingsSnapshot, StartupRecoverySnapshot};
use crate::task_execution::NotificationPermissionState;
use crate::transfer_events::{emit_queue_log, try_record_queue_log, wake_after_commit};

#[derive(Debug, Clone, Deserialize)]
pub struct ParseCreateSourceRequest {
    pub input: String,
    #[serde(default)]
    pub fetch_streams: bool,
    #[serde(default)]
    pub expand_video_collection: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParseCloseSourceResponse {
    pub removed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueRemoveResponse {
    pub removed: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BulkQueueRequest {
    pub task_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleTaskRequest {
    pub task_id: String,
    pub scheduled_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpeedLimitTaskRequest {
    pub task_id: String,
    pub speed_limit_bytes_per_second: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BulkQueueFailure {
    pub problem: Option<Box<PublicError>>,
    pub task_id: String,
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
}

impl BulkQueueFailure {
    fn from_error(task_id: String, error: CommandError) -> Self {
        Self {
            task_id,
            problem: error.problem,
            code: error.code,
            message: error.message,
            detail: error.detail,
        }
    }
}

async fn journal_bulk_failures(state: &AppState, command: &str, result: &mut BulkQueueResult) {
    if result.failed.is_empty() {
        return;
    }
    let environment = crate::diagnostic_export::collect_environment(state)
        .await
        .and_then(|environment| serde_json::to_value(environment).map_err(Into::into));
    for failure in &mut result.failed {
        let mut error = CommandError {
            problem: failure.problem.clone(),
            code: failure.code.clone(),
            message: failure.message.clone(),
            detail: failure.detail.clone(),
        }
        .with_context(&format!(
            "[stage=bulk_task_operation] task_id={}",
            failure.task_id
        ));
        let recorded = match &environment {
            Ok(environment) => state
                .append_operation_error(
                    error.problem.as_deref(),
                    command,
                    &error.code,
                    &error.message,
                    error.detail.as_deref(),
                    environment,
                )
                .map_err(|cause| cause.to_string()),
            Err(cause) => Err(cause.to_string()),
        };
        let context = match recorded {
            Ok(id) => format!("operation_error_id={id}"),
            Err(cause) => format!("[stage=diagnostic_persist] 操作错误未能写入日志: {cause}"),
        };
        error = error.with_context(&context);
        failure.detail = error.detail;
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct BulkQueueResult {
    #[serde(serialize_with = "crate::queue_view::serialize_tasks")]
    pub updated: Vec<DownloadTask>,
    pub removed: Vec<String>,
    pub failed: Vec<BulkQueueFailure>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParseSourcePageRequest {
    pub source_id: String,
    pub snapshot: NormalizedSourceTree,
    pub operation_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParseLoadPageRequest {
    pub source_id: String,
    pub snapshot: NormalizedSourceTree,
    pub operation_id: String,
    pub page_number: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParseLoadPageResponse {
    pub tree: NormalizedSourceTree,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParseLoadAllRequest {
    pub source_id: String,
    pub snapshot: NormalizedSourceTree,
    pub operation_id: String,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
pub struct AccountImportCookieRequest {
    pub cookie: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountLoginQrPollRequest {
    pub qrcode_key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountLibraryRequest {
    pub kind: AccountLibraryFolderKind,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountLoginQrPollResponse {
    pub status: QrLoginStatus,
    pub message: String,
    pub account: Option<AccountSnapshot>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EnvironmentHealthRequest {
    pub download_dir: Option<String>,
    pub ffmpeg_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateDownloadDirectoryRequest {
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadDirectoryStatus {
    Ready,
    Missing,
    NotDirectory,
    Unwritable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DownloadDirectoryHealth {
    pub status: DownloadDirectoryStatus,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FfmpegStatus {
    Ready,
    Missing,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FfmpegSource {
    Configured,
    System,
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FfmpegHealth {
    pub status: FfmpegStatus,
    pub source: FfmpegSource,
    pub path: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnvironmentHealthSnapshot {
    pub ready: bool,
    pub download_directory: DownloadDirectoryHealth,
    pub ffmpeg: FfmpegHealth,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsExportResponse {
    pub path: String,
    pub saved: bool,
}

#[tauri::command]
pub async fn parse_create_source(
    state: State<'_, AppState>,
    request: ParseCreateSourceRequest,
    operation_id: String,
) -> CommandResult<NormalizedSourceTree> {
    let operation = state.parse_control.begin(&operation_id, "create_source");
    operation.phase(crate::parse_control::Phase::Running);
    let tree = operation
        .run(state.parse_source_for_workspace(
            &request.input,
            request.fetch_streams,
            request.expand_video_collection,
        ))
        .await?;
    Ok(tree)
}

#[tauri::command]
pub fn parse_cancel(
    state: State<'_, AppState>,
    source_id: String,
    reason: crate::parse_control::CancelReason,
) {
    state.cancel_parse(&source_id, reason);
}

#[tauri::command]
pub fn parse_progress(
    state: State<'_, AppState>,
    source_id: String,
) -> crate::parse_control::ParseProgress {
    state.parse_progress(&source_id)
}

#[tauri::command]
pub async fn parse_load_more(
    state: State<'_, AppState>,
    request: ParseSourcePageRequest,
) -> CommandResult<NormalizedSourceTree> {
    let tree = state
        .load_more(request.snapshot, &request.operation_id)
        .await?;
    Ok(tree)
}

#[tauri::command]
pub async fn parse_load_section(
    state: State<'_, AppState>,
    request: ParseSourcePageRequest,
    group_id: String,
) -> CommandResult<NormalizedSourceTree> {
    Ok(state
        .load_collection_section(&request.snapshot, &group_id, &request.operation_id)
        .await?)
}

#[tauri::command]
pub async fn parse_load_page(
    state: State<'_, AppState>,
    request: ParseLoadPageRequest,
) -> CommandResult<ParseLoadPageResponse> {
    let (tree, item_ids, _) = state
        .load_page(request.snapshot, request.page_number, &request.operation_id)
        .await?;
    Ok(ParseLoadPageResponse { tree, item_ids })
}

#[tauri::command]
pub async fn parse_load_all(
    state: State<'_, AppState>,
    request: ParseLoadAllRequest,
) -> CommandResult<NormalizedSourceTree> {
    let tree = state
        .load_all(request.snapshot, request.limit, &request.operation_id)
        .await?;
    Ok(tree)
}

#[tauri::command]
pub async fn parse_refresh_source(
    state: State<'_, AppState>,
    request: ParseSourcePageRequest,
) -> CommandResult<NormalizedSourceTree> {
    let operation = state
        .parse_control
        .begin(&request.operation_id, "refresh_source");
    let tree = operation
        .run(state.parse_source_for_workspace(&request.snapshot.source.input, false, false))
        .await?;
    Ok(tree)
}

#[tauri::command]
pub async fn selection_create_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    request: SelectionCreateTasksRequest,
    snapshot: NormalizedSourceTree,
    operation_id: String,
) -> CommandResult<SelectionCreateTasksResult> {
    let input = crate::preparation::build_input(&state, request, snapshot, operation_id.clone())?;
    state
        .task_execution()
        .set_preparation_active(&operation_id, true)?;
    let result = async {
        let plan = crate::preparation::plan_input(&state, &input, None).await?;
        state.check_account_revision(input.context.account_revision)?;
        let mut result = crate::preparation::commit(
            &state,
            plan.tasks,
            plan.skipped,
            input.policy,
            input.options.duplicate_naming_strategy,
        )?;
        result.unavailable = plan.unavailable;
        crate::preparation::publish(&app, &state, &result).await;
        Ok(result)
    }
    .await;
    if let Err(error) = state
        .task_execution()
        .set_preparation_active(&operation_id, false)
    {
        report_runtime_error(&app, &state, "stop_preparation_execution", error.into()).await;
    }
    result
}

#[tauri::command]
pub async fn selection_enqueue_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    mut request: SelectionCreateTasksRequest,
    snapshot: NormalizedSourceTree,
    operation_id: String,
    item_index_offset: usize,
) -> CommandResult<BackgroundEnqueueResult> {
    // Download All skips duplicates without interrupting the batch for a prompt.
    request.duplicate_policy = DuplicateTaskPolicy::Skip;
    let part_ids = request.part_ids.clone();
    let operation = state.parse_control.begin(&operation_id, "enqueue_batch");
    operation.phase(crate::parse_control::Phase::Running);
    let input = crate::preparation::build_input(&state, request, snapshot, operation_id.clone())?;
    state
        .task_execution()
        .set_preparation_active(&operation_id, true)?;
    let result = async {
        let (tasks, mut result) = operation
            .run(crate::preparation::plan_background_batch(
                &state,
                &input,
                part_ids,
                item_index_offset,
            ))
            .await?;
        let committed = operation
            .run(async {
                state.check_account_revision(input.context.account_revision)?;
                Ok(crate::preparation::commit(
                    &state,
                    tasks,
                    result.skipped,
                    input.policy,
                    input.options.duplicate_naming_strategy,
                ))
            })
            .await??;
        drop(operation);
        crate::preparation::publish(&app, &state, &committed).await;
        result.created = committed.created;
        result.skipped = committed.skipped_existing + committed.duplicates.len();
        Ok(result)
    }
    .await;
    if let Err(error) = state
        .task_execution()
        .set_preparation_active(&operation_id, false)
    {
        report_runtime_error(&app, &state, "stop_preparation_execution", error.into()).await;
    }
    result
}

#[tauri::command]
pub async fn selection_prepare(
    state: State<'_, AppState>,
    source_id: String,
    part_ids: Vec<String>,
    snapshot: NormalizedSourceTree,
    operation_id: String,
) -> CommandResult<NormalizedSourceTree> {
    if source_id != snapshot.source.id.0 {
        return Err(
            BdlError::classified(ErrorCode::QueueSelectionChanged, "所选来源已变化。").into(),
        );
    }
    let ids = part_ids.into_iter().map(PartId).collect::<Vec<_>>();
    let context = state.preparation_context(operation_id)?;
    let options = DownloadOptions::new(PathBuf::from("downloads"))
        .with_archive_mode(ArchiveMode::CompleteArchive);
    let prepared = state
        .prepare_selection_owned(
            snapshot,
            &ids,
            &options,
            &context,
            crate::download_resolution::SelectionPreparation::MissingStreams,
            None,
        )
        .await?;
    for id in &prepared.part_ids {
        let ready = crate::parse_session::find_part(&prepared.tree, id)
            .is_some_and(|part| part.cid.is_some() && !part.streams.is_empty());
        if !ready {
            return Err(BdlError::classified(
                ErrorCode::DownloadNoTracks,
                format!(
                    "分 P `{}` 尚无可用音视频流，请检查视频是否可播放后重试。",
                    id.0
                ),
            )
            .into());
        }
    }
    Ok(prepared.tree)
}

#[tauri::command]
pub async fn inspect_media_streams(
    state: State<'_, AppState>,
    snapshot: NormalizedSourceTree,
    part_id: String,
    operation_id: String,
) -> CommandResult<Vec<StreamFormat>> {
    let id = PartId(part_id);
    let changed = || {
        BdlError::classified(
            ErrorCode::QueueSelectionChanged,
            "请重新打开单集的媒体流详情。",
        )
    };
    let mut parts = snapshot
        .groups
        .iter()
        .flat_map(|g| &g.items)
        .flat_map(|i| &i.parts);
    if parts.next().is_none_or(|part| part.id != id)
        || parts.next().is_some()
        || snapshot.source.has_more
        || !matches!(
            snapshot.source.kind,
            bdl_core::model::SourceKind::Video
                | bdl_core::model::SourceKind::Bangumi
                | bdl_core::model::SourceKind::Cheese
        )
    {
        return Err(changed().into());
    }
    let context = state.preparation_context(operation_id)?;
    // Always query both kinds, even when the saved preset is audio-only.
    let mut options = DownloadOptions::new(PathBuf::new());
    let prepared = state
        .prepare_selection_owned(
            snapshot,
            std::slice::from_ref(&id),
            &options,
            &context,
            crate::download_resolution::SelectionPreparation::Refresh,
            None,
        )
        .await?;
    let part = crate::parse_session::find_part(&prepared.tree, &id).ok_or_else(changed)?;
    let settings = state.settings()?;
    if settings.selected_download_preset.is_empty() {
        bdl_core::workflow::DownloadWorkflow::default()
            .with_quality_settings(&settings)
            .apply(&mut options)?;
    } else {
        preset_workflow(&settings, &settings.selected_download_preset)?.apply(&mut options)?;
    }
    Ok(inspect_streams(part, &options))
}

#[tauri::command]
pub async fn selection_estimate_size(
    state: State<'_, AppState>,
    request: SelectionEstimateSizeRequest,
    snapshot: NormalizedSourceTree,
) -> CommandResult<DownloadSizeEstimate> {
    let settings = state.settings()?;
    let options = estimate_download_options(&request, &settings)?;
    let selected_part_ids = request.part_ids.into_iter().map(PartId).collect::<Vec<_>>();
    let tree = snapshot;
    let part_ids = crate::parse_session::normalize_selected_part_ids(&tree, &selected_part_ids);
    let part_ids =
        if tree.source.kind.queues_whole_posts() || tree.source.kind.prepares_list_parts() {
            crate::parse_session::expand_selected_posts(&tree, &part_ids)
        } else {
            part_ids
        };
    Ok(estimate_selected_parts_download_size(
        &tree, &part_ids, &options,
    )?)
}

#[tauri::command]
pub fn queue_list(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Vec<crate::queue_view::QueueTaskSnapshot>> {
    let tasks = state.queue_snapshot_with_completion()?;
    start_queue_worker(&app);
    Ok(tasks)
}

#[tauri::command]
pub fn queue_revision(state: State<'_, AppState>) -> u64 {
    state.queue_revision()
}

#[tauri::command]
pub async fn queue_output_sizes(
    state: State<'_, AppState>,
    task_ids: Vec<String>,
) -> CommandResult<std::collections::BTreeMap<String, Option<u64>>> {
    let requested: std::collections::HashSet<_> = task_ids.into_iter().take(200).collect();
    let tasks = state.completed_task_snapshots(&requested)?;
    let mut sizes = std::collections::BTreeMap::new();
    for task in tasks {
        let mut size: Option<u64> = None;
        for part in task
            .file_parts()
            .filter(|part| part.export_target.is_none())
        {
            if let Ok(metadata) = fs::metadata(&part.output_path).await
                && metadata.is_file()
            {
                size = Some(size.unwrap_or(0).saturating_add(metadata.len()));
            }
        }
        sizes.insert(task.id, size);
    }
    Ok(sizes)
}

#[tauri::command]
pub fn mobile_pick_export_directory(
    state: State<'_, AppState>,
    persist: bool,
) -> CommandResult<Option<DocumentTreeDirectory>> {
    Ok(state.mobile_storage().pick_document_tree(persist)?)
}

#[tauri::command]
pub fn mobile_read_clipboard_text(state: State<'_, AppState>) -> CommandResult<String> {
    Ok(state.mobile_storage().read_clipboard_text()?)
}

#[tauri::command]
pub fn mobile_write_clipboard_text(state: State<'_, AppState>, text: String) -> CommandResult<()> {
    Ok(state.mobile_storage().write_clipboard_text(&text)?)
}

#[tauri::command]
pub fn mobile_save_image_to_gallery(
    state: State<'_, AppState>,
    file_name: String,
    image_base64: String,
) -> CommandResult<String> {
    Ok(state
        .mobile_storage()
        .save_image_to_gallery(&file_name, "image/png", &image_base64)?)
}

#[tauri::command]
pub async fn mobile_prepare_notifications(
    state: State<'_, AppState>,
) -> CommandResult<NotificationPermissionState> {
    let backend = state.task_execution();

    let checker = backend.clone();
    let current =
        tauri::async_runtime::spawn_blocking(move || checker.notification_permission_state())
            .await
            .map_err(|error| {
                CommandError::from(BdlError::Platform {
                    message: format!("通知权限检查任务失败：{error}"),
                })
            })??;

    if current != NotificationPermissionState::Prompt {
        return Ok(current);
    }

    tauri::async_runtime::spawn_blocking(move || backend.request_notification_permission())
        .await
        .map_err(|error| {
            CommandError::from(BdlError::Platform {
                message: format!("通知权限请求任务失败：{error}"),
            })
        })?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn queue_startup_recovery(
    state: State<'_, AppState>,
) -> CommandResult<StartupRecoverySnapshot> {
    Ok(state.startup_recovery()?)
}

#[tauri::command]
pub fn queue_dismiss_startup_recovery(
    state: State<'_, AppState>,
) -> CommandResult<StartupRecoverySnapshot> {
    Ok(state.clear_startup_recovery()?)
}

#[tauri::command]
pub fn queue_logs(
    state: State<'_, AppState>,
    task_id: String,
    limit: Option<usize>,
) -> CommandResult<Vec<QueueLogEntry>> {
    let limit = limit.unwrap_or(200).clamp(1, 500);
    Ok(state.task_logs(&task_id, limit)?)
}

#[tauri::command]
pub fn queue_pause(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    update_task_status(app, state, &task_id, TaskStatus::Paused).map(|task| (&task).into())
}

#[tauri::command]
pub fn queue_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    update_task_status(app, state, &task_id, TaskStatus::Waiting).map(|task| (&task).into())
}

#[tauri::command]
pub fn queue_schedule(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ScheduleTaskRequest,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    let scheduled_at =
        parse_future_schedule(Some(&request.scheduled_at), Utc::now())?.ok_or_else(|| {
            BdlError::classified(ErrorCode::QueueInvalidStartTime, "请选择任务开始时间。")
        })?;
    let task = state.set_task_schedule(&request.task_id, Some(scheduled_at))?;
    publish_runnable_change(
        &app,
        &state,
        &task,
        Some(&format!("任务已定时至 {}", scheduled_at.to_rfc3339())),
    );
    Ok((&task).into())
}

#[tauri::command]
pub fn queue_unschedule(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    let task = state.set_task_schedule(&task_id, None)?;
    publish_runnable_change(&app, &state, &task, Some("已取消定时，任务恢复到队列"));
    Ok((&task).into())
}

#[tauri::command]
pub fn queue_set_speed_limit(
    app: AppHandle,
    state: State<'_, AppState>,
    request: SpeedLimitTaskRequest,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    let speed_limit = parse_speed_limit(request.speed_limit_bytes_per_second)?;
    let task = state.set_task_speed_limit(&request.task_id, speed_limit)?;
    let message = speed_limit.map_or_else(
        || "单任务下载限速已取消".to_owned(),
        |limit| format!("单任务下载限速已设为 {limit} B/s"),
    );
    publish_runnable_change(&app, &state, &task, Some(&message));
    Ok((&task).into())
}

#[tauri::command]
pub fn queue_cancel(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    update_task_status(app, state, &task_id, TaskStatus::Cancelled).map(|task| (&task).into())
}

#[tauri::command]
pub fn queue_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    retry_task(app, state.inner(), &task_id, ManualRetry::ReuseUrls).map(|task| (&task).into())
}

/// MCP deliberately permits retry only for failed tasks.
pub fn retry_failed_task(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    retry_task(app, state.inner(), &task_id, ManualRetry::FailedOnly).map(|task| (&task).into())
}

#[tauri::command]
pub async fn queue_refresh_urls_and_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<crate::queue_view::QueueTaskSnapshot> {
    refresh_urls_and_retry(app, state.inner(), &task_id)
        .await
        .map(|task| (&task).into())
}

#[tauri::command]
pub async fn queue_bulk_pause(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result = bulk_mutate_tasks(&app, state.inner(), request.task_ids, QueueAction::Pause);
    journal_bulk_failures(&state, "queue_bulk_pause", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_cancel(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result = bulk_mutate_tasks(&app, state.inner(), request.task_ids, QueueAction::Cancel);
    journal_bulk_failures(&state, "queue_bulk_cancel", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result = bulk_mutate_tasks(&app, state.inner(), request.task_ids, QueueAction::Resume);
    start_queue_worker(&app);

    journal_bulk_failures(&state, "queue_bulk_resume", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result = bulk_mutate_tasks(
        &app,
        state.inner(),
        request.task_ids,
        QueueAction::Retry(ManualRetry::ReuseUrls),
    );
    start_queue_worker(&app);
    journal_bulk_failures(&state, "queue_bulk_retry", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_refresh_urls_and_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let (queued, refresh_now) = state.partition_refresh_requests(request.task_ids)?;
    let mut result = if queued.is_empty() {
        BulkQueueResult::default()
    } else {
        let result = bulk_mutate_tasks(
            &app,
            state.inner(),
            queued,
            QueueAction::Retry(ManualRetry::RefreshUrls),
        );
        start_queue_worker(&app);
        result
    };

    for task_id in refresh_now {
        let outcome = refresh_urls_and_retry(app.clone(), state.inner(), &task_id).await;
        match outcome {
            Ok(task) => result.updated.push(task),
            Err(error) => result
                .failed
                .push(BulkQueueFailure::from_error(task_id, error)),
        }
    }

    journal_bulk_failures(&state, "queue_bulk_refresh_urls_and_retry", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_remove(
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    remove_task_records(
        state.inner(),
        crate::file_removal::RemovalSelection::Requested(&request.task_ids),
    )
    .await
}

#[tauri::command]
pub async fn queue_clear_completed(state: State<'_, AppState>) -> CommandResult<BulkQueueResult> {
    remove_task_records(
        state.inner(),
        crate::file_removal::RemovalSelection::Completed,
    )
    .await
}

async fn remove_task_records(
    state: &AppState,
    selection: crate::file_removal::RemovalSelection<'_>,
) -> CommandResult<BulkQueueResult> {
    let outcome = state.remove_task_records(selection).await?;
    let mut result = BulkQueueResult {
        removed: outcome.removed,
        failed: outcome
            .failed
            .into_iter()
            .map(|(id, error)| BulkQueueFailure::from_error(id, error.into()))
            .collect(),
        ..Default::default()
    };
    journal_bulk_failures(state, "queue_bulk_remove", &mut result).await;
    Ok(result)
}

async fn refresh_urls_and_retry(
    app: AppHandle,
    state: &AppState,
    task_id: &str,
) -> CommandResult<DownloadTask> {
    let task = state.task_snapshot(task_id)?;
    QueueAction::Retry(ManualRetry::RefreshUrls).validate(task.status)?;
    if task.media_selection.deferred.is_some() || task.can_resolve_media_urls() {
        return retry_task(app, state, task_id, ManualRetry::RefreshUrls);
    }
    emit_queue_log(&app, state, task_id, QueueLogLevel::Info, "刷新下载地址");
    if let Err(error) = state
        .refresh_task_media_urls(task_id, crate::parse_pacing::CooldownBehavior::Report)
        .await
    {
        let error = CommandError::from(error);
        crate::transfer_events::observe_queue(
            state
                .append_task_log(error.task_log(task_id, "refresh_urls"))
                .map_err(CommandError::from)
                .and_then(|entry| events::emit(&app, events::QUEUE_LOG_APPENDED, &entry)),
        );
        return Err(error);
    }

    retry_task(app, state, task_id, ManualRetry::ReuseUrls)
}

fn retry_task(
    app: AppHandle,
    state: &AppState,
    task_id: &str,
    mode: ManualRetry,
) -> CommandResult<DownloadTask> {
    let task = state.retry_task_with_mode(task_id, mode)?;
    publish_runnable_change(&app, state, &task, Some("重试任务"));
    Ok(task)
}

fn bulk_mutate_tasks(
    app: &AppHandle,
    state: &AppState,
    task_ids: Vec<String>,
    action: QueueAction,
) -> BulkQueueResult {
    let changed = match state.bulk_update_tasks(&task_ids, action) {
        Ok(changed) => changed,
        Err(error) => {
            let error = CommandError::from(error);
            return BulkQueueResult {
                updated: vec![],
                removed: vec![],
                failed: task_ids
                    .into_iter()
                    .map(|task_id| BulkQueueFailure::from_error(task_id, error.clone()))
                    .collect(),
            };
        }
    };
    let result = BulkQueueResult {
        updated: changed.updated,
        removed: vec![],
        failed: changed
            .failed
            .into_iter()
            .map(|(task_id, error)| BulkQueueFailure::from_error(task_id, error.into()))
            .collect(),
    };
    // The invocation returns the committed tasks to the queue view in one batch.
    if matches!(action, QueueAction::Retry(_)) {
        for task in &result.updated {
            emit_queue_log(app, state, &task.id, QueueLogLevel::Info, "重试任务");
        }
    }
    result
}

#[tauri::command]
pub async fn queue_remove(
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<QueueRemoveResponse> {
    Ok(QueueRemoveResponse {
        removed: state.stop_and_remove_task(&task_id).await?,
    })
}

#[tauri::command]
pub async fn queue_delete_preview(
    app: AppHandle,
    request: BulkQueueRequest,
) -> CommandResult<crate::file_removal::RemovalPreview> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .preview_task_deletion(&request.task_ids)
    })
    .await
    .map_err(|e| CommandError {
        code: "cleanup_failed".into(),
        ..CommandError::coded(ErrorCode::FileCleanupFailed, e)
    })?
    .map_err(Into::into)
}

#[tauri::command]
pub async fn queue_delete_files(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> CommandResult<BulkQueueResult> {
    let result = state.delete_task_files(&token).await;
    start_queue_worker(&app);
    let removed = result?;
    Ok(BulkQueueResult {
        removed,
        ..Default::default()
    })
}

#[tauri::command]
pub async fn maintenance_temp_preview(
    app: AppHandle,
) -> CommandResult<crate::file_removal::RemovalPreview> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().preview_temp_cleanup())
        .await
        .map_err(|e| CommandError {
            code: "cleanup_failed".into(),
            ..CommandError::coded(ErrorCode::FileCleanupFailed, e)
        })?
        .map_err(Into::into)
}

#[tauri::command]
pub fn queue_open_file(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    cid: Option<u64>,
) -> CommandResult<()> {
    let task = state.task_snapshot(&task_id)?;
    let task = task
        .file_parts()
        .find(|part| {
            cid.is_none_or(|cid| {
                part.refresh_intent
                    .as_ref()
                    .is_some_and(|intent| intent.cid == cid)
            })
        })
        .ok_or_else(|| {
            BdlError::classified(ErrorCode::QueueTaskMissing, "找不到这个分 P 的下载记录。")
        })?;
    if let Some(target) = task.export_target.as_ref() {
        state.mobile_storage().open_exported_file(target)?;
        return Ok(());
    }
    if task.output_path.exists() {
        open_path(&app, &task.output_path)
    } else if task.status == TaskStatus::Completed
        && task.media_selection.workflow.is_none()
        && task
            .resources
            .iter()
            .any(|resource| resource.kind != bdl_core::queue::DownloadResourceKind::Asset)
    {
        Err(CommandError {
            detail: None,
            problem: Some(Box::new(ErrorCode::FileNotFound.into())),
            code: "output_file_missing".to_owned(),
            message: "找不到下载文件，文件可能已被移动或删除。".to_owned(),
        })
    } else {
        open_task_output_dir(&app, task)
    }
}

#[tauri::command]
pub fn queue_open_dir(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> CommandResult<()> {
    let task = state.task_snapshot(&task_id)?;
    if let Some(target) = task.export_target.as_ref() {
        state.mobile_storage().open_export_directory(target)?;
        return Ok(());
    }
    if let Some(deferred) = &task.media_selection.deferred
        && let Some(directory) = &deferred.document_tree
    {
        state
            .mobile_storage()
            .open_export_directory(&DownloadExportTarget::DocumentTree {
                tree_uri: directory.tree_uri.clone(),
                relative_path: String::new(),
                duplicate_naming_strategy: deferred.options.duplicate_naming_strategy,
                document_uri: None,
            })?;
        return Ok(());
    }
    open_task_output_dir(&app, &task)
}

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> CommandResult<()> {
    if !is_allowed_external_url(&url) {
        return Err(CommandError {
            detail: None,
            problem: Some(Box::new(ErrorCode::PlatformUrlBlocked.into())),
            code: "external_url_not_allowed".to_owned(),
            message: "该链接不在允许打开的列表中。".to_owned(),
        });
    }

    app.opener()
        .open_url(url, None::<String>)
        .map_err(|error| CommandError {
            code: "open_url_failed".to_owned(),
            ..CommandError::coded(ErrorCode::PlatformOpenUrlFailed, error)
        })
}

fn is_allowed_external_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }

    matches!(
        url.host_str(),
        Some(
            "bilibili.com"
                | "www.bilibili.com"
                | "space.bilibili.com"
                | "github.com"
                | "www.yuelili.com"
                | "apps.yuelili.com"
        )
    )
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> CommandResult<SettingsSnapshot> {
    Ok(state.settings()?)
}

#[tauri::command]
pub fn settings_update(
    state: State<'_, AppState>,
    settings: serde_json::Map<String, serde_json::Value>,
) -> CommandResult<SettingsSnapshot> {
    Ok(state.edit_settings(|current| current.apply_patch(settings))?)
}

#[tauri::command]
pub async fn environment_health(
    request: EnvironmentHealthRequest,
) -> CommandResult<EnvironmentHealthSnapshot> {
    let download_path = resolve_download_directory(request.download_dir.as_deref())?;
    let download_directory = check_download_directory(download_path).await;
    let ffmpeg = check_ffmpeg(request.ffmpeg_path.as_deref()).await;
    let ready = matches!(
        download_directory.status,
        DownloadDirectoryStatus::Ready | DownloadDirectoryStatus::Missing
    ) && ffmpeg.status == FfmpegStatus::Ready;

    Ok(EnvironmentHealthSnapshot {
        ready,
        download_directory,
        ffmpeg,
    })
}

#[tauri::command]
pub async fn environment_create_download_directory(
    request: CreateDownloadDirectoryRequest,
) -> CommandResult<DownloadDirectoryHealth> {
    let path = resolve_download_directory(Some(&request.path))?;
    fs::create_dir_all(&path).await.map_err(BdlError::from)?;
    Ok(check_download_directory(path).await)
}

#[tauri::command]
pub async fn maintenance_cleanup_cache(
    app: AppHandle,
    tree_uri: Option<String>,
) -> CommandResult<crate::file_removal::CleanupResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut result = state.clean_export_cache(tree_uri.as_deref())?;
        if tree_uri.is_none() {
            result.merge(crate::file_removal::clear_cache_directory(
                &state.data_dir().join("cache"),
            )?);
        }
        Ok(result)
    })
    .await
    .map_err(|e| CommandError::coded(ErrorCode::FileCleanupFailed, e))?
}

#[tauri::command]
pub async fn maintenance_cleanup_temp(
    app: AppHandle,
    token: String,
) -> CommandResult<crate::file_removal::CleanupResult> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().cleanup_temp_files(&token))
        .await
        .map_err(|e| CommandError::coded(ErrorCode::FileCleanupFailed, e))?
        .map_err(Into::into)
}

// The entry page can fail before settings or the rest of the application load.
#[tauri::command]
pub async fn runtime_environment(
    state: State<'_, AppState>,
) -> CommandResult<crate::runtime_environment::RuntimeEnvironment> {
    let backend = state.task_execution();
    let environment =
        tauri::async_runtime::spawn_blocking(move || backend.device_environment().map(Into::into))
            .await
            .map_err(|error| BdlError::Platform {
                message: format!("读取设备信息失败：{error}"),
            })??;
    Ok(environment)
}

#[tauri::command]
pub async fn diagnostics_environment(
    state: State<'_, AppState>,
) -> CommandResult<crate::diagnostic_export::DiagnosticEnvironment> {
    Ok(crate::diagnostic_export::collect_environment(&state).await?)
}

#[tauri::command]
pub async fn diagnostics_record_operation_error(
    state: State<'_, AppState>,
    command: String,
    error: CommandError,
) -> CommandResult<i64> {
    Ok(record_runtime_error(&state, &command, &error).await?)
}

#[tauri::command]
pub fn diagnostics_operation_errors(
    state: State<'_, AppState>,
) -> CommandResult<Vec<bdl_core::storage::OperationErrorRecord>> {
    Ok(state.operation_errors(20)?)
}

#[tauri::command]
pub async fn diagnostics_export(
    state: State<'_, AppState>,
    task_id: Option<String>,
) -> CommandResult<DiagnosticsExportResponse> {
    let path = export_diagnostics(&state, task_id.as_deref()).await?;
    #[cfg(target_os = "android")]
    let saved = state.mobile_storage().save_diagnostic_file(&path)?;
    #[cfg(not(target_os = "android"))]
    let saved = true;
    Ok(DiagnosticsExportResponse {
        path: path.to_string_lossy().into_owned(),
        saved,
    })
}

#[tauri::command]
pub fn diagnostics_open_directory(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    open_path(&app, &state.data_dir().join("diagnostics"))
}

pub async fn diagnostic_report(
    state: &AppState,
    task_id: Option<&str>,
) -> BdlResult<serde_json::Value> {
    let settings = state.settings()?;
    let mut settings_json = serde_json::to_value(&settings).map_err(BdlError::from)?;
    if let Some(proxy_url) = settings_json
        .get("proxy_url")
        .and_then(serde_json::Value::as_str)
        .map(redact_url)
    {
        settings_json["proxy_url"] = serde_json::Value::String(proxy_url);
    }

    let mut tasks = state.queue_snapshot()?;
    if let Some(task_id) = task_id {
        tasks.retain(|task| task.id == task_id);
        if tasks.is_empty() {
            return Err(BdlError::classified(
                ErrorCode::QueueTaskMissing,
                "任务不存在，请刷新任务列表。",
            ));
        }
    }
    let redacted_tasks = tasks
        .iter()
        .cloned()
        .map(redact_task_for_diagnostics)
        .collect::<Vec<_>>();
    let task_logs = tasks
        .iter()
        .map(|task| {
            let logs = state
                .task_logs(&task.id, if task_id.is_some() { 1000 } else { 50 })?
                .into_iter()
                .map(redact_log_for_diagnostics)
                .collect::<Vec<_>>();
            Ok(serde_json::json!({
                "task_id": task.id,
                "logs": logs,
            }))
        })
        .collect::<BdlResult<Vec<_>>>()?;

    let mut report = serde_json::json!({
        "environment": crate::diagnostic_export::collect_environment(state).await?,
        "generated_at": Utc::now().to_rfc3339(),
        "version": crate::version(),
        "data_dir": state.data_dir(),
        "settings": settings_json,
        "tasks": redacted_tasks,
        "task_logs": task_logs,
        "operation_errors": if task_id.is_none() { state.operation_errors(200)? } else { Vec::new() },
    });
    if task_id.is_none() {
        report["account"] = serde_json::to_value(state.account()?).map_err(BdlError::from)?;
        let jobs = state
            .preparation_jobs()
            .into_iter()
            .map(|mut job| {
                job.input = bdl_core::account::redact_diagnostic(&job.input);
                for failure in &mut job.failures {
                    failure.title = bdl_core::account::redact_diagnostic(&failure.title);
                    failure.part_id = bdl_core::account::redact_diagnostic(&failure.part_id);
                }
                for error in job
                    .error
                    .iter_mut()
                    .chain(job.failures.iter_mut().map(|failure| &mut failure.error))
                {
                    error.message = bdl_core::account::redact_diagnostic(&error.message);
                    error.detail = error
                        .detail
                        .as_deref()
                        .map(bdl_core::account::redact_diagnostic);
                }
                job
            })
            .collect::<Vec<_>>();
        report["preparations"] = serde_json::to_value(jobs)?;
    }
    Ok(report)
}

pub async fn export_diagnostics(
    state: &AppState,
    task_id: Option<&str>,
) -> BdlResult<std::path::PathBuf> {
    let report = diagnostic_report(state, task_id).await?;
    let bytes = serde_json::to_vec_pretty(&report)?;
    let data_dir = state.data_dir();
    tauri::async_runtime::spawn_blocking(move || crate::diagnostic_files::write(&data_dir, &bytes))
        .await
        .map_err(|error| {
            BdlError::caused_by(
                ErrorCode::PlatformFailed,
                format!("诊断导出任务失败：{error}"),
                error,
            )
        })?
}

#[derive(Debug, Serialize)]
pub struct LogMaintenanceUsage {
    pub log_count: u64,
    pub log_bytes: u64,
    pub cleanable_log_count: u64,
    pub diagnostic_files: usize,
    pub diagnostic_bytes: u64,
}

#[tauri::command]
pub async fn maintenance_log_usage(app: AppHandle) -> CommandResult<LogMaintenanceUsage> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (log_count, log_bytes, cleanable_log_count) = state.task_log_usage()?;
        let (diagnostic_files, diagnostic_bytes) =
            crate::diagnostic_files::usage(&state.data_dir())?;
        Ok(LogMaintenanceUsage {
            log_count,
            log_bytes,
            cleanable_log_count,
            diagnostic_files,
            diagnostic_bytes,
        })
    })
    .await
    .map_err(|error| {
        BdlError::caused_by(
            ErrorCode::PlatformFailed,
            format!("读取日志用量失败：{error}"),
            error,
        )
    })?
}

#[tauri::command]
pub async fn maintenance_cleanup_logs(
    app: AppHandle,
) -> CommandResult<bdl_core::storage::TaskLogCleanup> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .clear_finished_task_logs()
            .map_err(CommandError::from)
    })
    .await
    .map_err(|error| {
        BdlError::caused_by(
            ErrorCode::PlatformFailed,
            format!("清理任务日志失败：{error}"),
            error,
        )
    })?
}

#[tauri::command]
pub async fn maintenance_cleanup_diagnostics(app: AppHandle) -> CommandResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::diagnostic_files::clear(&app.state::<AppState>().data_dir())
            .map_err(CommandError::from)
    })
    .await
    .map_err(|error| {
        BdlError::caused_by(
            ErrorCode::PlatformFailed,
            format!("清理诊断文件失败：{error}"),
            error,
        )
    })?
}

#[tauri::command]
pub fn account_get(state: State<'_, AppState>) -> CommandResult<AccountSnapshot> {
    Ok(state.account()?)
}

#[tauri::command]
pub async fn account_login_qr_start(
    state: State<'_, AppState>,
    request_id: String,
) -> CommandResult<QrLoginSession> {
    let generation = state.begin_qr_login(&request_id)?;
    let session = start_qr_login().await?;
    state.register_qr_login(generation, &session.qrcode_key)?;
    Ok(session)
}

#[tauri::command]
pub fn account_login_qr_cancel(
    state: State<'_, AppState>,
    request_id: String,
) -> CommandResult<()> {
    Ok(state.cancel_qr_login(&request_id)?)
}

#[tauri::command]
pub async fn account_login_qr_poll(
    app: AppHandle,
    state: State<'_, AppState>,
    request: AccountLoginQrPollRequest,
) -> CommandResult<AccountLoginQrPollResponse> {
    let generation = state.qr_login_generation(&request.qrcode_key)?;
    let outcome = poll_qr_login(&request.qrcode_key).await?;
    if state.qr_login_generation(&request.qrcode_key)? != generation {
        return Err(BdlError::Account {
            message: "二维码会话已结束。".into(),
        }
        .into());
    }
    let account = match outcome.cookie_header {
        Some(cookie_header) => {
            let account =
                state.import_qr_cookie(&request.qrcode_key, generation, &cookie_header)?;
            events::emit(&app, events::ACCOUNT_UPDATED, &account)?;
            Some(account)
        }
        None => None,
    };

    Ok(AccountLoginQrPollResponse {
        status: outcome.status,
        message: outcome.message,
        account,
    })
}

#[tauri::command]
pub fn account_import_cookie(
    app: AppHandle,
    state: State<'_, AppState>,
    request: AccountImportCookieRequest,
) -> CommandResult<AccountSnapshot> {
    let account = state.import_cookie(&request.cookie)?;
    events::emit(&app, events::ACCOUNT_UPDATED, &account)?;
    Ok(account)
}

#[tauri::command]
pub fn account_logout(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<AccountSnapshot> {
    let account = state.logout()?;
    events::emit(&app, events::ACCOUNT_UPDATED, &account)?;
    Ok(account)
}

#[tauri::command]
pub async fn account_verify(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<AccountSnapshot> {
    let account = state.verify_account().await?;
    events::emit(&app, events::ACCOUNT_UPDATED, &account)?;
    Ok(account)
}

#[tauri::command]
pub async fn account_playback_history(
    state: State<'_, AppState>,
    cursor: Option<bdl_core::account::PlaybackCursor>,
) -> CommandResult<bdl_core::account::PlaybackHistoryPage> {
    Ok(state.playback_history(cursor).await?)
}

#[tauri::command]
pub async fn account_library_list(
    state: State<'_, AppState>,
    request: AccountLibraryRequest,
) -> CommandResult<AccountLibraryPage> {
    Ok(state
        .account_library(request.kind, request.page, request.page_size)
        .await?)
}

pub fn start_account_startup_verification(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let state = app.state::<AppState>();
        let account = match state.verify_account().await {
            Ok(account) => account,
            Err(error) => {
                tracing::warn!("startup account verification failed: {error}");
                report_runtime_error(&app, &state, "startup_account_verification", error.into())
                    .await;
                match state.account() {
                    Ok(account) => account,
                    Err(error) => {
                        tracing::warn!(
                            "failed to read account after startup verification: {error}"
                        );
                        return;
                    }
                }
            }
        };

        if let Err(error) = events::emit(&app, events::ACCOUNT_UPDATED, &account) {
            tracing::warn!("failed to emit startup account update: {}", error.message);
        }
    });
}

pub fn start_queue_processing(app: &AppHandle) {
    start_queue_worker(app);
}

fn publish_runnable_change(
    app: &AppHandle,
    state: &AppState,
    task: &DownloadTask,
    message: Option<&str>,
) {
    wake_after_commit(
        events::try_task_updated(app, task),
        message.map_or(Ok(()), |text| {
            try_record_queue_log(app, state, &task.id, QueueLogLevel::Info, text, None)
        }),
        || start_queue_worker(app),
    );
}

fn update_task_status(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: &str,
    status: TaskStatus,
) -> CommandResult<DownloadTask> {
    let task = state.update_task_status(task_id, status)?;
    if status.can_start() {
        publish_runnable_change(&app, &state, &task, None);
    } else {
        events::task_updated(&app, &task);
    }
    Ok(task)
}

async fn check_download_directory(path: PathBuf) -> DownloadDirectoryHealth {
    let display_path = path.to_string_lossy().into_owned();
    let metadata = match fs::metadata(&path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return DownloadDirectoryHealth {
                status: DownloadDirectoryStatus::Missing,
                path: display_path,
                message: "开始下载时将自动创建保存目录。".to_owned(),
            };
        }
        Err(error) => {
            return DownloadDirectoryHealth {
                status: DownloadDirectoryStatus::Unwritable,
                path: display_path,
                message: format!("无法访问保存目录：{error}"),
            };
        }
    };

    if !metadata.is_dir() {
        return DownloadDirectoryHealth {
            status: DownloadDirectoryStatus::NotDirectory,
            path: display_path,
            message: "保存路径指向文件，不是目录。".to_owned(),
        };
    }

    let probe_path = path.join(format!(
        ".bdl-write-probe-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let probe_result = async {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&probe_path)
            .await?;
        file.write_all(b"bdl").await?;
        file.flush().await?;
        drop(file);
        fs::remove_file(&probe_path).await
    }
    .await;

    match probe_result {
        Ok(()) => DownloadDirectoryHealth {
            status: DownloadDirectoryStatus::Ready,
            path: display_path,
            message: "保存目录可写。".to_owned(),
        },
        Err(error) => {
            let _ = fs::remove_file(&probe_path).await;
            DownloadDirectoryHealth {
                status: DownloadDirectoryStatus::Unwritable,
                path: display_path,
                message: format!("保存目录不可写：{error}"),
            }
        }
    }
}

#[cfg(target_os = "android")]
async fn check_ffmpeg(_configured: Option<&str>) -> FfmpegHealth {
    FfmpegHealth {
        status: FfmpegStatus::Ready,
        source: FfmpegSource::Native,
        path: None,
        version: Some("FFmpeg 8.1.2 (Android ARM64 bundled)".to_owned()),
        message: "Android 内置 FFmpeg 媒体合并可用。".to_owned(),
    }
}

#[cfg(not(target_os = "android"))]
async fn check_ffmpeg(configured: Option<&str>) -> FfmpegHealth {
    let configured_path = configured
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let source = if configured_path.is_some() {
        FfmpegSource::Configured
    } else {
        FfmpegSource::System
    };
    let muxer = match MediaMuxer::new(MediaMuxerConfig {
        ffmpeg_path: configured_path,
    }) {
        Ok(muxer) => muxer,
        Err(MuxError::FfmpegNotFound { path }) => {
            return FfmpegHealth {
                status: FfmpegStatus::Missing,
                source,
                path: Some(path),
                version: None,
                message: "未找到可用的 FFmpeg。".to_owned(),
            };
        }
        Err(error) => {
            return FfmpegHealth {
                status: FfmpegStatus::Invalid,
                source,
                path: None,
                version: None,
                message: format!("FFmpeg 配置无效：{error}"),
            };
        }
    };

    match tokio::time::timeout(std::time::Duration::from_secs(3), muxer.probe()).await {
        Ok(Ok(probe)) => FfmpegHealth {
            status: FfmpegStatus::Ready,
            source,
            path: Some(probe.path.to_string_lossy().into_owned()),
            version: Some(probe.version),
            message: "FFmpeg 可用。".to_owned(),
        },
        Ok(Err(error)) => FfmpegHealth {
            status: FfmpegStatus::Invalid,
            source,
            path: Some(muxer.ffmpeg_path().to_string_lossy().into_owned()),
            version: None,
            message: format!("FFmpeg 无法运行：{error}"),
        },
        Err(_) => FfmpegHealth {
            status: FfmpegStatus::Invalid,
            source,
            path: Some(muxer.ffmpeg_path().to_string_lossy().into_owned()),
            version: None,
            message: "FFmpeg 检查超时。".to_owned(),
        },
    }
}

fn open_task_output_dir(app: &AppHandle, task: &DownloadTask) -> CommandResult<()> {
    let dir = task
        .media_selection
        .deferred
        .as_ref()
        .map(|deferred| deferred.options.output_dir.as_path())
        .or_else(|| task.output_path.parent())
        .ok_or_else(|| CommandError {
            detail: None,
            problem: Some(Box::new(ErrorCode::FileInvalidPath.into())),
            code: "invalid_output_path".to_owned(),
            message: format!("任务 `{}` 没有有效输出目录。", task.title),
        })?;
    std::fs::create_dir_all(dir).map_err(BdlError::from)?;
    open_path(app, dir)
}

fn open_path(app: &AppHandle, path: &Path) -> CommandResult<()> {
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<String>)
        .map_err(|error| CommandError {
            code: "open_path_failed".to_owned(),
            ..CommandError::coded(ErrorCode::FileOpenFailed, error)
        })
}

#[cfg(test)]
mod tests;
