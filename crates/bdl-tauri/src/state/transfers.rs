//! Worker-owned phases, expiring media addresses and export receipts.
use super::{AppState, source_kind_name, state_poisoned, task_missing};
use crate::queue_coordinator::{clear_media_urls, reset_task_for_retry};
use bdl_core::fetcher::FetchCancelToken;
use bdl_core::input::{ClassifiedInput, classify_input};
use bdl_core::model::{MediaKind, MediaStream, NormalizedPart, NormalizedSourceTree};
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::public_error::ErrorCode;
use bdl_core::queue::{
    DownloadResourceIntent, DownloadTask, DownloadTaskMediaSelection, DownloadTaskRefreshInput,
    DownloadTaskRefreshIntent, PostDownload, QueueLogEntry, ResourceStatus, TaskStatus,
};
use bdl_core::{BdlError, BdlResult};
use std::sync::atomic::Ordering;

impl AppState {
    pub fn update_resource_status(
        &self,
        task_id: &str,
        resource_id: &str,
        status: ResourceStatus,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue.lock()?;
        let current = queue
            .get_task_mut(task_id)
            .ok_or_else(|| task_missing(task_id))?;
        let mut task = current.clone();
        let resource = task
            .resources
            .iter_mut()
            .find(|resource| resource.id == resource_id)
            .ok_or_else(|| {
                BdlError::classified(
                    ErrorCode::MediaInputMissing,
                    format!("资源 `{resource_id}` 不存在。"),
                )
            })?;

        // Pause, cancel and immediate resume may race a fetch result. Resolve
        // the interrupted resource against the queue under this same lock.
        resource.status = match (current.status, status) {
            (TaskStatus::Waiting, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Pending
            }
            (TaskStatus::Paused, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Paused
            }
            (TaskStatus::Cancelled, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Cancelled
            }
            _ => status,
        };
        self.persist_task_update(current, task)
    }

    pub(crate) fn reserve_url_refresh(
        &self,
        task_id: &str,
        cancel: &FetchCancelToken,
        limit: u8,
    ) -> BdlResult<Option<u8>> {
        let queue = self.queue.lock()?;
        if cancel.is_cancelled()
            || !queue.get_task(task_id).is_some_and(|task| {
                task.status == TaskStatus::Downloading
                    && task.can_resolve_media_urls()
                    && task.resources.iter().any(|resource| {
                        resource.status == ResourceStatus::Failed
                            && matches!(
                                resource.intent,
                                DownloadResourceIntent::Video | DownloadResourceIntent::Audio
                            )
                    })
            })
        {
            return Ok(None);
        }
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .reserve_url_refresh(task_id, limit)
    }

    pub(crate) fn finish_task_attempt(
        &self,
        task_id: &str,
        next: TaskStatus,
        cancel_token: &FetchCancelToken,
        failure: Option<&QueueLogEntry>,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let Some(current) = queue.get_task_mut(task_id) else {
            return Ok(None);
        };
        // Check and transition under the same lock as pause/cancel. A late
        // completion must also leave an explicitly resumed/scheduled task alone.
        let can_finish = match (current.status, next) {
            (TaskStatus::Downloading, TaskStatus::Waiting | TaskStatus::Failed)
            | (TaskStatus::Parsing | TaskStatus::MuxQueued, TaskStatus::Failed) => {
                !cancel_token.is_cancelled()
            }
            (TaskStatus::Muxing, TaskStatus::Failed) => true,
            _ => false,
        };
        if !can_finish {
            return Ok(None);
        }
        let mut task = current.clone();
        if next == TaskStatus::Waiting {
            reset_task_for_retry(&mut task);
        } else {
            task.status = next;
        }
        self.persist_task_outcome(current, task, failure).map(Some)
    }

