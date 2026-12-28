//! Build and validate a request's immutable download options for estimation,
//! immediate submission and background preparation.
use crate::command_error::{CommandError, CommandResult};
use crate::state::SettingsSnapshot;
use bdl_core::planner::streams::ManualStreams;
use bdl_core::planner::{
    ArchiveMode, DownloadMediaMode, DownloadOptions, MissingQualityPolicy, StreamPreference,
    parse_stream_codec,
};
use bdl_core::public_error::ErrorCode;
use bdl_core::queue::{DownloadTask, DuplicateTaskPolicy, TaskStatus};
use bdl_core::settings::{
    DocumentTreeDirectory, validate_embedding_container, validate_speed_limit,
};
use bdl_core::{BdlError, BdlResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SelectionCreateTasksRequest {
    pub manual_streams: Option<ManualStreams>,
    pub download_workflow: Option<bdl_core::workflow::DownloadWorkflow>,
    pub download_preset_id: Option<String>,
    pub source_id: String,
    pub part_ids: Vec<String>,
    pub output_dir: Option<String>,
    pub document_tree_output: Option<DocumentTreeDirectory>,
    pub archive_mode: Option<String>,
    pub output_extension: Option<String>,
    pub subtitle_format: Option<bdl_core::subtitles::SubtitleFormat>,
    pub danmaku_format: Option<bdl_core::danmaku::DanmakuFormat>,
    pub naming_template: Option<String>,
    pub naming_template_version: Option<u8>,
    pub duplicate_naming_strategy: Option<bdl_core::naming::DuplicateNamingStrategy>,
    pub archive_assets: Option<bdl_core::planner::ArchiveAssetSelection>,
    pub retain_raw_streams: Option<bool>,
    pub embed_cover: Option<bool>,
    pub embed_subtitles: Option<bool>,
    pub missing_quality_policy: Option<String>,
    pub media_mode: Option<String>,
    pub quality: Option<String>,
    pub audio_quality: Option<String>,
    pub codec: Option<String>,
    pub media_preferences: Option<bdl_core::media_preferences::MediaPreferences>,
    pub scheduled_at: Option<String>,
    pub speed_limit_bytes_per_second: Option<u64>,
    #[serde(default)]
    pub duplicate_policy: DuplicateTaskPolicy,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SelectionEstimateSizeRequest {
    pub download_workflow: Option<bdl_core::workflow::DownloadWorkflow>,
    pub download_preset_id: Option<String>,
    pub source_id: String,
    pub part_ids: Vec<String>,
    pub missing_quality_policy: Option<String>,
    pub media_mode: Option<String>,
    pub quality: Option<String>,
    pub audio_quality: Option<String>,
    pub codec: Option<String>,
    pub media_preferences: Option<bdl_core::media_preferences::MediaPreferences>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateTaskMatch {
    pub proposed_task_id: String,
    pub title: String,
    pub existing_task_id: String,
    pub existing_status: TaskStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelectionCreateTasksResult {
    #[serde(serialize_with = "crate::queue_view::serialize_tasks")]
    pub created: Vec<DownloadTask>,
    pub duplicates: Vec<DuplicateTaskMatch>,
    pub skipped_existing: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unavailable: Vec<PreparationFailure>,
    pub requires_confirmation: bool,
}

#[derive(Default, Serialize)]
pub struct BackgroundEnqueueResult {
    #[serde(serialize_with = "crate::queue_view::serialize_tasks")]
    pub created: Vec<DownloadTask>,
    pub skipped: usize,
    pub processed_part_ids: Vec<String>,
    pub failures: Vec<PreparationFailure>,
    pub blocked: Option<CommandError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparationFailure {
    pub part_id: String,
    pub title: String,
    pub error: CommandError,
}

pub(crate) fn preset_workflow(
    settings: &SettingsSnapshot,
    id: &str,
) -> CommandResult<bdl_core::workflow::DownloadWorkflow> {
    let preset = settings
        .download_presets
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueuePresetMissing,
                "下载预设已不存在，请重新选择。",
            )
        })?;
    Ok(preset.resolved_workflow(settings))
}

pub(crate) fn estimate_download_options(
    request: &SelectionEstimateSizeRequest,
    settings: &SettingsSnapshot,
) -> CommandResult<DownloadOptions> {
    let mut options = DownloadOptions::new(PathBuf::from("downloads"));
    if let Some(id) = &request.download_preset_id {
        preset_workflow(settings, id)?.apply(&mut options)?;
    } else if let Some(workflow) = &request.download_workflow {
        workflow.apply(&mut options)?;
    } else {
        apply_media_options(
            &mut options,
            MediaOptionOverrides {
                media_mode: selected_media_mode(request.media_mode.as_deref(), settings)?,
                quality: request.quality.as_deref(),
                audio_quality: request.audio_quality.as_deref(),
                codec: request.codec.as_deref(),
                missing_quality_policy: request.missing_quality_policy.as_deref(),
                media_preferences: request.media_preferences.as_ref(),
            },
            settings,
        )?;
    }
    Ok(options)
}

pub(crate) fn download_options_from_request(
    request: &SelectionCreateTasksRequest,
    settings: &SettingsSnapshot,
    output_dir_override: Option<PathBuf>,
) -> CommandResult<DownloadOptions> {
    let output_dir = output_dir_override.unwrap_or_else(|| {
        request
            .output_dir
            .as_deref()
            .or(settings.download_dir.as_deref())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("downloads"))
    });

    let archive_mode = parse_archive_mode(
        request
            .archive_mode
            .as_deref()
            .unwrap_or(&settings.archive_mode),
    )?;

    let mut options = DownloadOptions::new(output_dir).with_archive_mode(archive_mode);
    options.naming_template_version = if request.naming_template.is_some() {
        request
            .naming_template_version
            .unwrap_or(bdl_core::naming::LEGACY_NAMING_VERSION)
    } else {
        settings.naming_template_version
    };
    bdl_core::naming::validate_naming_version(options.naming_template_version)?;
    let workflow = if let Some(manual) = &request.manual_streams {
        if request.part_ids.len() != 1
            || request.part_ids[0] != manual.part_id.0
            || request.download_preset_id.is_some()
            || request.download_workflow.is_some()
        {
            return Err(BdlError::classified(
                ErrorCode::QueueSelectionChanged,
                "请重新打开单集的媒体流详情并选择。",
            )
            .into());
        }
        options.manual_streams = Some(manual.clone());
        Some(manual.workflow(request.output_extension.as_deref().unwrap_or("mp4")))
    } else if let Some(id) = &request.download_preset_id {
        Some(preset_workflow(settings, id)?)
    } else {
        request.download_workflow.clone()
    };
    if let Some(workflow) = workflow {
        #[cfg(target_os = "android")]
        if (workflow.cover.enabled
            && workflow.cover.embed
            && (!workflow.has_mp3_output()
                || (workflow.has_media_output() && workflow.container == "mkv")))
            || (workflow.subtitles.enabled && workflow.subtitles.embed)
        {
            return Err(BdlError::classified(
                ErrorCode::SettingsEmbeddingContainer,
                "Android 仅支持在 MP3 中嵌入封面，视频附件请保存独立文件。",
            )
            .into());
        }
        workflow.apply(&mut options)?;
    } else {
        apply_direct_options(&mut options, request, settings)?;
    }
    options.naming_template = request
        .naming_template
        .clone()
        .unwrap_or_else(|| settings.naming_template.clone());
    options.duplicate_naming_strategy = request
        .duplicate_naming_strategy
        .unwrap_or(settings.duplicate_naming_strategy);
    bdl_core::naming::validate_template(&options.naming_template)?;
    Ok(options)
}

fn selected_media_mode(
    value: Option<&str>,
    settings: &SettingsSnapshot,
) -> BdlResult<DownloadMediaMode> {
    value
        .map(DownloadMediaMode::parse)
        .transpose()
        .map(|mode| mode.unwrap_or(settings.media_mode))
}

fn apply_direct_options(
    options: &mut DownloadOptions,
    request: &SelectionCreateTasksRequest,
    settings: &SettingsSnapshot,
) -> CommandResult<()> {
    let media_mode = selected_media_mode(request.media_mode.as_deref(), settings)?;
    let audio_only = media_mode == DownloadMediaMode::AudioOnly;
    let output_extension = request
        .output_extension
        .as_deref()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            if audio_only {
                settings.audio_output_format.clone()
            } else {
                settings.output_extension.clone()
            }
        });
    if (audio_only && !matches!(output_extension.as_str(), "m4s" | "mp3"))
        || (!audio_only && !matches!(output_extension.as_str(), "mp4" | "mkv"))
    {
        return Err(BdlError::classified(
            ErrorCode::SettingsContainer,
            "仅音频请选择 m4s 或 MP3；包含视频请选择 MP4 或 MKV。",
        )
        .into());
    }
    options.archive_assets = request.archive_assets.unwrap_or(settings.archive_assets);
    let processing = bdl_core::queue::TaskProcessingOptions {
        retain_raw_streams: !(audio_only && output_extension == "m4s")
            && request
                .retain_raw_streams
                .unwrap_or(settings.retain_raw_streams),
        embed_cover: !audio_only && request.embed_cover.unwrap_or(settings.embed_cover),
        embed_subtitles: !audio_only && request.embed_subtitles.unwrap_or(settings.embed_subtitles),
        archive_assets: Some(options.selected_archive_assets()),
        subtitle_format: Some(request.subtitle_format.unwrap_or(settings.subtitle_format)),
        danmaku_format: Some(request.danmaku_format.unwrap_or(settings.danmaku_format)),
    };
    options.processing = Some(processing);
    validate_embedding_container(
        &output_extension,
        processing.embed_cover,
        processing.embed_subtitles,
    )?;
    options.output_extension = output_extension;
    apply_media_options(
        options,
        MediaOptionOverrides {
            media_mode,
            quality: request.quality.as_deref(),
            audio_quality: request.audio_quality.as_deref(),
            codec: request.codec.as_deref(),
            missing_quality_policy: request.missing_quality_policy.as_deref(),
            media_preferences: request.media_preferences.as_ref(),
        },
        settings,
    )
}

