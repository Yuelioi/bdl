use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{BdlError, BdlResult};
use crate::model::HeaderPair;
use crate::naming::DuplicateNamingStrategy;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateTaskPolicy {
    Skip,
    Create,
    #[default]
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Waiting,
    Parsing,
    Downloading,
    MuxQueued,
    Muxing,
    Completed,
    Failed,
    Paused,
    Cancelled,
}

impl TaskStatus {
    pub fn can_pause(self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::Parsing | Self::Downloading | Self::MuxQueued
        )
    }

    pub fn can_cancel(self) -> bool {
        self.can_pause() || self == Self::Paused
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn can_start(self) -> bool {
        matches!(self, Self::Waiting)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    Pending,
    Downloading,
    Completed,
    Failed,
    Paused,
    Cancelled,
}

impl ResourceStatus {
    pub fn can_start(self) -> bool {
        matches!(self, Self::Pending | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueLogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueLogEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<crate::public_error::PublicError>,
    pub task_id: String,
    pub level: QueueLogLevel,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadResourceKind {
    Video,
    Audio,
    Asset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadResourceIntent {
    Video,
    Audio,
    Cover,
    Subtitle,
    Danmaku,
    Nfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DownloadExportTarget {
    DocumentTree {
        tree_uri: String,
        relative_path: String,
        duplicate_naming_strategy: DuplicateNamingStrategy,
        #[serde(default)]
        document_uri: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub title: String,
    pub source_id: String,
    pub status: TaskStatus,
    pub resources: Vec<DownloadResource>,
    pub output_path: PathBuf,
    #[serde(default)]
    pub export_target: Option<DownloadExportTarget>,
    #[serde(default)]
    pub refresh_intent: Option<DownloadTaskRefreshIntent>,
    #[serde(default)]
    pub media_selection: DownloadTaskMediaSelection,
    #[serde(default)]
    pub scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub speed_limit_bytes_per_second: Option<u64>,
}

impl DownloadTask {
    pub fn can_resolve_media_urls(&self) -> bool {
        self.refresh_intent.is_some()
            && (self.media_selection.audio_codec.is_some()
                || !self
                    .resources
                    .iter()
                    .any(|resource| resource.intent == DownloadResourceIntent::Audio))
            && self.resources.iter().any(|resource| {
                matches!(
                    resource.intent,
                    DownloadResourceIntent::Audio | DownloadResourceIntent::Video
                )
            })
    }

    pub fn can_start_at(&self, now: DateTime<Utc>) -> bool {
        self.status.can_start()
            && self
                .scheduled_at
                .as_ref()
                .is_none_or(|scheduled_at| scheduled_at <= &now)
    }

    pub fn logical_id(&self) -> &str {
        logical_task_id(&self.id)
    }

    pub fn is_copy(&self) -> bool {
        self.logical_id() != self.id
    }

    /// "Download another copy" applies to the whole job, including a later
    /// resolution and the final document-tree destination.
    pub fn with_copy_id(mut self, copy_index: usize) -> BdlResult<Self> {
        let copy_id = format!("{}:copy:{copy_index}", self.logical_id());
        if let Some(deferred) = &mut self.media_selection.deferred {
            deferred.options.duplicate_naming_strategy = DuplicateNamingStrategy::AppendSuffix;
        }
        if let Some(DownloadExportTarget::DocumentTree {
            duplicate_naming_strategy,
            ..
        }) = &mut self.export_target
        {
            *duplicate_naming_strategy = DuplicateNamingStrategy::AppendSuffix;
        }
        self.with_task_id(copy_id.clone(), &copy_id)
    }

    pub fn into_duplicate_copy(self, copy_index: usize, output_path: PathBuf) -> BdlResult<Self> {
        self.with_copy_id(copy_index)?.with_output_path(output_path)
    }

    pub fn with_task_id(mut self, task_id: String, resource_prefix: &str) -> BdlResult<Self> {
        let original_id = self.id.clone();

        for resource in &mut self.resources {
            let suffix =
                resource
                    .id
                    .strip_prefix(&original_id)
                    .ok_or_else(|| BdlError::Planning {
                        message: format!(
                            "资源 `{}` 不属于任务 `{original_id}`，无法创建重复任务。",
                            resource.id
                        ),
                    })?;
            resource.id = format!("{resource_prefix}{suffix}");
        }

        for artifact in &mut self.media_selection.artifacts {
            if let Some(resource_id) = &mut artifact.resource_id
                && let Some(suffix) = resource_id.strip_prefix(&original_id)
            {
                *resource_id = format!("{resource_prefix}{suffix}");
            }
        }
        self.id = task_id;
        Ok(self)
    }

    /// Retarget a not-yet-enqueued task without changing its logical identity.
    pub fn with_output_path(mut self, output_path: PathBuf) -> BdlResult<Self> {
        if let Some(DownloadExportTarget::DocumentTree { relative_path, .. }) =
            &mut self.export_target
        {
            let file_name = output_path.file_name().ok_or_else(|| BdlError::Planning {
                message: format!("输出路径 {} 没有有效文件名。", output_path.display()),
            })?;
            let retargeted = Path::new(relative_path).with_file_name(file_name);
            *relative_path = portable_relative_path(&retargeted)?;
        }
        for resource in &mut self.resources {
            resource.target_path =
                retarget_task_path(&resource.target_path, &self.output_path, &output_path)?;
            resource.temp_path =
                retarget_task_path(&resource.temp_path, &self.output_path, &output_path)?;
        }
        for artifact in &mut self.media_selection.artifacts {
            artifact.path = retarget_task_path(&artifact.path, &self.output_path, &output_path)?;
        }
        self.output_path = output_path;
        Ok(self)
    }
}

impl DownloadTask {
    /// Keep one shared stem so resources can still be retargeted and exported.
    /// Reserve the actual track, temporary-download and artifact-copy suffixes.
    pub fn file_stem_byte_limit(&self) -> BdlResult<usize> {
        let stem = self
            .output_path
            .file_stem()
            .and_then(|value| value.to_str())
            .ok_or_else(|| BdlError::Planning {
                message: "输出文件名无效。".into(),
            })?;
        let mut longest_suffix = 0;
        let paths = std::iter::once((&self.output_path, ".bdl-mux.backup".len()))
            .chain(
                self.resources
                    .iter()
                    .flat_map(|resource| [(&resource.target_path, 0), (&resource.temp_path, 0)]),
            )
            .chain(
                self.media_selection
                    .artifacts
                    .iter()
                    .map(|artifact| (&artifact.path, ".bdl-copy.tmp".len())),
            );
        for (path, extra) in paths {
            let suffix = path
                .file_name()
                .and_then(|value| value.to_str())
                .and_then(|value| value.strip_prefix(stem))
                .ok_or_else(|| BdlError::Planning {
                    message: "资源路径与输出文件名不匹配。".into(),
                })?;
            longest_suffix = longest_suffix.max(suffix.len() + extra);
        }
        crate::naming::MAX_FILE_NAME_BYTES
            .checked_sub(longest_suffix)
            .filter(|limit| *limit > 0)
            .ok_or_else(|| BdlError::Planning {
                message: "文件后缀过长。".into(),
            })
    }

    pub(crate) fn limit_file_names(self) -> BdlResult<Self> {
        let limit = self.file_stem_byte_limit()?;
        let output = crate::naming::with_counter_suffix(&self.output_path, 0, limit);
        self.with_output_path(output)
    }

    pub fn sidecar_output_path(&self, resource: &DownloadResource) -> PathBuf {
        if let Some(workflow) = &self.media_selection.workflow {
            if let Some(artifact) = self.media_selection.artifacts.iter().find(|artifact| {
                artifact.resource_id.as_ref() == Some(&resource.id) && !artifact.original
            }) {
                return artifact.path.clone();
            }
            let format = match resource.intent {
                DownloadResourceIntent::Subtitle
                    if workflow.subtitles.save || workflow.subtitles.embed =>
                {
                    workflow.subtitles.format.as_str()
                }
                DownloadResourceIntent::Danmaku if workflow.danmaku.save => {
                    workflow.danmaku.format.as_str()
                }
                _ => "original",
            };
            return if format == "original" {
                resource.target_path.clone()
            } else {
                resource.target_path.with_extension(format)
            };
        }
        let processing = self.media_selection.processing.unwrap_or_default();
        let extension = match resource.intent {
            DownloadResourceIntent::Subtitle => {
                processing.subtitle_format.map(|format| format.extension())
            }
            DownloadResourceIntent::Danmaku => {
                processing.danmaku_format.map(|format| format.extension())
            }
            _ => None,
        };
        extension.map_or_else(
            || resource.target_path.clone(),
            |ext| resource.target_path.with_extension(ext),
        )
    }

    pub fn file_paths(&self) -> Vec<PathBuf> {
        self.file_parts().flat_map(Self::part_file_paths).collect()
    }

    pub fn file_parts(&self) -> impl Iterator<Item = &Self> {
        self.media_selection
            .post
            .iter()
            .flat_map(|post| post.finished.iter().chain(&post.replay))
            .chain(std::iter::once(self))
    }

    pub fn part_file_paths(&self) -> Vec<PathBuf> {
        if self.media_selection.deferred.is_some() {
            return Vec::new();
        }
        let mut paths = vec![self.output_path.clone()];
        paths.extend(
            self.media_selection
                .artifacts
                .iter()
                .map(|a| a.path.clone()),
        );
        paths.extend(self.resource_paths());
        paths.sort_unstable();
        paths.dedup();
        paths
    }

    /// The files read or written during processing, including conversions
    /// used only for embedding. Download checkpoints are tracked separately.
    pub fn resource_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.resources.iter().flat_map(|resource| {
            let source = &resource.target_path;
            let converted = match resource.intent {
                DownloadResourceIntent::Danmaku if self.media_selection.workflow.is_some() => self
                    .media_selection
                    .artifacts
                    .iter()
                    .find(|artifact| {
                        artifact.resource_id.as_ref() == Some(&resource.id)
                            && !artifact.original
                            && artifact.path != *source
                    })
                    .map(|artifact| artifact.path.clone()),
                DownloadResourceIntent::Subtitle | DownloadResourceIntent::Danmaku => {
                    let output = self.sidecar_output_path(resource);
                    if output != *source {
                        Some(output)
                    } else if resource.intent == DownloadResourceIntent::Subtitle
                        && self
                            .media_selection
                            .processing
                            .is_some_and(|p| p.embed_subtitles)
                        && source
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                    {
                        Some(source.with_extension("srt"))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            std::iter::once(source.clone()).chain(converted)
        })
    }

    /// Overwrite applies to requested outputs, never to a previous job's
    /// saved tracks that this job would use as disposable inputs.
    pub fn retains_path(&self, path: &Path) -> bool {
        if self.output_path == path
            || self
                .media_selection
                .artifacts
                .iter()
                .any(|a| a.path == path)
        {
            return true;
        }
        if self.media_selection.workflow.is_some() {
            return false;
        }
        let processing = self.media_selection.processing.unwrap_or_default();
        let assets = processing.archive_assets;
        self.resources.iter().any(|r| match r.intent {
            DownloadResourceIntent::Video | DownloadResourceIntent::Audio => {
                processing.retain_raw_streams && r.target_path == path
            }
            DownloadResourceIntent::Subtitle => {
                assets.is_none_or(|a| a.subtitles) && self.sidecar_output_path(r) == path
            }
            DownloadResourceIntent::Danmaku => {
                assets.is_none_or(|a| a.danmaku) && self.sidecar_output_path(r) == path
            }
            DownloadResourceIntent::Cover => {
                assets.is_none_or(|a| a.cover) && r.target_path == path
            }
            DownloadResourceIntent::Nfo => r.target_path == path,
        })
    }
}

pub fn portable_relative_path(path: &Path) -> BdlResult<String> {
    use std::path::Component;

    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => parts.push(value.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(BdlError::Planning {
                    message: format!("导出相对路径 {} 无效。", path.display()),
                });
            }
        }
    }
    if parts.is_empty() {
        return Err(BdlError::Planning {
            message: "导出相对路径不能为空。".to_owned(),
        });
    }
    Ok(parts.join("/"))
}

pub fn logical_task_id(task_id: &str) -> &str {
    let Some((logical_id, copy_index)) = task_id.rsplit_once(":copy:") else {
        return task_id;
    };
    if copy_index.parse::<usize>().is_ok() {
        logical_id
    } else {
        task_id
    }
}

pub fn retarget_task_path(path: &Path, old_output: &Path, new_output: &Path) -> BdlResult<PathBuf> {
    let old_stem = old_output
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| BdlError::Planning {
            message: format!("输出路径 `{}` 没有有效文件名。", old_output.display()),
        })?;
    let new_stem = new_output
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| BdlError::Planning {
            message: format!("输出路径 `{}` 没有有效文件名。", new_output.display()),
        })?;
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .and_then(|value| value.strip_prefix(old_stem))
        .ok_or_else(|| BdlError::Planning {
            message: format!("资源路径 `{}` 与输出文件名不匹配。", path.display()),
        })?;

    Ok(new_output.with_file_name(format!("{new_stem}{file_name}")))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadTaskRefreshIntent {
    pub input: DownloadTaskRefreshInput,
    pub cid: u64,
    #[serde(default)]
    pub page_number: Option<u32>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DownloadTaskRefreshInput {
    VideoBvid { bvid: String },
    VideoAid { aid: u64 },
    BangumiEpisode { ep_id: u64 },
    CheeseEpisode { ep_id: u64 },
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskProcessingOptions {
    pub retain_raw_streams: bool,
    pub embed_cover: bool,
    pub embed_subtitles: bool,
    /// Explicit standalone files to retain; absent for tasks created by older versions.
    pub archive_assets: Option<crate::planner::ArchiveAssetSelection>,
    pub subtitle_format: Option<crate::subtitles::SubtitleFormat>,
    pub danmaku_format: Option<crate::danmaku::DanmakuFormat>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadTaskMediaSelection {
    #[serde(default)]
    pub grouped_video: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deferred: Option<Box<crate::planner::DeferredDownload>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<Box<PostDownload>>,
    #[serde(default)]
    pub nfo_metadata: crate::nfo::NfoMetadata,
    /// SAF receipts distinguish files created here from "skip existing" files.
    #[serde(default)]
    pub owned_document_uris: Vec<String>,
    #[serde(default)]
    pub preserved_document_uris: Vec<String>,
    #[serde(default)]
    pub outputs_verified: bool,
    #[serde(default)]
    pub workflow: Option<crate::workflow::DownloadWorkflow>,
    #[serde(default)]
    pub artifacts: Vec<crate::workflow::DownloadArtifact>,
    /// Exact one-off choice for renewing expiring addresses after resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_streams: Option<crate::planner::streams::ManualStreams>,
    pub video_quality: String,
    pub audio_quality: String,
    pub video_codec: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_bandwidth: Option<u64>,
    #[serde(default)]
    pub audio_codec: Option<String>,
    /// Source audio bitrate in bits per second, as reported by the selected stream.
    #[serde(default)]
    pub audio_bandwidth: Option<u64>,
    pub container: String,
    #[serde(default)]
    pub processing: Option<TaskProcessingOptions>,
}

impl Default for DownloadTaskMediaSelection {
    fn default() -> Self {
        Self {
            grouped_video: false,
            deferred: None,
            post: None,
            nfo_metadata: Default::default(),
            owned_document_uris: Vec::new(),
            preserved_document_uris: Vec::new(),
            processing: None,
            workflow: None,
            artifacts: Vec::new(),
            outputs_verified: false,
            manual_streams: None,
            video_quality: "unknown".to_owned(),
            audio_quality: "unknown".to_owned(),
            video_codec: "unknown".to_owned(),
            video_bandwidth: None,
            audio_codec: None,
            audio_bandwidth: None,
            container: "unknown".to_owned(),
        }
    }
}

/// The task itself holds the active part. Pending parts contain metadata only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostDownload {
    pub pending: std::collections::VecDeque<crate::planner::DeferredDownload>,
    #[serde(default, skip_serializing_if = "std::collections::VecDeque::is_empty")]
    pub replay: std::collections::VecDeque<DownloadTask>,
    pub finished: Vec<DownloadTask>,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadResource {
    pub id: String,
    pub kind: DownloadResourceKind,
    pub intent: DownloadResourceIntent,
    pub current_urls: Vec<String>,
    pub headers: Vec<HeaderPair>,
    pub target_path: PathBuf,
    pub temp_path: PathBuf,
    pub status: ResourceStatus,
}
