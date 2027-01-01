pub mod streams;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{BdlError, BdlResult};
use crate::ids::{GroupId, PartId};
use crate::model::{
    AssetKind, DerivedAsset, MediaKind, MediaStream, NormalizedGroup, NormalizedItem,
    NormalizedPart, NormalizedSourceTree, SourceKind, SourceSummary, StreamCodec, StreamQuality,
};
use crate::naming::{
    DEFAULT_NAMING_TEMPLATE, DuplicateNamingStrategy, NamingContext, ReservedPaths,
    render_output_path,
};
use crate::queue::{
    DownloadResource, DownloadResourceIntent, DownloadResourceKind, DownloadTask,
    DownloadTaskMediaSelection, DownloadTaskRefreshInput, DownloadTaskRefreshIntent,
    ResourceStatus, TaskStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveMode {
    Fast,
    CompleteArchive,
    Custom,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadMediaMode {
    #[default]
    AudioVideo,
    VideoOnly,
    AudioOnly,
    AssetsOnly,
}

impl DownloadMediaMode {
    pub fn parse(value: &str) -> BdlResult<Self> {
        match value {
            "audio_video" => Ok(Self::AudioVideo),
            "video_only" => Ok(Self::VideoOnly),
            "audio_only" => Ok(Self::AudioOnly),
            "assets_only" => Ok(Self::AssetsOnly),
            other => Err(BdlError::Planning {
                message: format!("下载内容设置无效：`{other}`。"),
            }),
        }
    }

    pub const fn includes_video(self) -> bool {
        matches!(self, Self::AudioVideo | Self::VideoOnly)
    }

    pub const fn includes_audio(self) -> bool {
        matches!(self, Self::AudioVideo | Self::AudioOnly)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchiveAssetSelection {
    pub cover: bool,
    pub subtitles: bool,
    pub danmaku: bool,
    pub nfo: bool,
}

impl ArchiveAssetSelection {
    pub const fn all() -> Self {
        Self {
            cover: true,
            subtitles: true,
            danmaku: true,
            nfo: true,
        }
    }

    pub const fn none() -> Self {
        Self {
            cover: false,
            subtitles: false,
            danmaku: false,
            nfo: false,
        }
    }

    fn includes(self, intent: DownloadResourceIntent) -> bool {
        match intent {
            DownloadResourceIntent::Cover => self.cover,
            DownloadResourceIntent::Subtitle => self.subtitles,
            DownloadResourceIntent::Danmaku => self.danmaku,
            DownloadResourceIntent::Nfo => self.nfo,
            DownloadResourceIntent::Video | DownloadResourceIntent::Audio => false,
        }
    }
}

impl Default for ArchiveAssetSelection {
    fn default() -> Self {
        Self::all()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamPreference {
    #[default]
    Best,
    Sdr,
    Quality(u32),
}

impl StreamPreference {
    pub fn parse_video(value: &str) -> BdlResult<Self> {
        if value.trim().eq_ignore_ascii_case("sdr") {
            return Ok(Self::Sdr);
        }
        Self::parse(value, "视频清晰度")
    }

    pub fn parse(value: &str, field_name: &str) -> BdlResult<Self> {
        let trimmed = value.trim();
        if trimmed.eq_ignore_ascii_case("best") {
            return Ok(Self::Best);
        }

        let quality = trimmed.parse::<u32>().map_err(|_| BdlError::Planning {
            message: format!("{field_name}设置无效：`{value}`。"),
        })?;

        if quality == 0 {
            return Err(BdlError::Planning {
                message: format!("{field_name}设置无效：清晰度必须大于 0。"),
            });
        }

        Ok(Self::Quality(quality))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissingQualityPolicy {
    #[default]
    Lower,
    Skip,
    Ask,
}

impl MissingQualityPolicy {
    pub fn parse(value: &str) -> BdlResult<Self> {
        match value {
            "lower" => Ok(Self::Lower),
            "skip" => Ok(Self::Skip),
            "ask" => Ok(Self::Ask),
            other => Err(BdlError::Planning {
                message: format!("缺失清晰度策略无效：`{other}`。"),
            }),
        }
    }
}

pub fn parse_stream_codec(value: &str) -> BdlResult<StreamCodec> {
    match value {
        "auto" => Ok(StreamCodec::Auto),
        "avc" => Ok(StreamCodec::Avc),
        "hevc" => Ok(StreamCodec::Hevc),
        "av1" => Ok(StreamCodec::Av1),
        other => Err(BdlError::Planning {
            message: format!("视频编码设置无效：`{other}`。"),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadOptions {
    pub output_dir: PathBuf,
    pub archive_mode: ArchiveMode,
    pub media_mode: DownloadMediaMode,
    pub output_extension: String,
    pub naming_template: String,
    #[serde(default = "crate::naming::legacy_naming_version")]
    pub naming_template_version: u8,
    pub duplicate_naming_strategy: DuplicateNamingStrategy,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual_streams: Option<streams::ManualStreams>,
    pub video_quality: StreamPreference,
    pub audio_quality: StreamPreference,
    pub video_codec: StreamCodec,
    pub media_preferences: crate::media_preferences::MediaPreferences,
    pub missing_quality_policy: MissingQualityPolicy,
    pub archive_assets: ArchiveAssetSelection,
    pub processing: Option<crate::queue::TaskProcessingOptions>,
    pub workflow: Option<crate::workflow::DownloadWorkflow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeferredDownload {
    pub options: DownloadOptions,
    pub document_tree: Option<crate::settings::DocumentTreeDirectory>,
    source: SourceSummary,
    item: NormalizedItem,
    part_id: PartId,
    item_index: usize,
    part_index: usize,
    part_count: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole_post: bool,
}

impl DeferredDownload {
    pub fn source_tree(&self) -> NormalizedSourceTree {
        NormalizedSourceTree {
            source: self.source.clone(),
            groups: vec![NormalizedGroup {
                section_count: None,
                section_cover_url: None,
                id: GroupId("queued-download".into()),
                kind: String::new(),
                title: String::new(),
                items: vec![self.item.clone()],
                page: None,
            }],
        }
    }

    pub fn part_id(&self) -> &PartId {
        &self.part_id
    }

    /// Verify an unbound plan against the frozen request. The database row
    /// ID identifies an attempt or a whole post, not necessarily this part.
    pub fn matches_plan(&self, task: &DownloadTask) -> BdlResult<bool> {
        Ok(task.source_id == self.source.id.0
            && task.media_selection.manual_streams == self.options.manual_streams
            && task.media_selection.workflow == self.options.workflow
            && task.id == planned_task_id(&self.source.id.0, &self.part_id, &self.options)?)
    }

    pub fn plan(&self, tree: &NormalizedSourceTree) -> BdlResult<Option<DownloadTask>> {
        self.plan_with_reservations(tree, &mut ReservedPaths::new())
    }

    pub fn plan_with_reservations(
        &self,
        tree: &NormalizedSourceTree,
        reserved: &mut ReservedPaths,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut selected = required_part(tree, &self.part_id)?;
        selected.item_index = self.item_index;
        selected.part_index = self.part_index;
        selected.part_count = self.part_count;
        plan_part(tree, selected, &self.options, reserved)
    }

    pub fn post_parts(&self, tree: &NormalizedSourceTree) -> Vec<DeferredDownload> {
        tree.groups
            .iter()
            .flat_map(|group| &group.items)
            .flat_map(|item| {
                let mut metadata = item.clone();
                metadata.parts.clear();
                item.parts
                    .iter()
                    .enumerate()
                    .map(move |(index, part)| Self {
                        item: NormalizedItem {
                            parts: vec![part.clone()],
                            ..metadata.clone()
                        },
                        part_id: part.id.clone(),
                        part_index: index,
                        part_count: item.parts.len(),
                        whole_post: false,
                        ..self.clone()
                    })
            })
            .collect()
    }
}

pub fn plan_queue_selection(
    tree: &NormalizedSourceTree,
    selected_part_ids: &[PartId],
    prepared_part_ids: &std::collections::HashSet<PartId>,
    options: &DownloadOptions,
    document_tree: Option<&crate::settings::DocumentTreeDirectory>,
    item_index_offset: usize,
) -> BdlResult<Vec<DownloadTask>> {
    let mut source = tree.source.clone();
    source.input.clear();
    let mut tasks = Vec::with_capacity(selected_part_ids.len());
    let mut reserved_paths = ReservedPaths::new();
    let whole_post = tree.source.kind.queues_whole_posts();
    let mut posts = std::collections::HashSet::new();
    for id in selected_part_ids {
        let mut selected = required_part(tree, id)?;
        selected.item_index = selected.item_index.saturating_add(item_index_offset);
        if selected.item.nfo_metadata.index > 0 {
            selected.item_index = selected.item.nfo_metadata.index - 1;
        }
        if whole_post && !posts.insert(&selected.item.id) {
            continue;
        }
        if !whole_post && prepared_part_ids.contains(id) {
            if let Some(task) = plan_part(tree, selected, options, &mut reserved_paths)? {
                tasks.push(task);
            }
            continue;
        }
        let mut part = selected.part.clone();
        if whole_post {
            part.id = PartId(format!(
                "part:{}",
                selected
                    .item
                    .id
                    .0
                    .strip_prefix("item:")
                    .unwrap_or(&selected.item.id.0)
            ));
            part.cid = None;
        }
        part.streams.clear();
        part.assets
            .retain(|asset| asset.kind != AssetKind::Subtitle);
        let queued_part_id = part.id.clone();
        let item = NormalizedItem {
            parts: vec![part],
            ..selected.item.clone()
        };
        tasks.push(DownloadTask {
            id: planned_task_id(&tree.source.id.0, &queued_part_id, options)?,
            title: if whole_post {
                selected.item.title.clone()
            } else {
                task_title(selected.item, selected.part)
            },
            source_id: tree.source.id.0.clone(),
            status: TaskStatus::Waiting,
            resources: Vec::new(),
            output_path: PathBuf::new(),
            export_target: None,
            refresh_intent: media_refresh_intent(
                tree.source.kind,
                selected.part,
                selected.part_index + 1,
            )
            .map(|mut intent| {
                intent.cover_url.clone_from(&selected.item.cover_url);
                intent.duration_seconds = selected
                    .part
                    .duration_seconds
                    .or(selected.item.duration_seconds);
                intent
            }),
            scheduled_at: None,
            speed_limit_bytes_per_second: None,
            media_selection: DownloadTaskMediaSelection {
                grouped_video: selected.item.is_grouped_video(),
                deferred: Some(Box::new(DeferredDownload {
                    options: options.clone(),
                    document_tree: document_tree.cloned(),
                    source: source.clone(),
                    item,
                    part_id: queued_part_id,
                    item_index: selected.item_index,
                    part_index: selected.part_index,
                    part_count: selected.part_count,
                    whole_post,
                })),
                workflow: options.workflow.clone(),
                ..Default::default()
            },
        });
    }
    Ok(tasks)
}

impl DownloadOptions {
    pub fn new(output_dir: PathBuf) -> Self {
        Self {
            output_dir,
            archive_mode: ArchiveMode::Fast,
            media_mode: DownloadMediaMode::default(),
            output_extension: "mp4".to_owned(),
            naming_template: DEFAULT_NAMING_TEMPLATE.to_owned(),
            naming_template_version: crate::naming::NAMING_VERSION,
            duplicate_naming_strategy: DuplicateNamingStrategy::default(),
            manual_streams: None,
            video_quality: StreamPreference::default(),
            audio_quality: StreamPreference::default(),
            video_codec: StreamCodec::Auto,
            media_preferences: Default::default(),
            missing_quality_policy: MissingQualityPolicy::default(),
            archive_assets: ArchiveAssetSelection::all(),
            processing: None,
            workflow: None,
        }
    }

    pub fn with_archive_mode(mut self, archive_mode: ArchiveMode) -> Self {
        self.archive_mode = archive_mode;
        self
    }

    pub fn selected_archive_assets(&self) -> ArchiveAssetSelection {
        match self.archive_mode {
            ArchiveMode::Fast => ArchiveAssetSelection::none(),
            ArchiveMode::CompleteArchive => ArchiveAssetSelection::all(),
            ArchiveMode::Custom => self.archive_assets,
        }
    }
}

/// Refresh only absent media required by the effective download recipe.
pub fn missing_required_media_parts(
    tree: &NormalizedSourceTree,
    selected_part_ids: &[PartId],
    options: &DownloadOptions,
) -> Vec<PartId> {
    selected_part_ids
        .iter()
        .filter(|id| {
            find_part(tree, id).is_some_and(|selected| {
                (options.media_mode.includes_video()
                    && !selected
                        .part
                        .streams
                        .iter()
                        .any(|s| s.kind == MediaKind::Video))
                    || (options.media_mode.includes_audio()
                        && !selected
                            .part
                            .streams
                            .iter()
                            .any(|s| s.kind == MediaKind::Audio))
            })
        })
        .cloned()
        .collect()
}

pub fn plan_selected_parts(
    tree: &NormalizedSourceTree,
    selected_part_ids: &[PartId],
    options: &DownloadOptions,
) -> BdlResult<Vec<DownloadTask>> {
    let mut reserved_paths = ReservedPaths::new();
    let mut tasks = Vec::with_capacity(selected_part_ids.len());

    for part_id in selected_part_ids {
        let selected = required_part(tree, part_id)?;
        if let Some(task) = plan_part(tree, selected, options, &mut reserved_paths)? {
            tasks.push(task);
        }
    }

    Ok(tasks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DownloadSizeEstimate {
    pub estimated_bytes: u64,
    pub estimated_parts: usize,
    pub unknown_streams: usize,
}

pub fn estimate_selected_parts_download_size(
    tree: &NormalizedSourceTree,
    selected_part_ids: &[PartId],
    options: &DownloadOptions,
) -> BdlResult<DownloadSizeEstimate> {
    let mut estimated_bytes = 0_u128;
    let mut unknown_streams = 0_usize;

    for part_id in selected_part_ids {
        let selected = find_part(tree, part_id).ok_or_else(|| BdlError::Planning {
            message: format!(
                "选中的分 P `{}` 未加载，请重新解析后再估算下载大小。",
                part_id.0
            ),
        })?;
        let duration = selected.part.duration_seconds;
        if options.workflow.is_some() {
            unknown_streams += complete_archive_resources(
                "estimate",
                Path::new("estimate.tmp"),
                selected.item,
                selected.part,
                options.selected_archive_assets(),
            )
            .iter()
            .filter(|resource| resource.intent != DownloadResourceIntent::Nfo)
            .count();
        }
        if options.media_mode.includes_video() {
            if selected
                .part
                .streams
                .iter()
                .any(|stream| stream.kind == MediaKind::Video)
            {
                add_stream_size_estimate(
                    select_video_stream(selected.part, options)?,
                    duration,
                    &mut estimated_bytes,
                    &mut unknown_streams,
                );
            } else {
                unknown_streams += 1;
            }
        }
        if options.media_mode.includes_audio() {
            if selected
                .part
                .streams
                .iter()
                .any(|stream| stream.kind == MediaKind::Audio)
            {
                add_stream_size_estimate(
                    select_audio_stream(selected.part, options)?,
                    duration,
                    &mut estimated_bytes,
                    &mut unknown_streams,
                );
            } else {
                unknown_streams += 1;
            }
        }
    }

    Ok(DownloadSizeEstimate {
        estimated_bytes: estimated_bytes.min(u128::from(u64::MAX)) as u64,
        estimated_parts: selected_part_ids.len(),
        unknown_streams,
    })
}

fn add_stream_size_estimate(
    stream: &MediaStream,
    duration_seconds: Option<u64>,
    estimated_bytes: &mut u128,
    unknown_streams: &mut usize,
) {
    let (Some(bandwidth), Some(duration_seconds)) = (stream.bandwidth, duration_seconds) else {
        *unknown_streams += 1;
        return;
    };
    let bits = u128::from(bandwidth).saturating_mul(u128::from(duration_seconds));
    *estimated_bytes = estimated_bytes.saturating_add(bits.div_ceil(8));
}

struct SelectedPart<'a> {
    item: &'a NormalizedItem,
    part: &'a NormalizedPart,
    item_index: usize,
    part_index: usize,
    part_count: usize,
}

fn required_part<'a>(tree: &'a NormalizedSourceTree, id: &PartId) -> BdlResult<SelectedPart<'a>> {
    find_part(tree, id).ok_or_else(|| BdlError::Planning {
        message: format!("选中的分 P `{}` 未加载，请重新解析后再创建下载任务。", id.0),
    })
}

fn find_part<'a>(tree: &'a NormalizedSourceTree, part_id: &PartId) -> Option<SelectedPart<'a>> {
    tree.groups
        .iter()
        .flat_map(|group| &group.items)
        .enumerate()
        .find_map(|(item_index, item)| {
            item.parts
                .iter()
                .enumerate()
                .find(|(_, part)| &part.id == part_id)
                .map(|(part_index, part)| SelectedPart {
                    item,
                    part,
                    item_index,
                    part_index,
                    part_count: item.parts.len(),
                })
        })
}

fn planned_task_id(
    source_id: &str,
    part_id: &PartId,
    options: &DownloadOptions,
) -> BdlResult<String> {
    let mut id = format!("task:{source_id}:{}", part_id.0);
    if let Some(workflow) = &options.workflow {
        workflow.validate()?;
        id.push_str(&format!(":workflow:{}", workflow.fingerprint()));
    }
    if let Some(manual) = &options.manual_streams {
        id.push_str(&format!(
            ":streams:{}",
            crate::workflow::selection_fingerprint(manual)
        ));
    }
    Ok(id)
}

fn plan_part(
    tree: &NormalizedSourceTree,
    selected: SelectedPart<'_>,
    options: &DownloadOptions,
    reserved_paths: &mut ReservedPaths,
) -> BdlResult<Option<DownloadTask>> {
    let item = selected.item;
    let part = selected.part;
    let task_id = planned_task_id(&tree.source.id.0, &part.id, options)?;
    let title = task_title(item, part);
    let video = if options.media_mode.includes_video() {
        Some(select_video_stream(part, options)?)
    } else {
        None
    };
    let audio = if options.media_mode.includes_audio() {
        Some(select_audio_stream(part, options)?)
    } else {
        None
    };
    let mut effective_options = options.clone();
    if let Some(workflow) = &options.workflow {
        effective_options.output_extension = workflow_output_extension(workflow, item, part)?;
    }
    let number_file = selected.part_count > 1
        && selected.part_index > 0
        && !options.naming_template.split('{').skip(1).any(|segment| {
            segment.split_once('}').is_some_and(|(name, _)| {
                (options.naming_template_version == crate::naming::NAMING_VERSION
                    && matches!(name.trim(), "title" | "index"))
                    || matches!(
                        name.trim(),
                        "part_index"
                            | "part_title"
                            | "episode_title"
                            | "cid"
                            | "entry_name"
                            | "flat_name"
                    )
            })
        });
    let output_path = output_path_for(tree, &selected, video, audio, &effective_options)?;

    let mut resources = Vec::with_capacity(2);
    if let Some(video) = video {
        resources.push(media_resource(
            &task_id,
            &output_path,
            DownloadResourceIntent::Video,
            DownloadResourceKind::Video,
            video,
        )?);
    }
    if let Some(audio) = audio {
        resources.push(media_resource(
            &task_id,
            &output_path,
            DownloadResourceIntent::Audio,
            DownloadResourceKind::Audio,
            audio,
        )?);
    }

    let mut archive_assets = options.selected_archive_assets();
    if let Some(processing) = options.processing {
        archive_assets.cover |= processing.embed_cover;
        archive_assets.subtitles |= processing.embed_subtitles;
    }
    if archive_assets != ArchiveAssetSelection::none() {
        resources.extend(complete_archive_resources(
            &task_id,
            &output_path,
            item,
            part,
            archive_assets,
        ));
    }

    // Movie artwork naming recognized without relying on XML image scraping.
    if options
        .workflow
        .as_ref()
        .is_some_and(|w| w.nfo && w.nfo_options.include_cover && w.cover.save)
    {
        for resource in &mut resources {
            if resource.intent == DownloadResourceIntent::Cover {
                let stem = output_path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                let ext = resource
                    .target_path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy();
                resource.target_path = output_path.with_file_name(format!("{stem}-poster.{ext}"));
                resource.temp_path = temp_path_for(&resource.target_path);
            }
        }
    }

    let artifacts = options
        .workflow
        .as_ref()
        .map(|workflow| workflow_artifacts(workflow, &resources, &output_path))
        .unwrap_or_default();
    let task = DownloadTask {
        id: task_id,
        title,
        source_id: tree.source.id.0.clone(),
        status: TaskStatus::Waiting,
        resources,
        output_path,
        export_target: None,
        refresh_intent: media_refresh_intent(tree.source.kind, part, selected.part_index + 1).map(
            |mut intent| {
                intent.cover_url.clone_from(&item.cover_url);
                intent.duration_seconds = part.duration_seconds.or(item.duration_seconds);
                intent
            },
        ),
        media_selection: DownloadTaskMediaSelection {
            grouped_video: item.is_grouped_video() || selected.part_count > 1,
            deferred: None,
            post: None,
            nfo_metadata: crate::nfo::NfoMetadata {
                aid: part.aid,
                owner_mid: item.owner_mid,
                part_index: selected.part_index + 1,
                index: selected.item_index + 1,
                source_title: tree.source.title.clone(),
                date: Local::now().date_naive().to_string(),
                quality: video.map(stream_quality_label).unwrap_or_default(),
                codec: video.map(stream_codec_label).unwrap_or_default().to_owned(),
                source_url: media_refresh_intent(tree.source.kind, part, selected.part_index + 1)
                    .map(|intent| match intent.input {
                        DownloadTaskRefreshInput::VideoBvid { bvid } => format!(
                            "https://www.bilibili.com/video/{bvid}?p={}",
                            selected.part_index + 1
                        ),
                        DownloadTaskRefreshInput::VideoAid { aid } => format!(
                            "https://www.bilibili.com/video/av{aid}?p={}",
                            selected.part_index + 1
                        ),
                        DownloadTaskRefreshInput::BangumiEpisode { ep_id } => {
                            format!("https://www.bilibili.com/bangumi/play/ep{ep_id}")
                        }
                        DownloadTaskRefreshInput::CheeseEpisode { ep_id } => {
                            format!("https://www.bilibili.com/cheese/play/ep{ep_id}")
                        }
                    })
                    .unwrap_or_default(),
                title: item.title.clone(),
                part_title: part.title.clone(),
                uploader: item.owner_name.clone().unwrap_or_default(),
                publish_date: item.publish_date.clone().unwrap_or_default(),
                duration_seconds: part.duration_seconds.or(if selected.part_count == 1 {
                    item.duration_seconds
                } else {
                    None
                }),
                bvid: part.bvid.clone().unwrap_or_default(),
                cid: part.cid,
                ..item.nfo_metadata.clone()
            },
            owned_document_uris: Vec::new(),
            preserved_document_uris: Vec::new(),
            outputs_verified: false,
            workflow: options.workflow.clone(),
            artifacts,
            manual_streams: options.manual_streams.clone(),
            processing: options.processing,
            video_quality: video
                .map(stream_quality_label)
                .unwrap_or_else(|| "none".to_owned()),
            audio_quality: audio
                .map(stream_quality_label)
                .unwrap_or_else(|| "none".to_owned()),
            video_codec: video.map(stream_codec_label).unwrap_or("none").to_owned(),
            video_bandwidth: video.and_then(|stream| stream.bandwidth),
            audio_codec: audio.map(|stream| stream_codec_label(stream).to_owned()),
            audio_bandwidth: audio.and_then(|stream| stream.bandwidth),
            container: effective_options.output_extension.clone(),
        },
        scheduled_at: None,
        speed_limit_bytes_per_second: None,
    };
    let task = if number_file {
        let mut name = OsString::from(format!("{} - ", selected.part_index + 1));
        name.push(task.output_path.file_name().unwrap_or_default());
        let output = crate::naming::with_counter_suffix(
            &task.output_path.with_file_name(name),
            0,
            task.file_stem_byte_limit()?,
        );
        task.with_output_path(output)?
    } else {
        task.limit_file_names()?
    };
    crate::workflow::reserve_task_paths(task, reserved_paths, options.duplicate_naming_strategy)
}

fn workflow_output_extension(
    workflow: &crate::workflow::DownloadWorkflow,
    item: &NormalizedItem,
    part: &NormalizedPart,
) -> BdlResult<String> {
    if workflow.has_media_output() {
        return Ok(workflow.container.clone());
    }
    if workflow.video.enabled && (workflow.video.save || workflow.video.retain_original) {
        return Ok("m4s".into());
    }
    if workflow.audio.enabled && (workflow.audio.save || workflow.audio.retain_original) {
        return Ok(if workflow.audio.save {
            workflow.audio.format.clone()
        } else {
            "m4s".into()
        });
    }
    for (intent, rule) in [
        (DownloadResourceIntent::Cover, &workflow.cover),
        (DownloadResourceIntent::Subtitle, &workflow.subtitles),
        (DownloadResourceIntent::Danmaku, &workflow.danmaku),
    ] {
        if !rule.enabled
            || (!rule.save && !rule.retain_original)
            || !asset_is_available(item, part, intent)
        {
            continue;
        }
        let source = asset_resource("extension", Path::new("output.tmp"), item, part, intent);
        return Ok(if rule.save && rule.format != "original" {
            rule.format.clone()
        } else {
            source
                .target_path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("bin")
                .into()
        });
    }
    if workflow.nfo {
        return Ok("nfo".into());
    }
    Err(BdlError::Planning {
        message: if workflow.subtitles.enabled {
            "没有可下载的字幕。"
        } else {
            "来源没有所选的可下载内容。"
        }
        .into(),
    })
}

/// Derive the full output plan from the task's frozen workflow, before any
/// optional files are skipped or Android export receipts are recorded.
pub fn workflow_artifacts(
    workflow: &crate::workflow::DownloadWorkflow,
    resources: &[DownloadResource],
    output: &Path,
) -> Vec<crate::workflow::DownloadArtifact> {
    use crate::workflow::DownloadArtifact;
    let mut artifacts = Vec::new();
    if workflow.has_media_output() {
        artifacts.push(DownloadArtifact {
            path: output.into(),
            intent: None,
            resource_id: None,
            original: false,
            document_uri: None,
        });
    }
    for resource in resources {
        let (save, retain, format) = match resource.intent {
            DownloadResourceIntent::Video => {
                (workflow.video.save, workflow.video.retain_original, "m4s")
            }
            DownloadResourceIntent::Audio => (
                workflow.audio.save,
                workflow.audio.retain_original,
                workflow.audio.format.as_str(),
            ),
            DownloadResourceIntent::Cover => (
                workflow.cover.save,
                workflow.cover.retain_original,
                workflow.cover.format.as_str(),
            ),
            DownloadResourceIntent::Subtitle => (
                workflow.subtitles.save,
                workflow.subtitles.retain_original,
                workflow.subtitles.format.as_str(),
            ),
            DownloadResourceIntent::Danmaku => (
                workflow.danmaku.save,
                workflow.danmaku.retain_original,
                workflow.danmaku.format.as_str(),
            ),
            DownloadResourceIntent::Nfo => (true, false, "original"),
        };
        if save {
            let mut path = if format == "original" {
                resource.target_path.clone()
            } else {
                resource.target_path.with_extension(format)
            };
            if artifacts.is_empty() {
                path = output.into();
            }
            artifacts.push(DownloadArtifact {
                path,
                intent: Some(resource.intent),
                resource_id: Some(resource.id.clone()),
                original: format == "original" || format == "m4s" || format == "xml",
                document_uri: None,
            });
        }
        if retain
            && !artifacts
                .iter()
                .any(|a| a.resource_id.as_ref() == Some(&resource.id) && a.original)
        {
            let path = if artifacts.is_empty() {
                output.into()
            } else {
                resource.target_path.clone()
            };
            artifacts.push(DownloadArtifact {
                path,
                intent: Some(resource.intent),
                resource_id: Some(resource.id.clone()),
                original: true,
                document_uri: None,
            });
        }
    }
    artifacts
}

fn select_video_stream<'a>(
    part: &'a NormalizedPart,
    options: &DownloadOptions,
) -> BdlResult<&'a MediaStream> {
    if let Some(manual) = &options.manual_streams {
        return manual.resolve(part, MediaKind::Video);
    }
    let streams = streams_by_kind(part, MediaKind::Video)
        .into_iter()
        .filter(|stream| {
            options.video_quality != StreamPreference::Sdr
                || crate::media_preferences::is_sdr(stream.quality)
        })
        .collect::<Vec<_>>();
    options.media_preferences.validate()?;
    let codecs = &options.media_preferences.video_codecs;
    if !options.media_preferences.video.is_empty()
        && matches!(
            options.video_quality,
            StreamPreference::Best | StreamPreference::Sdr
        )
    {
        options.media_preferences.validate()?;
        for rule in &options.media_preferences.video {
            let matching = streams
                .iter()
                .copied()
                .filter(|stream| rule.matches(stream))
                .collect();
            if let Some(stream) = preferred_codec_streams(matching, codecs)
                .into_iter()
                .max_by_key(|stream| stream_selection_rank(stream))
            {
                return Ok(stream);
            }
        }
        return select_stream_by_quality(
            preferred_codec_streams(streams, codecs),
            StreamPreference::Best,
            MissingQualityPolicy::Lower,
            "视频",
            &part.title,
        );
    }
    let codec_matches = if !codecs.is_empty() || options.video_codec == StreamCodec::Auto {
        Vec::new()
    } else {
        streams
            .iter()
            .copied()
            .filter(|stream| stream.codec == options.video_codec)
            .collect::<Vec<_>>()
    };
    let candidates = if codec_matches.is_empty() {
        streams
    } else {
        codec_matches
    };

    select_stream_by_quality(
        preferred_codec_streams(candidates, codecs),
        options.video_quality,
        options.missing_quality_policy,
        "视频",
        &part.title,
    )
}

fn select_audio_stream<'a>(
    part: &'a NormalizedPart,
    options: &DownloadOptions,
) -> BdlResult<&'a MediaStream> {
    options.media_preferences.validate()?;
    if let Some(manual) = &options.manual_streams {
        return manual.resolve(part, MediaKind::Audio);
    }
    let codecs = &options.media_preferences.audio_codecs;
    let streams = streams_by_kind(part, MediaKind::Audio);
    let streams = preferred_codec_streams(streams, codecs);
    if !options.media_preferences.audio.is_empty()
        && options.audio_quality == StreamPreference::Best
    {
        options.media_preferences.validate()?;
        for quality in &options.media_preferences.audio {
            if let Some(stream) = streams
                .iter()
                .copied()
                .filter(|stream| {
                    quality == "best"
                        || quality
                            .parse::<u32>()
                            .is_ok_and(|quality| stream.quality == StreamQuality::Quality(quality))
                })
                .max_by_key(|stream| stream_selection_rank(stream))
            {
                return Ok(stream);
            }
        }
        return select_stream_by_quality(
            streams,
            StreamPreference::Best,
            MissingQualityPolicy::Lower,
            "音频",
            &part.title,
        );
    }
    select_stream_by_quality(
        streams,
        options.audio_quality,
        options.missing_quality_policy,
        "音频",
        &part.title,
    )
}

// Resolution/fidelity remains the primary choice. For each quality, retain only
// the first available codec from the independent encoding order.
fn preferred_codec_streams<'a>(
    streams: Vec<&'a MediaStream>,
    codecs: &[StreamCodec],
) -> Vec<&'a MediaStream> {
    if codecs.is_empty() {
        return streams;
    }
    streams
        .iter()
        .copied()
        .filter(|stream| {
            let rank = codecs
                .iter()
                .position(|codec| *codec == stream.codec)
                .unwrap_or(codecs.len());
            !streams.iter().any(|other| {
                other.quality == stream.quality
                    && codecs
                        .iter()
                        .position(|codec| *codec == other.codec)
                        .unwrap_or(codecs.len())
                        < rank
            })
        })
        .collect()
}

fn streams_by_kind(part: &NormalizedPart, kind: MediaKind) -> Vec<&MediaStream> {
    part.streams
        .iter()
        .filter(|stream| stream.kind == kind)
        .collect()
}

fn select_stream_by_quality<'a>(
    streams: Vec<&'a MediaStream>,
    preference: StreamPreference,
    missing_policy: MissingQualityPolicy,
    stream_label: &str,
    part_title: &str,
) -> BdlResult<&'a MediaStream> {
    if streams.is_empty() {
        return Err(BdlError::Planning {
            message: if preference == StreamPreference::Sdr {
                format!("`{part_title}` 没有可用的 SDR 视频轨道，请选择其他画质后重试。")
            } else {
                format!("`{part_title}` 缺少{stream_label}流，请重新解析后再试。")
            },
        });
    }

    match preference {
        StreamPreference::Sdr => streams
            .into_iter()
            .filter(|stream| {
                stream.kind == MediaKind::Video && crate::media_preferences::is_sdr(stream.quality)
            })
            .max_by_key(|stream| stream_selection_rank(stream))
            .ok_or_else(|| BdlError::Planning {
                message: format!("`{part_title}` 没有可用的 SDR 视频轨道，请选择其他画质后重试。"),
            }),
        StreamPreference::Best => streams
            .into_iter()
            .max_by_key(|stream| stream_selection_rank(stream))
            .ok_or_else(|| BdlError::Planning {
                message: format!("`{part_title}` 缺少{stream_label}流，请重新解析后再试。"),
            }),
        StreamPreference::Quality(target) => {
            select_target_quality(streams, target, missing_policy, stream_label, part_title)
        }
    }
}

fn select_target_quality<'a>(
    streams: Vec<&'a MediaStream>,
    target: u32,
    missing_policy: MissingQualityPolicy,
    stream_label: &str,
    part_title: &str,
) -> BdlResult<&'a MediaStream> {
    if let Some(exact) = streams
        .iter()
        .copied()
        .filter(|stream| stream_quality_rank(stream.quality) == target)
        .max_by_key(|stream| stream_selection_rank(stream))
    {
        return Ok(exact);
    }

    if missing_policy == MissingQualityPolicy::Lower {
        let lower_or_equal = streams
            .iter()
            .copied()
            .filter(|stream| {
                media_quality_rank(stream.kind, stream.quality)
                    <= media_quality_rank(stream.kind, StreamQuality::Quality(target))
            })
            .max_by_key(|stream| stream_selection_rank(stream));

        return lower_or_equal
            .or_else(|| {
                streams
                    .iter()
                    .copied()
                    .min_by_key(|stream| stream_selection_rank(stream))
            })
            .ok_or_else(|| BdlError::Planning {
                message: format!("`{part_title}` 缺少{stream_label}流，请重新解析后再试。"),
            });
    }

    let action = match missing_policy {
        MissingQualityPolicy::Skip => "已按设置跳过创建任务",
        MissingQualityPolicy::Ask => "需要用户确认后再创建任务",
        MissingQualityPolicy::Lower => unreachable!("lower policy handled above"),
    };

    let target = target.to_string();
    let target_label = crate::naming::quality_label(&target);
    Err(BdlError::Planning {
        message: format!("`{part_title}` 没有 {target_label} 的{stream_label}流，{action}。"),
    })
}

