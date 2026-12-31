use serde::{Deserialize, Serialize};

use crate::error::BdlResult;
use crate::naming::{
    DEFAULT_NAMING_TEMPLATE, DuplicateNamingStrategy, FLAT_NAMING_TEMPLATE, LEGACY_NAMING_VERSION,
    NAMING_VERSION, validate_template,
};
use crate::planner::{
    ArchiveAssetSelection, MissingQualityPolicy, StreamPreference, parse_stream_codec,
};

const MAX_SPEED_LIMIT_BYTES_PER_SECOND: u64 = 10 * 1024 * 1024 * 1024;
pub const MAX_CONCURRENT_DOWNLOADS: usize = 16;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    #[default]
    System,
    Direct,
    Custom,
}

impl ProxyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Direct => "direct",
            Self::Custom => "custom",
        }
    }

    pub fn configure_client(
        self,
        builder: reqwest::ClientBuilder,
        proxy_url: Option<&str>,
    ) -> BdlResult<reqwest::ClientBuilder> {
        let builder = bpi_rs::client::with_bundled_roots(builder);
        match self {
            Self::System => Ok(builder),
            Self::Direct => Ok(builder.no_proxy()),
            Self::Custom => Ok(builder.proxy(custom_proxy(proxy_url)?)),
        }
    }

    pub fn configure_bilibili_client(
        self,
        builder: bpi_rs::client::BpiClientBuilder,
        proxy_url: Option<&str>,
    ) -> BdlResult<bpi_rs::client::BpiClientBuilder> {
        match self {
            Self::System => Ok(builder.no_proxy(false)),
            Self::Direct => Ok(builder.no_proxy(true)),
            Self::Custom => Ok(builder.no_proxy(true).proxy(custom_proxy(proxy_url)?)),
        }
    }
}

fn custom_proxy(proxy_url: Option<&str>) -> BdlResult<reqwest::Proxy> {
    let address = required_proxy_url(proxy_url)?;
    validate_proxy_url(Some(address))?;
    reqwest::Proxy::all(address).map_err(|_| {
        crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsProxyInvalid,
            "代理地址无效。",
        )
    })
}

fn legacy_settings_schema_version() -> u16 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParseRules {
    pub auto_parse: bool,
    #[serde(alias = "cooldown_min_seconds")]
    pub interval_seconds: u64,
}

impl Default for ParseRules {
    fn default() -> Self {
        Self {
            auto_parse: false,
            interval_seconds: 2,
        }
    }
}

