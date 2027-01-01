//! Execute one resolved part from resource transfer to verified output,
//! export receipts and durable completion. No application handle is needed.
use crate::command_error::{CommandError, CommandResult};
use crate::media_finalize::{
    completed_resource_by_intent, select_mux_attachments, task_has_resource_intent, write_nfo,
};
use crate::mobile_storage::{ExportOutcome, ExportResult, MobileStorage};
use crate::state::{AppState, SettingsSnapshot};
use crate::transfer_events::{
    DownloadObserver, emit_queue_log, emit_queue_warning, publish_download_result,
};
use bdl_core::BdlError;
use bdl_core::fetcher::{FetchCancelToken, FetchConfig, ReqwestFetcher};
use bdl_core::muxer::MuxRequest;
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::queue::{
    DownloadExportTarget, DownloadResource, DownloadResourceIntent, DownloadTask, QueueLogLevel,
    ResourceStatus, TaskStatus, portable_relative_path, retarget_task_path,
};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs;

#[cfg(target_os = "android")]
mod android_mux;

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
    pub(crate) settings: Arc<SettingsSnapshot>,
    pub(crate) fetch_config: FetchConfig,
    pub(crate) runtime_options: DownloadRuntimeOptions,
}

pub(crate) fn queue_task_launch_context(
    settings: Arc<SettingsSnapshot>,
    task_speed_limit_bytes_per_second: Option<u64>,
) -> QueueTaskLaunchContext {
    let fetch_config = FetchConfig {
        max_retries: settings.retry_count,
        proxy_mode: settings.proxy_mode,
        proxy_url: settings.proxy_url.clone(),
        segment_count: settings.segment_count,
        speed_limit_bytes_per_second: task_speed_limit_bytes_per_second,
    };
    let runtime_options = DownloadRuntimeOptions::from(settings.as_ref());
    QueueTaskLaunchContext {
        settings,
        fetch_config,
        runtime_options,
    }
}

pub(crate) async fn run_download_task(
    observer: &dyn DownloadObserver,
    state: &AppState,
    fetcher: &ReqwestFetcher,
    task: &DownloadTask,
    runtime_options: &DownloadRuntimeOptions,
    cancel: &FetchCancelToken,
    slots: &mut crate::task_slots::TaskSlots<'_>,
) -> CommandResult<()> {
    let recovered = has_recoverable_completed_output(task).await?;
    if !recovered && !fetch_resources(observer, state, fetcher, task, cancel).await? {
        return Ok(());
    }
    let Some((_permit, latest)) =
        begin_post_processing(observer, state, &task.id, cancel, slots).await?
    else {
        return Ok(());
    };
    let message = if recovered {
        if latest.media_selection.workflow.is_some() {
            cleanup_workflow(observer, state, &latest).await;
        } else {
            finalize_archive_assets(observer, state, &latest).await?;
        }
        "检测到已生成的成品，任务已恢复为完成状态"
    } else {
        emit_queue_log(
            observer,
            state,
            &latest.id,
            QueueLogLevel::Info,
            task_mux_label(&latest),
        );
        let options = runtime_options
            .clone()
            .with_processing(latest.media_selection.processing);
        #[cfg(target_os = "android")]
        if android_mux::try_direct_output(observer, state, &latest, &options, cancel).await? {
            return Ok(());
        }
        if latest.media_selection.workflow.is_some() {
            process_workflow(observer, state, &latest, options.ffmpeg_path).await?;
        } else {
            process_media(observer, state, &latest, options).await?;
        }
        "下载完成"
    };
    let exported = export_task_files(observer, state, &latest.id).await?;
    complete_download_part(observer, state, &exported, cancel, message)
}

