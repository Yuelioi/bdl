use super::{
    is_allowed_external_url, parse_future_schedule, redact_log_for_diagnostics,
    redact_task_for_diagnostics,
};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bdl_core::BdlError;
use bdl_core::model::HeaderPair;
use bdl_core::muxer::MuxError;
use bdl_core::queue::{
    DownloadResource, DownloadResourceIntent, DownloadResourceKind, DownloadTask,
    DownloadTaskMediaSelection, QueueLogEntry, QueueLogLevel, ResourceStatus, TaskStatus,
};
use chrono::{TimeZone, Utc};

#[test]
fn manual_streams_are_scoped_to_one_part_and_do_not_inherit_the_saved_recipe() {
    let settings = super::SettingsSnapshot::default().normalized();
    let mut request: super::SelectionCreateTasksRequest =
        serde_json::from_value(serde_json::json!({
            "source_id": "video:fixture", "part_ids": ["part:fixture:1"],
            "manual_streams": {
                "part_id": "part:fixture:1", "video": null,
                "audio": {"quality": 30280, "codec": "aac", "bandwidth": 192000}
            }
        }))
        .unwrap();
    let options = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(options.manual_streams, request.manual_streams);
    assert_eq!(
        options.media_mode,
        bdl_core::planner::DownloadMediaMode::AudioOnly
    );
    assert_eq!(options.output_extension, "m4s");
    request.part_ids.push("part:fixture:2".into());
    assert!(super::download_options_from_request(&request, &settings, None).is_err());
    request.part_ids.remove(0);
    assert!(super::download_options_from_request(&request, &settings, None).is_err());
}

#[test]
fn unsaved_workflow_estimate_and_submission_use_the_same_tracks_and_output() {
    let mut settings = super::SettingsSnapshot::default().normalized();
    settings.download_presets.clear();
    settings.selected_download_preset.clear();
    let payload = serde_json::json!({
        "source_id": "example", "part_ids": ["one"],
        "download_workflow": {
            "container": "mkv", "quality": "120", "audio_quality": "30251",
            "media_preferences": { "video_codecs": ["hevc", "avc"], "audio_codecs": ["flac"] },
            "missing_quality_policy": "skip",
            "subtitles": {"enabled": true, "format": "ass", "embed": true, "save": false}
        }
    });
    let estimate = super::estimate_download_options(
        &serde_json::from_value(payload.clone()).unwrap(),
        &settings,
    )
    .unwrap();
    let options = super::download_options_from_request(
        &serde_json::from_value(payload).unwrap(),
        &settings,
        None,
    )
    .unwrap();
    assert_eq!(estimate.workflow, options.workflow);
    assert_eq!(
        estimate.video_quality,
        bdl_core::planner::StreamPreference::Quality(120)
    );
    assert_eq!(
        options.audio_quality,
        bdl_core::planner::StreamPreference::Quality(30251)
    );
    assert_eq!(options.output_extension, "mkv");
    assert!(options.workflow.unwrap().subtitles.embed);
    assert_eq!(estimate.media_preferences.video_codecs.len(), 2);
    assert_eq!(estimate.media_preferences.audio_codecs.len(), 1);
    assert_eq!(
        estimate.missing_quality_policy,
        bdl_core::planner::MissingQualityPolicy::Skip
    );
}

#[test]
fn saved_preset_is_authoritative_and_options_own_an_immutable_snapshot() {
    let mut settings = super::SettingsSnapshot::default().normalized();
    settings
        .download_presets
        .push(bdl_core::workflow::legacy_builtin_presets().remove(2));
    settings.quality = "80".into();
    settings.media_preferences.video = vec![bdl_core::media_preferences::VideoPreference {
        quality: "sdr".into(),
        codec: "auto".into(),
    }];
    let request: super::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
        "source_id": "test", "part_ids": [], "download_preset_id": "subtitles",
        "media_mode": "audio_video", "quality": "120", "embed_cover": true,
        "output_extension": "mkv", "naming_template": "{title}.{ext}", "naming_template_version": 2,
        "duplicate_naming_strategy": "append_suffix"
    }))
    .unwrap();
    let options = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(
        options.media_mode,
        bdl_core::planner::DownloadMediaMode::AssetsOnly
    );
    assert_eq!(options.output_extension, "srt");
    assert_eq!(options.naming_template, "{title}.{ext}");
    assert_eq!(options.naming_template_version, 2);
    assert!(!options.processing.unwrap().embed_cover);
    assert_eq!(options.workflow.as_ref().unwrap().quality, "80");
    assert_eq!(options.media_preferences, settings.media_preferences);
    let stored = serde_json::to_string(&options.workflow).unwrap();
    settings
        .download_presets
        .iter_mut()
        .find(|p| p.id == "subtitles")
        .unwrap()
        .workflow
        .subtitles
        .format = "ass".into();
    assert_eq!(options.workflow.as_ref().unwrap().subtitles.format, "srt");
    assert_eq!(
        serde_json::from_str::<Option<bdl_core::workflow::DownloadWorkflow>>(&stored).unwrap(),
        options.workflow
    );
    let changed = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(changed.output_extension, "ass");
    settings.download_presets.retain(|p| p.id != "subtitles");
    assert!(super::download_options_from_request(&request, &settings, None).is_err());

    settings.quality = "120".into();
    let continued: super::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
        "source_id": "test", "part_ids": ["next"], "download_workflow": options.workflow,
    }))
    .unwrap();
    let page = super::download_options_from_request(&continued, &settings, None).unwrap();
    assert_eq!(page.workflow, options.workflow);
    assert_eq!(page.output_extension, "srt");
}