impl ParseRules {
    pub fn validate(&self) -> BdlResult<()> {
        if !(1..=120).contains(&self.interval_seconds) {
            return Err(crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsParsePacing,
                "翻页间隔需为 1～120 秒。",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamingPreset {
    pub id: String,
    pub name: String,
    pub template: String,
    #[serde(default = "current_naming_version")]
    pub template_version: u8,
}

fn current_naming_version() -> u8 {
    NAMING_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentTreeDirectory {
    pub tree_uri: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    #[serde(default = "legacy_settings_schema_version")]
    pub settings_schema_version: u16,
    #[serde(default)]
    pub clipboard_monitor_enabled: bool,
    pub usage_notice_acknowledged: bool,
    pub auto_check_updates: bool,
    pub theme_preference: String,
    pub tray_enabled: bool,
    pub close_to_tray: bool,
    pub download_dir: Option<String>,
    pub document_tree_output: Option<DocumentTreeDirectory>,
    pub parse_rules: ParseRules,
    pub naming_template: String,
    pub naming_template_version: u8,
    pub naming_presets: Vec<NamingPreset>,
    #[serde(default)]
    pub download_presets: Vec<crate::workflow::DownloadPreset>,
    pub selected_download_preset: String,
    pub quality: String,
    pub archive_mode: String,
    pub archive_assets: ArchiveAssetSelection,
    pub output_extension: String,
    pub media_mode: crate::planner::DownloadMediaMode,
    pub audio_output_format: String,
    pub subtitle_format: crate::subtitles::SubtitleFormat,
    pub danmaku_format: crate::danmaku::DanmakuFormat,
    pub duplicate_naming_strategy: DuplicateNamingStrategy,
    pub audio_quality: String,
    pub codec: String,
    pub media_preferences: crate::media_preferences::MediaPreferences,
    pub missing_quality_policy: String,
    pub ffmpeg_path: Option<String>,
    pub retain_raw_streams: bool,
    pub embed_cover: bool,
    pub embed_subtitles: bool,
    pub proxy_mode: ProxyMode,
    pub proxy_url: Option<String>,
    pub log_level: String,
    pub data_dir: Option<String>,
    pub concurrent_tasks: usize,
    pub task_start_interval_seconds: u32,
    pub retry_count: usize,
    pub segment_count: usize,
    pub global_speed_limit_bytes_per_second: Option<u64>,
    pub startup_auto_recovery: bool,
    pub auto_refresh_expired_urls: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            settings_schema_version: 5,
            clipboard_monitor_enabled: false,
            usage_notice_acknowledged: false,
            auto_check_updates: false,
            theme_preference: "system".to_owned(),
            tray_enabled: false,
            close_to_tray: false,
            download_dir: None,
            document_tree_output: None,
            parse_rules: ParseRules::default(),
            naming_template: DEFAULT_NAMING_TEMPLATE.to_owned(),
            naming_template_version: NAMING_VERSION,
            naming_presets: Vec::new(),
            download_presets: crate::workflow::builtin_presets(),
            selected_download_preset: "video".into(),
            quality: "best".to_owned(),
            archive_mode: "fast".to_owned(),
            archive_assets: ArchiveAssetSelection::all(),
            output_extension: "mp4".to_owned(),
            media_mode: crate::planner::DownloadMediaMode::default(),
            audio_output_format: "m4s".to_owned(),
            subtitle_format: crate::subtitles::SubtitleFormat::default(),
            danmaku_format: crate::danmaku::DanmakuFormat::default(),
            duplicate_naming_strategy: DuplicateNamingStrategy::default(),
            audio_quality: "best".to_owned(),
            codec: "auto".to_owned(),
            media_preferences: Default::default(),
            missing_quality_policy: "lower".to_owned(),
            ffmpeg_path: None,
            retain_raw_streams: false,
            embed_cover: false,
            embed_subtitles: false,
            proxy_mode: ProxyMode::System,
            proxy_url: None,
            log_level: "info".to_owned(),
            data_dir: None,
            concurrent_tasks: 1,
            task_start_interval_seconds: 3,
            retry_count: 3,
            segment_count: 4,
            global_speed_limit_bytes_per_second: None,
            startup_auto_recovery: false,
            auto_refresh_expired_urls: true,
        }
    }
}

// Only normalize saved preferences. Queued tasks keep their original selections.
fn remove_sdr_preference(
    quality: &mut String,
    preferences: &mut crate::media_preferences::MediaPreferences,
) {
    if quality.trim().eq_ignore_ascii_case("sdr") {
        *quality = "best".into();
    }
    preferences.video.retain(|rule| rule.quality != "sdr");
}

impl AppSettings {
    /// Apply the JSON fields edited by a client to the current snapshot.
    /// Arrays are complete selections and null explicitly clears an optional value.
    pub fn apply_patch(
        &mut self,
        fields: serde_json::Map<String, serde_json::Value>,
    ) -> BdlResult<()> {
        fn apply(target: &mut serde_json::Value, patch: serde_json::Value) -> BdlResult<()> {
            match (target, patch) {
                (serde_json::Value::Object(current), serde_json::Value::Object(changes)) => {
                    for (name, change) in changes {
                        let value = current.get_mut(&name).ok_or_else(|| {
                            crate::BdlError::InvalidInput {
                                message: format!("未知设置字段：{name}"),
                            }
                        })?;
                        apply(value, change)?;
                    }
                }
                (current, value) => *current = value,
            }
            Ok(())
        }
        if fields.contains_key("settings_schema_version") {
            return Err(crate::BdlError::InvalidInput {
                message: "设置版本由应用管理。".into(),
            });
        }
        let mut snapshot = serde_json::to_value(&*self)?;
        apply(&mut snapshot, fields.into())?;
        *self = serde_json::from_value(snapshot)?;
        Ok(())
    }

    pub fn normalized(mut self) -> Self {
        self.close_to_tray &= self.tray_enabled;
        // Missing nested fields retain defaults. The v1 proxy setting is migrated
        // below because an empty custom address never meant explicit direct mode.
        if self.naming_template.trim().is_empty() {
            self.naming_template = DEFAULT_NAMING_TEMPLATE.to_owned();
        }
        self.ffmpeg_path = self
            .ffmpeg_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(ToOwned::to_owned);
        self.document_tree_output = self.document_tree_output.and_then(|directory| {
            let tree_uri = directory.tree_uri.trim().to_owned();
            if tree_uri.is_empty() {
                return None;
            }
            let display_name = directory.display_name.trim().to_owned();
            Some(DocumentTreeDirectory {
                tree_uri,
                display_name: if display_name.is_empty() {
                    "已选择目录".to_owned()
                } else {
                    display_name
                },
            })
        });
        self.proxy_url = self
            .proxy_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(ToOwned::to_owned);
        if self.settings_schema_version < 2 {
            self.proxy_mode = if self.proxy_url.is_some() {
                ProxyMode::Custom
            } else {
                ProxyMode::System
            };
        }
        if self.settings_schema_version < 4 {
            fn without_extension(template: &str) -> &str {
                template.strip_suffix(".{ext}").unwrap_or(template)
            }
            let active = without_extension(&self.naming_template);
            self.naming_template_version = LEGACY_NAMING_VERSION;
            if !self
                .naming_presets
                .iter()
                .any(|preset| without_extension(&preset.template) == active)
            {
                let replacement = match active {
                    "{parent_title}/{entry_name}" if self.settings_schema_version == 3 => {
                        Some(DEFAULT_NAMING_TEMPLATE)
                    }
                    "{flat_name}" if self.settings_schema_version == 3 => {
                        Some(FLAT_NAMING_TEMPLATE)
                    }
                    "{title}/P{part_index} - {part_title}"
                    | "{title}/{title} - P{part_index} - {part_title}"
                    | "{collection_title}/{index} - {title}"
                    | "{series_title}/{episode_index} - {episode_title}"
                        if self.settings_schema_version < 3 =>
                    {
                        Some(DEFAULT_NAMING_TEMPLATE)
                    }
                    "{title}" | "{title} - P{part_index} - {part_title}"
                        if self.settings_schema_version < 3 =>
                    {
                        Some(FLAT_NAMING_TEMPLATE)
                    }
                    _ => None,
                };
                if let Some(template) = replacement {
                    self.naming_template = template.to_owned();
                    self.naming_template_version = NAMING_VERSION;
                }
            }
            for preset in &mut self.naming_presets {
                preset.template_version = LEGACY_NAMING_VERSION;
            }
            self.settings_schema_version = 4;
        }
        if self.naming_template == DEFAULT_NAMING_TEMPLATE {
            self.naming_template_version = NAMING_VERSION;
        }
        self.data_dir = self
            .data_dir
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(ToOwned::to_owned);
        self.concurrent_tasks = self.concurrent_tasks.clamp(1, MAX_CONCURRENT_DOWNLOADS);
        self.retry_count = self.retry_count.min(5);
        self.segment_count = normalize_segment_count(self.segment_count);
        self.global_speed_limit_bytes_per_second = self
            .global_speed_limit_bytes_per_second
            .filter(|limit| *limit > 0);

        remove_sdr_preference(&mut self.quality, &mut self.media_preferences);
        // From v5, an empty list or default is an explicit user choice.
        if self.download_presets.is_empty()
            && (self.settings_schema_version < 5 || !self.selected_download_preset.is_empty())
        {
            self.download_presets = crate::workflow::builtin_presets();
            let legacy = crate::workflow::DownloadWorkflow::from_legacy(&self);
            let matching = self
                .download_presets
                .iter()
                .find(|preset| preset.workflow.with_quality_settings(&self) == legacy);
            self.selected_download_preset = if let Some(preset) = matching {
                preset.id.clone()
            } else {
                self.download_presets.push(crate::workflow::DownloadPreset {
                    id: "migrated".into(),
                    name: "历史配置".into(),
                    workflow: legacy,
                    custom_media: false,
                });
                "migrated".into()
            };
        } else if self.settings_schema_version < 5 && self.selected_download_preset.is_empty() {
            self.selected_download_preset = self.download_presets[0].id.clone();
        }
        self.settings_schema_version = self.settings_schema_version.max(5);

        for preset in &mut self.download_presets {
            let workflow = &mut preset.workflow;
            remove_sdr_preference(&mut workflow.quality, &mut workflow.media_preferences);
            if preset.id == "migrated" && preset.name == "原下载配置" {
                preset.name = "历史配置".into();
            }
        }

        self
    }

    pub fn validate(&self) -> BdlResult<()> {
        self.parse_rules.validate()?;
        validate_template(&self.naming_template)?;
        crate::naming::validate_naming_version(self.naming_template_version)?;
        validate_naming_presets(&self.naming_presets)?;
        // Before normalization, pre-v5 settings may have no preset list at all.
        if self.settings_schema_version >= 5 || !self.download_presets.is_empty() {
            crate::workflow::validate_presets(
                &self.download_presets,
                &self.selected_download_preset,
            )?;
        }
        validate_archive_mode(&self.archive_mode)?;
        validate_output_extension(&self.output_extension)?;
        if !matches!(self.audio_output_format.as_str(), "m4s" | "mp3") {
            return Err(crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsAudioFormat,
                "音频输出格式仅支持 m4s 或 MP3。",
            ));
        }
        validate_embedding_container(
            &self.output_extension,
            self.embed_cover,
            self.embed_subtitles,
        )?;
        StreamPreference::parse_video(&self.quality)?;
        StreamPreference::parse(&self.audio_quality, "音频质量")?;
        parse_stream_codec(&self.codec)?;
        self.media_preferences.validate()?;
        MissingQualityPolicy::parse(&self.missing_quality_policy)?;
        validate_log_level(&self.log_level)?;
        if self.proxy_mode == ProxyMode::Custom {
            validate_proxy_url(Some(required_proxy_url(self.proxy_url.as_deref())?))?;
        }
        validate_segment_count(self.segment_count)?;
        if self.task_start_interval_seconds == 0 {
            return Err(crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsTaskInterval,
                "任务间隔至少为 1 秒。",
            ));
        }
        validate_speed_limit(
            self.global_speed_limit_bytes_per_second,
            SpeedLimitScope::Global,
        )?;
        if let Some(directory) = &self.document_tree_output
            && !directory.tree_uri.starts_with("content://")
        {
            return Err(crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsExportDirectory,
                "Android 导出目录无效，请重新选择保存位置。",
            ));
        }
        Ok(())
    }
}