/// False means a user action stopped the attempt. An actual fetch failure
/// goes to the worker with resource details for retry and diagnosis.
async fn fetch_resources(
    observer: &dyn DownloadObserver,
    state: &AppState,
    fetcher: &ReqwestFetcher,
    task: &DownloadTask,
    cancel_token: &FetchCancelToken,
) -> CommandResult<bool> {
    for resource in task
        .resources
        .iter()
        .filter(|resource| should_fetch(resource))
    {
        if cancel_token.is_cancelled() || state.task_status(&task.id)? != TaskStatus::Downloading {
            emit_queue_log(
                observer,
                state,
                &task.id,
                QueueLogLevel::Warning,
                "任务已暂停或取消",
            );
            return Ok(false);
        }
        let invalid_completed_media =
            bdl_core::fetcher::completed_media_needs_redownload(resource).await?;
        if !resource.status.can_start() && !invalid_completed_media {
            continue;
        }
        if invalid_completed_media {
            emit_queue_log(
                observer,
                state,
                &task.id,
                QueueLogLevel::Warning,
                "已完成的媒体输入无效，重新下载该轨道",
            );
        }

        let updated =
            state.update_resource_status(&task.id, &resource.id, ResourceStatus::Downloading)?;
        if updated.status != TaskStatus::Downloading {
            return Ok(false);
        }
        observer.task_updated(&updated);
        emit_queue_log(
            observer,
            state,
            &task.id,
            QueueLogLevel::Info,
            &format!("下载资源 {}", resource_label(resource)),
        );

        let progress = observer.progress_sender(&task.id);
        if let Err(error) = fetcher
            .fetch_cancelable(resource, progress, cancel_token.clone())
            .await
        {
            let updated =
                state.update_resource_status(&task.id, &resource.id, ResourceStatus::Failed)?;
            observer.task_updated(&updated);
            if cancel_token.is_cancelled() || updated.status != TaskStatus::Downloading {
                emit_queue_log(
                    observer,
                    state,
                    &task.id,
                    QueueLogLevel::Warning,
                    "任务已暂停或取消",
                );
                return Ok(false);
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
        observer.task_updated(&updated);
    }

    if cancel_token.is_cancelled() || state.task_status(&task.id)? != TaskStatus::Downloading {
        emit_queue_log(
            observer,
            state,
            &task.id,
            QueueLogLevel::Warning,
            "任务已暂停或取消",
        );
        return Ok(false);
    }

    Ok(true)
}

async fn process_workflow(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task: &DownloadTask,
    ffmpeg_path: Option<PathBuf>,
) -> CommandResult<()> {
    let (warnings, skipped) =
        crate::workflow_execution::execute(task, &state.media_mux(), ffmpeg_path).await?;
    for warning in warnings {
        emit_queue_warning(observer, state, &task.id, &warning);
    }
    for resource in task
        .resources
        .iter()
        .filter(|resource| resource.intent == DownloadResourceIntent::Nfo)
    {
        state.update_resource_status(&task.id, &resource.id, ResourceStatus::Completed)?;
    }
    let verified = state.verify_task_outputs(&task.id, &skipped)?;
    cleanup_workflow(observer, state, &verified).await;
    Ok(())
}

async fn cleanup_workflow(observer: &dyn DownloadObserver, state: &AppState, task: &DownloadTask) {
    for warning in crate::workflow_execution::cleanup(task).await {
        emit_queue_warning(observer, state, &task.id, &warning);
    }
}

async fn process_media(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task: &DownloadTask,
    runtime_options: DownloadRuntimeOptions,
) -> CommandResult<()> {
    crate::media_finalize::prepare_sidecars(task).await?;
    let attachments = select_mux_attachments(
        task,
        runtime_options.embed_cover,
        runtime_options.embed_subtitles,
    )
    .await;
    for warning in &attachments.warnings {
        emit_queue_warning(observer, state, &task.id, warning);
    }
    if attachments.cover_path.is_some() || !attachments.subtitle_paths.is_empty() {
        emit_queue_log(
            observer,
            state,
            &task.id,
            QueueLogLevel::Info,
            "嵌入归档素材",
        );
    }

    let video_path = completed_resource_by_intent(task, DownloadResourceIntent::Video)
        .map(|resource| resource.target_path.clone());
    let audio_path = completed_resource_by_intent(task, DownloadResourceIntent::Audio)
        .map(|resource| resource.target_path.clone());
    state
        .media_mux()
        .mux(
            &MuxRequest {
                video_path,
                audio_path,
                output_path: task.output_path.clone(),
                cover_path: attachments.cover_path.clone(),
                subtitle_paths: attachments.subtitle_paths.clone(),
            },
            runtime_options.ffmpeg_path,
        )
        .await?;

    for warning in crate::media_finalize::cleanup_embedded_sources(task, &attachments).await {
        emit_queue_warning(observer, state, &task.id, &warning);
    }

    if !runtime_options.retain_raw_streams {
        cleanup_raw_streams(observer, state, task).await?;
    }

    finalize_archive_assets(observer, state, task).await?;
    crate::media_finalize::cleanup_converted_sources(task).await?;
    Ok(())
}

async fn begin_post_processing<'a>(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task_id: &str,
    cancel: &FetchCancelToken,
    slots: &mut crate::task_slots::TaskSlots<'a>,
) -> CommandResult<Option<(tokio::sync::SemaphorePermit<'a>, DownloadTask)>> {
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
        observer.task_updated(&waiting);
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
    observer.task_updated(&muxing);
    Ok(Some((permit, muxing)))
}

fn complete_download_part(
    observer: &dyn DownloadObserver,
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
            emit_queue_warning(observer, state, &task.id, &warning);
        }
        publish_download_result(observer, state, &task, message);
    }
    Ok(())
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
    observer: &dyn DownloadObserver,
    state: &AppState,
    task_id: &str,
) -> CommandResult<DownloadTask> {
    let task = state.task_snapshot(task_id)?;
    let Some(target) = task.export_target.clone() else {
        return Ok(task);
    };
    if task.media_selection.workflow.is_some() {
        emit_queue_log(
            observer,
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
            observer.task_updated(&updated);
            Ok(())
        })
        .await?;
        emit_queue_log(
            observer,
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
        observer,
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
    observer.task_updated(&updated);

    if result.outcome == ExportOutcome::SkippedExisting {
        emit_queue_log(
            observer,
            state,
            task_id,
            QueueLogLevel::Info,
            "目标文件已存在，按设置跳过导出",
        );
        return Ok(updated);
    }

    let exported_output = PathBuf::from(&result.relative_path);
    for resource in &updated.resources {
        let source_path = updated.sidecar_output_path(resource);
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
        observer,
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

async fn cleanup_raw_streams(
    observer: &dyn DownloadObserver,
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
        observer,
        state,
        &task.id,
        QueueLogLevel::Info,
        "清理原始音视频轨道",
    );
    Ok(())
}

async fn finalize_archive_assets(
    observer: &dyn DownloadObserver,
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
                observer.task_updated(&updated);
                emit_queue_log(observer, state, &latest.id, QueueLogLevel::Info, "生成 NFO");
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
                observer.task_updated(&updated);
                emit_queue_log(
                    observer,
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

#[cfg(test)]
mod tests;