#[test]
fn audio_outputs_use_saved_choices_and_disable_video_embedding() {
    let settings = super::SettingsSnapshot {
        media_mode: bdl_core::planner::DownloadMediaMode::AudioOnly,
        audio_output_format: "mp3".to_owned(),
        output_extension: "mkv".to_owned(),
        embed_cover: true,
        embed_subtitles: true,
        ..Default::default()
    };
    let mut request: super::SelectionCreateTasksRequest =
        serde_json::from_value(serde_json::json!({"source_id":"test", "part_ids":[]})).unwrap();
    let options = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(
        options.media_mode,
        bdl_core::planner::DownloadMediaMode::AudioOnly
    );
    assert_eq!(options.output_extension, "mp3");
    assert!(!options.processing.unwrap().embed_cover);
    assert!(!options.processing.unwrap().embed_subtitles);
    request.output_extension = Some("m4s".to_owned());
    request.retain_raw_streams = Some(true);
    let options = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(options.output_extension, "m4s");
    assert!(!options.processing.unwrap().retain_raw_streams);
    request.output_extension = Some("mp4".to_owned());
    assert!(super::download_options_from_request(&request, &settings, None).is_err());
}

#[test]
fn direct_selection_uses_the_same_tracks_for_estimation_and_saves_only_requested_assets() {
    use bdl_core::planner::ArchiveAssetSelection;

    let settings = super::SettingsSnapshot::default().normalized();
    let covers = ArchiveAssetSelection {
        cover: true,
        ..ArchiveAssetSelection::none()
    };
    for (mode, expected) in [
        ("fast", ArchiveAssetSelection::none()),
        ("complete_archive", ArchiveAssetSelection::all()),
        ("custom", covers),
    ] {
        let payload = serde_json::json!({
            "source_id": "example", "part_ids": ["one"],
            "media_mode": "audio_only", "audio_quality": "30280",
            "archive_mode": mode, "archive_assets": covers,
        });
        let estimate = super::estimate_download_options(
            &serde_json::from_value(payload.clone()).unwrap(),
            &settings,
        )
        .unwrap();
        let options = super::download_options_from_request(
            &serde_json::from_value(payload).unwrap(),
            &settings,
            None,
        )
        .unwrap();
        assert_eq!(
            estimate.media_mode,
            bdl_core::planner::DownloadMediaMode::AudioOnly
        );
        assert_eq!(options.media_mode, estimate.media_mode);
        assert_eq!(options.audio_quality, estimate.audio_quality);
        assert_eq!(options.processing.unwrap().archive_assets, Some(expected));
    }
}

#[test]
fn download_options_keep_one_time_overrides_separate() {
    let settings = super::SettingsSnapshot::default();
    let request: super::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
        "source_id": "test", "part_ids": [],
        "naming_template": "{title}.{ext}",
        "duplicate_naming_strategy": "append_suffix",
        "missing_quality_policy": "skip",
        "archive_assets": { "cover": true, "subtitles": false, "danmaku": false, "nfo": false }
    }))
    .unwrap();
    let options = super::download_options_from_request(&request, &settings, None).unwrap();
    assert_eq!(options.naming_template, "{title}.{ext}");
    assert_eq!(
        options.duplicate_naming_strategy,
        bdl_core::naming::DuplicateNamingStrategy::AppendSuffix
    );
    assert!(options.archive_assets.cover);
    assert!(!options.archive_assets.subtitles);
    assert_eq!(options.naming_template_version, 1);
    assert_ne!(options.naming_template, settings.naming_template);
    let defaults: super::SelectionCreateTasksRequest =
        serde_json::from_value(serde_json::json!({"source_id": "test", "part_ids": []})).unwrap();
    let inherited = super::download_options_from_request(&defaults, &settings, None).unwrap();
    assert_eq!(inherited.naming_template, settings.naming_template);
    assert_eq!(
        inherited.naming_template_version,
        settings.naming_template_version
    );
    assert_eq!(
        inherited.duplicate_naming_strategy,
        settings.duplicate_naming_strategy
    );
}

