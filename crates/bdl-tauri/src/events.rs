use bdl_core::public_error::ErrorCode;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

use crate::command_error::{CommandError, CommandResult};
use crate::state::AppState;
use crate::transfer_events::{DownloadObserver, observe_queue};
use bdl_core::fetcher::{FetchProgress, ProgressSender};
use bdl_core::queue::{DownloadTask, QueueLogEntry};
use bdl_core::{BdlError, BdlResult};
use chrono::Utc;
use tokio::sync::mpsc::unbounded_channel;

pub const QUEUE_TASK_UPDATED: &str = "queue://task-updated";
pub const QUEUE_TASKS_ADDED: &str = "queue://tasks-added";
pub const QUEUE_PROGRESS_UPDATED: &str = "queue://progress-updated";
pub const QUEUE_LOG_APPENDED: &str = "queue://log-appended";
pub const SETTINGS_EXTERNAL_UPDATED: &str = "settings://external-updated";
pub const ACCOUNT_UPDATED: &str = "account://updated";
pub const OPERATION_ERROR: &str = "diagnostic://operation-error";

pub fn emit<R, T>(app: &AppHandle<R>, event: &str, payload: &T) -> Result<(), CommandError>
where
    R: Runtime,
    T: Serialize + Clone,
{
    app.emit(event, payload).map_err(|error| CommandError {
        code: "event_emit_failed".to_owned(),
        ..CommandError::coded(ErrorCode::PlatformEventFailed, error)
    })
}

pub(crate) fn task_updated<R: Runtime>(app: &AppHandle<R>, task: &bdl_core::queue::DownloadTask) {
    observe_queue(try_task_updated(app, task));
}

pub(crate) fn try_task_updated<R: Runtime>(
    app: &AppHandle<R>,
    task: &bdl_core::queue::DownloadTask,
) -> Result<(), CommandError> {
    emit(
        app,
        QUEUE_TASK_UPDATED,
        &crate::queue_view::QueueTaskSnapshot::from(task),
    )
}

impl DownloadObserver for AppHandle {
    fn task_updated(&self, task: &DownloadTask) {
        task_updated(self, task);
    }

    fn log_appended(&self, entry: &QueueLogEntry) -> CommandResult<()> {
        emit(self, QUEUE_LOG_APPENDED, entry)
    }

    fn progress_sender(&self, task_id: &str) -> Option<ProgressSender> {
        Some(progress_sender(self, task_id))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct QueueProgressEntry {
    pub task_id: String,
    pub resource_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub created_at: String,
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
    if let Err(error) = emit(app, QUEUE_PROGRESS_UPDATED, &entry) {
        tracing::warn!("failed to emit queue progress: {}", error.message);
    }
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

// A batch already presents its own errors. Journal each cause without also
// opening a separate notification for every inaccessible video.
pub(crate) async fn journal_runtime_error(
    state: &AppState,
    command: &str,
    error: CommandError,
) -> CommandError {
    match record_runtime_error(state, command, &error).await {
        Ok(id) => error.with_context(&format!("operation_error_id={id} command={command}")),
        Err(journal_error) => error.with_context(&format!(
            "[stage=diagnostic_persist] 操作错误未能写入日志: {}",
            bdl_core::account::redact_diagnostic(&journal_error.to_string()),
        )),
    }
}

pub(crate) async fn report_runtime_error(
    app: &AppHandle,
    state: &AppState,
    command: &str,
    error: CommandError,
) {
    let error = journal_runtime_error(state, command, error).await;
    if let Err(notify_error) = emit(
        app,
        OPERATION_ERROR,
        &serde_json::json!({"command": command, "error": error}),
    ) {
        tracing::error!(
            "cannot notify operation error: {}",
            notify_error.diagnostic_message()
        );
    }
}