struct MediaOptionOverrides<'a> {
    media_mode: DownloadMediaMode,
    quality: Option<&'a str>,
    audio_quality: Option<&'a str>,
    codec: Option<&'a str>,
    missing_quality_policy: Option<&'a str>,
    media_preferences: Option<&'a bdl_core::media_preferences::MediaPreferences>,
}

fn apply_media_options(
    options: &mut DownloadOptions,
    overrides: MediaOptionOverrides<'_>,
    settings: &SettingsSnapshot,
) -> CommandResult<()> {
    options.media_mode = overrides.media_mode;
    options.video_quality =
        StreamPreference::parse_video(overrides.quality.unwrap_or(&settings.quality))?;
    options.audio_quality = StreamPreference::parse(
        overrides.audio_quality.unwrap_or(&settings.audio_quality),
        "音频质量",
    )?;
    options.video_codec = parse_stream_codec(overrides.codec.unwrap_or(&settings.codec))?;
    options.missing_quality_policy = MissingQualityPolicy::parse(
        overrides
            .missing_quality_policy
            .unwrap_or(&settings.missing_quality_policy),
    )?;
    options.media_preferences = overrides
        .media_preferences
        .cloned()
        .unwrap_or_else(|| settings.media_preferences.clone());
    options.media_preferences.validate()?;
    Ok(())
}