fn media_resource(
    task_id: &str,
    output_path: &Path,
    intent: DownloadResourceIntent,
    kind: DownloadResourceKind,
    stream: &MediaStream,
) -> BdlResult<DownloadResource> {
    if stream.urls.is_empty() {
        return Err(BdlError::Planning {
            message: format!("`{}` 没有可用下载地址，请重新解析后再试。", stream.id),
        });
    }

    let suffix = resource_suffix(intent);
    let target_path = sibling_resource_path(output_path, suffix, Some("m4s"));
    Ok(DownloadResource {
        id: format!("{task_id}:resource:{suffix}"),
        kind,
        intent,
        current_urls: stream.urls.clone(),
        headers: stream.headers.clone(),
        temp_path: temp_path_for(&target_path),
        target_path,
        status: ResourceStatus::Pending,
    })
}

fn media_refresh_intent(
    source_kind: SourceKind,
    part: &NormalizedPart,
    page_number: usize,
) -> Option<DownloadTaskRefreshIntent> {
    match source_kind {
        SourceKind::Bangumi => episode_refresh_intent(part, "bangumi")
            .or_else(|| video_refresh_intent(part, page_number)),
        SourceKind::Cheese => episode_refresh_intent(part, "cheese")
            .or_else(|| video_refresh_intent(part, page_number)),
        SourceKind::Video
        | SourceKind::WatchLater
        | SourceKind::Favorite
        | SourceKind::Collection
        | SourceKind::Series
        | SourceKind::Uploader
        | SourceKind::Unknown => video_refresh_intent(part, page_number)
            .or_else(|| episode_refresh_intent(part, "bangumi"))
            .or_else(|| episode_refresh_intent(part, "cheese")),
    }
}

