use super::*;
use bdl_core::queue::{DownloadResourceKind, DownloadTaskMediaSelection};
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn task_processing_overrides_runtime_defaults_and_survives_serialization() {
    let settings = super::SettingsSnapshot {
        retain_raw_streams: true,
        embed_cover: true,
        embed_subtitles: true,
        ..Default::default()
    };
    let request: crate::selection::SelectionCreateTasksRequest = serde_json::from_value(serde_json::json!({
        "source_id": "test", "part_ids": [], "retain_raw_streams": false, "embed_cover": false, "embed_subtitles": false
    })).unwrap();
    let options =
        crate::selection::download_options_from_request(&request, &settings, None).unwrap();
    let selection = bdl_core::queue::DownloadTaskMediaSelection {
        nfo_metadata: Default::default(),
        processing: options.processing,
        ..Default::default()
    };
    let restored: bdl_core::queue::DownloadTaskMediaSelection =
        serde_json::from_str(&serde_json::to_string(&selection).unwrap()).unwrap();
    let runtime =
        super::DownloadRuntimeOptions::from(&settings).with_processing(restored.processing);
    assert!(!runtime.retain_raw_streams && !runtime.embed_cover && !runtime.embed_subtitles);
    let legacy: bdl_core::queue::DownloadTaskMediaSelection = serde_json::from_value(serde_json::json!({ "video_quality": "80", "audio_quality": "30280", "video_codec": "avc", "container": "mkv" })).unwrap();
    let legacy_runtime =
        super::DownloadRuntimeOptions::from(&settings).with_processing(legacy.processing);
    assert!(
        legacy_runtime.retain_raw_streams
            && legacy_runtime.embed_cover
            && legacy_runtime.embed_subtitles
    );
    assert!(settings.embed_cover);
}

#[test]
fn task_launch_context_uses_the_supplied_latest_settings() {
    let settings = super::SettingsSnapshot {
        proxy_mode: bdl_core::settings::ProxyMode::Custom,
        proxy_url: Some("http://127.0.0.1:7890".to_owned()),
        retry_count: 5,
        segment_count: 8,
        ffmpeg_path: Some("C:/tools/ffmpeg.exe".to_owned()),
        retain_raw_streams: true,
        embed_cover: true,
        embed_subtitles: true,
        ..Default::default()
    };

    let settings = Arc::new(settings);
    let launch = queue_task_launch_context(settings.clone(), Some(3 * 1024 * 1024));

    assert_eq!(launch.settings, settings);
    assert_eq!(launch.fetch_config.max_retries, 5);
    assert_eq!(launch.fetch_config.proxy_mode, settings.proxy_mode);
    assert_eq!(
        launch.fetch_config.proxy_url.as_deref(),
        Some("http://127.0.0.1:7890")
    );
    assert_eq!(launch.fetch_config.segment_count, 8);
    assert_eq!(
        launch.fetch_config.speed_limit_bytes_per_second,
        Some(3 * 1024 * 1024)
    );
    assert_eq!(
        launch.runtime_options.ffmpeg_path.as_deref(),
        Some(std::path::Path::new("C:/tools/ffmpeg.exe"))
    );
    assert!(launch.runtime_options.retain_raw_streams);
    assert!(launch.runtime_options.embed_cover);
    assert!(launch.runtime_options.embed_subtitles);
}

#[test]
fn missing_urls_reach_the_fetcher_for_required_tracks_only() {
    assert!(!should_fetch(&resource(
        DownloadResourceIntent::Cover,
        Vec::new()
    )));
    for intent in [DownloadResourceIntent::Video, DownloadResourceIntent::Audio] {
        assert!(should_fetch(&resource(intent, Vec::new())));
    }
}

#[test]
fn should_fetch_downloads_subtitle_and_danmaku_assets_with_urls() {
    let subtitle = resource(
        DownloadResourceIntent::Subtitle,
        vec!["https://example.invalid/subtitle.json".to_owned()],
    );
    let danmaku = resource(
        DownloadResourceIntent::Danmaku,
        vec!["https://example.invalid/danmaku.xml".to_owned()],
    );

    assert!(should_fetch(&subtitle));
    assert!(should_fetch(&danmaku));
}

#[test]
fn missing_optional_asset_messages_explain_why_the_resource_was_skipped() {
    assert_eq!(
        super::missing_asset_message(DownloadResourceIntent::Subtitle),
        "跳过字幕：当前视频未提供可下载字幕"
    );
    assert_eq!(
        super::missing_asset_message(DownloadResourceIntent::Danmaku),
        "跳过弹幕：未能获取弹幕地址"
    );
    assert_eq!(
        super::missing_asset_log_level(),
        QueueLogLevel::Info,
        "known-missing optional assets are not partial failures"
    );
}

#[tokio::test]
async fn completed_output_with_cleaned_media_inputs_is_recoverable() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should follow Unix epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bdl-recover-output-{nonce}"));
    std::fs::create_dir_all(&dir).expect("test directory should be created");
    let output_path = dir.join("finished.mp4");
    std::fs::write(&output_path, b"muxed-output").expect("output fixture should be written");
    let mut video = resource(
        DownloadResourceIntent::Video,
        vec!["https://example.invalid/video".to_owned()],
    );
    video.status = ResourceStatus::Completed;
    video.target_path = dir.join("cleaned-video.m4s");
    let task = DownloadTask {
        id: "task:recover".to_owned(),
        title: "recover".to_owned(),
        source_id: "video:recover".to_owned(),
        status: TaskStatus::Paused,
        resources: vec![video],
        output_path,
        export_target: None,
        refresh_intent: None,
        media_selection: DownloadTaskMediaSelection::default(),
        scheduled_at: None,
        speed_limit_bytes_per_second: None,
    };

    assert!(
        has_recoverable_completed_output(&task)
            .await
            .expect("recovery check should succeed")
    );

    let _ = std::fs::remove_dir_all(dir);
}

fn resource(intent: DownloadResourceIntent, current_urls: Vec<String>) -> DownloadResource {
    let suffix = format!("{intent:?}").to_ascii_lowercase();
    DownloadResource {
        id: format!("resource:{suffix}"),
        kind: DownloadResourceKind::Asset,
        intent,
        current_urls,
        headers: Vec::new(),
        target_path: PathBuf::from(&suffix),
        temp_path: PathBuf::from(format!("{suffix}.bdlpart")),
        status: ResourceStatus::Pending,
    }
}