pub(crate) fn resolve_download_directory(configured: Option<&str>) -> BdlResult<PathBuf> {
    let candidate = configured
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("downloads"));
    if candidate.is_absolute() {
        Ok(candidate)
    } else {
        Ok(std::env::current_dir()?.join(candidate))
    }
}

pub(crate) fn parse_future_schedule(
    value: Option<&str>,
    now: DateTime<Utc>,
) -> BdlResult<Option<DateTime<Utc>>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let scheduled_at = DateTime::parse_from_rfc3339(value)
        .map_err(|error| {
            BdlError::caused_by(
                ErrorCode::QueueInvalidStartTime,
                format!("开始时间格式无效：{error}"),
                error,
            )
        })?
        .with_timezone(&Utc);
    if scheduled_at <= now {
        return Err(BdlError::classified(
            ErrorCode::QueueInvalidStartTime,
            "开始时间必须晚于当前时间。",
        ));
    }
    Ok(Some(scheduled_at))
}

pub(crate) fn parse_speed_limit(value: Option<u64>) -> CommandResult<Option<u64>> {
    let value = value.filter(|limit| *limit > 0);
    validate_speed_limit(value, bdl_core::settings::SpeedLimitScope::Task)?;
    Ok(value)
}

fn parse_archive_mode(value: &str) -> CommandResult<ArchiveMode> {
    match value {
        "fast" => Ok(ArchiveMode::Fast),
        "complete_archive" => Ok(ArchiveMode::CompleteArchive),
        "custom" => Ok(ArchiveMode::Custom),
        other => Err(CommandError {
            detail: None,
            problem: Some(Box::new(ErrorCode::InputArchiveMode.into())),
            code: "invalid_archive_mode".to_owned(),
            message: format!("unknown archive mode `{other}`"),
        }),
    }
}
