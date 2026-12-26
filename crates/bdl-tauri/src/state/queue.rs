//! Queue ownership, user actions, scheduling and snapshots.
use super::{AppState, state_poisoned, task_missing};
use crate::queue_coordinator::{
    DuplicateTaskEnqueueResult, ManualRetry, QueueAction, RetryReservations,
    StartupRecoverySnapshot, TaskQueue, prepare_duplicate_copies, prepare_startup_recovery,
    reserve_queued_paths, reset_interrupted_resources,
};
use crate::queue_view::QueueTaskSnapshot;
use bdl_core::fetcher::FetchCancelToken;
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::public_error::ErrorCode;
use bdl_core::queue::{DownloadTask, DuplicateTaskPolicy, TaskStatus};
use bdl_core::settings::validate_speed_limit;
use bdl_core::storage::{PreparationWrite, TaskStorage};
use bdl_core::{BdlError, BdlResult};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

#[derive(Default)]
pub(crate) struct QueueState {
    pub(crate) tasks: Mutex<TaskQueue>,
    worker_active: AtomicBool,
    last_start: Mutex<Option<Instant>>,
    changed: Notify,
    pub(super) revision: AtomicU64,
    pub(crate) cancellations: Mutex<HashMap<String, FetchCancelToken>>,
    pub(crate) removals: Mutex<HashSet<String>>,
    pub(crate) previews: Mutex<crate::file_removal::PreviewStore>,
    pub(crate) cleanup_active: AtomicBool,
    recovery: Mutex<StartupRecoverySnapshot>,
}

impl QueueState {
    pub(super) fn new(tasks: Vec<DownloadTask>, recovery: StartupRecoverySnapshot) -> Self {
        Self {
            tasks: Mutex::new(tasks.into()),
            recovery: Mutex::new(recovery),
            ..Self::default()
        }
    }

    pub(super) fn load(
        storage: &mut TaskStorage,
        auto: bool,
    ) -> BdlResult<(Vec<DownloadTask>, StartupRecoverySnapshot)> {
        let mut tasks = storage.load_tasks()?;
        let recovery = prepare_startup_recovery(&mut tasks, auto, |previous, next| {
            storage.apply_queue_changes(previous, next)
        })?;
        Ok((tasks, recovery))
    }

    pub(crate) fn lock(&self) -> BdlResult<std::sync::MutexGuard<'_, TaskQueue>> {
        self.tasks.lock().map_err(|_| state_poisoned("queue"))
    }
}

impl AppState {
    pub fn enqueue_tasks_with_duplicate_policy(
        &self,
        tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        self.enqueue_tasks(tasks, policy, naming_strategy, |result| {
            self.persist_queue(&[], &result.inserted)
        })
    }

    pub(crate) fn enqueue_prepared_tasks(
        &self,
        tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
        job_id: &str,
        record: impl FnOnce(&DuplicateTaskEnqueueResult) -> BdlResult<PreparationWrite>,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        self.enqueue_tasks(tasks, policy, naming_strategy, |result| {
            let write = record(result)?;
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .append_prepared_tasks(&result.inserted, job_id, write)?;
            Ok(())
        })
    }