#[test]
fn external_links_allow_only_trusted_https_hosts() {
    assert!(is_allowed_external_url(
        "https://www.bilibili.com/video/BV1xx411c7mD"
    ));
    assert!(is_allowed_external_url(
        "https://space.bilibili.com/4279370"
    ));
    assert!(is_allowed_external_url("https://github.com/Yuelioi/bdl"));
    assert!(is_allowed_external_url(
        "https://apps.yuelili.com/software/ffmpeg"
    ));
    assert!(!is_allowed_external_url(
        "https://apps.yuelili.com.example.test/software/ffmpeg"
    ));
    assert!(!is_allowed_external_url(
        "http://apps.yuelili.com/software/ffmpeg"
    ));
    assert!(!is_allowed_external_url(
        "http://www.bilibili.com/video/BV1"
    ));
    assert!(!is_allowed_external_url(
        "https://bilibili.com.example.test/video/BV1"
    ));
    assert!(!is_allowed_external_url("javascript:alert(1)"));
}

#[test]
fn future_schedule_parses_and_normalizes_to_utc() {
    let now = Utc.with_ymd_and_hms(2026, 7, 10, 10, 0, 0).unwrap();

    let scheduled = parse_future_schedule(Some("2026-07-10T20:00:00+08:00"), now)
        .expect("future schedule should parse")
        .expect("schedule should be present");

    assert_eq!(
        scheduled,
        Utc.with_ymd_and_hms(2026, 7, 10, 12, 0, 0).unwrap()
    );
}

#[test]
fn past_schedule_is_rejected() {
    let now = Utc.with_ymd_and_hms(2026, 7, 10, 12, 0, 0).unwrap();

    let result = parse_future_schedule(Some("2026-07-10T19:00:00+08:00"), now);

    assert!(result.is_err());
}

#[test]
fn zero_speed_limit_normalizes_to_unlimited() {
    assert_eq!(
        super::parse_speed_limit(Some(0)).expect("zero should mean unlimited"),
        None
    );
}

#[test]
fn excessive_task_speed_limit_is_rejected() {
    let error = super::parse_speed_limit(Some(10 * 1024 * 1024 * 1024 + 1))
        .expect_err("excessive task limit should fail");

    assert!(error.message.contains("单任务下载限速"));
}

#[tokio::test]
async fn download_directory_health_reports_missing_path_without_creating_it() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should follow Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("bdl-health-missing-{nonce}"));

    let health = super::check_download_directory(path.clone()).await;

    assert_eq!(health.status, super::DownloadDirectoryStatus::Missing);
    assert!(!path.exists());
}

#[tokio::test]
async fn download_directory_health_rejects_file_path() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should follow Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("bdl-health-file-{nonce}"));
    std::fs::write(&path, b"not a directory").expect("fixture file should be written");

    let health = super::check_download_directory(path.clone()).await;

    assert_eq!(health.status, super::DownloadDirectoryStatus::NotDirectory);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn download_directory_health_accepts_writable_directory_and_cleans_probe() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should follow Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("bdl-health-ready-{nonce}"));
    std::fs::create_dir_all(&path).expect("fixture directory should be created");

    let health = super::check_download_directory(path.clone()).await;

    assert_eq!(health.status, super::DownloadDirectoryStatus::Ready);
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn diagnostics_redaction_removes_resource_urls_headers_and_log_secrets() {
    let mut task = DownloadTask {
        id: "task:fixture".to_owned(),
        title: "fixture".to_owned(),
        source_id: "video:fixture".to_owned(),
        status: TaskStatus::Failed,
        resources: vec![DownloadResource {
            id: "resource:video".to_owned(),
            kind: DownloadResourceKind::Video,
            intent: DownloadResourceIntent::Video,
            current_urls: vec!["https://cdn.test/video.m4s?token=secret&deadline=123".to_owned()],
            headers: vec![
                HeaderPair {
                    name: "Cookie".to_owned(),
                    value: "SESSDATA=secret".to_owned(),
                },
                HeaderPair {
                    name: "Authorization".to_owned(),
                    value: "Bearer secret-token".to_owned(),
                },
            ],
            target_path: PathBuf::from("video.m4s"),
            temp_path: PathBuf::from("video.m4s.bdlpart"),
            status: ResourceStatus::Failed,
        }],
        output_path: PathBuf::from("downloads/fixture.mp4"),
        export_target: None,
        refresh_intent: None,
        media_selection: DownloadTaskMediaSelection::default(),
        scheduled_at: None,
        speed_limit_bytes_per_second: None,
    };

    task = redact_task_for_diagnostics(task);
    let log = redact_log_for_diagnostics(QueueLogEntry {
        problem: None,
        task_id: "task:fixture".to_owned(),
        level: QueueLogLevel::Error,
        message: "Authorization: Bearer secret-token".to_owned(),
        created_at: "2026-07-09T12:00:00Z".to_owned(),
    });

    assert_eq!(
        task.resources[0].current_urls,
        ["https://cdn.test/video.m4s?<redacted>"]
    );
    assert_eq!(task.resources[0].headers[0].value, "<redacted>");
    assert_eq!(task.resources[0].headers[1].value, "<redacted>");
    assert!(!log.message.contains("secret-token"));
}