fn validate_naming_presets(presets: &[NamingPreset]) -> BdlResult<()> {
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    if presets.len() > 32 {
        return Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsNamingLimit,
            "命名预设最多保存 32 个。",
        ));
    }
    for preset in presets {
        if preset.id.is_empty()
            || preset.name.trim().is_empty()
            || preset.name.chars().count() > 40
            || !ids.insert(&preset.id)
            || !names.insert(preset.name.trim())
        {
            return Err(crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsNamingPreset,
                "命名预设需要唯一标识和不重复的名称，名称最多 40 个字符。",
            ));
        }
        validate_template(&preset.template)?;
        crate::naming::validate_naming_version(preset.template_version)?;
    }
    Ok(())
}

pub fn validate_embedding_container(
    output_extension: &str,
    embed_cover: bool,
    embed_subtitles: bool,
) -> BdlResult<()> {
    if output_extension != "mkv" && (embed_cover || embed_subtitles) {
        return Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsEmbeddingContainer,
            "嵌入封面和字幕仅支持 MKV 封装，请改用 MKV 或关闭嵌入选项。",
        ));
    }

    Ok(())
}

fn validate_archive_mode(value: &str) -> BdlResult<()> {
    match value {
        "fast" | "complete_archive" | "custom" => Ok(()),
        other => Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsArchiveMode,
            format!("下载内容模式设置无效：`{other}`。"),
        )),
    }
}