    pub(crate) async fn refresh_task_media_urls(
        &self,
        task_id: &str,
        cooldown: crate::parse_pacing::CooldownBehavior,
    ) -> BdlResult<DownloadTask> {
        let task = self.task_snapshot(task_id)?;
        let account_revision = self.account_revision();
        let needs_audio = task.resources.iter().any(|resource| {
            resource.intent == DownloadResourceIntent::Audio
                && resource.status != ResourceStatus::Completed
        });
        if needs_audio && task.media_selection.audio_codec.is_none() {
            return Err(BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                "此旧任务未记录音频编码，无法刷新下载地址，请重新创建任务。",
            ));
        }
        let refresh_ids = task_media_refresh_ids(&task)?;
        let refreshed = self
            .resolve_media_input_with_streams(refresh_ids.input, Some(refresh_ids.cid), cooldown)
            .await?;
        let part = find_part_by_cid(&refreshed, refresh_ids.cid).ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueSelectionChanged,
                format!(
                    "刷新下载地址失败：视频解析结果缺少 CID `{}`。",
                    refresh_ids.cid
                ),
            )
        })?;
        let needs_video = task.resources.iter().any(|resource| {
            resource.intent == DownloadResourceIntent::Video
                && resource.status != ResourceStatus::Completed
        });
        let video = if needs_video {
            Some(
                task.media_selection
                    .stream_for_refresh(part, MediaKind::Video)
                    .ok_or_else(|| {
                        BdlError::classified(
                            ErrorCode::DownloadNoTracks,
                            format!("刷新下载地址失败：`{}` 缺少视频流。", part.title),
                        )
                    })?,
            )
        } else {
            None
        };
        let audio = if needs_audio {
            Some(
                task.media_selection
                    .stream_for_refresh(part, MediaKind::Audio)
                    .ok_or_else(|| {
                        BdlError::classified(
                            ErrorCode::DownloadNoTracks,
                            format!("刷新下载地址失败：`{}` 缺少音频流。", part.title),
                        )
                    })?,
            )
        } else {
            None
        };

        self.check_account_revision(account_revision)?;
        self.replace_task_media_urls(&task, video, audio)
    }

    pub(crate) fn commit_queued_download(
        &self,
        queued: &DownloadTask,
        planned: Option<DownloadTask>,
        strategy: DuplicateNamingStrategy,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let Some(current) = queue.get_task(&queued.id) else {
            return Ok(None);
        };
        if token.is_cancelled()
            || current.status != TaskStatus::Parsing
            || current.media_selection.deferred != queued.media_selection.deferred
        {
            return Ok(None);
        }
        let blocked = self.queue.cleanup_active.load(Ordering::SeqCst);
        let next = if blocked {
            let mut task = current.clone();
            task.status = TaskStatus::Waiting;
            task
        } else {
            let resolved = match planned {
                Some(planned) => {
                    // The current deferred part has no files yet. Its finished
                    // siblings still reserve their paths, as do pending removals.
                    let is_copy = queued.is_copy();
                    let mut reserved = queue.reserved_paths(
                        &*self
                            .queue
                            .removals
                            .lock()
                            .map_err(|_| state_poisoned("removals"))?,
                        is_copy,
                    );
                    let mut planned = bind_planned_task(current, planned)?;
                    planned.status = TaskStatus::Downloading;
                    planned.speed_limit_bytes_per_second = current.speed_limit_bytes_per_second;
                    let naming = if is_copy {
                        DuplicateNamingStrategy::AppendSuffix
                    } else {
                        strategy
                    };
                    bdl_core::workflow::reserve_task_paths(planned, &mut reserved, naming)?
                }
                None => None,
            };
            if let Some(mut task) = resolved {
                task.media_selection
                    .post
                    .clone_from(&current.media_selection.post);
                task
            } else {
                let mut task = current.clone();
                advance_post(&mut task, false);
                task
            }
        };
        let current = queue.get_task_mut(&queued.id).expect("queue lock held");
        let updated = self.persist_task_update(current, next)?;
        if blocked {
            self.notify_queue_changed();
        }
        Ok(Some(updated))
    }

    pub(crate) fn stage_post_parts(
        &self,
        queued: &DownloadTask,
        parts: Vec<bdl_core::planner::DeferredDownload>,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let Some(current) = queue.get_task_mut(&queued.id) else {
            return Ok(None);
        };
        if token.is_cancelled()
            || current.status != TaskStatus::Parsing
            || current.media_selection.deferred != queued.media_selection.deferred
        {
            return Ok(None);
        }
        let total = parts.len();
        let mut pending = std::collections::VecDeque::from(parts);
        let first = pending.pop_front().ok_or_else(|| {
            BdlError::classified(ErrorCode::DownloadNoTracks, "该投稿没有可下载的视频。")
        })?;
        let mut task = current.clone();
        task.media_selection.deferred = Some(Box::new(first));
        task.media_selection.post = Some(Box::new(PostDownload {
            pending,
            replay: Default::default(),
            finished: Vec::new(),
            total,
        }));
        self.persist_task_update(current, task).map(Some)
    }

    pub(crate) fn complete_download_part(
        &self,
        task_id: &str,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let Some(current) = queue.get_task_mut(task_id) else {
            return Ok(None);
        };
        if current.status != TaskStatus::Muxing
            && (current.status != TaskStatus::Downloading || token.is_cancelled())
        {
            return Ok(None);
        }
        let mut task = current.clone();
        advance_post(&mut task, true);
        // Once a mux has started it must publish its receipt. A stop request
        // still ends this attempt, so never leave the next part running.
        if token.is_cancelled()
            && matches!(task.status, TaskStatus::Parsing | TaskStatus::Downloading)
        {
            task.status = TaskStatus::Paused;
        }
        self.persist_task_update(current, task).map(Some)
    }

    pub(crate) fn transition_post_processing(
        &self,
        task_id: &str,
        expected: TaskStatus,
        next: TaskStatus,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock()?;
        let Some(current) = queue.get_task_mut(task_id) else {
            return Ok(None);
        };
        if current.status != expected || token.is_cancelled() {
            return Ok(None);
        }
        let mut task = current.clone();
        task.status = next;
        self.persist_task_update(current, task).map(Some)
    }

    pub(super) fn replace_task_media_urls(
        &self,
        expected: &DownloadTask,
        video: Option<&MediaStream>,
        audio: Option<&MediaStream>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue.lock()?;
        let current = queue
            .get_task_mut(&expected.id)
            .ok_or_else(|| BdlError::classified(ErrorCode::QueueTaskMissing, "任务不存在。"))?;
        // A response belongs to the attempt and part it was requested for.
        if current != expected {
            return Err(BdlError::classified(
                ErrorCode::QueueTransitionBlocked,
                "任务已变化，已停止刷新下载地址。",
            ));
        }
        let mut task = current.clone();
        for resource in &mut task.resources {
            let stream = match resource.intent {
                DownloadResourceIntent::Video => video,
                DownloadResourceIntent::Audio => audio,
                DownloadResourceIntent::Cover
                | DownloadResourceIntent::Subtitle
                | DownloadResourceIntent::Danmaku
                | DownloadResourceIntent::Nfo => None,
            };

            if let Some(stream) = stream {
                resource.current_urls.clone_from(&stream.urls);
                resource.headers.clone_from(&stream.headers);
            }
        }

        if let Some(audio) = audio {
            task.media_selection.audio_bandwidth = audio.bandwidth;
        }
        self.persist_task_update(current, task)
    }

    pub fn update_task_export_target(
        &self,
        task_id: &str,
        export_target: Option<bdl_core::queue::DownloadExportTarget>,
    ) -> BdlResult<DownloadTask> {
        self.update_task(task_id, |task| {
            task.export_target = export_target;
            Ok(())
        })
    }

    pub fn update_task_file_exports(
        &self,
        task_id: &str,
        export_target: Option<bdl_core::queue::DownloadExportTarget>,
        artifacts: Vec<bdl_core::workflow::DownloadArtifact>,
        owned_document_uris: Vec<String>,
        preserved_document_uris: Vec<String>,
    ) -> BdlResult<DownloadTask> {
        self.update_task(task_id, |task| {
            task.export_target = export_target;
            task.media_selection.artifacts = artifacts;
            task.media_selection.owned_document_uris = owned_document_uris;
            task.media_selection.preserved_document_uris = preserved_document_uris;
            Ok(())
        })
    }

    pub fn verify_task_outputs(
        &self,
        task_id: &str,
        skipped: &[std::path::PathBuf],
    ) -> BdlResult<DownloadTask> {
        self.update_task(task_id, |task| {
            task.media_selection
                .artifacts
                .retain(|artifact| !skipped.contains(&artifact.path));
            task.media_selection.outputs_verified = true;
            Ok(())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TaskMediaRefreshIds {
    pub(super) input: ClassifiedInput,
    pub(super) cid: u64,
}

fn bind_planned_task(current: &DownloadTask, mut planned: DownloadTask) -> BdlResult<DownloadTask> {
    let changed = || BdlError::classified(ErrorCode::QueueSelectionChanged, "下载任务选择已改变。");
    let frozen = current
        .media_selection
        .deferred
        .as_ref()
        .ok_or_else(changed)?;
    if current.source_id != planned.source_id || !frozen.matches_plan(&planned)? {
        return Err(changed());
    }
    if let Some(post) = &current.media_selection.post {
        let part_number = post
            .total
            .checked_sub(post.pending.len())
            .filter(|number| *number > 0)
            .ok_or_else(changed)?;
        let prefix = format!("{}:p:{part_number}", current.id);
        planned = planned.with_task_id(current.id.clone(), &prefix)?;
        planned.title.clone_from(&current.title);
    } else if planned.id != current.id {
        planned = planned.with_task_id(current.id.clone(), &current.id)?;
    }
    Ok(planned)
}

fn advance_post(task: &mut DownloadTask, completed: bool) {
    let Some(mut post) = task.media_selection.post.take() else {
        task.status = if completed {
            TaskStatus::Completed
        } else {
            TaskStatus::Cancelled
        };
        return;
    };
    if !post.pending.is_empty() || !post.replay.is_empty() {
        if completed {
            let mut finished = task.clone();
            finished.status = TaskStatus::Completed;
            clear_media_urls(&mut finished.resources);
            post.finished.push(finished);
        }
        if let Some(mut next) = post.replay.pop_front() {
            next.status = TaskStatus::Downloading;
            next.speed_limit_bytes_per_second = task.speed_limit_bytes_per_second;
            *task = next;
        } else if let Some(next) = post.pending.pop_front() {
            task.status = TaskStatus::Parsing;
            task.resources.clear();
            task.output_path.clear();
            task.export_target = None;
            task.refresh_intent = None;
            task.media_selection = DownloadTaskMediaSelection {
                workflow: next.options.workflow.clone(),
                deferred: Some(Box::new(next)),
                ..Default::default()
            };
        }
        task.media_selection.post = Some(post);
        return;
    }
    task.status = if completed {
        TaskStatus::Completed
    } else if let Some(mut last) = post.finished.pop() {
        last.speed_limit_bytes_per_second = task.speed_limit_bytes_per_second;
        *task = last;
        TaskStatus::Completed
    } else {
        TaskStatus::Cancelled
    };
    if post.total > 1 || task.status == TaskStatus::Cancelled {
        task.media_selection.post = Some(post);
    }
}

pub(super) fn task_media_refresh_ids(task: &DownloadTask) -> BdlResult<TaskMediaRefreshIds> {
    if let Some(refresh_intent) = &task.refresh_intent {
        return Ok(task_media_refresh_ids_from_intent(refresh_intent));
    }

    legacy_task_media_refresh_ids(task)
}

fn task_media_refresh_ids_from_intent(
    refresh_intent: &DownloadTaskRefreshIntent,
) -> TaskMediaRefreshIds {
    let input = match &refresh_intent.input {
        DownloadTaskRefreshInput::VideoBvid { bvid } => ClassifiedInput::VideoBvid(bvid.clone()),
        DownloadTaskRefreshInput::VideoAid { aid } => ClassifiedInput::VideoAid(*aid),
        DownloadTaskRefreshInput::BangumiEpisode { ep_id } => ClassifiedInput::Bangumi {
            raw_url: format!("https://www.bilibili.com/bangumi/play/ep{ep_id}"),
        },
        DownloadTaskRefreshInput::CheeseEpisode { ep_id } => ClassifiedInput::Cheese {
            raw_url: format!("https://www.bilibili.com/cheese/play/ep{ep_id}"),
        },
    };

    TaskMediaRefreshIds {
        input,
        cid: refresh_intent.cid,
    }
}

fn legacy_task_media_refresh_ids(task: &DownloadTask) -> BdlResult<TaskMediaRefreshIds> {
    let part_segment = task
        .id
        .split_once(":part:")
        .map(|(_, part_segment)| part_segment)
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少可刷新媒体标识。", task.title),
            )
        })?;

    if let Some(ids) = episode_task_media_refresh_ids(part_segment, "bangumi")? {
        return Ok(ids);
    }

    if let Some(ids) = episode_task_media_refresh_ids(part_segment, "cheese")? {
        return Ok(ids);
    }

    let mut parts = part_segment.split(':');
    let video_key = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少视频 ID，无法刷新下载地址。", task.title),
            )
        })?;
    let cid = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少 CID，无法刷新下载地址。", task.title),
            )
        })?;
    let input = match classify_input(video_key)? {
        ClassifiedInput::VideoAid(aid) => ClassifiedInput::VideoAid(aid),
        ClassifiedInput::VideoBvid(bvid) => ClassifiedInput::VideoBvid(bvid),
        other => {
            return Err(BdlError::UnsupportedSource {
                kind: source_kind_name(other.source_kind()).to_owned(),
            });
        }
    };

    Ok(TaskMediaRefreshIds { input, cid })
}