fn video_refresh_intent(
    part: &NormalizedPart,
    page_number: usize,
) -> Option<DownloadTaskRefreshIntent> {
    let cid = part.cid?;
    let input = if let Some(bvid) = part.bvid.as_ref().filter(|value| !value.is_empty()) {
        DownloadTaskRefreshInput::VideoBvid { bvid: bvid.clone() }
    } else {
        DownloadTaskRefreshInput::VideoAid { aid: part.aid? }
    };

    Some(DownloadTaskRefreshIntent {
        input,
        cid,
        page_number: u32::try_from(page_number).ok(),
        cover_url: None,
        duration_seconds: None,
    })
}

fn episode_refresh_intent(part: &NormalizedPart, kind: &str) -> Option<DownloadTaskRefreshIntent> {
    let cid = part.cid?;
    let part_key = part.id.0.strip_prefix("part:")?;
    let mut segments = part_key.split(':');
    if segments.next()? != kind {
        return None;
    }

    let _season_id = parse_positive_u64(segments.next()?)?;
    let ep_id = parse_positive_u64(segments.next()?)?;
    let input = match kind {
        "bangumi" => DownloadTaskRefreshInput::BangumiEpisode { ep_id },
        "cheese" => DownloadTaskRefreshInput::CheeseEpisode { ep_id },
        _ => return None,
    };

    Some(DownloadTaskRefreshIntent {
        input,
        cid,
        page_number: None,
        cover_url: None,
        duration_seconds: None,
    })
}

