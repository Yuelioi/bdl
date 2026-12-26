use std::time::Duration;

use bdl_core::fetcher::{FetchCancelToken, ReqwestFetcher};
use bdl_core::queue::{
    DownloadResourceIntent, DownloadTask, QueueLogLevel, ResourceStatus, TaskStatus,
};
use futures::stream::{FuturesUnordered, StreamExt};
use tauri::{AppHandle, Manager};
use tokio::time::Instant;

use crate::command_error::CommandResult;
use crate::download_executor::{
    QueueTaskLaunchContext, queue_task_launch_context, run_download_task,
};
use crate::events;
use crate::state::AppState;
use crate::task_failure::should_refresh_media_url;
use crate::task_slots::{QueueSlots, TaskSlots};
use crate::transfer_events::{
    DownloadObserver, emit_queue_log, observe_queue, publish_download_result, record_queue_log,
};

const MAX_AUTO_REFRESH_ATTEMPTS: u8 = 1;
pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        state.notify_queue_changed();
        if !state.try_start_queue_worker() {
            return;
        }

        let result = run(&app, state.inner()).await;
        if let Err(error) = state.sync_download_activity() {
            tracing::warn!("failed to stop platform task execution: {error}");
            events::report_runtime_error(&app, &state, "stop_task_execution", error.into()).await;
        }
        state.finish_queue_worker();

        if let Err(error) = result {
            tracing::error!("queue worker failed: {}", error.diagnostic_message());
            events::report_runtime_error(&app, &state, "queue_worker", error).await;
            // A failed pickup can leave the same row waiting. Only an explicit
            // command should start another worker after a scheduler failure.
            return;
        }

        let should_restart = matches!(state.has_startable_task(), Ok(true))
            || matches!(state.next_scheduled_at(), Ok(Some(_)));
        if should_restart {
            start(&app);
        }
    });
}

async fn run(app: &AppHandle, state: &AppState) -> CommandResult<()> {
    let slots = QueueSlots::new(state);
    let mut running = FuturesUnordered::new();
    let mut execution_active = false;

    let result = async {
        loop {
            let current_settings = state.shared_settings()?;
            slots.set_download_limit(current_settings.concurrent_tasks);
            let mut start_wakeup = state
                .queue_start_deadline()?
                .filter(|deadline| *deadline > Instant::now());
            if slots.can_start_new_download()
                && start_wakeup.is_none()
                && let Some(task) = state.take_next_startable_task()?
            {
                let download = slots
                    .try_start()
                    .expect("queue worker owns download admission");
                let attempt = AttemptGuard {
                    state,
                    task_id: task.id.clone(),
                };
                if !execution_active {
                    match state.task_execution().set_active(true) {
                        Ok(()) => execution_active = true,
                        Err(error) => {
                            tracing::warn!("failed to activate platform task execution: {error}");
                            events::report_runtime_error(
                                app,
                                state,
                                "start_task_execution",
                                error.into(),
                            )
                            .await;
                        }
                    }
                }
                let launch =
                    queue_task_launch_context(current_settings, task.speed_limit_bytes_per_second);

                running.push(attempt.run(app, task, download, launch));
                start_wakeup = state.queue_start_deadline()?;
                if start_wakeup.is_none_or(|deadline| deadline <= Instant::now())
                    && slots.can_start_new_download()
                {
                    continue;
                }
            }

            let scheduled_wakeups = state.scheduled_wakeups()?;
            let schedule_wakeup = scheduled_wakeups.first().map(|scheduled_at| {
                let delay = (*scheduled_at - chrono::Utc::now())
                    .to_std()
                    .unwrap_or(Duration::ZERO);
                Instant::now() + delay
            });
            if start_wakeup.is_some()
                && (!slots.can_start_new_download() || !state.has_startable_task()?)
            {
                start_wakeup = None;
            }
            let next_wakeup = [schedule_wakeup, start_wakeup].into_iter().flatten().min();
            let scheduled_wakeup_millis = scheduled_wakeups
                .iter()
                .map(|scheduled_at| scheduled_at.timestamp_millis())
                .collect::<Vec<_>>();
            if let Err(error) = state
                .task_execution()
                .sync_scheduled_wakeups(&scheduled_wakeup_millis)
            {
                tracing::warn!("failed to sync platform scheduled wakeups: {error}");
                events::report_runtime_error(app, state, "sync_scheduled_wakeups", error.into())
                    .await;
            }

            if running.is_empty() {
                if execution_active {
                    match state.sync_download_activity() {
                        Ok(active) => execution_active = active,
                        Err(error) => {
                            tracing::warn!("failed to stop platform task execution: {error}");
                            events::report_runtime_error(
                                app,
                                state,
                                "stop_task_execution",
                                error.into(),
                            )
                            .await;
                        }
                    }
                }
                let Some(wakeup) = next_wakeup else {
                    if state
                        .queue
                        .cleanup_active
                        .load(std::sync::atomic::Ordering::SeqCst)
                    {
                        wait_for_queue_wakeup(state, None).await;
                        continue;
                    }
                    break;
                };
                wait_for_queue_wakeup(state, Some(wakeup)).await;
                continue;
            }

            let completed = tokio::select! {
                completed = running.next() => completed,
                () = wait_for_queue_wakeup(state, next_wakeup) => None,
            };

            if let Some(outcome) = completed {
                outcome?;
            }
        }

        Ok(())
    }
    .await;
    if result.is_err() {
        // Native exports and muxers may keep writing after their awaiter is
        // dropped. Stop new pickups, then drain all attempts before exit.
        match state.pause_worker_transfers() {
            Ok(tasks) => {
                for task in tasks {
                    events::task_updated(app, &task);
                }
            }
            Err(error) => tracing::error!("failed to pause interrupted transfers: {error}"),
        }
        while running.next().await.is_some() {}
    }
    result
}

