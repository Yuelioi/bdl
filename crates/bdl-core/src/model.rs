use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{GroupId, ItemId, PartId, SourceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Video,
    Bangumi,
    Cheese,
    Favorite,
    WatchLater,
    Collection,
    Series,
    Uploader,
    Unknown,
}

impl SourceKind {
    pub fn queues_whole_posts(self) -> bool {
        matches!(self, Self::Uploader)
    }

    pub fn selects_list_episode(self) -> bool {
        matches!(self, Self::Favorite | Self::WatchLater)
    }

    pub fn prepares_list_parts(self) -> bool {
        matches!(self, Self::Collection | Self::Series)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    pub id: SourceId,
    pub kind: SourceKind,
    pub input: String,
    pub title: String,
    pub loaded_count: usize,
    pub total_count: Option<usize>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedSourceTree {
    pub source: SourceSummary,
    pub groups: Vec<NormalizedGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedGroup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_cover_url: Option<String>,
    pub id: GroupId,
    pub kind: String,
    pub title: String,
    pub items: Vec<NormalizedItem>,
    pub page: Option<PageState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageState {
    pub page_number: u32,
    pub page_size: u32,
    pub loaded_count: usize,
    pub total_count: Option<usize>,
    pub has_more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionEpisodeInfo {
    pub title: Option<String>,
    pub play_count: Option<u64>,
    pub danmaku_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoCollection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_cover_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_episode_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<CollectionEpisodeInfo>,
    #[serde(default)]
    pub episode_count: Option<usize>,
    #[serde(default)]
    pub section_count: Option<usize>,
    pub season_id: u64,
    pub title: String,
    pub section: Option<String>,
    pub index: Option<usize>,
}

impl VideoCollection {
    pub fn enrich(target: &mut Option<Self>, details: Option<&Self>) {
        let Some(details) = details else {
            return;
        };
        if let Some(existing) = target {
            if existing.season_id == details.season_id {
                if existing.section.is_none() {
                    existing.section.clone_from(&details.section);
                }
                if details.cover_url.is_some() {
                    existing.cover_url.clone_from(&details.cover_url);
                }
                if existing.section == details.section {
                    if details.section_cover_url.is_some() {
                        existing
                            .section_cover_url
                            .clone_from(&details.section_cover_url);
                    }
                    existing.section_episode_count = details
                        .section_episode_count
                        .or(existing.section_episode_count);
                }
                if existing.title.is_empty() {
                    existing.title.clone_from(&details.title);
                }
                if details.episode.is_some() {
                    existing.episode.clone_from(&details.episode);
                }
                existing.episode_count = details.episode_count.or(existing.episode_count);
                existing.section_count = details.section_count.or(existing.section_count);
                existing.index = existing.index.or(details.index);
            }
        } else {
            *target = Some(details.clone());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum VideoListStructure {
    Collection,
    MultiPart { count: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoStatistics {
    pub view: Option<i64>,
    pub danmaku: Option<i64>,
    pub favorite: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistics: Option<VideoStatistics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_structure: Option<VideoListStructure>,
    /// Number supplied by the episode API, which may differ from its offset in the loaded page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode_number: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<VideoCollection>,
    #[serde(default)]
    pub nfo_metadata: crate::nfo::NfoMetadata,
    pub id: ItemId,
    pub title: String,
    pub owner_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_avatar_url: Option<String>,
    #[serde(default)]
    pub owner_mid: Option<u64>,
    #[serde(default)]
    pub publish_date: Option<String>,
    pub cover_url: Option<String>,
    pub duration_seconds: Option<u64>,
    pub parts: Vec<NormalizedPart>,
}

impl NormalizedItem {
    pub fn is_grouped_video(&self) -> bool {
        self.collection.is_some() || self.list_structure.is_some() || self.parts.len() > 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedPart {
    pub id: PartId,
    pub title: String,
    pub aid: Option<u64>,
    pub bvid: Option<String>,
    pub cid: Option<u64>,
    #[serde(default)]
    pub duration_seconds: Option<u64>,
    pub streams: Vec<MediaStream>,
    pub assets: Vec<DerivedAsset>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamDetails {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaStream {
    pub id: String,
    pub kind: MediaKind,
    pub quality: StreamQuality,
    pub codec: StreamCodec,
    pub bandwidth: Option<u64>,
    #[serde(default)]
    pub details: StreamDetails,
    pub urls: Vec<String>,
    pub headers: Vec<HeaderPair>,
    pub acquired_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderPair {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum StreamQuality {
    Best,
    Quality(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamCodec {
    Auto,
    Avc,
    Hevc,
    Av1,
    Aac,
    Flac,
    Eac3,
    Unknown,
}

impl StreamCodec {
    pub fn from_source(value: &str) -> Self {
        let lower = value.trim().to_ascii_lowercase();
        if lower.is_empty() {
            Self::Auto
        } else if lower.contains("av01") || lower.contains("av1") {
            Self::Av1
        } else if lower.contains("hev")
            || lower.contains("hvc")
            || lower.contains("h265")
            || lower.starts_with("dvhe")
            || lower.starts_with("dvh1")
        {
            Self::Hevc
        } else if lower.contains("avc") || lower.contains("h264") {
            Self::Avc
        } else if lower.starts_with("mp4a") || lower == "aac" {
            Self::Aac
        } else if lower == "flac" {
            Self::Flac
        } else if matches!(lower.as_str(), "ec-3" | "eac3" | "e-ac-3") {
            Self::Eac3
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Avc => "avc",
            Self::Hevc => "hevc",
            Self::Av1 => "av1",
            Self::Aac => "aac",
            Self::Flac => "flac",
            Self::Eac3 => "eac3",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Cover,
    Subtitle,
    Danmaku,
    Nfo,
}

impl AssetKind {
    pub fn with_policy(self, fetch_policy: FetchPolicy) -> DerivedAsset {
        DerivedAsset {
            kind: self,
            format: None,
            fetch_policy,
            urls: Vec::new(),
            headers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedAsset {
    pub kind: AssetKind,
    pub format: Option<String>,
    pub fetch_policy: FetchPolicy,
    #[serde(default)]
    pub urls: Vec<String>,
    #[serde(default)]
    pub headers: Vec<HeaderPair>,
}

impl DerivedAsset {
    pub fn with_urls(
        kind: AssetKind,
        fetch_policy: FetchPolicy,
        format: impl Into<String>,
        urls: Vec<String>,
        headers: Vec<HeaderPair>,
    ) -> Self {
        Self {
            kind,
            format: Some(format.into()),
            fetch_policy,
            urls,
            headers,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchPolicy {
    Never,
    OnDemand,
    Always,
}
