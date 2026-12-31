//! 创作中心。上传视频只生成可供投递的素材，提交稿件是独立操作。

pub mod archive;
pub mod checks;
pub mod client;
pub mod drafts;
pub mod media;
pub mod opus;
pub mod params;
pub mod publishing;
pub mod railgun;
pub mod season;
pub mod statistics_data;
pub mod upload;
pub mod videos;
mod wire;

pub use archive::{
    ArchiveEdit, ArchivePart, ArchiveReceipt, Copyright, EditableArchive, SubmissionPart,
    SubmitParams, Visibility,
};
pub use checks::{
    CreationStatement, PartLimits, Partition, RecommendedTopic, StatementOptions,
    SubmissionOptions, SubmissionPermissions, TagContext, TitleCheck, TitleKind, TopicInfo,
    TopicMission, TopicPartitionCheck, TopicRecommendationParams, TopicRecommendations,
};
pub use client::CreativeCenterClient;
pub use drafts::{DraftEdit, DraftReceipt, DraftSummary, VideoDraft};
pub use media::{
    AiCoverCandidate, AiCoverInput, AiCoverStatus, PartitionPrediction, VideoCheck,
    video_check_metadata,
};
pub use params::{
    UpArchiveCompareParams, UpArchiveVideosParams, UpArchivesListParams, UpArticleTrendMetric,
    UpArticleTrendParams, UpVideoTrendMetric, UpVideoTrendParams,
};
pub use publishing::{
    RecommendedTag, SubmissionCategory, SubmissionTopic, TagCheck, TopicPage, TopicPageInfo,
    UploadTemplate,
};
pub use upload::{UploadCheckpoint, UploadLine, UploadProgress, UploadedVideo, VideoUploadOptions};