    fn enqueue_tasks(
        &self,
        mut tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
        persist: impl FnOnce(&DuplicateTaskEnqueueResult) -> BdlResult<()>,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        let mut queue = self.queue.lock()?;
        if self.queue.cleanup_active.load(Ordering::SeqCst) {
            return Err(BdlError::classified(
                ErrorCode::QueueCleanupInProgress,
                "正在清理文件，请稍后创建任务。",
            ));
        }
        let duplicates = queue.duplicates(&tasks);

        if policy == DuplicateTaskPolicy::Ask && !duplicates.is_empty() {
            let outcome = DuplicateTaskEnqueueResult {
                inserted: Vec::new(),
                duplicates,
                requires_confirmation: true,
                skipped_existing: 0,
            };
            persist(&outcome)?;
            return Ok(outcome);
        }

        match policy {
            DuplicateTaskPolicy::Skip => {
                let duplicate_ids = duplicates
                    .iter()
                    .map(|duplicate| duplicate.proposed_task_id.as_str())
                    .collect::<HashSet<_>>();
                tasks.retain(|task| !duplicate_ids.contains(task.id.as_str()));
            }
            DuplicateTaskPolicy::Create if !duplicates.is_empty() => {
                tasks = prepare_duplicate_copies(tasks, &queue)?;
            }
            DuplicateTaskPolicy::Ask | DuplicateTaskPolicy::Create => {}
        }

        let planned_count = tasks.len();
        // Deferred tasks reserve their output paths when they start.
        let tasks = if tasks
            .iter()
            .all(|task| task.media_selection.deferred.is_some())
        {
            tasks
        } else {
            let removing = self
                .queue
                .removals
                .lock()
                .map_err(|_| state_poisoned("removals"))?
                .clone();
            reserve_queued_paths(tasks, &queue, &removing, naming_strategy)?
        };
        let skipped_existing = planned_count - tasks.len();
        let inserted = queue.new_tasks(tasks);
        let outcome = DuplicateTaskEnqueueResult {
            inserted,
            duplicates,
            requires_confirmation: false,
            skipped_existing,
        };
        // This transaction is append-only: no existing row or sort key changes.
        persist(&outcome)?;
        if !outcome.inserted.is_empty() {
            queue.append(outcome.inserted.iter().cloned());
            self.queue.revision.fetch_add(1, Ordering::Release);
        }
        Ok(outcome)
    }

    pub fn try_start_queue_worker(&self) -> bool {
        !self.queue.worker_active.swap(true, Ordering::SeqCst)
    }

    pub fn finish_queue_worker(&self) {
        self.queue.worker_active.store(false, Ordering::SeqCst);
    }

    pub fn notify_queue_changed(&self) {
        self.queue.changed.notify_one();
    }

    pub(crate) fn queue_revision(&self) -> u64 {
        self.queue.revision.load(Ordering::Acquire)
    }

    pub async fn wait_for_queue_change(&self) {
        self.queue.changed.notified().await;
    }

    pub(crate) fn queue_start_deadline(&self) -> BdlResult<Option<Instant>> {
        let interval =
            Duration::from_secs(self.shared_settings()?.task_start_interval_seconds.into());
        self.queue
            .last_start
            .lock()
            .map(|started| started.map(|time| time + interval))
            .map_err(|_| state_poisoned("last_queue_start"))
    }

    pub fn take_next_startable_task(&self) -> BdlResult<Option<DownloadTask>> {
        let mut last_start = self
            .queue
            .last_start
            .lock()
            .map_err(|_| state_poisoned("last_queue_start"))?;
        let interval =
            Duration::from_secs(self.shared_settings()?.task_start_interval_seconds.into());
        if last_start.is_some_and(|time| time + interval > Instant::now()) {
            return Ok(None);
        }
        let task = self.take_next_startable_task_at(Utc::now())?;
        if task.is_some() {
            *last_start = Some(Instant::now());
        }
        Ok(task)
    }

    pub fn take_next_startable_task_at(
        &self,
        now: DateTime<Utc>,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        if self.queue.cleanup_active.load(Ordering::SeqCst) {
            return Ok(None);
        }
        // A paused attempt may still be unwinding after an immediate resume.
        let mut cancellations = self
            .queue
            .cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?;
        let removals = self
            .queue
            .removals
            .lock()
            .map_err(|_| state_poisoned("removals"))?;
        let Some(current) = queue.iter_mut().find(|task| {
            task.can_start_at(now)
                && !cancellations.contains_key(&task.id)
                && !removals.contains(&task.id)
        }) else {
            return Ok(None);
        };
        let mut task = current.clone();
        task.status = if task.media_selection.deferred.is_some() {
            TaskStatus::Parsing
        } else {
            TaskStatus::Downloading
        };
        task.scheduled_at = None;
        let task = self.persist_task_update(current, task)?;
        cancellations.insert(task.id.clone(), FetchCancelToken::new());
        Ok(Some(task))
    }