#[test]
fn command_error_hides_response_decode_details() {
    for detail in [
        "failed to decode response (Data) at line 1 column 15164",
        "failed to decode response: missing field `data` at line 1 column 42",
    ] {
        let error = super::CommandError::from(BdlError::Bpi(detail.to_owned()));
        assert_eq!(error.code, "bilibili_response_decode_failed");
        assert!(error.message.contains("暂时无法解析"));
        assert!(!error.message.contains("bpi error"));
        assert!(!error.message.contains("column"));
        assert!(!error.message.contains("missing field"));
    }
}

#[test]
fn command_error_hides_unknown_bpi_failures() {
    let error =
        super::CommandError::from(BdlError::Bpi("video view cache lock poisoned".to_owned()));
    assert_eq!(error.code, "bilibili_api_error");
    assert!(error.message.contains("操作失败"));
    assert!(!error.message.contains("lock poisoned"));
}

#[test]
fn command_error_maps_action_specific_codes() {
    let parse = super::CommandError::from(BdlError::InvalidInput {
        message: "无法识别这个输入。".to_owned(),
    });
    let ffmpeg = super::CommandError::from(BdlError::Mux(MuxError::FfmpegNotFound {
        path: "ffmpeg".to_owned(),
    }));
    let permission = super::CommandError::from(BdlError::Io(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "denied",
    )));
    let login = super::CommandError::from(BdlError::Fetch {
        message: "HTTP 403 Forbidden".to_owned(),
    });
    let private = super::CommandError::from(BdlError::Bpi("稿件不可见".to_owned()));
    let rejected = super::CommandError::from(BdlError::Bpi(
        "HTTP request failed with status 412".to_owned(),
    ));

    assert_eq!(parse.code, "parse_unrecognized");
    assert_eq!(ffmpeg.code, "missing_ffmpeg");
    assert_eq!(permission.code, "file_access_denied");
    assert_eq!(login.code, "remote_forbidden");
    assert!(login.diagnostic_message().contains("HTTP 403 Forbidden"));
    assert_eq!(private.code, "private_resource");
    assert_eq!(rejected.code, "source_verification_required");
    assert!(rejected.message.contains("稍后重试"));
}

#[tokio::test]
async fn command_error_preserves_cause_and_redacts_secrets_before_delivery() {
    let error = super::CommandError::from(BdlError::Bpi(
        "HTTP 429 Too Many Requests; Retry-After: 60\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token".into()
    ));
    assert_eq!(error.code, "source_rate_limited");
    assert!(error.diagnostic_message().contains("HTTP 429"));
    assert!(error.diagnostic_message().contains("Retry-After: 60"));
    assert!(!error.diagnostic_message().contains("private-cookie"));
    assert!(!error.diagnostic_message().contains("private-token"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.task")
        .join(format!("error-journal-{}", uuid::Uuid::new_v4()));
    let state = crate::state::AppState::new_with_secure_store(
        root.join("data"),
        root.join("downloads"),
        crate::secure_store::SecureStore::in_memory(),
    )
    .unwrap();
    let database = super::CommandError::from(BdlError::Storage(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(5),
        Some("database mux locked".into()),
    )));
    assert_eq!(database.code, "database_error");
    assert!(
        database
            .detail
            .as_deref()
            .unwrap()
            .contains("sqlite_extended_code=5")
    );
    let mut result = super::BulkQueueResult {
        failed: vec![
            super::BulkQueueFailure::from_error("task:api".into(), error),
            super::BulkQueueFailure::from_error("task:db".into(), database),
        ],
        ..Default::default()
    };
    super::journal_bulk_failures(&state, "queue_bulk_retry", &mut result).await;
    for failure in &result.failed {
        let detail = failure.detail.as_deref().unwrap();
        assert!(detail.contains(&failure.task_id));
        assert!(detail.contains("operation_error_id="));
        assert!(!detail.contains("private-cookie"));
    }
    let report = super::diagnostic_report(&state, None).await.unwrap();
    assert_eq!(report["operation_errors"].as_array().unwrap().len(), 2);
    assert!(report.to_string().contains("Retry-After: 60"));
    assert!(!report.to_string().contains("private-token"));
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
}
