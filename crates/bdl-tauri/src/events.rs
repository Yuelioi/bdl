use bdl_core::public_error::ErrorCode;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

use crate::commands::CommandError;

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

// The durable queue is authoritative. Failure to notify a view must never
// become a download error, consume a retry, or stop unrelated workers.
pub(crate) fn observe_queue(result: Result<(), CommandError>) {
    if let Err(error) = result {
        tracing::warn!(code = %error.code, "queue notification or diagnostic log failed");
    }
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