fn complete_archive_resources(
    task_id: &str,
    output_path: &Path,
    item: &NormalizedItem,
    part: &NormalizedPart,
    selection: ArchiveAssetSelection,
) -> Vec<DownloadResource> {
    [
        DownloadResourceIntent::Cover,
        DownloadResourceIntent::Subtitle,
        DownloadResourceIntent::Danmaku,
        DownloadResourceIntent::Nfo,
    ]
    .into_iter()
    .filter(|intent| selection.includes(*intent) && asset_is_available(item, part, *intent))
    .map(|intent| asset_resource(task_id, output_path, item, part, intent))
    .collect()
}

fn asset_is_available(
    item: &NormalizedItem,
    part: &NormalizedPart,
    intent: DownloadResourceIntent,
) -> bool {
    match intent {
        DownloadResourceIntent::Cover => {
            part_asset(part, intent).is_some_and(|asset| !asset.urls.is_empty())
                || item
                    .cover_url
                    .as_ref()
                    .is_some_and(|url| !url.trim().is_empty())
        }
        DownloadResourceIntent::Subtitle | DownloadResourceIntent::Danmaku => {
            part_asset(part, intent).is_some_and(|asset| !asset.urls.is_empty())
        }
        DownloadResourceIntent::Nfo => true,
        DownloadResourceIntent::Video | DownloadResourceIntent::Audio => false,
    }
}

