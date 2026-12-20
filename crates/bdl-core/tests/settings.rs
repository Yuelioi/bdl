use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::planner::ArchiveAssetSelection;
use bdl_core::settings::AppSettings;

#[test]
fn legacy_media_configuration_migrates_once_without_losing_outputs() {
    let old: AppSettings = serde_json::from_value(serde_json::json!({ "media_mode": "audio_only", "audio_output_format": "m4s", "archive_mode": "custom", "archive_assets": { "cover": false, "subtitles": true, "danmaku": true, "nfo": false }, "subtitle_format": "ass", "danmaku_format": "html" })).unwrap();
    let settings = old.normalized();
    settings.validate().unwrap();
    let preset = settings
        .download_presets
        .iter()
        .find(|p| p.id == settings.selected_download_preset)
        .unwrap();
    assert_eq!(preset.name, "历史配置");
    assert!(!preset.workflow.video.enabled);
    assert!(preset.workflow.audio.enabled && preset.workflow.audio.save);
    assert_eq!(preset.workflow.audio.format, "m4s");
    assert!(preset.workflow.subtitles.enabled && preset.workflow.subtitles.save);
    assert_eq!(preset.workflow.subtitles.format, "ass");
    assert_eq!(preset.workflow.danmaku.format, "html");
    let restored: AppSettings =
        serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(restored.normalized(), settings);
}

#[test]
fn saved_qualities_drop_only_sdr_and_keep_track_order_and_codecs() {
    let mut settings = AppSettings::default().normalized();
    settings.quality = "sdr".into();
    settings.media_preferences = serde_json::from_value(serde_json::json!({
        "video": [
            {"quality": "120", "codec": "av1"},
            {"quality": "sdr", "codec": "auto"},
            {"quality": "125", "codec": "hevc"}
        ],
        "audio": ["30280"]
    }))
    .unwrap();
    settings.download_presets[0].workflow.quality = "sdr".into();
    settings.download_presets[0].workflow.media_preferences = settings.media_preferences.clone();
    settings.download_presets[1].workflow.quality = "126".into();

    let settings = settings.normalized();
    settings.validate().unwrap();
    let prefs = &settings.media_preferences;
    assert_eq!(settings.quality, "best");
    assert_eq!(prefs.video.len(), 2);
    assert_eq!(prefs.video[0].quality, "120");
    assert_eq!(prefs.video[0].codec, "av1");
    assert_eq!(prefs.video[1].quality, "125");
    assert_eq!(prefs.video[1].codec, "hevc");
    assert_eq!(prefs.audio, ["30280"]);
    let workflow = &settings.download_presets[0].workflow;
    assert_eq!(workflow.quality, "best");
    assert_eq!(&workflow.media_preferences, prefs);
    assert_eq!(settings.download_presets[1].workflow.quality, "126");
    assert_eq!(settings.clone().normalized(), settings);
}

#[test]
fn recipes_validate_outputs_default_and_names() {
    let mut settings = AppSettings::default().normalized();
    settings.validate().unwrap();
    settings.download_presets[0].workflow.video.enabled = false;
    settings.download_presets[0].workflow.audio.enabled = false;
    assert!(settings.validate().is_err());
    let mut settings = AppSettings::default().normalized();
    settings.selected_download_preset = "removed".into();
    assert!(settings.validate().is_err());
    settings.selected_download_preset = "video".into();
    settings.download_presets[1].name = settings.download_presets[0].name.clone();
    assert!(settings.validate().is_err());
}

#[test]
fn settings_missing_fields_recursively_use_current_defaults() {
    fn check(defaults: &serde_json::Value, path: &mut Vec<String>, object: &serde_json::Value) {
        for (key, value) in object.as_object().unwrap() {
            path.push(key.clone());
            let mut partial = defaults.clone();
            let mut parent = &mut partial;
            for segment in &path[..path.len() - 1] {
                parent = parent.get_mut(segment).unwrap();
            }
            parent.as_object_mut().unwrap().remove(key);
            let restored: AppSettings = serde_json::from_value(partial).unwrap();
            assert_eq!(
                serde_json::to_value(restored.normalized()).unwrap(),
                *defaults,
                "missing {}",
                path.join(".")
            );
            if value.is_object() {
                check(defaults, path, value);
            }
            path.pop();
        }
    }
    let defaults = serde_json::to_value(AppSettings::default().normalized()).unwrap();
    check(&defaults, &mut Vec::new(), &defaults);
}