async fn wait_for_queue_wakeup(state: &AppState, deadline: Option<Instant>) {
    if let Some(deadline) = deadline {
        tokio::select! {
            () = tokio::time::sleep_until(deadline) => {}
            () = state.wait_for_queue_change() => {}
        }
    } else {
        state.wait_for_queue_change().await;
    }
}

// Created at pickup, before the future is polled. Dropping a queued or failed
// future must release its cancellation slot as well as a normal completion.
struct AttemptGuard<'a> {
    state: &'a AppState,
    task_id: String,
}

impl AttemptGuard<'_> {
    async fn run(
        self,
        observer: &dyn DownloadObserver,
        task: DownloadTask,
        mut slots: TaskSlots<'_>,
        launch: QueueTaskLaunchContext,
    ) -> CommandResult<()> {
        let state = self.state;
        let cancel_token = state.register_task_cancel_token(&task.id)?;
        // Pause/remove can arrive after pickup, before this future is first polled.
        if !matches!(
            state.task_status(&task.id),
            Ok(TaskStatus::Parsing | TaskStatus::Downloading)
        ) {
            return Ok(());
        }
        observer.task_updated(&task);
        let message = if task.status == TaskStatus::Parsing {
            "正在获取下载地址"
        } else {
            "开始下载任务"
        };
        emit_queue_log(observer, state, &task.id, QueueLogLevel::Info, message);
        let auto_refresh = launch.settings.auto_refresh_expired_urls;
        let outcome = self
            .execute_parts(observer, task, &mut slots, launch, &cancel_token)
            .await;
        // Refresh belongs to this attempt so other downloads can still run and
        // the same cancellation token remains valid throughout.
        handle_download_outcome(
            observer,
            state,
            auto_refresh,
            &self.task_id,
            outcome,
            &cancel_token,
        )
        .await
    }

    async fn execute_parts(
        &self,
        observer: &dyn DownloadObserver,
        mut current: DownloadTask,
        slots: &mut TaskSlots<'_>,
        launch: QueueTaskLaunchContext,
        cancel_token: &FetchCancelToken,
    ) -> CommandResult<()> {
        let state = self.state;
        let fetcher =
            ReqwestFetcher::with_global_limiter(launch.fetch_config, state.global_limiter())?;
        loop {
            if !slots.continue_download(cancel_token).await {
                return Ok(());
            }
            if current.media_selection.deferred.is_some() {
                let Some(resolved) = cancellable_refresh(
                    cancel_token,
                    crate::preparation::materialize_queued_download(state, &current, cancel_token),
                )
                .await
                else {
                    return Ok(());
                };
                let Some(resolved) = resolved? else {
                    return Ok(());
                };
                publish_download_result(observer, state, &resolved, "下载完成");
                match resolved.status {
                    TaskStatus::Parsing => {
                        current = resolved;
                        continue;
                    }
                    TaskStatus::Cancelled => {
                        emit_queue_log(
                            observer,
                            state,
                            &self.task_id,
                            QueueLogLevel::Info,
                            "已跳过已有文件",
                        );
                        return Ok(());
                    }
                    TaskStatus::Downloading => {}
                    _ => return Ok(()),
                }
                emit_queue_log(
                    observer,
                    state,
                    &self.task_id,
                    QueueLogLevel::Info,
                    "开始下载任务",
                );
                current = resolved;
            }
            if (current.can_resolve_media_urls() || current.media_selection.post.is_some())
                && current.resources.iter().any(|resource| {
                    matches!(
                        resource.intent,
                        DownloadResourceIntent::Video | DownloadResourceIntent::Audio
                    ) && resource.status != ResourceStatus::Completed
                        && resource.current_urls.is_empty()
                })
            {
                emit_queue_log(
                    observer,
                    state,
                    &self.task_id,
                    QueueLogLevel::Info,
                    "刷新下载地址",
                );
                let Some(refreshed) = cancellable_refresh(
                    cancel_token,
                    state.refresh_task_media_urls(
                        &current.id,
                        crate::parse_pacing::CooldownBehavior::Wait,
                    ),
                )
                .await
                else {
                    return Ok(());
                };
                current = refreshed?;
            }
            run_download_task(
                observer,
                state,
                &fetcher,
                &current,
                &launch.runtime_options,
                cancel_token,
                slots,
            )
            .await?;
            current = state.task_snapshot(&self.task_id)?;
            if !matches!(
                current.status,
                TaskStatus::Parsing | TaskStatus::Downloading
            ) || cancel_token.is_cancelled()
            {
                return Ok(());
            }
        }
    }
}