fn asset_resource(
    task_id: &str,
    output_path: &Path,
    item: &NormalizedItem,
    part: &NormalizedPart,
    intent: DownloadResourceIntent,
) -> DownloadResource {
    let suffix = resource_suffix(intent);
    let asset = part_asset(part, intent);
    let current_urls = asset_urls(item, asset, intent);
    let inferred_format = asset
        .and_then(|asset| asset.format.clone())
        .or_else(|| infer_asset_extension(intent, &current_urls));
    let target_path = sibling_resource_path(output_path, suffix, inferred_format.as_deref());
    DownloadResource {
        id: format!("{task_id}:resource:{suffix}"),
        kind: DownloadResourceKind::Asset,
        intent,
        current_urls,
        headers: asset.map(|asset| asset.headers.clone()).unwrap_or_default(),
        temp_path: temp_path_for(&target_path),
        target_path,
        status: ResourceStatus::Pending,
    }
}

fn infer_asset_extension(intent: DownloadResourceIntent, urls: &[String]) -> Option<String> {
    if intent != DownloadResourceIntent::Cover {
        return None;
    }

    urls.iter().find_map(|value| {
        let url = Url::parse(value).ok()?;
        let extension = Path::new(url.path())
            .extension()?
            .to_str()?
            .to_ascii_lowercase();
        matches!(
            extension.as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "avif" | "gif"
        )
        .then_some(extension)
    })
}

