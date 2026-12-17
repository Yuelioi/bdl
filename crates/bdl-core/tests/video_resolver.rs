use async_trait::async_trait;
use bdl_core::error::BdlError;
use bdl_core::input::ClassifiedInput;
use bdl_core::model::{AssetKind, FetchPolicy, MediaKind, SourceKind, StreamCodec, StreamQuality};
use bdl_core::resolver::video::{
    BpiVideoApi, ResolvedDashStream, ResolvedPlayUrl, ResolvedPlayerInfo, ResolvedSubtitle,
    ResolvedVideo, ResolvedVideoPage, VideoApi, VideoInputId, VideoResolver,
};
use bdl_core::resolver::{ResolveOptions, Resolver};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
struct FakeVideoApi {
    video: ResolvedVideo,
    play_url: ResolvedPlayUrl,
    player_info: ResolvedPlayerInfo,
}

#[derive(Debug, Clone)]
struct CountingVideoApi {
    calls: Arc<Mutex<Vec<(&'static str, u64)>>>,
}

#[derive(Debug)]
struct MetadataOnlyApi(FakeVideoApi);
#[async_trait]
impl VideoApi for MetadataOnlyApi {
    async fn view(&self, id: &VideoInputId) -> Result<ResolvedVideo, BdlError> {
        self.0.view(id).await
    }
    async fn play_url(&self, _: &VideoInputId, _: u64) -> Result<ResolvedPlayUrl, BdlError> {
        panic!("cover/NFO export must not depend on playback authorization")
    }
    async fn player_info(&self, _: &VideoInputId, _: u64) -> Result<ResolvedPlayerInfo, BdlError> {
        panic!("cover/NFO export does not request subtitles")
    }
}

#[tokio::test]
async fn cover_and_nfo_plan_succeeds_without_playback_or_subtitle_requests() {
    use bdl_core::{
        planner::{DownloadOptions, plan_selected_parts},
        queue::DownloadResourceIntent,
        workflow::{AssetOutput, DownloadWorkflow, MediaInput},
    };
    let tree = VideoResolver::with_api(MetadataOnlyApi(fake_api()))
        .resolve_assets(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".into()),
            None,
            false,
        )
        .await
        .unwrap();
    let mut options = DownloadOptions::new(std::path::PathBuf::from("downloads"));
    DownloadWorkflow {
        video: MediaInput::default(),
        audio: MediaInput::default(),
        cover: AssetOutput {
            enabled: true,
            ..Default::default()
        },
        nfo: true,
        merge_media: false,
        ..Default::default()
    }
    .apply(&mut options)
    .unwrap();
    let tasks = plan_selected_parts(
        &tree,
        &[tree.groups[0].items[0].parts[0].id.clone()],
        &options,
    )
    .unwrap();
    assert_eq!(tasks.len(), 1);
    assert!(
        tasks[0]
            .resources
            .iter()
            .any(|resource| resource.intent == DownloadResourceIntent::Cover)
    );
    assert!(
        tasks[0]
            .resources
            .iter()
            .any(|resource| resource.intent == DownloadResourceIntent::Nfo)
    );
    assert!(tasks[0].resources.iter().all(|resource| matches!(
        resource.intent,
        DownloadResourceIntent::Cover | DownloadResourceIntent::Nfo
    )));
}

#[async_trait]
impl VideoApi for CountingVideoApi {
    async fn view(&self, _id: &VideoInputId) -> Result<ResolvedVideo, BdlError> {
        self.calls
            .lock()
            .expect("calls should lock")
            .push(("view", 0));
        Ok(ResolvedVideo {
            statistics: None,
            collection: None,
            nfo_metadata: Default::default(),
            aid: 170001,
            bvid: "BV1xx411c7mD".to_owned(),
            default_cid: 62131,
            title: "large fixture".to_owned(),
            owner_name: None,
            owner_avatar_url: None,
            owner_mid: None,
            publish_date: None,
            cover_url: None,
            pages: (62131..62321)
                .enumerate()
                .map(|(index, cid)| ResolvedVideoPage {
                    cid,
                    index: index as u32 + 1,
                    title: format!("P{}", index + 1),
                    duration_seconds: Some(30),
                })
                .collect(),
        })
    }

    async fn play_url(&self, _id: &VideoInputId, cid: u64) -> Result<ResolvedPlayUrl, BdlError> {
        self.calls
            .lock()
            .expect("calls should lock")
            .push(("play", cid));
        Ok(ResolvedPlayUrl::default())
    }

    async fn player_info(
        &self,
        _id: &VideoInputId,
        cid: u64,
    ) -> Result<ResolvedPlayerInfo, BdlError> {
        self.calls
            .lock()
            .expect("calls should lock")
            .push(("player", cid));
        Ok(ResolvedPlayerInfo::default())
    }
}

#[async_trait]
impl VideoApi for FakeVideoApi {
    async fn view(&self, id: &VideoInputId) -> Result<ResolvedVideo, BdlError> {
        assert_eq!(id, &VideoInputId::Bvid("BV1xx411c7mD".to_owned()));
        Ok(self.video.clone())
    }