impl Drop for AttemptGuard<'_> {
    fn drop(&mut self) {
        let _ = self.state.clear_task_cancel_token(&self.task_id);
    }
}

async fn handle_download_outcome(
    observer: &dyn DownloadObserver,
    state: &AppState,
    auto_refresh: bool,
    task_id: &str,
    outcome: CommandResult<()>,
    cancel_token: &FetchCancelToken,
) -> CommandResult<()> {
    let Err(mut error) = outcome else {
        return Ok(());
    };
    if cancel_token.is_cancelled() && !matches!(state.task_status(task_id), Ok(TaskStatus::Muxing))
    {
        return Ok(());
    }
    match state.task_status(task_id) {
        Ok(TaskStatus::Paused | TaskStatus::Cancelled) => {
            emit_queue_log(
                observer,
                state,
                task_id,
                QueueLogLevel::Warning,
                "任务已停止",
            );
        }
        Ok(TaskStatus::Completed) => {
            let completed = state.task_snapshot(task_id)?;
            observer.task_updated(&completed);
            record_queue_log(
                observer,
                state,
                task_id,
                QueueLogLevel::Warning,
                &format!(
                    "成品已生成，但收尾处理未完全完成：{}",
                    error.diagnostic_message()
                ),
                error.problem.as_deref().cloned(),
            );
        }
        _ => {
            let mut stage = "task";
            let attempt = if auto_refresh
                && error
                    .problem
                    .as_ref()
                    .is_some_and(|problem| should_refresh_media_url(problem.condition.code))
            {
                match state.reserve_url_refresh(task_id, cancel_token, MAX_AUTO_REFRESH_ATTEMPTS) {
                    Ok(attempt) => attempt,
                    Err(cause) => {
                        stage = "reserve_url_refresh";
                        error = cause.into();
                        None
                    }
                }
            } else {
                None
            };
            if let Some(attempt) = attempt {
                record_queue_log(
                    observer,
                    state,
                    task_id,
                    QueueLogLevel::Warning,
                    &format!(
                        "自动刷新过期链接（{attempt}/{MAX_AUTO_REFRESH_ATTEMPTS}）\n{}",
                        error.diagnostic_message()
                    ),
                    error.problem.as_deref().cloned(),
                );

                let Some(refreshed) = cancellable_refresh(
                    cancel_token,
                    state.refresh_task_media_urls(
                        task_id,
                        crate::parse_pacing::CooldownBehavior::Wait,
                    ),
                )
                .await
                else {
                    return Ok(());
                };
                match refreshed {
                    Ok(_) => {
                        if let Some(retried) = state.finish_task_attempt(
                            task_id,
                            TaskStatus::Waiting,
                            cancel_token,
                            None,
                        )? {
                            observer.task_updated(&retried);
                        }
                        return Ok(());
                    }
                    Err(refresh_error) => {
                        error = crate::command_error::CommandError::from(refresh_error);
                        stage = "refresh_urls";
                    }
                }
            }

            let entry = error.task_log(task_id, stage);
            if let Some(failed) = state.finish_task_attempt(
                task_id,
                TaskStatus::Failed,
                cancel_token,
                Some(&entry),
            )? {
                observe_queue(observer.log_appended(&entry));
                observer.task_updated(&failed);
            }
        }
    }
    Ok(())
}

async fn cancellable_refresh<T>(
    cancel_token: &FetchCancelToken,
    refresh: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = cancel_token.cancelled() => None,
        result = refresh => Some(result),
    }
}

#[cfg(test)]
mod tests;
