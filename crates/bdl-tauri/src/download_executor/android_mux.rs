//! Single-video outputs can be muxed into an unpublished SAF document. The
//! ordinary local workflow still owns multiple outputs and non-seekable sinks.
use super::*;
use crate::workflow_execution::{cleanup_verified_inputs, record_export_ownership};
use bdl_core::BdlResult;

fn single_video(task: &DownloadTask, options: &DownloadRuntimeOptions) -> BdlResult<bool> {
    if !matches!(
        task.output_path.extension().and_then(|s| s.to_str()),
        Some("mp4" | "mkv")
    ) || task.resources.iter().any(|r| {
        r.status != ResourceStatus::Completed
            || !matches!(
                r.intent,
                DownloadResourceIntent::Video | DownloadResourceIntent::Audio
            )
    }) {
        return Ok(false);
    }
    let selection = &task.media_selection;
    if let Some(workflow) = &selection.workflow {
        workflow.validate()?;
        Ok(workflow.has_media_output()
            && !workflow.cover.enabled
            && !workflow.subtitles.enabled
            && !workflow.danmaku.enabled
            && !workflow.nfo
            && matches!(selection.artifacts.as_slice(), [a]
                if a.path == task.output_path && a.resource_id.is_none() && !a.original))
    } else {
        Ok(!options.retain_raw_streams && selection.artifacts.is_empty())
    }
}

pub(super) async fn try_direct_output(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task: &DownloadTask,
    options: &DownloadRuntimeOptions,
    cancel: &FetchCancelToken,
) -> CommandResult<bool> {
    let Some(target) = task.export_target.clone() else {
        return Ok(false);
    };
    if !single_video(task, options)? || task.output_path.try_exists().map_err(BdlError::from)? {
        return Ok(false);
    }
    // The private path contains the preparation UUID and identifies this part,
    // even when another task targets the same name in the document tree.
    let key = task.output_path.to_string_lossy().into_owned();
    if matches!(
        target,
        DownloadExportTarget::DocumentTree {
            document_uri: None,
            ..
        }
    ) {
        let Some(video) = completed_resource_by_intent(task, DownloadResourceIntent::Video) else {
            return Ok(false);
        };
        let request = MuxRequest {
            video_path: Some(video.target_path.clone()),
            audio_path: task
                .resources
                .iter()
                .find(|r| r.intent == DownloadResourceIntent::Audio)
                .map(|r| r.target_path.clone()),
            output_path: task.output_path.clone(),
            cover_path: None,
            subtitle_paths: Vec::new(),
        };
        let storage = state.mobile_storage();
        let mux = state.media_mux();
        let transaction = key.clone();
        let (result, timing) = tokio::task::spawn_blocking(move || {
            let mut timing = None;
            let result = storage.mux_document(&transaction, &target, &mut |file| {
                let start = std::time::Instant::now();
                let bytes = mux.mux_to_file(&request, file)?;
                timing = Some((bytes, start.elapsed(), std::time::Instant::now()));
                Ok(())
            })?;
            Ok::<_, BdlError>((result, timing))
        })
        .await
        .map_err(worker_error)??;
        let Some(result) = result else {
            return Ok(false);
        };
        let mut receipt = task.clone();
        record_export_ownership(&mut receipt, &result);
        if let Some(DownloadExportTarget::DocumentTree {
            document_uri,
            relative_path,
            ..
        }) = &mut receipt.export_target
        {
            *document_uri = Some(result.document_uri.clone());
            *relative_path = result.relative_path;
        }
        if let Some(artifact) = receipt.media_selection.artifacts.first_mut() {
            artifact.document_uri = Some(result.document_uri);
        }
        let updated = state.update_task_file_exports(
            &task.id,
            receipt.export_target,
            receipt.media_selection.artifacts,
            receipt.media_selection.owned_document_uris,
            receipt.media_selection.preserved_document_uris,
        )?;
        observer.task_updated(&updated);
        let message = match (result.outcome, timing) {
            (ExportOutcome::SkippedExisting, _) => "目标文件已存在，按设置跳过导出".to_owned(),
            (ExportOutcome::Exported, None) => "已恢复 Android 媒体保存记录".to_owned(),
            (ExportOutcome::Exported, Some((bytes, duration, written))) => {
                let speed = bytes as f64 / 1_048_576.0 / duration.as_secs_f64().max(0.001);
                format!(
                    "直接合并用时 {:.2} 秒，平均 {speed:.1} MiB/s，提交文件和记录用时 {:.2} 秒",
                    duration.as_secs_f64(),
                    written.elapsed().as_secs_f64()
                )
            }
        };
        emit_queue_log(observer, state, &task.id, QueueLogLevel::Info, &message);
    }

    // Also reached after a restart between durable receipt and task completion.
    // Never append another suffix or overwrite the already-published document.
    let snapshot = state.task_snapshot(&task.id)?;
    let target = snapshot.export_target.ok_or_else(|| BdlError::Platform {
        message: "缺少 Android 文件导出记录。".to_owned(),
    })?;
    let storage = state.mobile_storage();
    tokio::task::spawn_blocking(move || storage.confirm_mux_document(&key, &target))
        .await
        .map_err(worker_error)??;
    let verified = state.verify_task_outputs(&task.id, &[])?;
    if let Some(completed) = state.complete_download_part(&task.id, cancel)? {
        for warning in cleanup_verified_inputs(&verified).await {
            emit_queue_warning(observer, state, &task.id, &warning);
        }
        publish_download_result(observer, state, &completed, "下载完成");
    }
    Ok(true)
}

fn worker_error(error: tokio::task::JoinError) -> BdlError {
    BdlError::Platform {
        message: format!("Android 媒体输出任务异常结束：{error}"),
    }
}