fn output_path_for(
    tree: &NormalizedSourceTree,
    selected: &SelectedPart<'_>,
    video: Option<&MediaStream>,
    audio: Option<&MediaStream>,
    options: &DownloadOptions,
) -> BdlResult<PathBuf> {
    let item = selected.item;
    let part = selected.part;
    let today = Local::now().date_naive().to_string();
    let representative_stream = video.or(audio);
    if representative_stream.is_none() && options.workflow.is_none() {
        return Err(BdlError::Planning {
            message: format!("`{}` 没有可下载的媒体流。", part.title),
        });
    }
    let quality_label = representative_stream
        .map(stream_quality_label)
        .unwrap_or_else(|| "none".into());
    let codec_label = video.map(stream_codec_label).unwrap_or("none");
    let collection = item.collection.as_ref();
    let (parent, single_title, entry_index) = match tree.source.kind {
        SourceKind::Bangumi | SourceKind::Cheese => {
            let episode = part
                .title
                .strip_prefix(&tree.source.title)
                .and_then(|rest| rest.strip_prefix(" · "))
                .unwrap_or(&part.title);
            (
                tree.source.title.as_str(),
                episode,
                item.episode_number.unwrap_or(selected.item_index + 1),
            )
        }
        _ if selected.part_count > 1 => (
            item.title.as_str(),
            part.title.as_str(),
            selected.part_index + 1,
        ),
        SourceKind::Video | SourceKind::Unknown => (
            collection.map_or("", |c| c.title.as_str()),
            item.title.as_str(),
            collection.and_then(|c| c.index).unwrap_or(1),
        ),
        _ => (
            tree.source.title.as_str(),
            item.title.as_str(),
            if item.nfo_metadata.index > 0 {
                item.nfo_metadata.index
            } else {
                selected.item_index + 1
            },
        ),
    };
    let context = NamingContext {
        version: options.naming_template_version,
        group: collection
            .and_then(|c| c.section.as_deref())
            .unwrap_or_default(),
        parent,
        single_title,
        entry_index,
        source_kind: Some(tree.source.kind),
        part_count: selected.part_count,
        title: &item.title,
        part_title: &part.title,
        part_index: selected.part_index + 1,
        bvid: part.bvid.as_deref(),
        aid: part.aid,
        cid: part.cid,
        owner_name: item.owner_name.as_deref(),
        owner_mid: item.owner_mid,
        series_title: Some(&tree.source.title),
        season_index: None,
        episode_index: Some(selected.item_index + 1),
        collection_title: Some(&tree.source.title),
        index: Some(selected.item_index + 1),
        quality: Some(&quality_label),
        codec: Some(codec_label),
        date: Some(&today),
        publish_date: item.publish_date.as_deref(),
        ext: &options.output_extension,
    };
    Ok(options
        .output_dir
        .join(render_output_path(&options.naming_template, &context)?))
}