    async fn play_url(&self, id: &VideoInputId, cid: u64) -> Result<ResolvedPlayUrl, BdlError> {
        assert_eq!(id, &VideoInputId::Bvid("BV1xx411c7mD".to_owned()));
        assert!(self.video.pages.iter().any(|page| page.cid == cid));
        Ok(self.play_url.clone())
    }

    async fn player_info(
        &self,
        id: &VideoInputId,
        cid: u64,
    ) -> Result<ResolvedPlayerInfo, BdlError> {
        assert_eq!(id, &VideoInputId::Bvid("BV1xx411c7mD".to_owned()));
        assert!(self.video.pages.iter().any(|page| page.cid == cid));
        Ok(self.player_info.clone())
    }
}

#[tokio::test]
async fn video_resolver_resolves_bv_without_streams() -> Result<(), BdlError> {
    let resolver = VideoResolver::with_api(fake_api());

    let tree = resolver
        .resolve(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            ResolveOptions {
                fetch_streams: false,
            },
        )
        .await?;

    assert_eq!(tree.source.kind, SourceKind::Video);
    assert_eq!(tree.source.id.0, "video:BV1xx411c7mD");
    assert_eq!(tree.source.input, "BV1xx411c7mD");
    assert_eq!(tree.source.title, "fixture video");
    assert_eq!(tree.source.loaded_count, 1);
    assert_eq!(tree.source.total_count, Some(1));
    assert!(!tree.source.has_more);

    let group = tree.groups.first().expect("group should exist");
    assert_eq!(group.id.0, "group:BV1xx411c7mD");
    assert_eq!(group.kind, "video");
    assert_eq!(group.title, "fixture video");

    let item = group.items.first().expect("item should exist");
    assert_eq!(item.id.0, "item:BV1xx411c7mD");
    assert_eq!(item.title, "fixture video");
    assert_eq!(item.owner_name.as_deref(), Some("fixture owner"));
    assert_eq!(item.publish_date.as_deref(), Some("2025-12-31"));
    assert_eq!(
        item.cover_url.as_deref(),
        Some("https://example.invalid/cover.jpg")
    );
    assert_eq!(item.duration_seconds, Some(42));

    let part = item.parts.first().expect("part should exist");
    assert_eq!(part.id.0, "part:BV1xx411c7mD:62131");
    assert_eq!(part.title, "P1");
    assert_eq!(part.aid, Some(170001));
    assert_eq!(part.bvid.as_deref(), Some("BV1xx411c7mD"));
    assert_eq!(part.cid, Some(62131));
    assert_eq!(part.duration_seconds, Some(42));
    assert!(part.streams.is_empty());
    assert_eq!(part.assets[0].kind, AssetKind::Cover);
    assert_eq!(part.assets[0].fetch_policy, FetchPolicy::OnDemand);

    Ok(())
}

#[tokio::test]
async fn video_resolver_maps_dash_streams_when_requested() -> Result<(), BdlError> {
    let mut api = fake_api();
    api.video.pages.push(ResolvedVideoPage {
        cid: 62132,
        index: 2,
        title: "Ending".into(),
        duration_seconds: Some(20),
    });
    let resolver = VideoResolver::with_api(api);

    let tree = resolver
        .resolve(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            ResolveOptions {
                fetch_streams: true,
            },
        )
        .await?;

    let streams = &tree.groups[0].items[0].parts[0].streams;
    let video = streams
        .iter()
        .find(|stream| stream.kind == MediaKind::Video)
        .expect("video stream should exist");
    assert_eq!(video.quality, StreamQuality::Quality(80));
    assert_eq!(video.codec, StreamCodec::Avc);
    assert_eq!(video.bandwidth, Some(1_200_000));
    assert_eq!(
        video.urls,
        vec![
            "https://example.invalid/video.m4s".to_owned(),
            "https://example.invalid/video-backup.m4s".to_owned()
        ]
    );
    assert!(video.headers.iter().any(|header| header.name == "Referer"));
    let request = bpi_rs::BpiClient::new()
        .expect("API client")
        .get("https://api.bilibili.com/x/test")
        .build()
        .expect("API request");
    for name in ["User-Agent", "Referer", "Origin"] {
        assert_eq!(request.headers().get_all(name).iter().count(), 1);
    }
    assert_eq!(
        video
            .headers
            .iter()
            .find(|header| header.name == "User-Agent")
            .unwrap()
            .value,
        request.headers()["User-Agent"].to_str().unwrap(),
    );

    let audio = streams
        .iter()
        .find(|stream| stream.kind == MediaKind::Audio)
        .expect("audio stream should exist");
    assert_eq!(audio.quality, StreamQuality::Quality(30280));
    assert_eq!(audio.codec, StreamCodec::Aac);
    assert_eq!(audio.bandwidth, Some(192_000));

    let id = tree.groups[0].items[0].parts[0].id.clone();
    let mut options = bdl_core::planner::DownloadOptions::new("downloads".into());
    options.naming_template = "{index}-{title}.{ext}".to_owned();
    options.naming_template_version = 1;
    let prepared = bdl_core::planner::plan_queue_selection(
        &tree,
        std::slice::from_ref(&id),
        &std::collections::HashSet::from([id.clone()]),
        &options,
        None,
        6,
    )?;
    assert!(prepared[0].media_selection.deferred.is_none());
    assert!(
        prepared[0]
            .output_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("7-")
    );
    assert!(prepared[0].resources.iter().any(|resource| {
        resource
            .current_urls
            .iter()
            .any(|url| url == "https://example.invalid/video.m4s")
    }));
    let queued = bdl_core::planner::plan_queue_selection(
        &tree,
        &[id],
        &std::collections::HashSet::new(),
        &options,
        None,
        6,
    )?;
    assert!(queued[0].media_selection.deferred.is_some());
    assert!(queued[0].resources.is_empty());
    let later = queued[0]
        .media_selection
        .deferred
        .as_ref()
        .unwrap()
        .plan(&tree)?
        .unwrap();
    assert_eq!(later.output_path, prepared[0].output_path);

    let mut tree = tree;
    tree.groups[0].items[0].collection = Some(bdl_core::model::VideoCollection {
        cover_url: None,
        section_cover_url: None,
        section_episode_count: None,
        episode: None,
        episode_count: None,
        section_count: None,
        season_id: 1,
        title: "合集".into(),
        section: Some("第一章".into()),
        index: Some(4),
    });
    let ids = tree.groups[0].items[0]
        .parts
        .iter()
        .map(|part| part.id.clone())
        .collect::<Vec<_>>();
    let options = bdl_core::planner::DownloadOptions::new("downloads".into());
    let mut single = tree.clone();
    single.groups[0].items[0].parts.truncate(1);
    for (kind, parent) in [
        (SourceKind::Video, "合集"),
        (SourceKind::Favorite, "收藏夹"),
        (SourceKind::Series, "系列"),
    ] {
        single.source.kind = kind;
        single.source.title = parent.into();
        let tasks = bdl_core::planner::plan_selected_parts(&single, &ids[..1], &options)?;
        assert_eq!(
            tasks[0].output_path,
            options
                .output_dir
                .join("第一章")
                .join(parent)
                .join("fixture video.mp4")
        );
    }
    for kind in [
        SourceKind::Uploader,
        SourceKind::WatchLater,
        SourceKind::Favorite,
        SourceKind::Collection,
    ] {
        tree.source.kind = kind;
        tree.source.title = "source list".into();
        let queue = bdl_core::planner::plan_queue_selection(
            &tree,
            &ids,
            &Default::default(),
            &options,
            None,
            0,
        )?;
        assert!(queue.iter().all(|task| task.resources.is_empty()));
        let mut plans = if kind == SourceKind::Uploader {
            assert_eq!(queue.len(), 1);
            queue[0]
                .media_selection
                .deferred
                .as_ref()
                .unwrap()
                .post_parts(&tree)
        } else {
            assert_eq!(queue.len(), 2);
            queue
                .into_iter()
                .map(|task| *task.media_selection.deferred.unwrap())
                .collect()
        };
        for (template, version, expected) in [
            (
                bdl_core::naming::DEFAULT_NAMING_TEMPLATE,
                2,
                [
                    "第一章/fixture video/P1.mp4",
                    "第一章/fixture video/Ending.mp4",
                ],
            ),
            (
                bdl_core::naming::FLAT_NAMING_TEMPLATE,
                2,
                ["P1.mp4", "Ending.mp4"],
            ),
            (
                "{parent}/{index} - {title}",
                2,
                ["fixture video/1 - P1.mp4", "fixture video/2 - Ending.mp4"],
            ),
            ("{title}", 1, ["fixture video.mp4", "2 - fixture video.mp4"]),
        ] {
            for (plan, relative) in plans.iter_mut().zip(expected) {
                plan.options.naming_template = template.into();
                plan.options.naming_template_version = version;
                let task = plan.plan(&tree)?.unwrap();
                assert_eq!(task.output_path, options.output_dir.join(relative));
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn video_resolver_hydrates_only_the_selected_cid() -> Result<(), BdlError> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let resolver = VideoResolver::with_api(CountingVideoApi {
        calls: Arc::clone(&calls),
    });

    let tree = resolver
        .resolve_target_streams(ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()), 62132)
        .await?;

    assert_eq!(
        calls.lock().expect("calls should lock").as_slice(),
        &[("view", 0), ("play", 62132), ("player", 62132)]
    );
    let parts = &tree.groups[0].items[0].parts;
    assert_eq!(parts.len(), 190);
    assert!(parts[0].streams.is_empty());
    assert!(parts[2].streams.is_empty());
    calls.lock().unwrap().clear();
    let mut queued_part = parts[1].clone();
    resolver
        .load_part_playback(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            &mut queued_part,
            true,
            false,
        )
        .await?;
    assert_eq!(calls.lock().unwrap().as_slice(), &[("play", 62132)]);
    assert_eq!(queued_part, parts[1]);
    Ok(())
}

#[tokio::test]
async fn video_resolver_maps_archive_asset_urls_when_streams_are_requested() -> Result<(), BdlError>
{
    let resolver = VideoResolver::with_api(fake_api());

    let tree = resolver
        .resolve(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            ResolveOptions {
                fetch_streams: true,
            },
        )
        .await?;

    let assets = &tree.groups[0].items[0].parts[0].assets;
    let subtitle = assets
        .iter()
        .find(|asset| asset.kind == AssetKind::Subtitle)
        .expect("subtitle asset should exist");
    assert_eq!(subtitle.format.as_deref(), Some("json"));
    assert_eq!(
        subtitle.urls,
        vec!["https://subtitle.example.invalid/zh.json".to_owned()]
    );
    assert!(
        subtitle
            .headers
            .iter()
            .any(|header| header.name == "Referer")
    );

    let danmaku = assets
        .iter()
        .find(|asset| asset.kind == AssetKind::Danmaku)
        .expect("danmaku asset should exist");
    assert_eq!(danmaku.format.as_deref(), Some("xml"));
    assert_eq!(
        danmaku.urls,
        vec!["https://comment.bilibili.com/62131.xml".to_owned()]
    );

    Ok(())
}

#[tokio::test]
async fn video_resolver_rejects_non_video_input() {
    let resolver = VideoResolver::with_api(fake_api());

    let error = resolver
        .resolve(
            ClassifiedInput::Uploader { mid: 1000001 },
            ResolveOptions::default(),
        )
        .await
        .expect_err("uploader input should not resolve through video resolver");

    assert!(matches!(
        error,
        BdlError::UnsupportedSource { kind } if kind == "uploader"
    ));
}

#[tokio::test]
async fn live_video_resolver_resolves_bv_when_enabled() -> Result<(), BdlError> {
    if std::env::var("BDL_LIVE_TEST").ok().as_deref() != Some("1") {
        return Ok(());
    }

    let resolver = VideoResolver::with_api(BpiVideoApi::new()?);
    let tree = resolver
        .resolve(
            ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            ResolveOptions {
                fetch_streams: false,
            },
        )
        .await?;

    assert!(!tree.groups.is_empty());
    assert!(!tree.groups[0].items.is_empty());
    assert!(!tree.groups[0].items[0].parts.is_empty());
    Ok(())
}

fn fake_api() -> FakeVideoApi {
    FakeVideoApi {
        video: ResolvedVideo {
            statistics: None,
            collection: None,
            nfo_metadata: Default::default(),
            aid: 170001,
            bvid: "BV1xx411c7mD".to_owned(),
            default_cid: 62131,
            title: "fixture video".to_owned(),
            owner_name: Some("fixture owner".to_owned()),
            owner_avatar_url: None,
            owner_mid: Some(1001),
            publish_date: Some("2025-12-31".to_owned()),
            cover_url: Some("https://example.invalid/cover.jpg".to_owned()),
            pages: vec![ResolvedVideoPage {
                cid: 62131,
                index: 1,
                title: "P1".to_owned(),
                duration_seconds: Some(42),
            }],
        },
        play_url: ResolvedPlayUrl {
            video: vec![ResolvedDashStream {
                id: 80,
                base_url: "https://example.invalid/video.m4s".to_owned(),
                backup_urls: vec!["https://example.invalid/video-backup.m4s".to_owned()],
                bandwidth: Some(1_200_000),
                details: Default::default(),
                codecs: "avc1.640032".to_owned(),
            }],
            audio: vec![ResolvedDashStream {
                id: 30280,
                base_url: "https://example.invalid/audio.m4s".to_owned(),
                backup_urls: Vec::new(),
                bandwidth: Some(192_000),
                details: Default::default(),
                codecs: "mp4a.40.2".to_owned(),
            }],
        },
        player_info: ResolvedPlayerInfo {
            subtitles: vec![ResolvedSubtitle {
                lan: "zh-CN".to_owned(),
                lan_doc: "中文".to_owned(),
                url: "//subtitle.example.invalid/zh.json".to_owned(),
            }],
        },
    }
}
