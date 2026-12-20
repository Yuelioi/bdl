use bdl_core::public_error::{ErrorCode, ErrorCondition, PublicError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use bdl_core::account::{
    AccountLibraryFolderKind, AccountLibraryPage, QrLoginSession, QrLoginStatus, poll_qr_login,
    start_qr_login,
};
use bdl_core::fetcher::{
    FetchCancelToken, FetchConfig, FetchProgress, ProgressSender, ReqwestFetcher,
};
use bdl_core::ids::PartId;
use bdl_core::model::NormalizedSourceTree;
#[cfg(not(target_os = "android"))]
use bdl_core::muxer::{MediaMuxer, MediaMuxerConfig};
use bdl_core::muxer::{MuxError, MuxRequest};
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::planner::streams::{ManualStreams, StreamFormat, inspect_streams};
use bdl_core::planner::{
    ArchiveMode, DownloadMediaMode, DownloadOptions, DownloadSizeEstimate, MissingQualityPolicy,
    StreamPreference, estimate_selected_parts_download_size, parse_stream_codec,
};
use bdl_core::queue::{
    DownloadExportTarget, DownloadResource, DownloadResourceIntent, DownloadTask,
    DuplicateTaskPolicy, QueueLogEntry, QueueLogLevel, ResourceStatus, TaskStatus,
    portable_relative_path, retarget_task_path,
};
use bdl_core::settings::{
    DocumentTreeDirectory, validate_embedding_container, validate_speed_limit,
};
use bdl_core::{BdlError, BdlResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::unbounded_channel;
use url::Url;

use crate::diagnostic_export::{
    redact_log as redact_log_for_diagnostics, redact_task as redact_task_for_diagnostics,
    redact_url,
};
use crate::events;
use crate::media_finalize::{
    completed_resource_by_intent, select_mux_attachments, task_has_resource_intent, write_nfo,
};
use crate::mobile_storage::{ExportOutcome, ExportResult, MobileStorage};
use crate::queue_coordinator::ManualRetry;
use crate::queue_worker::start as start_queue_worker;
use crate::state::{AccountSnapshot, AppState, SettingsSnapshot, StartupRecoverySnapshot};
use crate::task_execution::NotificationPermissionState;
use bdl_core::diagnostics::classify_failure;

pub type CommandResult<T> = Result<T, CommandError>;

#[cfg(target_os = "android")]
mod android_mux;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandError {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Box<PublicError>>,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl From<BdlError> for CommandError {
    fn from(error: BdlError) -> Self {
        let problem = Some(Box::new(error.public_problem()));
        let cause = error.root_cause();
        if matches!(
            cause,
            BdlError::Classified { .. } | BdlError::DownloadHttp { .. }
        ) {
            let condition = error.public_condition();
            let detail = bdl_core::account::redact_diagnostic(&error.to_string());
            return Self {
                problem,
                code: condition.code.to_string(),
                message: condition.message(true),
                detail: Some(detail),
            };
        }
        if let BdlError::ParseRestricted { source, .. } = cause {
            let original = source.as_ref().map(ToString::to_string);
            let rule = original.as_deref().and_then(classify_failure);
            let code = rule.map_or("source_access_restricted", |rule| rule.code.as_str());
            let reason = rule.map_or("B 站请求暂时受限", |rule| rule.summary.as_str());
            let message = format!("{reason}。{cause}");
            let detail = original.map_or_else(
                || error.to_string(),
                |original| format!("{error}\n原始错误：{original}"),
            );
            let detail = Some(bdl_core::account::redact_diagnostic(&detail));
            tracing::warn!(code, message, detail = ?detail, "BDL operation failed");
            return Self {
                problem,
                code: code.to_owned(),
                message,
                detail,
            };
        }
        let raw = bdl_core::account::redact_diagnostic(&error.to_string());
        let explicit = bdl_core::diagnostics::explicit_failure(&raw);
        let code = explicit.map_or_else(
            || command_error_code(cause).to_owned(),
            |rule| rule.code.clone(),
        );
        let message = bdl_core::account::redact_sensitive(
            &explicit
                .map(|rule| format!("{}。{}", rule.summary, rule.detail))
                .or_else(|| command_error_message(cause))
                .unwrap_or_else(|| bdl_core::account::redact_diagnostic(&cause.to_string())),
        );
        let detail = (raw != message).then_some(raw);
        tracing::warn!(code, message, detail = ?detail, "BDL operation failed");
        Self {
            problem,
            code,
            message,
            detail,
        }
    }
}

impl CommandError {
    pub fn coded(code: ErrorCode, diagnostic: impl std::fmt::Display) -> Self {
        let condition = ErrorCondition::new(code);
        Self {
            code: code.to_string(),
            message: condition.message(true),
            detail: Some(bdl_core::account::redact_diagnostic(
                &diagnostic.to_string(),
            )),
            problem: Some(Box::new(PublicError::new(condition))),
        }
    }

    pub(crate) fn with_context(mut self, context: &str) -> Self {
        let detail = self.detail.take().unwrap_or_else(|| self.message.clone());
        self.detail = Some(bdl_core::account::redact_diagnostic(&format!(
            "{context}\n{detail}"
        )));
        self
    }

    pub(crate) fn task_log(&self, task_id: &str, stage: &str) -> QueueLogEntry {
        QueueLogEntry {
            task_id: task_id.to_owned(),
            level: QueueLogLevel::Error,
            message: bdl_core::account::redact_diagnostic(&format!(
                "[stage={stage} code={}] {}",
                self.code,
                self.diagnostic_message()
            )),
            problem: self.problem.as_deref().cloned(),
            created_at: Utc::now().to_rfc3339(),
        }
    }

    pub(crate) fn diagnostic_message(&self) -> String {
        match &self.detail {
            Some(detail) => format!("{}\n原始错误：{detail}", self.message),
            None => self.message.clone(),
        }
    }
}

fn command_error_code(error: &BdlError) -> &'static str {
    match error {
        BdlError::ParseCancelled { .. } => "parse_cancelled",
        BdlError::InvalidInput { .. } => "parse_unrecognized",
        BdlError::UnsupportedSource { .. } => "unsupported_source",
        BdlError::DrmProtected => "drm_protected",
        BdlError::CoursePreviewOnly => "course_preview_only",
        BdlError::Mux(MuxError::FfmpegNotFound { .. }) => "missing_ffmpeg",
        BdlError::Io(error) if error.kind() == ErrorKind::PermissionDenied => "file_access_denied",
        BdlError::Storage(_) => "database_error",
        BdlError::Serialization(_) => "data_format_error",
        BdlError::Io(_) => "local_io_failed",
        _ if classify_failure(&error.to_string()).is_some() => {
            &classify_failure(&error.to_string())
                .expect("classified failure")
                .code
        }
        BdlError::Bpi(message) if message.contains("failed to decode response") => {
            "bilibili_response_decode_failed"
        }
        BdlError::Bpi(_) | BdlError::BpiHttp { .. } => "bilibili_api_error",
        BdlError::BpiTransport { source, .. } => {
            if source.is_timeout() {
                "network_timeout"
            } else {
                "bilibili_request_failed"
            }
        }
        BdlError::Fetch { .. } => "download_error",
        BdlError::Platform { .. } => "platform_error",
        _ => "core_error",
    }
}

fn command_error_message(error: &BdlError) -> Option<String> {
    match error {
        BdlError::ParseCancelled { .. } => Some("解析已停止。".into()),
        BdlError::Storage(_) => Some("本地数据读写失败，请查看错误详情。".into()),
        BdlError::Serialization(_) => Some("应用数据格式异常，请查看错误详情。".into()),
        BdlError::DrmProtected | BdlError::CoursePreviewOnly => Some(error.to_string()),
        BdlError::InvalidInput { message } => Some(message.clone()),
        BdlError::UnsupportedSource { kind } => Some(format!("暂不支持 `{kind}` 类型的来源。")),
        BdlError::Mux(MuxError::FfmpegNotFound { .. }) => Some(
            "未找到 FFmpeg。请在设置中选择 FFmpeg 可执行文件，检查就绪并保存后重试。".to_owned(),
        ),
        BdlError::Io(error) if error.kind() == ErrorKind::PermissionDenied => {
            Some("本地文件访问被拒绝，请检查文件或目录权限。".to_owned())
        }
        BdlError::Io(_) => Some("本地文件操作失败，请查看错误详情。".into()),
        _ if classify_failure(&error.to_string()).is_some() => {
            let rule = classify_failure(&error.to_string()).expect("classified failure");
            Some(format!("{}。{}", rule.summary, rule.detail))
        }
        BdlError::Bpi(message) if message.contains("failed to decode response") => Some(
            "解析失败，返回的数据暂时无法解析。请稍后重试；如果持续失败，请反馈问题。".to_owned(),
        ),
        BdlError::Bpi(_) | BdlError::BpiHttp { .. } => {
            Some("操作失败，暂时无法获取 Bilibili 数据，请稍后重试。".to_owned())
        }
        BdlError::Fetch { .. } => Some("下载失败，请查看错误详情。".into()),
        BdlError::Platform { message } => Some(message.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod course_error_tests {
    use super::*;

    #[test]
    fn drm_error_preserves_actionable_message() {
        let error = CommandError::from(BdlError::DrmProtected);
        assert_eq!(error.code, "drm_protected");
        assert!(error.message.contains("DRM"));
        assert!(error.message.contains("暂不支持下载"));
    }

    #[test]
    fn preview_error_preserves_actionable_message() {
        let error = CommandError::from(BdlError::CoursePreviewOnly);
        assert_eq!(error.code, "course_preview_only");
        assert!(error.message.contains("只能试看"));
        assert!(error.message.contains("已购买"));
    }
}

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

    fn from_message(task_id: String, message: String) -> Self {
        Self::from_error(
            task_id,
            CommandError {
                problem: Some(Box::new(ErrorCode::QueueTaskMissing.into())),
                code: "task_operation_failed".into(),
                message,
                detail: None,
            },
        )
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

#[derive(Debug, Clone, Serialize)]
pub struct QueueProgressEntry {
    pub task_id: String,
    pub resource_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub created_at: String,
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

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SelectionCreateTasksRequest {
    pub manual_streams: Option<ManualStreams>,
    pub download_workflow: Option<bdl_core::workflow::DownloadWorkflow>,
    pub download_preset_id: Option<String>,
    pub source_id: String,
    pub part_ids: Vec<String>,
    pub output_dir: Option<String>,
    pub document_tree_output: Option<DocumentTreeDirectory>,
    pub archive_mode: Option<String>,
    pub output_extension: Option<String>,
    pub subtitle_format: Option<bdl_core::subtitles::SubtitleFormat>,
    pub danmaku_format: Option<bdl_core::danmaku::DanmakuFormat>,
    pub naming_template: Option<String>,
    pub naming_template_version: Option<u8>,
    pub duplicate_naming_strategy: Option<bdl_core::naming::DuplicateNamingStrategy>,
    pub archive_assets: Option<bdl_core::planner::ArchiveAssetSelection>,
    pub retain_raw_streams: Option<bool>,
    pub embed_cover: Option<bool>,
    pub embed_subtitles: Option<bool>,
    pub missing_quality_policy: Option<String>,
    pub media_mode: Option<String>,
    pub quality: Option<String>,
    pub audio_quality: Option<String>,
    pub codec: Option<String>,
    pub media_preferences: Option<bdl_core::media_preferences::MediaPreferences>,
    pub scheduled_at: Option<String>,
    pub speed_limit_bytes_per_second: Option<u64>,
    #[serde(default)]
    pub duplicate_policy: DuplicateTaskPolicy,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SelectionEstimateSizeRequest {
    pub download_preset_id: Option<String>,
    pub source_id: String,
    pub part_ids: Vec<String>,
    pub missing_quality_policy: Option<String>,
    pub media_mode: Option<String>,
    pub quality: Option<String>,
    pub audio_quality: Option<String>,
    pub codec: Option<String>,
    pub media_preferences: Option<bdl_core::media_preferences::MediaPreferences>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateTaskMatch {
    pub proposed_task_id: String,
    pub title: String,
    pub existing_task_id: String,
    pub existing_status: TaskStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelectionCreateTasksResult {
    #[serde(serialize_with = "crate::queue_view::serialize_tasks")]
    pub created: Vec<DownloadTask>,
    pub duplicates: Vec<DuplicateTaskMatch>,
    pub skipped_existing: usize,
    pub requires_confirmation: bool,
}

#[derive(Default, Serialize)]
pub struct BackgroundEnqueueResult {
    #[serde(serialize_with = "crate::queue_view::serialize_tasks")]
    pub created: Vec<DownloadTask>,
    pub skipped: usize,
    pub processed_part_ids: Vec<String>,
    pub failures: Vec<BackgroundEnqueueFailure>,
    pub blocked: Option<CommandError>,
}

#[derive(Serialize)]
pub struct BackgroundEnqueueFailure {
    pub part_id: String,
    pub error: CommandError,
}

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone)]
pub(crate) struct DownloadRuntimeOptions {
    pub(crate) ffmpeg_path: Option<PathBuf>,
    pub(crate) retain_raw_streams: bool,
    pub(crate) embed_cover: bool,
    pub(crate) embed_subtitles: bool,
}

impl From<&SettingsSnapshot> for DownloadRuntimeOptions {
    fn from(settings: &SettingsSnapshot) -> Self {
        Self {
            ffmpeg_path: settings.ffmpeg_path.as_deref().map(PathBuf::from),
            retain_raw_streams: settings.retain_raw_streams,
            embed_cover: settings.embed_cover,
            embed_subtitles: settings.embed_subtitles,
        }
    }
}

impl DownloadRuntimeOptions {
    fn with_processing(
        mut self,
        processing: Option<bdl_core::queue::TaskProcessingOptions>,
    ) -> Self {
        if let Some(processing) = processing {
            self.retain_raw_streams = processing.retain_raw_streams;
            self.embed_cover = processing.embed_cover;
            self.embed_subtitles = processing.embed_subtitles;
        }
        self
    }
}

pub(crate) struct QueueTaskLaunchContext {
    pub(crate) settings: SettingsSnapshot,
    pub(crate) fetch_config: FetchConfig,
    pub(crate) runtime_options: DownloadRuntimeOptions,
}

pub(crate) fn queue_task_launch_context(
    settings: SettingsSnapshot,
    task_speed_limit_bytes_per_second: Option<u64>,
) -> QueueTaskLaunchContext {
    let fetch_config = FetchConfig {
        max_retries: settings.retry_count,
        proxy_mode: settings.proxy_mode,
        proxy_url: settings.proxy_url.clone(),
        segment_count: settings.segment_count,
        speed_limit_bytes_per_second: task_speed_limit_bytes_per_second,
    };
    let runtime_options = DownloadRuntimeOptions::from(&settings);
    QueueTaskLaunchContext {
        settings,
        fetch_config,
        runtime_options,
    }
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
        let (tasks, skipped, input) = crate::preparation::plan_input(&state, input, None).await?;
        state.check_account_revision(input.context.account_revision)?;
        let result = crate::preparation::commit(
            &state,
            tasks,
            skipped,
            input.policy,
            input.options.duplicate_naming_strategy,
        )?;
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
    let preset = settings
        .download_presets
        .iter()
        .find(|p| p.id == settings.selected_download_preset)
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueuePresetMissing,
                "下载预设已不存在，请重新选择。",
            )
        })?;
    preset
        .workflow
        .resolve_media_settings(&settings)
        .apply(&mut options)?;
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

pub(crate) fn estimate_download_options(
    request: &SelectionEstimateSizeRequest,
    settings: &SettingsSnapshot,
) -> CommandResult<DownloadOptions> {
    let mut options = DownloadOptions::new(PathBuf::from("downloads"));
    let overrides = MediaOptionOverrides {
        media_mode: request.media_mode.as_deref(),
        quality: request.quality.as_deref(),
        audio_quality: request.audio_quality.as_deref(),
        codec: request.codec.as_deref(),
        missing_quality_policy: request.missing_quality_policy.as_deref(),
        media_preferences: request.media_preferences.as_ref(),
    };
    if let Some(id) = &request.download_preset_id {
        preset_workflow_with_overrides(settings, id, &overrides)?.apply(&mut options)?;
    } else {
        apply_media_options(&mut options, overrides, settings)?;
    }
    Ok(options)
}

pub(crate) fn download_options_from_request(
    request: &SelectionCreateTasksRequest,
    settings: &SettingsSnapshot,
    output_dir_override: Option<PathBuf>,
) -> CommandResult<DownloadOptions> {
    let output_dir = output_dir_override.unwrap_or_else(|| {
        request
            .output_dir
            .as_deref()
            .or(settings.download_dir.as_deref())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("downloads"))
    });

    let archive_mode = parse_archive_mode(
        request
            .archive_mode
            .as_deref()
            .unwrap_or(&settings.archive_mode),
    )?;

    let mut options = DownloadOptions::new(output_dir).with_archive_mode(archive_mode);
    options.naming_template_version = if request.naming_template.is_some() {
        request
            .naming_template_version
            .unwrap_or(bdl_core::naming::LEGACY_NAMING_VERSION)
    } else {
        settings.naming_template_version
    };
    bdl_core::naming::validate_naming_version(options.naming_template_version)?;
    let workflow = if let Some(manual) = &request.manual_streams {
        if request.part_ids.len() != 1
            || request.part_ids[0] != manual.part_id.0
            || request.download_preset_id.is_some()
            || request.download_workflow.is_some()
        {
            return Err(BdlError::classified(
                ErrorCode::QueueSelectionChanged,
                "请重新打开单集的媒体流详情并选择。",
            )
            .into());
        }
        options.manual_streams = Some(manual.clone());
        Some(manual.workflow(request.output_extension.as_deref().unwrap_or("mp4")))
    } else if let Some(id) = &request.download_preset_id {
        Some(preset_workflow_with_overrides(
            settings,
            id,
            &MediaOptionOverrides {
                media_mode: None,
                quality: request.quality.as_deref(),
                audio_quality: request.audio_quality.as_deref(),
                codec: request.codec.as_deref(),
                missing_quality_policy: request.missing_quality_policy.as_deref(),
                media_preferences: request.media_preferences.as_ref(),
            },
        )?)
    } else {
        request.download_workflow.clone()
    };
    if let Some(workflow) = workflow {
        #[cfg(target_os = "android")]
        if (workflow.cover.enabled
            && workflow.cover.embed
            && (!workflow.has_mp3_output()
                || (workflow.has_media_output() && workflow.container == "mkv")))
            || (workflow.subtitles.enabled && workflow.subtitles.embed)
        {
            return Err(BdlError::classified(
                ErrorCode::SettingsEmbeddingContainer,
                "Android 仅支持在 MP3 中嵌入封面，视频附件请保存独立文件。",
            )
            .into());
        }
        workflow.apply(&mut options)?;
        options.naming_template = request
            .naming_template
            .clone()
            .unwrap_or_else(|| settings.naming_template.clone());
        options.duplicate_naming_strategy = request
            .duplicate_naming_strategy
            .unwrap_or(settings.duplicate_naming_strategy);
        bdl_core::naming::validate_template(&options.naming_template)?;
        return Ok(options);
    }
    let media_mode = request
        .media_mode
        .as_deref()
        .map(DownloadMediaMode::parse)
        .transpose()?
        .unwrap_or(settings.media_mode);
    let audio_only = media_mode == DownloadMediaMode::AudioOnly;
    let output_extension = request
        .output_extension
        .as_deref()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            if audio_only {
                settings.audio_output_format.clone()
            } else {
                settings.output_extension.clone()
            }
        });
    if (audio_only && !matches!(output_extension.as_str(), "m4s" | "mp3"))
        || (!audio_only && !matches!(output_extension.as_str(), "mp4" | "mkv"))
    {
        return Err(BdlError::classified(
            ErrorCode::SettingsContainer,
            "仅音频请选择 m4s 或 MP3；包含视频请选择 MP4 或 MKV。",
        )
        .into());
    }
    let processing = bdl_core::queue::TaskProcessingOptions {
        retain_raw_streams: !(audio_only && output_extension == "m4s")
            && request
                .retain_raw_streams
                .unwrap_or(settings.retain_raw_streams),
        embed_cover: !audio_only && request.embed_cover.unwrap_or(settings.embed_cover),
        embed_subtitles: !audio_only && request.embed_subtitles.unwrap_or(settings.embed_subtitles),
        archive_assets: None,
        subtitle_format: Some(request.subtitle_format.unwrap_or(settings.subtitle_format)),
        danmaku_format: Some(request.danmaku_format.unwrap_or(settings.danmaku_format)),
    };
    options.processing = Some(processing);
    validate_embedding_container(
        &output_extension,
        processing.embed_cover,
        processing.embed_subtitles,
    )?;
    options.output_extension = output_extension;
    options.naming_template = request
        .naming_template
        .clone()
        .unwrap_or_else(|| settings.naming_template.clone());
    options.duplicate_naming_strategy = request
        .duplicate_naming_strategy
        .unwrap_or(settings.duplicate_naming_strategy);
    apply_media_options(
        &mut options,
        MediaOptionOverrides {
            media_mode: request.media_mode.as_deref(),
            quality: request.quality.as_deref(),
            audio_quality: request.audio_quality.as_deref(),
            codec: request.codec.as_deref(),
            missing_quality_policy: request.missing_quality_policy.as_deref(),
            media_preferences: request.media_preferences.as_ref(),
        },
        settings,
    )?;
    options.archive_assets = request.archive_assets.unwrap_or(settings.archive_assets);
    let saved_assets = options.selected_archive_assets();
    options.processing.as_mut().unwrap().archive_assets = Some(saved_assets);

    bdl_core::naming::validate_template(&options.naming_template)?;
    Ok(options)
}

struct MediaOptionOverrides<'a> {
    media_mode: Option<&'a str>,
    quality: Option<&'a str>,
    audio_quality: Option<&'a str>,
    codec: Option<&'a str>,
    missing_quality_policy: Option<&'a str>,
    media_preferences: Option<&'a bdl_core::media_preferences::MediaPreferences>,
}

fn apply_workflow_media_overrides(
    workflow: &mut bdl_core::workflow::DownloadWorkflow,
    overrides: &MediaOptionOverrides<'_>,
) {
    if let Some(quality) = overrides.quality {
        workflow.quality = quality.to_owned();
    }
    if let Some(audio_quality) = overrides.audio_quality {
        workflow.audio_quality = audio_quality.to_owned();
    }
    if let Some(codec) = overrides.codec {
        workflow.codec = codec.to_owned();
    }
    if let Some(media_preferences) = overrides.media_preferences {
        workflow.media_preferences = media_preferences.clone();
    }
    if let Some(missing_quality_policy) = overrides.missing_quality_policy {
        workflow.missing_quality_policy = missing_quality_policy.to_owned();
    }
}

fn preset_workflow_with_overrides(
    settings: &SettingsSnapshot,
    preset_id: &str,
    overrides: &MediaOptionOverrides<'_>,
) -> CommandResult<bdl_core::workflow::DownloadWorkflow> {
    let preset = settings
        .download_presets
        .iter()
        .find(|preset| preset.id == preset_id)
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueuePresetMissing,
                "下载预设已不存在，请重新选择。",
            )
        })?;
    let mut workflow = preset.workflow.resolve_media_settings(settings);
    apply_workflow_media_overrides(&mut workflow, overrides);
    Ok(workflow)
}