fn episode_task_media_refresh_ids(
    part_segment: &str,
    kind: &'static str,
) -> BdlResult<Option<TaskMediaRefreshIds>> {
    let mut parts = part_segment.split(':');
    if parts.next() != Some(kind) {
        return Ok(None);
    }

    let _season_id = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} season ID，无法刷新下载地址。"),
        )
    })?;
    let ep_id = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} ep ID，无法刷新下载地址。"),
        )
    })?;
    let cid = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} CID，无法刷新下载地址。"),
        )
    })?;
    let raw_url = format!("https://www.bilibili.com/{kind}/play/ep{ep_id}");
    let input = match kind {
        "bangumi" => ClassifiedInput::Bangumi { raw_url },
        "cheese" => ClassifiedInput::Cheese { raw_url },
        _ => {
            return Err(BdlError::UnsupportedSource {
                kind: kind.to_owned(),
            });
        }
    };

    Ok(Some(TaskMediaRefreshIds { input, cid }))
}

fn parse_positive_u64(value: Option<&str>) -> Option<u64> {
    value?.parse::<u64>().ok().filter(|value| *value > 0)
}

fn find_part_by_cid(tree: &NormalizedSourceTree, cid: u64) -> Option<&NormalizedPart> {
    tree.groups
        .iter()
        .flat_map(|group| &group.items)
        .flat_map(|item| &item.parts)
        .find(|part| part.cid == Some(cid))
}
