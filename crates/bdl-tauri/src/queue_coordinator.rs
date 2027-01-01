//! Deterministic queue transition rules shared by startup recovery and commands.

use std::collections::{HashMap, HashSet};

use bdl_core::BdlResult;
use bdl_core::naming::{DuplicateNamingStrategy, ReservedPaths};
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

/// User actions are separate from worker-only phase transitions. Validate
/// against the row held under the queue lock, including for bulk and MCP.
#[derive(Clone, Copy, Debug)]
pub(crate) enum QueueAction {
    Pause,
    Cancel,
    Resume,
    Retry(ManualRetry),
}

impl TryFrom<TaskStatus> for QueueAction {
    type Error = bdl_core::BdlError;

    fn try_from(status: TaskStatus) -> BdlResult<Self> {
        match status {
            TaskStatus::Paused => Ok(Self::Pause),
            TaskStatus::Cancelled => Ok(Self::Cancel),
            TaskStatus::Waiting => Ok(Self::Resume),
            _ => Err(transition_blocked()),
        }
    }
}

impl QueueAction {
    pub(crate) fn validate(self, current: TaskStatus) -> BdlResult<()> {
        let allowed = match self {
            Self::Pause => current.can_pause(),
            Self::Cancel => current.can_cancel(),
            Self::Resume => current == TaskStatus::Paused,
            Self::Retry(ManualRetry::FailedOnly) => current == TaskStatus::Failed,
            Self::Retry(_) => current.is_terminal(),
        };
        if allowed {
            Ok(())
        } else {
            Err(transition_blocked())
        }
    }

    pub(crate) fn stops_attempt(self) -> bool {
        matches!(self, Self::Pause | Self::Cancel)
    }
}

fn transition_blocked() -> bdl_core::BdlError {
    bdl_core::BdlError::classified(
        bdl_core::public_error::ErrorCode::QueueTransitionBlocked,
        "任务当前状态不支持这项操作，请刷新队列后重试。",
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
    type Target = [DownloadTask];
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

    pub fn remove_ids(&mut self, ids: &HashSet<&str>) {
        self.tasks.retain(|task| !ids.contains(task.id.as_str()));
        self.ids.clear();
        self.first.clear();
        for (index, task) in self.tasks.iter().enumerate() {
            self.ids.insert(task.id.clone(), index);
            self.first
                .entry(task.logical_id().to_owned())
                .or_insert(index);
        }
    }

    pub fn reserved_paths(
        &self,
        removing: &HashSet<String>,
        include_completed: bool,
    ) -> ReservedPaths {
        self.tasks
            .iter()
            .filter(|task| {
                include_completed
                    || task.status != TaskStatus::Completed
                    || removing.contains(&task.id)
            })
            .filter(|task| {
                task.media_selection.deferred.is_none() || task.media_selection.post.is_some()
            })
            .flat_map(DownloadTask::file_paths)
            .collect()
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
    existing: &TaskQueue,
) -> BdlResult<Vec<DownloadTask>> {
    let mut used_ids = tasks
        .iter()
        .map(|task| task.id.clone())
        .collect::<HashSet<_>>();
    let mut prepared = Vec::with_capacity(tasks.len());
    for task in tasks {
        if !existing.first.contains_key(&task.id) {
            prepared.push(task);
            continue;
        }
        let mut copy_index = 1;
        loop {
            let copy_id = format!("{}:copy:{copy_index}", task.logical_id());
            if existing.get_task(&copy_id).is_none() && used_ids.insert(copy_id) {
                break;
            }
            copy_index += 1;
        }
        prepared.push(task.with_copy_id(copy_index)?);
    }
    Ok(prepared)
}

/// A requested copy reserves completed names too. Other tasks in a mixed
/// submission keep their naming policy. Both sets see all new reservations.
pub(crate) fn reserve_queued_paths(
    tasks: Vec<DownloadTask>,
    queue: &TaskQueue,
    removing: &HashSet<String>,
    strategy: DuplicateNamingStrategy,
) -> BdlResult<Vec<DownloadTask>> {
    let mut active = queue.reserved_paths(removing, false);
    let mut all = tasks
        .iter()
        .any(|task| task.media_selection.deferred.is_none() && task.is_copy())
        .then(|| queue.reserved_paths(removing, true));
    let mut prepared = Vec::with_capacity(tasks.len());
    for task in tasks {
        if task.media_selection.deferred.is_some() {
            prepared.push(task);
            continue;
        }
        let (reserved, other, naming) = match all.as_mut() {
            Some(all) if task.is_copy() => (
                all,
                Some(&mut active),
                DuplicateNamingStrategy::AppendSuffix,
            ),
            other => (&mut active, other, strategy),
        };
        if let Some(task) = bdl_core::workflow::reserve_task_paths(task, reserved, naming)? {
            if let Some(other) = other {
                other.extend(task.file_paths());
            }
            prepared.push(task);
        }
    }
    Ok(prepared)
}

pub(crate) fn prepare_startup_recovery(
    queue: &mut [DownloadTask],
    auto_recovery_enabled: bool,
    persist: impl FnOnce(&[DownloadTask], &[DownloadTask]) -> BdlResult<()>,
) -> BdlResult<StartupRecoverySnapshot> {
    let mut task_ids = Vec::new();
    let mut before = Vec::new();
    let mut after = Vec::new();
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
        let original = task.clone();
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
        if original != *task {
            before.push(original);
            after.push(task.clone());
        }
    }
    if !after.is_empty() {
        persist(&before, &after)?;
    }
    Ok(StartupRecoverySnapshot {
        task_ids,
        auto_recovery_enabled,
    })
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum ManualRetry {
    FailedOnly,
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

fn prepare_redownload(part: &mut DownloadTask) -> BdlResult<()> {
    use bdl_core::error::IoResultExt;

    // The receipt only owns files produced last time. A skipped ASS may now
    // be produced, but an existing file at that path belongs to someone else.
    let planned = part
        .media_selection
        .workflow
        .as_ref()
        .filter(|workflow| {
            workflow.has_media_output()
                && workflow.danmaku.enabled
                && workflow.danmaku.save
                && workflow.danmaku.format == "ass"
        })
        .map(|workflow| {
            bdl_core::planner::workflow_artifacts(workflow, &part.resources, &part.output_path)
        });
    let outputs = planned.iter().flatten().map(|a| a.path.clone());
    for path in part
        .resource_paths()
        .chain(outputs)
        .filter(|path| !part.retains_path(path))
    {
        if path.try_exists().path_context("check_retry_input", &path)? {
            return Err(bdl_core::BdlError::classified(
                bdl_core::public_error::ErrorCode::QueueTransitionBlocked,
                "下载路径已有其他文件，请先移走该文件或创建新任务。",
            ));
        }
    }
    if let Some(artifacts) = planned {
        part.media_selection.artifacts = artifacts;
    }
    Ok(())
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
        if task.status == TaskStatus::Completed {
            if let Some(post) = &mut task.media_selection.post {
                for part in post.finished.iter_mut().chain(&mut post.replay) {
                    prepare_redownload(part)?;
                }
            }
            prepare_redownload(task)?;
        }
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