#[test]
fn settings_partial_config_preserves_choices_through_save_and_reload() {
    let saved = serde_json::json!({
        "download_dir": "D:/Videos",
        "usage_notice_acknowledged": true,
        "auto_check_updates": true,
        "theme_preference": "dark",
        "naming_template": "{title} ({bvid}).{ext}",
        "quality": "80", "codec": "hevc", "audio_quality": "30280",
        "media_mode": "audio_only", "audio_output_format": "mp3",
        "subtitle_format": "ass", "danmaku_format": "html",
        "retry_count": 0, "segment_count": 1,
        "auto_refresh_expired_urls": false,
        "global_speed_limit_bytes_per_second": null,
        "archive_assets": { "cover": false },
        "parse_rules": { "interval_seconds": 2 },
        "media_preferences": { "video": [] },
        "future_unknown_option": true
    });
    let mut previous_config = saved.clone();
    previous_config["parse_batch_size"] = serde_json::json!(50);
    previous_config["parse_rules"]["pages_per_round"] = serde_json::json!(3);
    previous_config["parse_rules"]["rest_seconds"] = serde_json::json!(8);
    let settings: AppSettings = serde_json::from_value(previous_config).unwrap();
    let settings = settings.normalized();
    settings.validate().unwrap();
    let complete = serde_json::to_value(&settings).unwrap();
    assert!(complete.get("parse_batch_size").is_none());
    assert_eq!(
        complete["parse_rules"],
        serde_json::json!({ "interval_seconds": 2, "auto_parse": false })
    );
    for (key, value) in saved.as_object().unwrap() {
        if key == "future_unknown_option" {
            continue;
        }
        if let Some(fields) = value.as_object() {
            for (field, value) in fields {
                assert_eq!(&complete[key][field], value);
            }
        } else {
            assert_eq!(&complete[key], value);
        }
    }
    assert!(settings.archive_assets.subtitles);
    assert_eq!(settings.parse_rules.interval_seconds, 2);
    let reloaded: AppSettings = serde_json::from_value(complete).unwrap();
    assert_eq!(reloaded.normalized(), settings);
}

#[test]
fn settings_normalization_preserves_existing_valid_title_template() {
    let settings = AppSettings {
        naming_template: "{title}/{title} - P{part_index} - {part_title}.{ext}".to_owned(),
        ..AppSettings::default()
    };

    assert_eq!(
        settings.normalized().naming_template,
        "{title}/{title} - P{part_index} - {part_title}.{ext}"
    );
}

#[test]
fn settings_normalization_preserves_custom_naming_template() {
    let settings = AppSettings {
        naming_template: "{title}.{ext}".to_owned(),
        ..AppSettings::default()
    };

    assert_eq!(settings.normalized().naming_template, "{title}.{ext}");
    for (old, current) in [
        (
            "{title}/P{part_index} - {part_title}.{ext}",
            "{group}/{parent}/{title}",
        ),
        (
            "{title}/{title} - P{part_index} - {part_title}.{ext}",
            "{group}/{parent}/{title}",
        ),
        (
            "{collection_title}/{index} - {title}",
            "{group}/{parent}/{title}",
        ),
        (
            "{series_title}/{episode_index} - {episode_title}",
            "{group}/{parent}/{title}",
        ),
        ("{title}", "{title}"),
        ("{title} - P{part_index} - {part_title}", "{title}"),
    ] {
        let mut old_settings = AppSettings {
            settings_schema_version: 2,
            naming_template: old.into(),
            ..AppSettings::default()
        };
        let upgraded = old_settings.clone().normalized();
        assert_eq!(upgraded.naming_template, current);
        assert_eq!(upgraded.naming_template_version, 2);
        old_settings
            .naming_presets
            .push(bdl_core::settings::NamingPreset {
                id: "personal".into(),
                name: "个人规则".into(),
                template: old.into(),
                template_version: 1,
            });
        let preserved = old_settings.normalized();
        assert_eq!(preserved.naming_template, old);
        assert_eq!(preserved.naming_template_version, 1);
        assert_eq!(preserved.naming_presets[0].template_version, 1);
    }
}

