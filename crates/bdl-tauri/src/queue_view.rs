use bdl_core::queue::{
    DownloadExportTarget, DownloadResourceIntent, DownloadResourceKind, DownloadTask,
    DownloadTaskRefreshIntent, ResourceStatus, TaskStatus,
};
use chrono::{DateTime, Utc};
use serde::{Serialize, Serializer};
use std::path::PathBuf;

#[derive(Clone, Serialize)]
pub struct TaskOverview {
    pub id: String,
    pub title: String,
    pub status: TaskStatus,
    pub output_path: PathBuf,
}

impl From<&DownloadTask> for TaskOverview {
    fn from(task: &DownloadTask) -> Self {
        Self {
            id: task.id.clone(),
            title: task.title.clone(),
            status: task.status,
            output_path: task.output_path.clone(),
        }
    }
}

/// Display data for the queue. Download plans and request credentials stay in Rust.
#[derive(Clone, Serialize)]
pub struct QueueTaskSnapshot {
    #[serde(flatten)]
    pub overview: TaskOverview,
    source_id: String,
    resources: Vec<ResourceSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    export_target: Option<ExportTargetSnapshot>,
    refresh_intent: Option<DownloadTaskRefreshIntent>,
    media_selection: MediaSnapshot,
    scheduled_at: Option<DateTime<Utc>>,
    speed_limit_bytes_per_second: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
}

#[derive(Clone, Serialize)]
struct ExportTargetSnapshot {
    relative_path: String,
}

#[derive(Clone, Serialize)]
struct ResourceSnapshot {
    id: String,
    kind: DownloadResourceKind,
    intent: DownloadResourceIntent,
    target_path: PathBuf,
    status: ResourceStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    cover_url: Option<String>,
}

#[derive(Clone, Serialize)]
struct MediaSnapshot {
    video_quality: String,
    audio_quality: String,
    video_codec: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    audio_codec: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audio_bandwidth: Option<u64>,
    container: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    post: Option<PostSnapshot>,
}

#[derive(Clone, Serialize)]
struct PostSnapshot {
    remaining: usize,
    total: usize,
    finished: Vec<FinishedPart>,
}

#[derive(Clone, Serialize)]
struct FinishedPart {
    output_path: PathBuf,
    refresh_intent: Option<DownloadTaskRefreshIntent>,
}

impl From<&DownloadTask> for QueueTaskSnapshot {
    fn from(task: &DownloadTask) -> Self {
        let media = &task.media_selection;
        Self {
            overview: task.into(),
            source_id: task.source_id.clone(),
            resources: task
                .resources
                .iter()
                .map(|resource| ResourceSnapshot {
                    id: resource.id.clone(),
                    kind: resource.kind,
                    intent: resource.intent,
                    target_path: resource.target_path.clone(),
                    status: resource.status,
                    cover_url: if resource.intent == DownloadResourceIntent::Cover {
                        resource.current_urls.first().cloned()
                    } else {
                        None
                    },
                })
                .collect(),
            export_target: task.export_target.as_ref().map(|target| match target {
                DownloadExportTarget::DocumentTree { relative_path, .. } => ExportTargetSnapshot {
                    relative_path: relative_path.clone(),
                },
            }),
            refresh_intent: task.refresh_intent.clone(),
            media_selection: MediaSnapshot {
                video_quality: media.video_quality.clone(),
                audio_quality: media.audio_quality.clone(),
                video_codec: media.video_codec.clone(),
                audio_codec: media.audio_codec.clone(),
                audio_bandwidth: media.audio_bandwidth,
                container: media.container.clone(),
                post: media.post.as_ref().map(|post| PostSnapshot {
                    remaining: post.pending.len() + post.replay.len(),
                    total: post.total,
                    finished: post
                        .finished
                        .iter()
                        .map(|part| FinishedPart {
                            output_path: part.output_path.clone(),
                            refresh_intent: part.refresh_intent.clone(),
                        })
                        .collect(),
                }),
            },
            scheduled_at: task.scheduled_at,
            speed_limit_bytes_per_second: task.speed_limit_bytes_per_second,
            completed_at: None,
        }
    }
}

pub(crate) fn serialize_tasks<S: Serializer>(
    tasks: &[DownloadTask],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(tasks.iter().map(QueueTaskSnapshot::from))
}