fn sibling_resource_path(output_path: &Path, suffix: &str, extension: Option<&str>) -> PathBuf {
    let stem = output_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("untitled");
    let file_name = match extension {
        Some(extension) => format!("{stem}.{suffix}.{extension}"),
        None => format!("{stem}.{suffix}"),
    };

    output_path.with_file_name(file_name)
}

fn part_asset(part: &NormalizedPart, intent: DownloadResourceIntent) -> Option<&DerivedAsset> {
    let kind = match intent {
        DownloadResourceIntent::Cover => AssetKind::Cover,
        DownloadResourceIntent::Subtitle => AssetKind::Subtitle,
        DownloadResourceIntent::Danmaku => AssetKind::Danmaku,
        DownloadResourceIntent::Nfo => AssetKind::Nfo,
        DownloadResourceIntent::Video | DownloadResourceIntent::Audio => return None,
    };

    part.assets.iter().find(|asset| asset.kind == kind)
}

fn asset_urls(
    item: &NormalizedItem,
    asset: Option<&DerivedAsset>,
    intent: DownloadResourceIntent,
) -> Vec<String> {
    match intent {
        DownloadResourceIntent::Cover => asset
            .map(|asset| asset.urls.clone())
            .unwrap_or_default()
            .into_iter()
            .chain(item.cover_url.iter().cloned())
            .collect(),
        DownloadResourceIntent::Subtitle | DownloadResourceIntent::Danmaku => {
            asset.map(|asset| asset.urls.clone()).unwrap_or_default()
        }
        DownloadResourceIntent::Video
        | DownloadResourceIntent::Audio
        | DownloadResourceIntent::Nfo => Vec::new(),
    }
}