fn validate_output_extension(value: &str) -> BdlResult<()> {
    match value {
        "mp4" | "mkv" => Ok(()),
        other => Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsContainer,
            format!("封装格式设置无效：`{other}`。"),
        )),
    }
}

fn validate_log_level(value: &str) -> BdlResult<()> {
    match value {
        "debug" | "info" | "warning" | "error" => Ok(()),
        other => Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsLogLevel,
            format!("日志级别设置无效：`{other}`。"),
        )),
    }
}

fn required_proxy_url(value: Option<&str>) -> BdlResult<&str> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            crate::error::BdlError::classified(
                crate::public_error::ErrorCode::SettingsProxyInvalid,
                "手动设置代理时，请填写代理地址。",
            )
        })
}

fn validate_proxy_url(value: Option<&str>) -> BdlResult<()> {
    let Some(value) = value else {
        return Ok(());
    };
    let parsed = url::Url::parse(value).map_err(|error| {
        crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsProxyInvalid,
            format!("代理地址无效：{error}"),
        )
    })?;
    if matches!(parsed.scheme(), "http" | "https" | "socks5" | "socks5h")
        && (parsed.host_str().is_none() || parsed.fragment().is_some() || parsed.query().is_some())
    {
        return Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsProxyInvalid,
            "代理地址须包含主机，且不能包含查询参数或片段。",
        ));
    }
    match parsed.scheme() {
        "http" | "https" | "socks5" | "socks5h" => Ok(()),
        scheme => Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsProxyInvalid,
            format!("代理地址协议不支持：`{scheme}`。"),
        )),
    }
}