#[test]
fn settings_validate_rejects_unknown_naming_variables() {
    let settings = AppSettings {
        naming_template: "{unknown}.{ext}".to_owned(),
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("unknown variable should fail");

    assert!(error.to_string().contains("未知变量"));
}

#[test]
fn settings_deserialize_old_config_defaults_duplicate_naming_strategy() {
    let settings: AppSettings = serde_json::from_str(r#"{"naming_template":"{title}.{ext}"}"#)
        .expect("old settings should deserialize");

    assert_eq!(
        settings.duplicate_naming_strategy,
        DuplicateNamingStrategy::SkipExisting
    );
    assert_eq!(settings.audio_quality, "best");
    assert_eq!(settings.codec, "auto");
    assert_eq!(settings.missing_quality_policy, "lower");
    assert_eq!(settings.archive_assets, ArchiveAssetSelection::all());
    assert_eq!(settings.ffmpeg_path, None);
    assert!(!settings.retain_raw_streams);
    assert!(!settings.embed_cover);
    assert!(!settings.embed_subtitles);
    assert_eq!(settings.proxy_url, None);
    assert_eq!(settings.log_level, "info");
    assert_eq!(settings.data_dir, None);
    assert_eq!(settings.segment_count, 4);
    assert_eq!(settings.global_speed_limit_bytes_per_second, None);
    assert!(!settings.startup_auto_recovery);
}

#[test]
fn settings_normalization_preserves_explicit_single_segment_without_version() {
    let legacy: AppSettings =
        serde_json::from_str(r#"{"segment_count":1,"naming_template":"{title}.{ext}"}"#)
            .expect("legacy settings should deserialize");
    let migrated = legacy.normalized();

    assert_eq!(migrated.settings_schema_version, 4);
    assert_eq!(migrated.naming_template, "{title}");
    assert_eq!(migrated.segment_count, 1);

    let explicit_single_segment = AppSettings {
        segment_count: 1,
        ..AppSettings::default()
    }
    .normalized();
    assert_eq!(explicit_single_segment.segment_count, 1);
}

#[test]
fn settings_validate_accepts_custom_archive_mode() {
    let settings = AppSettings {
        archive_mode: "custom".to_owned(),
        archive_assets: ArchiveAssetSelection {
            cover: true,
            subtitles: false,
            danmaku: true,
            nfo: false,
        },
        ..AppSettings::default()
    };

    settings
        .validate()
        .expect("custom archive mode should be valid");
}

#[test]
fn settings_validate_rejects_invalid_media_defaults() {
    let settings = AppSettings {
        quality: "not-a-quality".to_owned(),
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("invalid video quality should fail");

    assert!(error.to_string().contains("视频清晰度"));
}

#[test]
fn settings_validate_rejects_invalid_proxy_url() {
    let settings = AppSettings {
        proxy_mode: bdl_core::settings::ProxyMode::Custom,
        proxy_url: Some("file:///not-a-proxy".to_owned()),
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("unsupported proxy scheme should fail");

    assert!(error.to_string().contains("代理地址协议不支持"));
}

#[test]
fn settings_validate_rejects_invalid_segment_count() {
    let settings = AppSettings {
        segment_count: 6,
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("unsupported segment count should fail");

    assert!(error.to_string().contains("单任务分段数"));
}

#[test]
fn settings_validate_accepts_a_global_speed_limit() {
    let settings = AppSettings {
        global_speed_limit_bytes_per_second: Some(8 * 1024 * 1024),
        ..AppSettings::default()
    };

    settings
        .validate()
        .expect("a practical global speed limit should be valid");
}

#[test]
fn settings_validate_rejects_an_excessive_global_speed_limit() {
    let settings = AppSettings {
        global_speed_limit_bytes_per_second: Some(10 * 1024 * 1024 * 1024 + 1),
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("an excessive global speed limit should fail");

    assert!(error.to_string().contains("全局下载限速"));
}

#[test]
fn settings_validate_rejects_cover_embedding_for_mp4() {
    let settings = AppSettings {
        output_extension: "mp4".to_owned(),
        embed_cover: true,
        ..AppSettings::default()
    };

    let error = settings
        .validate()
        .expect_err("MP4 cover embedding should fail");

    assert!(error.to_string().contains("仅支持 MKV"));
}

#[test]
fn settings_validate_accepts_subtitle_embedding_for_mkv() {
    let settings = AppSettings {
        output_extension: "mkv".to_owned(),
        embed_subtitles: true,
        ..AppSettings::default()
    };

    settings
        .validate()
        .expect("MKV subtitle embedding should be valid");
}

#[test]
fn quality_is_separate_from_content_presets_and_history_name_is_migrated() {
    let settings = AppSettings {
        quality: "80".into(),
        ..Default::default()
    }
    .normalized();
    assert_eq!(settings.download_presets.len(), 3);
    assert_eq!(settings.selected_download_preset, "video");
    assert_eq!(
        settings
            .download_presets
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["快速下载", "下载全部资源", "封装 MKV（视频+字幕）"]
    );
    let mut old = settings;
    old.download_presets
        .push(bdl_core::workflow::DownloadPreset {
            id: "migrated".into(),
            name: "原下载配置".into(),
            workflow: bdl_core::workflow::DownloadWorkflow::default(),
        });
    let new = old.normalized();
    assert_eq!(new.download_presets.last().unwrap().name, "历史配置");
    assert_eq!(new.clone().normalized(), new);
}

#[test]
fn workflow_use_global_media_preferences_defaults_true_and_resolves_per_mode() {
    let legacy: bdl_core::workflow::DownloadWorkflow = serde_json::from_value(serde_json::json!({
        "container": "mp4",
        "quality": "120",
        "audio_quality": "30251",
        "missing_quality_policy": "lower"
    }))
    .unwrap();
    assert!(legacy.use_global_media_preferences);

    let mut settings = AppSettings::default().normalized();
    settings.quality = "80".into();
    settings.audio_quality = "30280".into();
    settings.codec = "avc".into();
    settings.missing_quality_policy = "skip".into();

    let from_global = legacy.resolve_media_settings(&settings);
    assert_eq!(from_global.quality, "80");
    assert_eq!(from_global.audio_quality, "30280");
    assert_eq!(from_global.codec, "avc");
    assert_eq!(from_global.missing_quality_policy, "skip");

    let mut custom = legacy;
    custom.use_global_media_preferences = false;
    let resolved_custom = custom.resolve_media_settings(&settings);
    assert_eq!(resolved_custom.quality, "120");
    assert_eq!(resolved_custom.audio_quality, "30251");
    assert_eq!(resolved_custom.missing_quality_policy, "lower");
}