fn apply_media_options(
    options: &mut DownloadOptions,
    overrides: MediaOptionOverrides<'_>,
    settings: &SettingsSnapshot,
) -> CommandResult<()> {
    options.media_mode = overrides
        .media_mode
        .map(DownloadMediaMode::parse)
        .transpose()?
        .unwrap_or(settings.media_mode);
    options.video_quality =
        StreamPreference::parse_video(overrides.quality.unwrap_or(&settings.quality))?;
    options.audio_quality = StreamPreference::parse(
        overrides.audio_quality.unwrap_or(&settings.audio_quality),
        "音频质量",
    )?;
    options.video_codec = parse_stream_codec(overrides.codec.unwrap_or(&settings.codec))?;
    options.missing_quality_policy = MissingQualityPolicy::parse(
        overrides
            .missing_quality_policy
            .unwrap_or(&settings.missing_quality_policy),
    )?;
    options.media_preferences = overrides
        .media_preferences
        .cloned()
        .unwrap_or_else(|| settings.media_preferences.clone());
    options.media_preferences.validate()?;
    Ok(())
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
    let mut result =
        bulk_update_task_status(&app, state.inner(), request.task_ids, TaskStatus::Paused);
    journal_bulk_failures(&state, "queue_bulk_pause", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_cancel(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result =
        bulk_update_task_status(&app, state.inner(), request.task_ids, TaskStatus::Cancelled);
    journal_bulk_failures(&state, "queue_bulk_cancel", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_bulk_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    request: BulkQueueRequest,
) -> CommandResult<BulkQueueResult> {
    let mut result =
        bulk_update_task_status(&app, state.inner(), request.task_ids, TaskStatus::Waiting);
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
        TaskStatus::Waiting,
        Some(ManualRetry::ReuseUrls),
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
    let resolve_on_start = state
        .queue_snapshot()?
        .into_iter()
        .filter(|task| task.media_selection.deferred.is_some() || task.can_resolve_media_urls())
        .map(|task| task.id)
        .collect::<std::collections::HashSet<_>>();
    let (queued, refresh_now): (Vec<_>, Vec<_>) = request
        .task_ids
        .into_iter()
        .partition(|id| resolve_on_start.contains(id));
    let mut result = if queued.is_empty() {
        BulkQueueResult::default()
    } else {
        let result = bulk_mutate_tasks(
            &app,
            state.inner(),
            queued,
            TaskStatus::Waiting,
            Some(ManualRetry::RefreshUrls),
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
    let removed = state.remove_idle_download_plans(&request.task_ids)?;
    let mut result = BulkQueueResult {
        removed,
        ..Default::default()
    };
    let mut handled = result
        .removed
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();

    for task_id in request.task_ids {
        if !handled.insert(task_id.clone()) {
            continue;
        }
        match state.stop_and_remove_task(&task_id).await {
            Ok(true) => result.removed.push(task_id),
            Ok(false) => result.failed.push(BulkQueueFailure::from_message(
                task_id,
                "任务不存在。".to_owned(),
            )),
            Err(error) => result
                .failed
                .push(BulkQueueFailure::from_error(task_id, error.into())),
        }
    }

    journal_bulk_failures(&state, "queue_bulk_remove", &mut result).await;
    Ok(result)
}

#[tauri::command]
pub async fn queue_clear_completed(state: State<'_, AppState>) -> CommandResult<BulkQueueResult> {
    let task_ids = state
        .queue_snapshot()?
        .into_iter()
        .filter(|task| task.status == TaskStatus::Completed)
        .map(|task| task.id)
        .collect::<Vec<_>>();
    let request = BulkQueueRequest { task_ids };

    queue_bulk_remove(state, request).await
}

async fn refresh_urls_and_retry(
    app: AppHandle,
    state: &AppState,
    task_id: &str,
) -> CommandResult<DownloadTask> {
    let task = state.task_snapshot(task_id)?;
    crate::queue_coordinator::validate_restart(task.status, true)?;
    if task.media_selection.deferred.is_some() || task.can_resolve_media_urls() {
        return retry_task(app, state, task_id, ManualRetry::RefreshUrls);
    }
    emit_queue_log(&app, state, task_id, QueueLogLevel::Info, "刷新下载地址");
    if let Err(error) = state
        .refresh_task_media_urls(task_id, crate::parse_pacing::CooldownBehavior::Report)
        .await
    {
        let error = CommandError::from(error);
        events::observe_queue(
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

fn bulk_update_task_status(
    app: &AppHandle,
    state: &AppState,
    task_ids: Vec<String>,
    status: TaskStatus,
) -> BulkQueueResult {
    bulk_mutate_tasks(app, state, task_ids, status, None)
}

fn bulk_mutate_tasks(
    app: &AppHandle,
    state: &AppState,
    task_ids: Vec<String>,
    status: TaskStatus,
    retry: Option<ManualRetry>,
) -> BulkQueueResult {
    let changed = match state.bulk_update_tasks(&task_ids, status, retry) {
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
    if retry.is_some() {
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

#[derive(serde::Serialize)]
pub struct StartupEnvironment {
    app_version: &'static str,
    os: &'static str,
    arch: &'static str,
    model: Option<String>,
    #[serde(flatten)]
    device: crate::task_execution::DeviceEnvironment,
}

// The entry page can fail before settings or the rest of the application load.
#[tauri::command]
pub async fn startup_environment(state: State<'_, AppState>) -> CommandResult<StartupEnvironment> {
    let backend = state.task_execution();
    let mut device = tauri::async_runtime::spawn_blocking(move || backend.device_environment())
        .await
        .map_err(|error| BdlError::Platform {
            message: format!("读取设备信息失败：{error}"),
        })??;
    Ok(StartupEnvironment {
        app_version: crate::version(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        model: device.model.take(),
        device,
    })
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

pub(crate) async fn record_runtime_error(
    state: &AppState,
    command: &str,
    error: &CommandError,
) -> BdlResult<i64> {
    let environment =
        serde_json::to_value(crate::diagnostic_export::collect_environment(state).await?)
            .map_err(BdlError::from)?;
    state.append_operation_error(
        error.problem.as_deref(),
        command,
        &error.code,
        &error.message,
        error.detail.as_deref(),
        &environment,
    )
}

pub(crate) async fn report_runtime_error(
    app: &AppHandle,
    state: &AppState,
    command: &str,
    mut error: CommandError,
) {
    match record_runtime_error(state, command, &error).await {
        Ok(id) => error = error.with_context(&format!("operation_error_id={id} command={command}")),
        Err(journal_error) => {
            error = error.with_context(&format!(
                "[stage=diagnostic_persist] 操作错误未能写入日志: {}",
                bdl_core::account::redact_diagnostic(&journal_error.to_string()),
            ))
        }
    }
    if let Err(notify_error) = events::emit(
        app,
        events::OPERATION_ERROR,
        &serde_json::json!({"command": command, "error": error}),
    ) {
        tracing::error!(
            "cannot notify operation error: {}",
            notify_error.diagnostic_message()
        );
    }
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
                if let Some(error) = &mut job.error {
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

// The queue change is durable. An observer error must not strand it or
// invite a second submission. Publish first to preserve event ordering.
pub(crate) fn wake_after_commit(
    update: CommandResult<()>,
    log: CommandResult<()>,
    wake: impl FnOnce(),
) {
    events::observe_queue(update);
    events::observe_queue(log);
    wake();
}

fn update_task_status(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: &str,
    status: TaskStatus,
) -> CommandResult<DownloadTask> {
    let task = state.update_task_status(task_id, status)?;
    if task.status != status && matches!(status, TaskStatus::Paused | TaskStatus::Cancelled) {
        return Err(BdlError::classified(
            ErrorCode::QueueTransitionBlocked,
            "任务已开始合并或已完成，无法暂停或取消。",
        )
        .into());
    }
    if status.can_start() {
        publish_runnable_change(&app, &state, &task, None);
    } else {
        events::task_updated(&app, &task);
    }
    Ok(task)
}

fn resolve_download_directory(configured: Option<&str>) -> BdlResult<PathBuf> {
    let candidate = configured
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("downloads"));
    if candidate.is_absolute() {
        Ok(candidate)
    } else {
        Ok(std::env::current_dir()?.join(candidate))
    }
}

pub(crate) fn parse_future_schedule(
    value: Option<&str>,
    now: DateTime<Utc>,
) -> BdlResult<Option<DateTime<Utc>>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let scheduled_at = DateTime::parse_from_rfc3339(value)
        .map_err(|error| {
            BdlError::caused_by(
                ErrorCode::QueueInvalidStartTime,
                format!("开始时间格式无效：{error}"),
                error,
            )
        })?
        .with_timezone(&Utc);
    if scheduled_at <= now {
        return Err(BdlError::classified(
            ErrorCode::QueueInvalidStartTime,
            "开始时间必须晚于当前时间。",
        ));
    }
    Ok(Some(scheduled_at))
}

pub(crate) fn parse_speed_limit(value: Option<u64>) -> CommandResult<Option<u64>> {
    let value = value.filter(|limit| *limit > 0);
    validate_speed_limit(value, bdl_core::settings::SpeedLimitScope::Task)?;
    Ok(value)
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

pub(crate) async fn run_download_task(
    app: &AppHandle,
    state: &AppState,
    fetcher: &ReqwestFetcher,
    task: DownloadTask,
    runtime_options: DownloadRuntimeOptions,
    cancel_token: FetchCancelToken,
    slots: &mut crate::queue_worker::TaskSlots<'_>,
) -> CommandResult<()> {
    if has_recoverable_completed_output(&task).await? {
        let Some(_permit) =
            begin_post_processing(app, state, &task.id, &cancel_token, slots).await?
        else {
            return Ok(());
        };
        if task.media_selection.workflow.is_none() {
            finalize_archive_assets(app, state, &task).await?;
        } else {
            for warning in crate::workflow_execution::cleanup(&task).await {
                emit_queue_warning(app, state, &task.id, &warning);
            }
        }
        let exported = export_task_files(app, state, &task.id).await?;
        return complete_download_part(
            app,
            state,
            &exported,
            &cancel_token,
            "检测到已生成的成品，任务已恢复为完成状态",
        );
    }

    run_download_task_inner(
        app,
        state,
        fetcher,
        task,
        runtime_options,
        cancel_token,
        slots,
    )
    .await
}

async fn run_download_task_inner(
    app: &AppHandle,
    state: &AppState,
    fetcher: &ReqwestFetcher,
    task: DownloadTask,
    runtime_options: DownloadRuntimeOptions,
    cancel_token: FetchCancelToken,
    slots: &mut crate::queue_worker::TaskSlots<'_>,
) -> CommandResult<()> {
    let runtime_options = runtime_options.with_processing(task.media_selection.processing);
    let media_mux = state.media_mux();
    for resource in task
        .resources
        .iter()
        .filter(|resource| should_fetch(resource))
    {
        if cancel_token.is_cancelled() || state.task_status(&task.id)? != TaskStatus::Downloading {
            emit_queue_log(
                app,
                state,
                &task.id,
                QueueLogLevel::Warning,
                "任务已暂停或取消",
            );
            return Ok(());
        }
        let invalid_completed_media =
            bdl_core::fetcher::completed_media_needs_redownload(resource).await?;
        if !resource.status.can_start() && !invalid_completed_media {
            continue;
        }
        if invalid_completed_media {
            emit_queue_log(
                app,
                state,
                &task.id,
                QueueLogLevel::Warning,
                "已完成的媒体输入无效，重新下载该轨道",
            );
        }

        let updated =
            state.update_resource_status(&task.id, &resource.id, ResourceStatus::Downloading)?;
        if updated.status != TaskStatus::Downloading {
            return Ok(());
        }
        events::task_updated(app, &updated);
        emit_queue_log(
            app,
            state,
            &task.id,
            QueueLogLevel::Info,
            &format!("下载资源 {}", resource_label(resource)),
        );

        let progress = progress_sender(app, &task.id);
        if let Err(error) = fetcher
            .fetch_cancelable(resource, Some(progress), cancel_token.clone())
            .await
        {
            let updated =
                state.update_resource_status(&task.id, &resource.id, ResourceStatus::Failed)?;
            events::task_updated(app, &updated);
            if cancel_token.is_cancelled() || updated.status != TaskStatus::Downloading {
                emit_queue_log(
                    app,
                    state,
                    &task.id,
                    QueueLogLevel::Warning,
                    "任务已暂停或取消",
                );
                return Ok(());
            }
            let mut failure = CommandError::from(error);
            failure.detail = Some(bdl_core::account::redact_diagnostic(&format!(
                "[stage=download_{} code={}] resource={} target={} temp={}\n{}",
                resource_label(resource),
                failure.code,
                resource.id,
                resource.target_path.display(),
                resource.temp_path.display(),
                failure.diagnostic_message()
            )));
            return Err(failure);
        }

        let updated =
            state.update_resource_status(&task.id, &resource.id, ResourceStatus::Completed)?;
        events::task_updated(app, &updated);
    }

    if cancel_token.is_cancelled() || state.task_status(&task.id)? != TaskStatus::Downloading {
        emit_queue_log(
            app,
            state,
            &task.id,
            QueueLogLevel::Warning,
            "任务已暂停或取消",
        );
        return Ok(());
    }

    let Some(_permit) = begin_post_processing(app, state, &task.id, &cancel_token, slots).await?
    else {
        return Ok(());
    };
    emit_queue_log(
        app,
        state,
        &task.id,
        QueueLogLevel::Info,
        task_mux_label(&task),
    );

    let latest = state.task_snapshot(&task.id)?;
    #[cfg(target_os = "android")]
    if android_mux::try_direct_output(app, state, &latest, &runtime_options, &cancel_token).await? {
        return Ok(());
    }
    if latest.media_selection.workflow.is_some() {
        let warnings = crate::workflow_execution::execute(
            &latest,
            &media_mux,
            runtime_options.ffmpeg_path.clone(),
        )
        .await?;
        for warning in warnings {
            emit_queue_warning(app, state, &latest.id, &warning);
        }
        for resource in latest
            .resources
            .iter()
            .filter(|resource| resource.intent == DownloadResourceIntent::Nfo)
        {
            state.update_resource_status(&latest.id, &resource.id, ResourceStatus::Completed)?;
        }
        let verified = state.verify_task_outputs(&latest.id)?;
        for warning in crate::workflow_execution::cleanup(&verified).await {
            emit_queue_warning(app, state, &latest.id, &warning);
        }
        let exported = export_task_files(app, state, &task.id).await?;
        return complete_download_part(app, state, &exported, &cancel_token, "下载完成");
    }
    crate::media_finalize::prepare_sidecars(&latest).await?;
    let attachments = select_mux_attachments(
        &latest,
        runtime_options.embed_cover,
        runtime_options.embed_subtitles,
    )
    .await;
    for warning in &attachments.warnings {
        emit_queue_warning(app, state, &latest.id, warning);
    }
    if attachments.cover_path.is_some() || !attachments.subtitle_paths.is_empty() {
        emit_queue_log(app, state, &latest.id, QueueLogLevel::Info, "嵌入归档素材");
    }

    let video_path = completed_resource_by_intent(&latest, DownloadResourceIntent::Video)
        .map(|resource| resource.target_path.clone());
    let audio_path = completed_resource_by_intent(&latest, DownloadResourceIntent::Audio)
        .map(|resource| resource.target_path.clone());
    media_mux
        .mux(
            &MuxRequest {
                video_path,
                audio_path,
                output_path: latest.output_path.clone(),
                cover_path: attachments.cover_path.clone(),
                subtitle_paths: attachments.subtitle_paths.clone(),
            },
            runtime_options.ffmpeg_path.clone(),
        )
        .await?;

    for warning in crate::media_finalize::cleanup_embedded_sources(&latest, &attachments).await {
        emit_queue_warning(app, state, &latest.id, &warning);
    }

    if !runtime_options.retain_raw_streams {
        cleanup_raw_streams(app, state, &task).await?;
    }

    finalize_archive_assets(app, state, &task).await?;
    crate::media_finalize::cleanup_converted_sources(&latest).await?;
    let exported = export_task_files(app, state, &task.id).await?;

    complete_download_part(app, state, &exported, &cancel_token, "下载完成")
}

async fn begin_post_processing<'a>(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    cancel: &FetchCancelToken,
    slots: &mut crate::queue_worker::TaskSlots<'a>,
) -> CommandResult<Option<tokio::sync::SemaphorePermit<'a>>> {
    let (permit, expected) = if let Some(permit) = slots.try_post_process() {
        (permit, TaskStatus::Downloading)
    } else {
        let Some(waiting) = state.transition_post_processing(
            task_id,
            TaskStatus::Downloading,
            TaskStatus::MuxQueued,
            cancel,
        )?
        else {
            return Ok(None);
        };
        events::task_updated(app, &waiting);
        let Some(permit) = slots.wait_for_post_process(cancel).await else {
            return Ok(None);
        };
        (permit, TaskStatus::MuxQueued)
    };
    let Some(muxing) =
        state.transition_post_processing(task_id, expected, TaskStatus::Muxing, cancel)?
    else {
        return Ok(None);
    };
    events::task_updated(app, &muxing);
    Ok(Some(permit))
}

fn complete_download_part(
    app: &AppHandle,
    state: &AppState,
    exported: &DownloadTask,
    cancel_token: &FetchCancelToken,
    message: &str,
) -> CommandResult<()> {
    if let Some(task) = state.complete_download_part(&exported.id, cancel_token)? {
        if exported.export_target.is_some()
            && let Err(warning) =
                state.clean_completed_export(&task.id, Some(&exported.output_path))
        {
            emit_queue_warning(app, state, &task.id, &warning);
        }
        publish_download_result(app, state, &task, message);
    }
    Ok(())
}

pub(crate) fn publish_download_result(
    app: &AppHandle,
    state: &AppState,
    task: &DownloadTask,
    message: &str,
) {
    events::task_updated(app, task);
    if task.status == TaskStatus::Completed {
        emit_queue_log(app, state, &task.id, QueueLogLevel::Info, message);
    }
}

pub(crate) async fn has_recoverable_completed_output(task: &DownloadTask) -> CommandResult<bool> {
    if task.media_selection.workflow.is_some() {
        return Ok(task.media_selection.outputs_verified
            && task
                .resources
                .iter()
                .all(|r| r.status == ResourceStatus::Completed)
            && crate::workflow_execution::outputs_complete(task).await?);
    }
    let media_resources = task.resources.iter().filter(|resource| {
        matches!(
            resource.intent,
            DownloadResourceIntent::Video | DownloadResourceIntent::Audio
        )
    });
    let media_resources = media_resources.collect::<Vec<_>>();
    if media_resources.is_empty()
        || media_resources
            .iter()
            .any(|resource| resource.status != ResourceStatus::Completed)
    {
        return Ok(false);
    }

    let output_metadata = match fs::metadata(&task.output_path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(bdl_core::error::file_io_error(
                "verify_recoverable_output",
                &task.output_path,
                error,
            )
            .into());
        }
    };
    if output_metadata.len() == 0 {
        return Ok(false);
    }

    Ok(media_resources
        .iter()
        .all(|resource| !resource.target_path.is_file()))
}

async fn export_task_files(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
) -> CommandResult<DownloadTask> {
    let task = state.task_snapshot(task_id)?;
    let Some(target) = task.export_target.clone() else {
        return Ok(task);
    };
    if task.media_selection.workflow.is_some() {
        emit_queue_log(
            app,
            state,
            task_id,
            QueueLogLevel::Info,
            "导出到 Android 保存目录",
        );
        crate::workflow_execution::export_manifest(task, state.mobile_storage(), |snapshot| {
            let updated = state.update_task_file_exports(
                task_id,
                snapshot.export_target.clone(),
                snapshot.media_selection.artifacts.clone(),
                snapshot.media_selection.owned_document_uris.clone(),
                snapshot.media_selection.preserved_document_uris.clone(),
            )?;
            events::task_updated(app, &updated);
            Ok(())
        })
        .await?;
        emit_queue_log(
            app,
            state,
            task_id,
            QueueLogLevel::Info,
            "Android 文件导出完成",
        );
        return state.task_snapshot(task_id).map_err(Into::into);
    }
    let DownloadExportTarget::DocumentTree {
        tree_uri,
        duplicate_naming_strategy,
        ..
    } = target.clone();

    emit_queue_log(
        app,
        state,
        task_id,
        QueueLogLevel::Info,
        "导出到 Android 保存目录",
    );
    let result =
        export_file_with_storage(state.mobile_storage(), task.output_path.clone(), target).await?;

    let updated_target = DownloadExportTarget::DocumentTree {
        tree_uri: tree_uri.clone(),
        relative_path: result.relative_path.clone(),
        duplicate_naming_strategy,
        document_uri: Some(result.document_uri.clone()),
    };
    let mut receipt_task = state.task_snapshot(task_id)?;
    crate::workflow_execution::record_export_ownership(&mut receipt_task, &result);
    let updated = state.update_task_file_exports(
        task_id,
        Some(updated_target),
        receipt_task.media_selection.artifacts,
        receipt_task.media_selection.owned_document_uris,
        receipt_task.media_selection.preserved_document_uris,
    )?;
    events::task_updated(app, &updated);

    if result.outcome == ExportOutcome::SkippedExisting {
        emit_queue_log(
            app,
            state,
            task_id,
            QueueLogLevel::Info,
            "目标文件已存在，按设置跳过导出",
        );
        return Ok(updated);
    }

    let exported_output = PathBuf::from(&result.relative_path);
    for resource in &updated.resources {
        let source_path = crate::media_finalize::sidecar_output_path(&updated, resource);
        if resource.status != ResourceStatus::Completed || !source_path.is_file() {
            continue;
        }
        let resource_relative =
            retarget_task_path(&source_path, &updated.output_path, &exported_output)?;
        let resource_target = DownloadExportTarget::DocumentTree {
            tree_uri: tree_uri.clone(),
            relative_path: portable_relative_path(&resource_relative)?,
            duplicate_naming_strategy: DuplicateNamingStrategy::OverwriteExisting,
            document_uri: None,
        };
        let exported =
            export_file_with_storage(state.mobile_storage(), source_path.clone(), resource_target)
                .await?;
        let mut receipt_task = state.task_snapshot(task_id)?;
        crate::workflow_execution::record_export_ownership(&mut receipt_task, &exported);
        receipt_task
            .media_selection
            .artifacts
            .push(bdl_core::workflow::DownloadArtifact {
                path: source_path,
                intent: Some(resource.intent),
                resource_id: Some(resource.id.clone()),
                original: true,
                document_uri: Some(exported.document_uri),
            });
        state.update_task_file_exports(
            task_id,
            receipt_task.export_target,
            receipt_task.media_selection.artifacts,
            receipt_task.media_selection.owned_document_uris,
            receipt_task.media_selection.preserved_document_uris,
        )?;
    }

    emit_queue_log(
        app,
        state,
        task_id,
        QueueLogLevel::Info,
        "Android 文件导出完成",
    );
    state.task_snapshot(task_id).map_err(Into::into)
}

async fn export_file_with_storage(
    storage: MobileStorage,
    source_path: PathBuf,
    target: DownloadExportTarget,
) -> CommandResult<ExportResult> {
    tokio::task::spawn_blocking(move || storage.export_file(&source_path, &target))
        .await
        .map_err(|error| BdlError::Platform {
            message: format!("Android 导出任务异常结束：{error}"),
        })?
        .map_err(Into::into)
}

fn should_fetch(resource: &DownloadResource) -> bool {
    match resource.intent {
        DownloadResourceIntent::Video | DownloadResourceIntent::Audio => true,
        DownloadResourceIntent::Cover
        | DownloadResourceIntent::Subtitle
        | DownloadResourceIntent::Danmaku => !resource.current_urls.is_empty(),
        DownloadResourceIntent::Nfo => false,
    }
}

fn progress_sender(app: &AppHandle, task_id: &str) -> ProgressSender {
    let (sender, mut receiver) = unbounded_channel::<FetchProgress>();
    let app = app.clone();
    let task_id = task_id.to_owned();

    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(PROGRESS_EMIT_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut latest = None;

        loop {
            tokio::select! {
                progress = receiver.recv() => match progress {
                    Some(progress) => latest = Some(progress),
                    None => {
                        if let Some(progress) = latest.take() {
                            emit_progress(&app, &task_id, progress);
                        }
                        break;
                    }
                },
                _ = interval.tick() => {
                    if let Some(progress) = latest.take() {
                        emit_progress(&app, &task_id, progress);
                    }
                }
            }
        }
    });

    sender
}

const PROGRESS_EMIT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(200);

fn emit_progress(app: &AppHandle, task_id: &str, progress: FetchProgress) {
    let entry = QueueProgressEntry {
        task_id: task_id.to_owned(),
        resource_id: progress.resource_id,
        downloaded_bytes: progress.downloaded_bytes,
        total_bytes: progress.total_bytes,
        created_at: Utc::now().to_rfc3339(),
    };
    if let Err(error) = events::emit(app, events::QUEUE_PROGRESS_UPDATED, &entry) {
        tracing::warn!("failed to emit queue progress: {}", error.message);
    }
}

async fn cleanup_raw_streams(
    app: &AppHandle,
    state: &AppState,
    task: &DownloadTask,
) -> CommandResult<()> {
    for resource in task.resources.iter().filter(|resource| {
        matches!(
            resource.intent,
            DownloadResourceIntent::Video | DownloadResourceIntent::Audio
        )
    }) {
        if resource.target_path == task.output_path {
            continue;
        }
        match fs::remove_file(&resource.target_path).await {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(BdlError::from(error).into()),
        }
    }

    emit_queue_log(
        app,
        state,
        &task.id,
        QueueLogLevel::Info,
        "清理原始音视频轨道",
    );
    Ok(())
}

async fn finalize_archive_assets(
    app: &AppHandle,
    state: &AppState,
    task: &DownloadTask,
) -> CommandResult<()> {
    let latest = state.task_snapshot(&task.id)?;
    crate::media_finalize::prepare_sidecars(&latest).await?;
    for resource in latest
        .resources
        .iter()
        .filter(|resource| resource.kind == bdl_core::queue::DownloadResourceKind::Asset)
        .filter(|resource| resource.status.can_start())
    {
        match resource.intent {
            DownloadResourceIntent::Nfo => {
                write_nfo(&latest, resource).await?;
                let updated = state.update_resource_status(
                    &latest.id,
                    &resource.id,
                    ResourceStatus::Completed,
                )?;
                events::task_updated(app, &updated);
                emit_queue_log(app, state, &latest.id, QueueLogLevel::Info, "生成 NFO");
            }
            DownloadResourceIntent::Cover
            | DownloadResourceIntent::Subtitle
            | DownloadResourceIntent::Danmaku
                if resource.current_urls.is_empty() =>
            {
                let updated = state.update_resource_status(
                    &latest.id,
                    &resource.id,
                    ResourceStatus::Completed,
                )?;
                events::task_updated(app, &updated);
                emit_queue_log(
                    app,
                    state,
                    &latest.id,
                    missing_asset_log_level(),
                    missing_asset_message(resource.intent),
                );
            }
            _ => {}
        }
    }

    Ok(())
}

fn resource_label(resource: &DownloadResource) -> &'static str {
    match resource.intent {
        DownloadResourceIntent::Video => "视频",
        DownloadResourceIntent::Audio => "音频",
        DownloadResourceIntent::Cover => "封面",
        DownloadResourceIntent::Subtitle => "字幕",
        DownloadResourceIntent::Danmaku => "弹幕",
        DownloadResourceIntent::Nfo => "NFO",
    }
}

fn missing_asset_message(intent: DownloadResourceIntent) -> &'static str {
    match intent {
        DownloadResourceIntent::Cover => "跳过封面：当前视频未提供可下载封面",
        DownloadResourceIntent::Subtitle => "跳过字幕：当前视频未提供可下载字幕",
        DownloadResourceIntent::Danmaku => "跳过弹幕：未能获取弹幕地址",
        DownloadResourceIntent::Video
        | DownloadResourceIntent::Audio
        | DownloadResourceIntent::Nfo => "跳过附加内容：暂无可用地址",
    }
}

fn missing_asset_log_level() -> QueueLogLevel {
    QueueLogLevel::Info
}

fn task_mux_label(task: &DownloadTask) -> &'static str {
    if task.media_selection.workflow.is_some() {
        return "处理预设输出";
    }
    match (
        task_has_resource_intent(task, DownloadResourceIntent::Video),
        task_has_resource_intent(task, DownloadResourceIntent::Audio),
    ) {
        (true, true) => "合并音视频",
        (true, false) => "封装视频",
        (false, true) if task.media_selection.container == "m4s" => "保存原始音频（m4s）",
        (false, true) if task.media_selection.container == "mp3" => "转换音频为 MP3",
        (false, true) => "封装音频",
        (false, false) => "封装媒体",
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

fn emit_queue_warning(app: &AppHandle, state: &AppState, task_id: &str, warning: &BdlError) {
    record_queue_log(
        app,
        state,
        task_id,
        QueueLogLevel::Warning,
        &bdl_core::account::redact_diagnostic(&warning.to_string()),
        Some(warning.public_problem()),
    )
}

pub(crate) fn emit_queue_log(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    level: QueueLogLevel,
    message: &str,
) {
    record_queue_log(app, state, task_id, level, message, None)
}

pub(crate) fn record_queue_log(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    level: QueueLogLevel,
    message: &str,
    problem: Option<PublicError>,
) {
    events::observe_queue(try_record_queue_log(
        app, state, task_id, level, message, problem,
    ));
}

fn try_record_queue_log(
    app: &AppHandle,
    state: &AppState,
    task_id: &str,
    level: QueueLogLevel,
    message: &str,
    problem: Option<PublicError>,
) -> CommandResult<()> {
    if !queue_log_enabled(state, level)? {
        return Ok(());
    }

    let entry = state.append_task_log(QueueLogEntry {
        problem,
        task_id: task_id.to_owned(),
        level,
        message: message.to_owned(),
        created_at: Utc::now().to_rfc3339(),
    })?;
    events::emit(app, events::QUEUE_LOG_APPENDED, &entry)
}

fn queue_log_enabled(state: &AppState, level: QueueLogLevel) -> CommandResult<bool> {
    let settings = state.settings()?;
    let threshold = match settings.log_level.as_str() {
        "debug" | "info" => 1,
        "warning" => 2,
        "error" => 3,
        _ => 1,
    };
    Ok(queue_log_level_rank(level) >= threshold)
}

fn queue_log_level_rank(level: QueueLogLevel) -> u8 {
    match level {
        QueueLogLevel::Info => 1,
        QueueLogLevel::Warning => 2,
        QueueLogLevel::Error => 3,
    }
}

fn parse_archive_mode(value: &str) -> CommandResult<ArchiveMode> {
    match value {
        "fast" => Ok(ArchiveMode::Fast),
        "complete_archive" => Ok(ArchiveMode::CompleteArchive),
        "custom" => Ok(ArchiveMode::Custom),
        other => Err(CommandError {
            detail: None,
            problem: Some(Box::new(ErrorCode::InputArchiveMode.into())),
            code: "invalid_archive_mode".to_owned(),
            message: format!("unknown archive mode `{other}`"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        has_recoverable_completed_output, is_allowed_external_url, parse_future_schedule,
        queue_task_launch_context, redact_log_for_diagnostics, redact_task_for_diagnostics,
        should_fetch,
    };
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use bdl_core::BdlError;
    use bdl_core::model::HeaderPair;
    use bdl_core::muxer::MuxError;
    use bdl_core::queue::{
        DownloadResource, DownloadResourceIntent, DownloadResourceKind, DownloadTask,
        DownloadTaskMediaSelection, QueueLogEntry, QueueLogLevel, ResourceStatus, TaskStatus,
    };
    use chrono::{TimeZone, Utc};

    #[test]
    fn manual_streams_are_scoped_to_one_part_and_do_not_inherit_the_saved_recipe() {
        let settings = super::SettingsSnapshot::default().normalized();
        let mut request: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({
                "source_id": "video:fixture", "part_ids": ["part:fixture:1"],
                "manual_streams": {
                    "part_id": "part:fixture:1", "video": null,
                    "audio": {"quality": 30280, "codec": "aac", "bandwidth": 192000}
                }
            }))
            .unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(options.manual_streams, request.manual_streams);
        assert_eq!(
            options.media_mode,
            bdl_core::planner::DownloadMediaMode::AudioOnly
        );
        assert_eq!(options.output_extension, "m4s");
        request.part_ids.push("part:fixture:2".into());
        assert!(super::download_options_from_request(&request, &settings, None).is_err());
        request.part_ids.remove(0);
        assert!(super::download_options_from_request(&request, &settings, None).is_err());
    }

    #[test]
    fn saved_preset_is_authoritative_and_options_own_an_immutable_snapshot() {
        let mut settings = super::SettingsSnapshot::default().normalized();
        settings
            .download_presets
            .push(bdl_core::workflow::legacy_builtin_presets().remove(2));
        settings.quality = "80".into();
        settings.media_preferences.video = vec![bdl_core::media_preferences::VideoPreference {
            quality: "sdr".into(),
            codec: "auto".into(),
        }];
        let request: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({
                "source_id": "test", "part_ids": [], "download_preset_id": "subtitles",
                "media_mode": "audio_video", "embed_cover": true,
                "output_extension": "mkv", "naming_template": "{title}.{ext}", "naming_template_version": 2,
                "duplicate_naming_strategy": "append_suffix"
            }))
            .unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(
            options.media_mode,
            bdl_core::planner::DownloadMediaMode::AssetsOnly
        );
        assert_eq!(options.output_extension, "srt");
        assert_eq!(options.naming_template, "{title}.{ext}");
        assert_eq!(options.naming_template_version, 2);
        assert!(!options.processing.unwrap().embed_cover);
        assert_eq!(options.workflow.as_ref().unwrap().quality, "80");
        assert_eq!(options.media_preferences, settings.media_preferences);
        let stored = serde_json::to_string(&options.workflow).unwrap();
        settings
            .download_presets
            .iter_mut()
            .find(|p| p.id == "subtitles")
            .unwrap()
            .workflow
            .subtitles
            .format = "ass".into();
        assert_eq!(options.workflow.as_ref().unwrap().subtitles.format, "srt");
        assert_eq!(
            serde_json::from_str::<Option<bdl_core::workflow::DownloadWorkflow>>(&stored).unwrap(),
            options.workflow
        );
        let changed = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(changed.output_extension, "ass");
        settings.download_presets.retain(|p| p.id != "subtitles");
        assert!(super::download_options_from_request(&request, &settings, None).is_err());

        settings.quality = "120".into();
        let continued: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({
                "source_id": "test", "part_ids": ["next"], "download_workflow": options.workflow,
            }))
            .unwrap();
        let page = super::download_options_from_request(&continued, &settings, None).unwrap();
        assert_eq!(page.workflow, options.workflow);
        assert_eq!(page.output_extension, "srt");
    }

    #[test]
    fn preset_download_applies_per_request_media_overrides_and_auto_fallback() {
        let mut settings = super::SettingsSnapshot::default().normalized();
        settings.quality = "80".into();
        settings.audio_quality = "30280".into();
        settings.missing_quality_policy = "skip".into();
        let override_payload = serde_json::json!({
            "source_id": "test",
            "part_ids": [],
            "download_preset_id": "video",
            "media_mode": "audio_only",
            "output_extension": "mkv",
            "quality": "120",
            "audio_quality": "30251",
            "codec": "auto",
            "media_preferences": {
                "video": [],
                "audio": [],
                "video_codecs": ["hevc", "avc", "av1"],
                "audio_codecs": ["flac", "aac", "eac3"]
            },
            "missing_quality_policy": "lower"
        });
        let request: super::SelectionCreateTasksRequest =
            serde_json::from_value(override_payload.clone()).unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(
            options.media_mode,
            bdl_core::planner::DownloadMediaMode::AudioVideo
        );
        assert_eq!(options.output_extension, "mp4");
        assert_eq!(
            options.video_quality,
            bdl_core::planner::StreamPreference::Quality(120)
        );
        assert_eq!(
            options.audio_quality,
            bdl_core::planner::StreamPreference::Quality(30251)
        );
        assert_eq!(
            options.missing_quality_policy,
            bdl_core::planner::MissingQualityPolicy::Lower
        );
        assert_eq!(
            options.media_preferences.video_codecs,
            vec![
                bdl_core::model::StreamCodec::Hevc,
                bdl_core::model::StreamCodec::Avc,
                bdl_core::model::StreamCodec::Av1,
            ]
        );
        assert_eq!(
            options.media_preferences.audio_codecs,
            vec![
                bdl_core::model::StreamCodec::Flac,
                bdl_core::model::StreamCodec::Aac,
                bdl_core::model::StreamCodec::Eac3,
            ]
        );
        let workflow = options.workflow.as_ref().unwrap();
        assert_eq!(workflow.quality, "120");
        assert_eq!(workflow.audio_quality, "30251");
        assert_eq!(workflow.missing_quality_policy, "lower");

        let estimate_request: super::SelectionEstimateSizeRequest =
            serde_json::from_value(override_payload).unwrap();
        let estimate_options =
            super::estimate_download_options(&estimate_request, &settings).unwrap();
        assert_eq!(estimate_options.video_quality, options.video_quality);
        assert_eq!(estimate_options.audio_quality, options.audio_quality);
        assert_eq!(
            estimate_options.missing_quality_policy,
            options.missing_quality_policy
        );
        assert_eq!(
            estimate_options.media_preferences,
            options.media_preferences
        );

        let mut invalid_quality = request.clone();
        invalid_quality.quality = Some("invalid".into());
        assert!(super::download_options_from_request(&invalid_quality, &settings, None).is_err());

        let mut invalid_policy = request;
        invalid_policy.missing_quality_policy = Some("invalid".into());
        assert!(super::download_options_from_request(&invalid_policy, &settings, None).is_err());
    }

    #[test]
    fn preset_global_toggle_follows_global_or_preset_media_preferences() {
        let mut settings = super::SettingsSnapshot::default().normalized();
        settings.quality = "80".into();
        settings.audio_quality = "30280".into();
        settings.missing_quality_policy = "skip".into();
        settings.media_preferences.video_codecs = vec![bdl_core::model::StreamCodec::Avc];

        // use_global_media_preferences = true inherits global quality and missing_quality_policy (Option A).
        let global_req: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({
                "source_id": "test",
                "part_ids": [],
                "download_preset_id": "video"
            }))
            .unwrap();
        let global_opts =
            super::download_options_from_request(&global_req, &settings, None).unwrap();
        assert_eq!(
            global_opts.video_quality,
            bdl_core::planner::StreamPreference::Quality(80)
        );
        assert_eq!(
            global_opts.audio_quality,
            bdl_core::planner::StreamPreference::Quality(30280)
        );
        assert_eq!(
            global_opts.missing_quality_policy,
            bdl_core::planner::MissingQualityPolicy::Skip
        );
        assert_eq!(
            global_opts.media_preferences.video_codecs,
            vec![bdl_core::model::StreamCodec::Avc]
        );

        // use_global_media_preferences = false preserves preset media preferences and auto fallback.
        let preset = settings
            .download_presets
            .iter_mut()
            .find(|p| p.id == "video")
            .unwrap();
        preset.workflow.use_global_media_preferences = false;
        preset.workflow.quality = "120".into();
        preset.workflow.audio_quality = "30251".into();
        preset.workflow.codec = "auto".into();
        preset.workflow.missing_quality_policy = "lower".into();
        preset.workflow.media_preferences.video_codecs = vec![
            bdl_core::model::StreamCodec::Hevc,
            bdl_core::model::StreamCodec::Avc,
            bdl_core::model::StreamCodec::Av1,
        ];
        preset.workflow.media_preferences.audio_codecs = vec![
            bdl_core::model::StreamCodec::Flac,
            bdl_core::model::StreamCodec::Aac,
            bdl_core::model::StreamCodec::Eac3,
        ];

        let custom_opts =
            super::download_options_from_request(&global_req, &settings, None).unwrap();
        assert_eq!(
            custom_opts.video_quality,
            bdl_core::planner::StreamPreference::Quality(120)
        );
        assert_eq!(
            custom_opts.audio_quality,
            bdl_core::planner::StreamPreference::Quality(30251)
        );
        assert_eq!(
            custom_opts.missing_quality_policy,
            bdl_core::planner::MissingQualityPolicy::Lower
        );
        assert_eq!(
            custom_opts.media_preferences.video_codecs,
            vec![
                bdl_core::model::StreamCodec::Hevc,
                bdl_core::model::StreamCodec::Avc,
                bdl_core::model::StreamCodec::Av1,
            ]
        );
        assert_eq!(
            custom_opts.media_preferences.audio_codecs,
            vec![
                bdl_core::model::StreamCodec::Flac,
                bdl_core::model::StreamCodec::Aac,
                bdl_core::model::StreamCodec::Eac3,
            ]
        );

        let est_req: super::SelectionEstimateSizeRequest =
            serde_json::from_value(serde_json::json!({
                "source_id": "test",
                "part_ids": [],
                "download_preset_id": "video"
            }))
            .unwrap();
        let est_opts = super::estimate_download_options(&est_req, &settings).unwrap();
        assert_eq!(est_opts.video_quality, custom_opts.video_quality);
        assert_eq!(est_opts.audio_quality, custom_opts.audio_quality);
        assert_eq!(
            est_opts.missing_quality_policy,
            custom_opts.missing_quality_policy
        );
        assert_eq!(est_opts.media_preferences, custom_opts.media_preferences);

        // Custom preset missing_quality_policy = "skip" overrides global "lower".
        settings.missing_quality_policy = "lower".into();
        let preset = settings
            .download_presets
            .iter_mut()
            .find(|p| p.id == "video")
            .unwrap();
        preset.workflow.missing_quality_policy = "skip".into();
        let custom_skip_opts =
            super::download_options_from_request(&global_req, &settings, None).unwrap();
        assert_eq!(
            custom_skip_opts.missing_quality_policy,
            bdl_core::planner::MissingQualityPolicy::Skip
        );
        let custom_skip_est = super::estimate_download_options(&est_req, &settings).unwrap();
        assert_eq!(
            custom_skip_est.missing_quality_policy,
            bdl_core::planner::MissingQualityPolicy::Skip
        );
    }

    #[test]
    fn task_processing_overrides_runtime_defaults_and_survives_serialization() {
        let settings = super::SettingsSnapshot {
            retain_raw_streams: true,
            embed_cover: true,
            embed_subtitles: true,
            ..Default::default()
        };
        let request: super::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
            "source_id": "test", "part_ids": [], "retain_raw_streams": false, "embed_cover": false, "embed_subtitles": false
        })).unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        let selection = bdl_core::queue::DownloadTaskMediaSelection {
            nfo_metadata: Default::default(),
            processing: options.processing,
            ..Default::default()
        };
        let restored: bdl_core::queue::DownloadTaskMediaSelection =
            serde_json::from_str(&serde_json::to_string(&selection).unwrap()).unwrap();
        let runtime =
            super::DownloadRuntimeOptions::from(&settings).with_processing(restored.processing);
        assert!(!runtime.retain_raw_streams && !runtime.embed_cover && !runtime.embed_subtitles);
        let legacy: bdl_core::queue::DownloadTaskMediaSelection = serde_json::from_value(serde_json::json!({ "video_quality": "80", "audio_quality": "30280", "video_codec": "avc", "container": "mkv" })).unwrap();
        let legacy_runtime =
            super::DownloadRuntimeOptions::from(&settings).with_processing(legacy.processing);
        assert!(
            legacy_runtime.retain_raw_streams
                && legacy_runtime.embed_cover
                && legacy_runtime.embed_subtitles
        );
        assert!(settings.embed_cover);
    }

    #[test]
    fn audio_outputs_use_saved_choices_and_disable_video_embedding() {
        let settings = super::SettingsSnapshot {
            media_mode: bdl_core::planner::DownloadMediaMode::AudioOnly,
            audio_output_format: "mp3".to_owned(),
            output_extension: "mkv".to_owned(),
            embed_cover: true,
            embed_subtitles: true,
            ..Default::default()
        };
        let mut request: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({"source_id":"test", "part_ids":[]})).unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(
            options.media_mode,
            bdl_core::planner::DownloadMediaMode::AudioOnly
        );
        assert_eq!(options.output_extension, "mp3");
        assert!(!options.processing.unwrap().embed_cover);
        assert!(!options.processing.unwrap().embed_subtitles);
        request.output_extension = Some("m4s".to_owned());
        request.retain_raw_streams = Some(true);
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(options.output_extension, "m4s");
        assert!(!options.processing.unwrap().retain_raw_streams);
        request.output_extension = Some("mp4".to_owned());
        assert!(super::download_options_from_request(&request, &settings, None).is_err());
    }

    #[test]
    fn download_options_keep_one_time_overrides_separate() {
        let settings = super::SettingsSnapshot::default();
        let request: super::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
            "source_id": "test", "part_ids": [],
            "naming_template": "{title}.{ext}",
            "duplicate_naming_strategy": "append_suffix",
            "missing_quality_policy": "skip",
            "archive_assets": { "cover": true, "subtitles": false, "danmaku": false, "nfo": false }
        })).unwrap();
        let options = super::download_options_from_request(&request, &settings, None).unwrap();
        assert_eq!(options.naming_template, "{title}.{ext}");
        assert_eq!(
            options.duplicate_naming_strategy,
            bdl_core::naming::DuplicateNamingStrategy::AppendSuffix
        );
        assert!(options.archive_assets.cover);
        assert!(!options.archive_assets.subtitles);
        assert_eq!(options.naming_template_version, 1);
        assert_ne!(options.naming_template, settings.naming_template);
        let defaults: super::SelectionCreateTasksRequest =
            serde_json::from_value(serde_json::json!({"source_id": "test", "part_ids": []}))
                .unwrap();
        let inherited = super::download_options_from_request(&defaults, &settings, None).unwrap();
        assert_eq!(inherited.naming_template, settings.naming_template);
        assert_eq!(
            inherited.naming_template_version,
            settings.naming_template_version
        );
        assert_eq!(
            inherited.duplicate_naming_strategy,
            settings.duplicate_naming_strategy
        );
    }

    #[test]
    fn external_links_allow_only_trusted_https_hosts() {
        assert!(is_allowed_external_url(
            "https://www.bilibili.com/video/BV1xx411c7mD"
        ));
        assert!(is_allowed_external_url(
            "https://space.bilibili.com/4279370"
        ));
        assert!(is_allowed_external_url("https://github.com/Yuelioi/bdl"));
        assert!(is_allowed_external_url(
            "https://apps.yuelili.com/software/ffmpeg"
        ));
        assert!(!is_allowed_external_url(
            "https://apps.yuelili.com.example.test/software/ffmpeg"
        ));
        assert!(!is_allowed_external_url(
            "http://apps.yuelili.com/software/ffmpeg"
        ));
        assert!(!is_allowed_external_url(
            "http://www.bilibili.com/video/BV1"
        ));
        assert!(!is_allowed_external_url(
            "https://bilibili.com.example.test/video/BV1"
        ));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
    }

    #[test]
    fn future_schedule_parses_and_normalizes_to_utc() {
        let now = Utc.with_ymd_and_hms(2026, 7, 10, 10, 0, 0).unwrap();

        let scheduled = parse_future_schedule(Some("2026-07-10T20:00:00+08:00"), now)
            .expect("future schedule should parse")
            .expect("schedule should be present");

        assert_eq!(
            scheduled,
            Utc.with_ymd_and_hms(2026, 7, 10, 12, 0, 0).unwrap()
        );
    }

    #[test]
    fn past_schedule_is_rejected() {
        let now = Utc.with_ymd_and_hms(2026, 7, 10, 12, 0, 0).unwrap();

        let result = parse_future_schedule(Some("2026-07-10T19:00:00+08:00"), now);

        assert!(result.is_err());
    }

    #[test]
    fn zero_speed_limit_normalizes_to_unlimited() {
        assert_eq!(
            super::parse_speed_limit(Some(0)).expect("zero should mean unlimited"),
            None
        );
    }

    #[test]
    fn excessive_task_speed_limit_is_rejected() {
        let error = super::parse_speed_limit(Some(10 * 1024 * 1024 * 1024 + 1))
            .expect_err("excessive task limit should fail");

        assert!(error.message.contains("单任务下载限速"));
    }

    #[test]
    fn task_launch_context_uses_the_supplied_latest_settings() {
        let settings = super::SettingsSnapshot {
            proxy_mode: bdl_core::settings::ProxyMode::Custom,
            proxy_url: Some("http://127.0.0.1:7890".to_owned()),
            retry_count: 5,
            segment_count: 8,
            ffmpeg_path: Some("C:/tools/ffmpeg.exe".to_owned()),
            retain_raw_streams: true,
            embed_cover: true,
            embed_subtitles: true,
            ..Default::default()
        };

        let launch = queue_task_launch_context(settings.clone(), Some(3 * 1024 * 1024));

        assert_eq!(launch.settings, settings);
        assert_eq!(launch.fetch_config.max_retries, 5);
        assert_eq!(launch.fetch_config.proxy_mode, settings.proxy_mode);
        assert_eq!(
            launch.fetch_config.proxy_url.as_deref(),
            Some("http://127.0.0.1:7890")
        );
        assert_eq!(launch.fetch_config.segment_count, 8);
        assert_eq!(
            launch.fetch_config.speed_limit_bytes_per_second,
            Some(3 * 1024 * 1024)
        );
        assert_eq!(
            launch.runtime_options.ffmpeg_path.as_deref(),
            Some(std::path::Path::new("C:/tools/ffmpeg.exe"))
        );
        assert!(launch.runtime_options.retain_raw_streams);
        assert!(launch.runtime_options.embed_cover);
        assert!(launch.runtime_options.embed_subtitles);
    }

    #[test]
    fn missing_urls_reach_the_fetcher_for_required_tracks_only() {
        assert!(!should_fetch(&resource(
            DownloadResourceIntent::Cover,
            Vec::new()
        )));
        for intent in [DownloadResourceIntent::Video, DownloadResourceIntent::Audio] {
            assert!(should_fetch(&resource(intent, Vec::new())));
        }
    }

    #[test]
    fn should_fetch_downloads_subtitle_and_danmaku_assets_with_urls() {
        let subtitle = resource(
            DownloadResourceIntent::Subtitle,
            vec!["https://example.invalid/subtitle.json".to_owned()],
        );
        let danmaku = resource(
            DownloadResourceIntent::Danmaku,
            vec!["https://example.invalid/danmaku.xml".to_owned()],
        );

        assert!(should_fetch(&subtitle));
        assert!(should_fetch(&danmaku));
    }

    #[test]
    fn missing_optional_asset_messages_explain_why_the_resource_was_skipped() {
        assert_eq!(
            super::missing_asset_message(DownloadResourceIntent::Subtitle),
            "跳过字幕：当前视频未提供可下载字幕"
        );
        assert_eq!(
            super::missing_asset_message(DownloadResourceIntent::Danmaku),
            "跳过弹幕：未能获取弹幕地址"
        );
        assert_eq!(
            super::missing_asset_log_level(),
            QueueLogLevel::Info,
            "known-missing optional assets are not partial failures"
        );
    }

    #[tokio::test]
    async fn completed_output_with_cleaned_media_inputs_is_recoverable() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow Unix epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bdl-recover-output-{nonce}"));
        std::fs::create_dir_all(&dir).expect("test directory should be created");
        let output_path = dir.join("finished.mp4");
        std::fs::write(&output_path, b"muxed-output").expect("output fixture should be written");
        let mut video = resource(
            DownloadResourceIntent::Video,
            vec!["https://example.invalid/video".to_owned()],
        );
        video.status = ResourceStatus::Completed;
        video.target_path = dir.join("cleaned-video.m4s");
        let task = DownloadTask {
            id: "task:recover".to_owned(),
            title: "recover".to_owned(),
            source_id: "video:recover".to_owned(),
            status: TaskStatus::Paused,
            resources: vec![video],
            output_path,
            export_target: None,
            refresh_intent: None,
            media_selection: DownloadTaskMediaSelection::default(),
            scheduled_at: None,
            speed_limit_bytes_per_second: None,
        };

        assert!(
            has_recoverable_completed_output(&task)
                .await
                .expect("recovery check should succeed")
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn download_directory_health_reports_missing_path_without_creating_it() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("bdl-health-missing-{nonce}"));

        let health = super::check_download_directory(path.clone()).await;

        assert_eq!(health.status, super::DownloadDirectoryStatus::Missing);
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn download_directory_health_rejects_file_path() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("bdl-health-file-{nonce}"));
        std::fs::write(&path, b"not a directory").expect("fixture file should be written");

        let health = super::check_download_directory(path.clone()).await;

        assert_eq!(health.status, super::DownloadDirectoryStatus::NotDirectory);
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn download_directory_health_accepts_writable_directory_and_cleans_probe() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("bdl-health-ready-{nonce}"));
        std::fs::create_dir_all(&path).expect("fixture directory should be created");

        let health = super::check_download_directory(path.clone()).await;

        assert_eq!(health.status, super::DownloadDirectoryStatus::Ready);
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn diagnostics_redaction_removes_resource_urls_headers_and_log_secrets() {
        let mut task = DownloadTask {
            id: "task:fixture".to_owned(),
            title: "fixture".to_owned(),
            source_id: "video:fixture".to_owned(),
            status: TaskStatus::Failed,
            resources: vec![DownloadResource {
                id: "resource:video".to_owned(),
                kind: DownloadResourceKind::Video,
                intent: DownloadResourceIntent::Video,
                current_urls: vec![
                    "https://cdn.test/video.m4s?token=secret&deadline=123".to_owned(),
                ],
                headers: vec![
                    HeaderPair {
                        name: "Cookie".to_owned(),
                        value: "SESSDATA=secret".to_owned(),
                    },
                    HeaderPair {
                        name: "Authorization".to_owned(),
                        value: "Bearer secret-token".to_owned(),
                    },
                ],
                target_path: PathBuf::from("video.m4s"),
                temp_path: PathBuf::from("video.m4s.bdlpart"),
                status: ResourceStatus::Failed,
            }],
            output_path: PathBuf::from("downloads/fixture.mp4"),
            export_target: None,
            refresh_intent: None,
            media_selection: DownloadTaskMediaSelection::default(),
            scheduled_at: None,
            speed_limit_bytes_per_second: None,
        };

        task = redact_task_for_diagnostics(task);
        let log = redact_log_for_diagnostics(QueueLogEntry {
            problem: None,
            task_id: "task:fixture".to_owned(),
            level: QueueLogLevel::Error,
            message: "Authorization: Bearer secret-token".to_owned(),
            created_at: "2026-07-09T12:00:00Z".to_owned(),
        });

        assert_eq!(
            task.resources[0].current_urls,
            ["https://cdn.test/video.m4s?<redacted>"]
        );
        assert_eq!(task.resources[0].headers[0].value, "<redacted>");
        assert_eq!(task.resources[0].headers[1].value, "<redacted>");
        assert!(!log.message.contains("secret-token"));
    }

    #[test]
    fn command_error_hides_response_decode_details() {
        for detail in [
            "failed to decode response (Data) at line 1 column 15164",
            "failed to decode response: missing field `data` at line 1 column 42",
        ] {
            let error = super::CommandError::from(BdlError::Bpi(detail.to_owned()));
            assert_eq!(error.code, "bilibili_response_decode_failed");
            assert!(error.message.contains("暂时无法解析"));
            assert!(!error.message.contains("bpi error"));
            assert!(!error.message.contains("column"));
            assert!(!error.message.contains("missing field"));
        }
    }

    #[test]
    fn command_error_hides_unknown_bpi_failures() {
        let error =
            super::CommandError::from(BdlError::Bpi("video view cache lock poisoned".to_owned()));
        assert_eq!(error.code, "bilibili_api_error");
        assert!(error.message.contains("操作失败"));
        assert!(!error.message.contains("lock poisoned"));
    }

    #[test]
    fn command_error_maps_action_specific_codes() {
        let parse = super::CommandError::from(BdlError::InvalidInput {
            message: "无法识别这个输入。".to_owned(),
        });
        let ffmpeg = super::CommandError::from(BdlError::Mux(MuxError::FfmpegNotFound {
            path: "ffmpeg".to_owned(),
        }));
        let permission = super::CommandError::from(BdlError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        )));
        let login = super::CommandError::from(BdlError::Fetch {
            message: "HTTP 403 Forbidden".to_owned(),
        });
        let private = super::CommandError::from(BdlError::Bpi("稿件不可见".to_owned()));
        let rejected = super::CommandError::from(BdlError::Bpi(
            "HTTP request failed with status 412".to_owned(),
        ));

        assert_eq!(parse.code, "parse_unrecognized");
        assert_eq!(ffmpeg.code, "missing_ffmpeg");
        assert_eq!(permission.code, "file_access_denied");
        assert_eq!(login.code, "remote_forbidden");
        assert!(login.diagnostic_message().contains("HTTP 403 Forbidden"));
        assert_eq!(private.code, "private_resource");
        assert_eq!(rejected.code, "source_verification_required");
        assert!(rejected.message.contains("稍后重试"));
    }

    #[tokio::test]
    async fn command_error_preserves_cause_and_redacts_secrets_before_delivery() {
        let error = super::CommandError::from(BdlError::Bpi(
            "HTTP 429 Too Many Requests; Retry-After: 60\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token".into()
        ));
        assert_eq!(error.code, "source_rate_limited");
        assert!(error.diagnostic_message().contains("HTTP 429"));
        assert!(error.diagnostic_message().contains("Retry-After: 60"));
        assert!(!error.diagnostic_message().contains("private-cookie"));
        assert!(!error.diagnostic_message().contains("private-token"));
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.task")
            .join(format!("error-journal-{}", uuid::Uuid::new_v4()));
        let state = crate::state::AppState::new_with_secure_store(
            root.join("data"),
            root.join("downloads"),
            crate::secure_store::SecureStore::in_memory(),
        )
        .unwrap();
        let database =
            super::CommandError::from(BdlError::Storage(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(5),
                Some("database mux locked".into()),
            )));
        assert_eq!(database.code, "database_error");
        assert!(
            database
                .detail
                .as_deref()
                .unwrap()
                .contains("sqlite_extended_code=5")
        );
        let mut result = super::BulkQueueResult {
            failed: vec![
                super::BulkQueueFailure::from_error("task:api".into(), error),
                super::BulkQueueFailure::from_error("task:db".into(), database),
            ],
            ..Default::default()
        };
        super::journal_bulk_failures(&state, "queue_bulk_retry", &mut result).await;
        for failure in &result.failed {
            let detail = failure.detail.as_deref().unwrap();
            assert!(detail.contains(&failure.task_id));
            assert!(detail.contains("operation_error_id="));
            assert!(!detail.contains("private-cookie"));
        }
        let report = super::diagnostic_report(&state, None).await.unwrap();
        assert_eq!(report["operation_errors"].as_array().unwrap().len(), 2);
        assert!(report.to_string().contains("Retry-After: 60"));
        assert!(!report.to_string().contains("private-token"));
        drop(state);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn resource(intent: DownloadResourceIntent, current_urls: Vec<String>) -> DownloadResource {
        let suffix = format!("{intent:?}").to_ascii_lowercase();
        DownloadResource {
            id: format!("resource:{suffix}"),
            kind: DownloadResourceKind::Asset,
            intent,
            current_urls,
            headers: Vec::<HeaderPair>::new(),
            target_path: PathBuf::from(&suffix),
            temp_path: PathBuf::from(format!("{suffix}.bdlpart")),
            status: ResourceStatus::Pending,
        }
    }
}