fn temp_path_for(target_path: &Path) -> PathBuf {
    let mut value = OsString::from(target_path.as_os_str());
    value.push(".bdlpart");
    PathBuf::from(value)
}

fn task_title(item: &NormalizedItem, part: &NormalizedPart) -> String {
    if part.title.trim().is_empty() || part.title == item.title {
        item.title.clone()
    } else {
        format!("{} - {}", item.title, part.title)
    }
}

fn resource_suffix(intent: DownloadResourceIntent) -> &'static str {
    match intent {
        DownloadResourceIntent::Video => "video",
        DownloadResourceIntent::Audio => "audio",
        DownloadResourceIntent::Cover => "cover",
        DownloadResourceIntent::Subtitle => "subtitle",
        DownloadResourceIntent::Danmaku => "danmaku",
        DownloadResourceIntent::Nfo => "nfo",
    }
}

fn stream_selection_rank(stream: &MediaStream) -> (u32, u64) {
    (
        media_quality_rank(stream.kind, stream.quality),
        stream.bandwidth.unwrap_or_default(),
    )
}

fn media_quality_rank(kind: MediaKind, quality: StreamQuality) -> u32 {
    if kind == MediaKind::Audio {
        // Platform IDs are identifiers, not fidelity scores. Explicit audio rules can
        // override this default preference for lossless, Dolby, then ordinary AAC.
        return match quality {
            StreamQuality::Best => u32::MAX,
            StreamQuality::Quality(30251) => 6,
            StreamQuality::Quality(30250) => 5,
            StreamQuality::Quality(30255) => 4,
            StreamQuality::Quality(30280) => 3,
            StreamQuality::Quality(30232) => 2,
            StreamQuality::Quality(30216) => 1,
            StreamQuality::Quality(_) => 0,
        };
    }
    stream_quality_rank(quality)
}

fn stream_quality_rank(quality: StreamQuality) -> u32 {
    match quality {
        crate::model::StreamQuality::Best => u32::MAX,
        crate::model::StreamQuality::Quality(value) => value,
    }
}

fn parse_positive_u64(value: &str) -> Option<u64> {
    value.parse::<u64>().ok().filter(|value| *value > 0)
}

fn stream_quality_label(stream: &MediaStream) -> String {
    match stream.quality {
        crate::model::StreamQuality::Best => "best".to_owned(),
        crate::model::StreamQuality::Quality(value) => value.to_string(),
    }
}

fn stream_codec_label(stream: &MediaStream) -> &'static str {
    stream.codec.as_str()
}
