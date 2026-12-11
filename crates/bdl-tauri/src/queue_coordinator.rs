//! Deterministic queue transition rules shared by startup recovery and commands.

use std::collections::{HashMap, HashSet};

use bdl_core::BdlResult;
use bdl_core::naming::{
    DuplicateNamingStrategy, ReservedPaths, resolve_duplicate_path_with_stem_limit,
    unique_path_with_stem_limit,
};
use bdl_core::queue::{
    DownloadResource, DownloadResourceIntent, DownloadTask, ResourceStatus, TaskStatus,
};
use serde::Serialize;

#[derive(Default)]
pub(crate) struct QueueMutationResult {
    pub updated: Vec<DownloadTask>,
    pub failed: Vec<(String, bdl_core::BdlError)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateTaskMatch {
    pub proposed_task_id: String,
    pub title: String,
    pub existing_task_id: String,
    pub existing_status: TaskStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateTaskEnqueueResult {
    pub inserted: Vec<DownloadTask>,
    pub duplicates: Vec<DuplicateTaskMatch>,
    pub requires_confirmation: bool,
    pub skipped_existing: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StartupRecoverySnapshot {
    pub task_ids: Vec<String>,
    pub auto_recovery_enabled: bool,
}

pub(crate) fn validate_restart(current: TaskStatus, retry: bool) -> BdlResult<()> {
    if (retry && current.is_terminal()) || (!retry && current == TaskStatus::Paused) {
        return Ok(());
    }
    Err(bdl_core::BdlError::classified(
        bdl_core::public_error::ErrorCode::QueueTransitionBlocked,
        "任务状态已变化，无法继续或重试。",
    ))
}

pub(crate) fn ignores_status_transition(current: TaskStatus, next: TaskStatus) -> bool {
    matches!(
        (current, next),
        (
            TaskStatus::Muxing | TaskStatus::Completed,
            TaskStatus::Paused | TaskStatus::Cancelled
        ) | (
            TaskStatus::Paused | TaskStatus::Cancelled,
            TaskStatus::MuxQueued | TaskStatus::Muxing
        )
    )
}

/// Index both the exact task and the first copy of each logical download.
/// Structural changes go through append or rebuild, under the queue lock.
#[derive(Default)]
pub(crate) struct TaskQueue {
    tasks: Vec<DownloadTask>,
    ids: HashMap<String, usize>,
    first: HashMap<String, usize>,
}

impl std::ops::Deref for TaskQueue {
    type Target = Vec<DownloadTask>;
    fn deref(&self) -> &Self::Target {
        &self.tasks
    }
}

impl From<Vec<DownloadTask>> for TaskQueue {
    fn from(tasks: Vec<DownloadTask>) -> Self {
        let mut queue = Self::default();
        queue.append(tasks);
        queue
    }
}

impl TaskQueue {
    pub fn append(&mut self, tasks: impl IntoIterator<Item = DownloadTask>) {
        for task in tasks {
            if self.ids.contains_key(&task.id) {
                continue;
            }
            let index = self.tasks.len();
            self.ids.insert(task.id.clone(), index);
            self.first
                .entry(task.logical_id().to_owned())
                .or_insert(index);
            self.tasks.push(task);
        }
    }

    pub fn get_task(&self, id: &str) -> Option<&DownloadTask> {
        self.ids.get(id).map(|&i| &self.tasks[i])
    }

    pub fn get_task_mut(&mut self, id: &str) -> Option<&mut DownloadTask> {
        self.ids.get(id).map(|&i| &mut self.tasks[i])
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, DownloadTask> {
        self.tasks.iter_mut()
    }

    pub fn new_tasks(&self, tasks: Vec<DownloadTask>) -> Vec<DownloadTask> {
        let mut incoming = HashSet::new();
        tasks
            .into_iter()
            .filter(|t| !self.ids.contains_key(&t.id) && incoming.insert(t.id.clone()))
            .collect()
    }

    pub fn duplicates(&self, planned: &[DownloadTask]) -> Vec<DuplicateTaskMatch> {
        planned
            .iter()
            .filter_map(|candidate| {
                let task = &self.tasks[*self.first.get(&candidate.id)?];
                Some(DuplicateTaskMatch {
                    proposed_task_id: candidate.id.clone(),
                    title: candidate.title.clone(),
                    existing_task_id: task.id.clone(),
                    existing_status: task.status,
                })
            })
            .collect()
    }
}

pub(crate) fn prepare_duplicate_copies(
    tasks: Vec<DownloadTask>,
    existing: &[DownloadTask],
) -> BdlResult<Vec<DownloadTask>> {
    let mut used_ids = existing
        .iter()
        .map(|task| task.id.clone())
        .chain(tasks.iter().map(|task| task.id.clone()))
        .collect::<HashSet<_>>();
    let mut reserved_paths = existing
        .iter()
        .flat_map(DownloadTask::file_paths)
        .collect::<ReservedPaths>();
    let mut prepared = Vec::with_capacity(tasks.len());
    for task in tasks {
        if !existing
            .iter()
            .any(|candidate| candidate.logical_id() == task.id)
        {
            if task.media_selection.deferred.is_none() {
                reserved_paths.insert(task.output_path.clone());
            }
            prepared.push(task);
            continue;
        }
        let mut copy_index = 1;
        while !used_ids.insert(format!("{}:copy:{copy_index}", task.logical_id())) {
            copy_index += 1;
        }
        if task.media_selection.deferred.is_some() {
            let mut copy = task;
            copy.id = format!("{}:copy:{copy_index}", copy.logical_id());
            prepared.push(copy);
            continue;
        }
        let output_path = unique_path_with_stem_limit(
            task.output_path.clone(),
            &mut reserved_paths,
            task.file_stem_byte_limit()?,
        );
        prepared.push(task.into_duplicate_copy(copy_index, output_path)?);
    }
    Ok(prepared)
}

/// A separate planning call must not reuse an unfinished task's files. As with
/// collisions within one plan, suffix live reservations even in overwrite mode;
/// completed outputs remain subject to the planner's selected naming policy.
pub(crate) fn reserve_queued_paths(
    tasks: Vec<DownloadTask>,
    existing: &[DownloadTask],
    strategy: DuplicateNamingStrategy,
) -> BdlResult<Vec<DownloadTask>> {
    let mut reserved = existing
        .iter()
        .filter(|task| task.status != TaskStatus::Completed)
        .flat_map(DownloadTask::file_paths)
        .collect::<ReservedPaths>();
    let mut prepared = Vec::with_capacity(tasks.len());
    for task in tasks {
        if task.media_selection.deferred.is_some() {
            prepared.push(task);
            continue;
        }
        if task.media_selection.workflow.is_some() {
            if let Some(task) =
                bdl_core::workflow::reserve_task_paths(task, &mut reserved, strategy)?
            {
                prepared.push(task);
            }
            continue;
        }
        let path = if reserved.contains(&task.output_path) {
            Some(unique_path_with_stem_limit(
                task.output_path.clone(),
                &mut reserved,
                task.file_stem_byte_limit()?,
            ))
        } else {
            // Recheck disk under the enqueue lock: an earlier download may have
            // completed since the planner inspected its destination.
            resolve_duplicate_path_with_stem_limit(
                task.output_path.clone(),
                &mut reserved,
                strategy,
                task.file_stem_byte_limit()?,
            )
        };
        if let Some(path) = path {
            prepared.push(if path == task.output_path {
                task
            } else {
                task.with_output_path(path)?
            });
        }
    }
    Ok(prepared)
}

pub(crate) fn prepare_startup_recovery(
    queue: &mut [DownloadTask],
    auto_recovery_enabled: bool,
) -> StartupRecoverySnapshot {
    let mut task_ids = Vec::new();
    for task in queue {
        if task.status == TaskStatus::Waiting && task.scheduled_at.is_some() {
            continue;
        }
        if !matches!(
            task.status,
            TaskStatus::Waiting
                | TaskStatus::Parsing
                | TaskStatus::Downloading
                | TaskStatus::MuxQueued
                | TaskStatus::Muxing
        ) {
            continue;
        }
        task_ids.push(task.id.clone());
        task.status = if auto_recovery_enabled {
            TaskStatus::Waiting
        } else {
            TaskStatus::Paused
        };
        reset_interrupted_resources(&mut task.resources);
        if task.can_resolve_media_urls() {
            // Refresh at the next pickup, keeping the partial files and the selected tracks.
            clear_media_urls(
                task.resources
                    .iter_mut()
                    .filter(|resource| resource.status != ResourceStatus::Completed),
            );
        }
    }
    StartupRecoverySnapshot {
        task_ids,
        auto_recovery_enabled,
    }
}

pub(crate) fn reset_interrupted_resources(resources: &mut [DownloadResource]) {
    for resource in resources {
        if matches!(
            resource.status,
            ResourceStatus::Downloading | ResourceStatus::Paused
        ) {
            resource.status = ResourceStatus::Pending;
        }
    }
}

pub(crate) fn clear_media_urls<'a>(resources: impl IntoIterator<Item = &'a mut DownloadResource>) {
    for resource in resources.into_iter().filter(|resource| {
        matches!(
            resource.intent,
            DownloadResourceIntent::Video | DownloadResourceIntent::Audio
        )
    }) {
        resource.current_urls.clear();
        resource.headers.clear();
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ManualRetry {
    ReuseUrls,
    RefreshUrls,
}

// A completed task relinquished its paths. Reclaim them as one set before
// replay, including the finished parts that reset_task_for_retry will move.
pub(crate) struct RetryReservations {
    active: ReservedPaths,
    stopped: ReservedPaths,
}

fn retry_paths(task: &DownloadTask) -> impl Iterator<Item = std::path::PathBuf> + '_ {
    task.file_paths()
        .into_iter()
        .chain(task.file_parts().flat_map(|part| {
            part.resources
                .iter()
                .map(|resource| resource.temp_path.clone())
        }))
}

impl RetryReservations {
    pub(crate) fn new(queue: &[DownloadTask], removing: &HashSet<String>) -> Self {
        let mut active = ReservedPaths::new();
        let mut stopped = ReservedPaths::new();
        for task in queue {
            if !task.status.is_terminal() || removing.contains(&task.id) {
                active.extend(retry_paths(task));
            } else if task.status != TaskStatus::Completed {
                stopped.extend(retry_paths(task));
            }
        }
        Self { active, stopped }
    }

    pub(crate) fn restart(&mut self, task: &mut DownloadTask, mode: ManualRetry) -> BdlResult<()> {
        let paths: Vec<_> = retry_paths(task).collect();
        if paths.iter().any(|path| {
            self.active.contains(path)
                || (task.status == TaskStatus::Completed && self.stopped.contains(path))
        }) {
            return Err(bdl_core::BdlError::classified(
                bdl_core::public_error::ErrorCode::QueueTransitionBlocked,
                "其他任务正在使用相同的下载路径，请在任务完成后重试。",
            ));
        }
        self.active.extend(paths);
        reset_task_for_retry(task);
        if matches!(mode, ManualRetry::RefreshUrls) && task.can_resolve_media_urls() {
            clear_media_urls(
                task.resources
                    .iter_mut()
                    .filter(|r| r.status != ResourceStatus::Completed),
            );
        }
        Ok(())
    }
}

pub(crate) fn reset_task_for_retry(task: &mut DownloadTask) {
    let redownload_all = task.status == TaskStatus::Completed;
    if redownload_all && let Some(mut post) = task.media_selection.post.take() {
        let speed_limit = task.speed_limit_bytes_per_second;
        let remaining = std::mem::take(&mut post.finished);
        post.replay.extend(
            remaining
                .into_iter()
                .chain(std::iter::once(task.clone()))
                .map(|mut part| {
                    reset_resources_for_retry(&mut part, true);
                    clear_media_urls(&mut part.resources);
                    part
                }),
        );
        post.total = post.replay.len();
        let mut first = post
            .replay
            .pop_front()
            .expect("completed post has an output");
        first.speed_limit_bytes_per_second = speed_limit;
        first.media_selection.post = Some(post);
        *task = first;
        return;
    }
    reset_resources_for_retry(task, redownload_all);
}

fn reset_resources_for_retry(task: &mut DownloadTask, redownload_all: bool) {
    task.status = TaskStatus::Waiting;
    task.scheduled_at = None;
    if redownload_all {
        task.media_selection.outputs_verified = false;
        // A new transfer must export again. Retain ownership receipts for cleanup.
        if let Some(bdl_core::queue::DownloadExportTarget::DocumentTree { document_uri, .. }) =
            &mut task.export_target
        {
            *document_uri = None;
        }
        for artifact in &mut task.media_selection.artifacts {
            artifact.document_uri = None;
        }
    }
    for resource in &mut task.resources {
        if redownload_all || resource.status != ResourceStatus::Completed {
            resource.status = ResourceStatus::Pending;
        }
    }
}
