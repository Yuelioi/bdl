//! Queue commits always hold the queue lock before the storage lock.
//! Publish to memory and advance the revision only after SQLite commits.
use super::{AppState, state_poisoned, task_missing};
use crate::queue_coordinator::TaskQueue;
use bdl_core::BdlResult;
use bdl_core::queue::{DownloadTask, QueueLogEntry, TaskStatus};
use std::sync::atomic::Ordering;

impl AppState {
    pub(super) fn update_task(
        &self,
        id: &str,
        edit: impl FnOnce(&mut DownloadTask) -> BdlResult<()>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue.lock()?;
        let current = queue.get_task_mut(id).ok_or_else(|| task_missing(id))?;
        let mut task = current.clone();
        edit(&mut task)?;
        self.persist_task_update(current, task)
    }

    pub(super) fn persist_task_update(
        &self,
        current: &mut DownloadTask,
        next: DownloadTask,
    ) -> BdlResult<DownloadTask> {
        self.persist_task_outcome(current, next, None)
    }

    pub(super) fn persist_task_outcome(
        &self,
        current: &mut DownloadTask,
        next: DownloadTask,
        failure: Option<&QueueLogEntry>,
    ) -> BdlResult<DownloadTask> {
        debug_assert_eq!(current.id, next.id);
        if *current == next {
            return Ok(next);
        }
        let before = std::slice::from_ref(current);
        let after = std::slice::from_ref(&next);
        let mut storage = self.storage.lock().map_err(|_| state_poisoned("storage"))?;
        if let Some(failure) = failure {
            storage.apply_queue_failure(before, after, failure)?;
        } else if next.status == TaskStatus::Completed && current.status != TaskStatus::Completed {
            storage.apply_queue_completion(before, after, &next)?;
        } else {
            storage.apply_queue_changes(before, after)?;
        }
        current.clone_from(&next);
        self.queue.revision.fetch_add(1, Ordering::Release);
        Ok(next)
    }

    /// Sparse updates preserve queue order. Only the affected before-images
    /// participate in SQLite's diff, in the same order as their replacements.
    pub(crate) fn persist_task_batch(
        &self,
        queue: &mut TaskQueue,
        changes: &[DownloadTask],
        manual_retry: bool,
    ) -> BdlResult<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let previous = changes
            .iter()
            .map(|row| {
                queue
                    .get_task(&row.id)
                    .cloned()
                    .ok_or_else(|| task_missing(&row.id))
            })
            .collect::<BdlResult<Vec<_>>>()?;
        if !manual_retry && previous == changes {
            return Ok(());
        }
        if manual_retry {
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .apply_manual_retry(&previous, changes, changes)?;
        } else {
            self.persist_queue(&previous, changes)?;
        }
        for task in changes {
            queue
                .get_task_mut(&task.id)
                .expect("queue lock held")
                .clone_from(task);
        }
        self.queue.revision.fetch_add(1, Ordering::Release);
        Ok(())
    }

    pub(crate) fn persist_task_removals(
        &self,
        queue: &mut TaskQueue,
        ids: &[String],
    ) -> BdlResult<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .remove_queue_rows(ids)?;
        self.invalidate_task_previews(ids);
        queue.remove_ids(&ids.iter().map(String::as_str).collect());
        self.queue.revision.fetch_add(1, Ordering::Release);
        self.notify_queue_changed();
        Ok(())
    }

    pub(crate) fn persist_queue(
        &self,
        previous: &[DownloadTask],
        next: &[DownloadTask],
    ) -> BdlResult<()> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .apply_queue_changes(previous, next)
    }
}