    pub fn has_startable_task(&self) -> BdlResult<bool> {
        if self.queue.cleanup_active.load(Ordering::SeqCst) {
            return Ok(false);
        }
        Ok(self
            .queue
            .lock()?
            .iter()
            .any(|task| task.can_start_at(Utc::now())))
    }

    pub(crate) fn sync_download_activity(&self) -> BdlResult<bool> {
        self.task_execution.sync_downloads(|| {
            let queue = self.queue.lock()?;
            let cancellations = self
                .queue
                .cancellations
                .lock()
                .map_err(|_| state_poisoned("queue_cancellations"))?;
            let now = Utc::now();
            Ok(!cancellations.is_empty() || queue.iter().any(|task| task.can_start_at(now)))
        })
    }

    pub fn next_scheduled_at(&self) -> BdlResult<Option<DateTime<Utc>>> {
        Ok(self.scheduled_wakeups()?.into_iter().next())
    }

    pub fn scheduled_wakeups(&self) -> BdlResult<Vec<DateTime<Utc>>> {
        self.scheduled_wakeups_at(Utc::now())
    }

    pub(super) fn scheduled_wakeups_at(&self, now: DateTime<Utc>) -> BdlResult<Vec<DateTime<Utc>>> {
        let mut scheduled = self
            .queue
            .lock()?
            .iter()
            .filter(|task| task.status == TaskStatus::Waiting)
            .filter_map(|task| task.scheduled_at)
            .filter(|scheduled_at| *scheduled_at > now)
            .collect::<Vec<_>>();
        scheduled.sort_unstable();
        scheduled.dedup();
        Ok(scheduled)
    }

    pub fn set_task_schedule(
        &self,
        task_id: &str,
        scheduled_at: Option<DateTime<Utc>>,
    ) -> BdlResult<DownloadTask> {
        self.update_task(task_id, |task| {
            self.ensure_not_removing(task_id)?;
            if !matches!(task.status, TaskStatus::Waiting | TaskStatus::Paused) {
                return Err(BdlError::classified(
                    ErrorCode::QueueScheduleUnavailable,
                    "只有排队中或已暂停的任务可以设置开始时间。",
                ));
            }
            task.status = TaskStatus::Waiting;
            task.scheduled_at = scheduled_at;
            reset_interrupted_resources(&mut task.resources);
            Ok(())
        })
    }

    pub fn set_task_speed_limit(
        &self,
        task_id: &str,
        speed_limit_bytes_per_second: Option<u64>,
    ) -> BdlResult<DownloadTask> {
        validate_speed_limit(
            speed_limit_bytes_per_second,
            bdl_core::settings::SpeedLimitScope::Task,
        )?;
        let updated = self.update_task(task_id, |task| {
            self.ensure_not_removing(task_id)?;
            if !matches!(
                task.status,
                TaskStatus::Waiting | TaskStatus::Paused | TaskStatus::Failed
            ) {
                return Err(BdlError::classified(
                    ErrorCode::QueuePauseBeforeLimit,
                    "请先暂停任务，再修改单任务下载限速。",
                ));
            }
            task.speed_limit_bytes_per_second = speed_limit_bytes_per_second;
            Ok(())
        })?;
        self.notify_queue_changed();
        Ok(updated)
    }

    pub fn update_task_status(&self, task_id: &str, status: TaskStatus) -> BdlResult<DownloadTask> {
        self.apply_queue_action(task_id, QueueAction::try_from(status)?)
    }

    fn apply_queue_action(&self, task_id: &str, action: QueueAction) -> BdlResult<DownloadTask> {
        let mut result = self.bulk_update_tasks(&[task_id.to_owned()], action)?;
        if let Some((_, error)) = result.failed.pop() {
            return Err(error);
        }
        result.updated.pop().ok_or_else(|| task_missing(task_id))
    }