fn normalize_segment_count(value: usize) -> usize {
    match value {
        1 | 2 | 4 | 8 => value,
        _ => 1,
    }
}

fn validate_segment_count(value: usize) -> BdlResult<()> {
    match value {
        1 | 2 | 4 | 8 => Ok(()),
        other => Err(crate::error::BdlError::classified(
            crate::public_error::ErrorCode::SettingsSegments,
            format!("单任务分段数设置无效：`{other}`。"),
        )),
    }
}

pub enum SpeedLimitScope {
    Global,
    Task,
}

pub fn validate_speed_limit(value: Option<u64>, scope: SpeedLimitScope) -> BdlResult<()> {
    let Some(value) = value else {
        return Ok(());
    };
    if value == 0 || value > MAX_SPEED_LIMIT_BYTES_PER_SECOND {
        use crate::public_error::ErrorCode;
        let (code, label) = match scope {
            SpeedLimitScope::Global => (ErrorCode::SettingsSpeedLimit, "全局下载限速"),
            SpeedLimitScope::Task => (ErrorCode::SettingsTaskSpeedLimit, "单任务下载限速"),
        };
        return Err(crate::error::BdlError::classified(
            code,
            format!("{label}必须大于 0 且不超过 10 GiB/s，收到 {value} B/s。"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod naming_preset_tests {
    use super::*;

    #[test]
    fn naming_presets_roundtrip_and_old_settings_default() {
        let mut settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.naming_presets.is_empty());
        settings.naming_presets.push(NamingPreset {
            id: "favorite".into(),
            name: "收藏".into(),
            template: "{title}.{ext}".into(),
            template_version: LEGACY_NAMING_VERSION,
        });
        settings.validate().unwrap();
        let restored: AppSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.naming_presets, settings.naming_presets);
        settings
            .naming_presets
            .push(settings.naming_presets[0].clone());
        assert!(settings.validate().is_err());
        settings.naming_presets.pop();
        settings.naming_presets[0].template = "{unknown}.{ext}".into();
        assert!(settings.validate().is_err());
    }
}

#[cfg(test)]
mod parse_rules_tests {
    use super::*;
    #[test]
    fn pagination_rules_default_and_validate() {
        let settings: AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.parse_rules.interval_seconds, 2);
        settings.validate().unwrap();
        for interval_seconds in [0, 121] {
            let rules = ParseRules {
                interval_seconds,
                ..ParseRules::default()
            };
            assert!(rules.validate().is_err());
        }
    }
}
