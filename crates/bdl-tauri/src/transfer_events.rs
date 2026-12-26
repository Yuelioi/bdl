//! The transfer engine reports progress through this boundary. A view or
//! diagnostic failure must never change a committed task's outcome.
use crate::command_error::CommandResult;
use crate::state::AppState;
use bdl_core::BdlError;
use bdl_core::fetcher::ProgressSender;
use bdl_core::public_error::PublicError;
use bdl_core::queue::{DownloadTask, QueueLogEntry, QueueLogLevel, TaskStatus};
use chrono::Utc;

// The durable queue is authoritative. Failure to notify a view must never
// become a download error, consume a retry, or stop unrelated workers.
pub(crate) fn observe_queue(result: CommandResult<()>) {
    if let Err(error) = result {
        tracing::warn!(code = %error.code, "queue notification or diagnostic log failed");
    }
}

pub(crate) trait DownloadObserver: Sync {
    fn task_updated(&self, task: &DownloadTask);
    fn log_appended(&self, entry: &QueueLogEntry) -> CommandResult<()>;
    fn progress_sender(&self, task_id: &str) -> Option<ProgressSender>;
}

pub(crate) fn emit_queue_warning(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task_id: &str,
    warning: &BdlError,
) {
    record_queue_log(
        observer,
        state,
        task_id,
        QueueLogLevel::Warning,
        &bdl_core::account::redact_diagnostic(&warning.to_string()),
        Some(warning.public_problem()),
    )
}

pub(crate) fn emit_queue_log(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task_id: &str,
    level: QueueLogLevel,
    message: &str,
) {
    record_queue_log(observer, state, task_id, level, message, None)
}

pub(crate) fn record_queue_log(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task_id: &str,
    level: QueueLogLevel,
    message: &str,
    problem: Option<PublicError>,
) {
    observe_queue(try_record_queue_log(
        observer, state, task_id, level, message, problem,
    ));
}

pub(crate) fn try_record_queue_log(
    observer: &dyn DownloadObserver,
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
    observer.log_appended(&entry)
}

fn queue_log_enabled(state: &AppState, level: QueueLogLevel) -> CommandResult<bool> {
    let settings = state.shared_settings()?;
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

pub(crate) fn publish_download_result(
    observer: &dyn DownloadObserver,
    state: &AppState,
    task: &DownloadTask,
    message: &str,
) {
    observer.task_updated(task);
    if task.status == TaskStatus::Completed {
        emit_queue_log(observer, state, &task.id, QueueLogLevel::Info, message);
    }
}

// The queue change is durable. An observer error must not strand it or
// invite a second submission. Publish first to preserve event ordering.
pub(crate) fn wake_after_commit(
    update: CommandResult<()>,
    log: CommandResult<()>,
    wake: impl FnOnce(),
) {
    observe_queue(update);
    observe_queue(log);
    wake();
}