    pub fn register_task_cancel_token(&self, task_id: &str) -> BdlResult<FetchCancelToken> {
        Ok(self
            .queue
            .cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .entry(task_id.to_owned())
            .or_default()
            .clone())
    }

    pub(crate) fn partition_refresh_requests(
        &self,
        ids: Vec<String>,
    ) -> BdlResult<(Vec<String>, Vec<String>)> {
        let queue = self.queue.lock()?;
        let mut seen = HashSet::new();
        Ok(ids
            .into_iter()
            .filter(|id| seen.insert(id.clone()))
            .partition(|id| {
                queue.get_task(id).is_some_and(|task| {
                    task.media_selection.deferred.is_some() || task.can_resolve_media_urls()
                })
            }))
    }

    /// Stop only worker-owned transfers. A resumed or scheduled row belongs
    /// to a later attempt, and an active mux must finish publishing its file.
    pub(crate) fn pause_worker_transfers(&self) -> BdlResult<Vec<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let changed = queue
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    TaskStatus::Parsing | TaskStatus::Downloading | TaskStatus::MuxQueued
                )
            })
            .cloned()
            .map(|mut task| {
                task.status = TaskStatus::Paused;
                task
            })
            .collect::<Vec<_>>();
        let cancellations = self
            .queue
            .cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?;
        let saved = self.persist_task_batch(&mut queue, &changed, false);
        // The worker is already shutting down. Its futures must drain even if
        // storage itself is the cause of the shutdown.
        for task in &changed {
            if let Some(token) = cancellations.get(&task.id) {
                token.cancel();
            }
        }
        // A mux ignores cancellation until its receipt is durable. Signal a
        // multi-part attempt now so it stops before the following transfer.
        for (id, token) in cancellations.iter() {
            if queue.get_task(id).is_some_and(|task| {
                task.status == TaskStatus::Muxing && task.media_selection.post.is_some()
            }) {
                token.cancel();
            }
        }
        saved?;
        Ok(changed)
    }

    pub(crate) fn bulk_update_tasks(
        &self,
        task_ids: &[String],
        action: QueueAction,
    ) -> BdlResult<crate::queue_coordinator::QueueMutationResult> {
        let mut queue = self.queue.lock()?;
        let mut result = crate::queue_coordinator::QueueMutationResult::default();
        let mut seen = HashSet::new();
        let mut reservations = None;
        for id in task_ids.iter().filter(|id| seen.insert(*id)) {
            let change = (|| {
                let current = queue.get_task(id).ok_or_else(|| task_missing(id))?;
                action.validate(current.status)?;
                self.ensure_not_removing(id)?;
                let mut task = current.clone();
                task.scheduled_at = None;
                match action {
                    QueueAction::Pause => task.status = TaskStatus::Paused,
                    QueueAction::Cancel => task.status = TaskStatus::Cancelled,
                    QueueAction::Resume => {
                        task.status = TaskStatus::Waiting;
                        reset_interrupted_resources(&mut task.resources);
                    }
                    QueueAction::Retry(mode) => {
                        let paths = if let Some(paths) = &mut reservations {
                            paths
                        } else {
                            let removing = self
                                .queue
                                .removals
                                .lock()
                                .map_err(|_| state_poisoned("removals"))?;
                            reservations.insert(RetryReservations::new(&queue, &removing))
                        };
                        paths.restart(&mut task, mode)?;
                    }
                }
                Ok(task)
            })();
            match change {
                Ok(task) => result.updated.push(task),
                Err(error) => result.failed.push((id.clone(), error)),
            }
        }
        if result.updated.is_empty() {
            return Ok(result);
        }
        // Reserve access to the tokens before committing, signal only after
        // SQLite has accepted every valid row in this batch.
        let cancellations = if action.stops_attempt() {
            Some(
                self.queue
                    .cancellations
                    .lock()
                    .map_err(|_| state_poisoned("queue_cancellations"))?,
            )
        } else {
            None
        };
        self.persist_task_batch(
            &mut queue,
            &result.updated,
            matches!(action, QueueAction::Retry(_)),
        )?;
        if let Some(cancellations) = cancellations {
            for task in &result.updated {
                if let Some(token) = cancellations.get(&task.id) {
                    token.cancel();
                }
            }
        }
        self.notify_queue_changed();
        Ok(result)
    }

    pub fn cancel_running_task(&self, task_id: &str) -> BdlResult<bool> {
        let token = self
            .queue
            .cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .get(task_id)
            .cloned();
        if let Some(token) = token {
            token.cancel();
            return Ok(true);
        }

        Ok(false)
    }

    pub fn clear_task_cancel_token(&self, task_id: &str) -> BdlResult<()> {
        self.queue
            .cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .remove(task_id);
        Ok(())
    }

    pub fn retry_task(&self, task_id: &str) -> BdlResult<DownloadTask> {
        self.retry_task_with_mode(task_id, ManualRetry::ReuseUrls)
    }

    pub(crate) fn retry_task_with_mode(
        &self,
        task_id: &str,
        mode: ManualRetry,
    ) -> BdlResult<DownloadTask> {
        self.apply_queue_action(task_id, QueueAction::Retry(mode))
    }

    pub fn task_status(&self, task_id: &str) -> BdlResult<TaskStatus> {
        self.queue
            .lock()?
            .get_task(task_id)
            .map(|task| task.status)
            .ok_or_else(|| task_missing(task_id))
    }

    pub fn remove_task(&self, task_id: &str) -> BdlResult<bool> {
        self.remove_idle_task(task_id)
    }

    pub fn queue_overviews(&self) -> BdlResult<Vec<crate::queue_view::TaskOverview>> {
        let queue = self.queue.lock()?;
        Ok(queue
            .iter()
            .map(crate::queue_view::TaskOverview::from)
            .collect())
    }

    pub fn queue_snapshot(&self) -> BdlResult<Vec<DownloadTask>> {
        Ok(self.queue.lock()?.to_vec())
    }

    pub fn queue_snapshot_with_completion(&self) -> BdlResult<Vec<QueueTaskSnapshot>> {
        let tasks = self.queue.lock()?;
        let mut times: HashMap<_, _> = self
            .storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .completed_queue_times()?;
        Ok(tasks
            .iter()
            .map(|task| {
                let completed_at = if task.status == TaskStatus::Completed {
                    times.remove(&task.id)
                } else {
                    None
                };
                let mut view = QueueTaskSnapshot::from(task);
                view.completed_at = completed_at;
                view
            })
            .collect())
    }

    pub fn task_snapshot(&self, task_id: &str) -> BdlResult<DownloadTask> {
        self.queue
            .lock()?
            .get_task(task_id)
            .cloned()
            .ok_or_else(|| task_missing(task_id))
    }

    pub(crate) fn completed_task_snapshots(
        &self,
        ids: &HashSet<String>,
    ) -> BdlResult<Vec<DownloadTask>> {
        Ok(self
            .queue
            .lock()?
            .iter()
            .filter(|task| task.status == TaskStatus::Completed && ids.contains(&task.id))
            .cloned()
            .collect())
    }

    pub fn startup_recovery(&self) -> BdlResult<StartupRecoverySnapshot> {
        Ok(self
            .queue
            .recovery
            .lock()
            .map_err(|_| state_poisoned("startup_recovery"))?
            .clone())
    }

    pub fn clear_startup_recovery(&self) -> BdlResult<StartupRecoverySnapshot> {
        let mut startup_recovery = self
            .queue
            .recovery
            .lock()
            .map_err(|_| state_poisoned("startup_recovery"))?;
        startup_recovery.task_ids.clear();
        Ok(startup_recovery.clone())
    }
}
