use super::transfers::task_media_refresh_ids;
use super::{AppState, load_account_snapshot, select_startup_data_dir};
use crate::parse_session::{
    PartHydrationRequest, append_source_page, find_part, hydrate_placeholder_part,
    merge_browsed_page, next_page_request, normalize_selected_part_ids, remap_selected_part_ids,
    should_continue_loading,
};
use crate::queue_coordinator::{ManualRetry, QueueAction, TaskQueue, prepare_startup_recovery};
use crate::secure_store::SecureStore;
use chrono::Utc;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use bdl_core::account::AccountSummary;
use bdl_core::fetcher::BandwidthLimiter;
use bdl_core::ids::{GroupId, ItemId, PartId, SourceId};
use bdl_core::input::ClassifiedInput;
use bdl_core::model::{
    HeaderPair, MediaKind, MediaStream, NormalizedGroup, NormalizedItem, NormalizedPart,
    NormalizedSourceTree, PageState, SourceKind, SourceSummary, StreamCodec, StreamQuality,
};
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::queue::{
    DownloadResource, DownloadResourceIntent, DownloadResourceKind, DownloadTask,
    DownloadTaskMediaSelection, DownloadTaskRefreshInput, DownloadTaskRefreshIntent,
    DuplicateTaskPolicy, ResourceStatus, TaskStatus,
};
use bdl_core::resolver::paged::PageRequest;
use bdl_core::settings::AppSettings;
use bdl_core::storage::TaskStorage;

fn missing_stream_resolution() -> crate::download_resolution::DownloadResolution {
    crate::download_resolution::DownloadResolution::for_selection(
        crate::download_resolution::SelectionPreparation::MissingStreams,
        &bdl_core::planner::DownloadOptions::new("downloads".into()),
    )
}

#[test]
#[ignore = "manual scaling measurement with a real SQLite queue"]
fn measure_single_task_commits_across_queue_sizes() {
    for size in [100, 1000, 5000] {
        let data_dir = temp_state_dir();
        let tasks = (0..size)
            .map(|index| {
                let mut task = task_with_id(&format!("task:{index}"));
                task.resources = vec![resource_with_intent_status(
                    &task.id,
                    DownloadResourceIntent::Video,
                    ResourceStatus::Pending,
                )];
                task.status = TaskStatus::Waiting;
                task
            })
            .collect();
        let state = test_state_with_tasks(&data_dir, tasks);
        let id = format!("task:{}", size - 1);
        let mut times = Vec::new();
        for index in 0..21 {
            let start = std::time::Instant::now();
            state
                .set_task_speed_limit(&id, Some((index + 1) * 1024 * 1024))
                .unwrap();
            times.push(start.elapsed());
        }
        times.sort();
        eprintln!(
            "single commit in {size} tasks, median {:?} p95 {:?}",
            times[10], times[19]
        );
        let stored = TaskStorage::open(data_dir.join("tasks.sqlite"))
            .unwrap()
            .load_tasks()
            .unwrap();
        assert_eq!(stored.len(), size);
        assert_eq!(
            stored.last().unwrap().speed_limit_bytes_per_second,
            Some(21 * 1024 * 1024)
        );
        assert_eq!(stored, state.queue_snapshot().unwrap());
        drop(state);
        std::fs::remove_dir_all(data_dir).unwrap();
    }
}

#[test]
fn rejected_user_transitions_preserve_terminal_rows_and_revision() {
    let data_dir = temp_state_dir();
    let mut tasks = vec![task_with_id("failed"), task_with_id("cancelled")];
    tasks[1].status = TaskStatus::Cancelled;
    let state = test_state_with_tasks(&data_dir, tasks.clone());
    let revision = state.queue_revision();
    for status in [TaskStatus::Paused, TaskStatus::Cancelled] {
        for task in &tasks {
            assert!(state.update_task_status(&task.id, status).is_err());
        }
        let result = state
            .bulk_update_tasks(
                &["failed".into(), "cancelled".into()],
                QueueAction::try_from(status).unwrap(),
            )
            .unwrap();
        assert_eq!(result.failed.len(), 2);
        assert!(result.updated.is_empty());
    }
    assert_eq!(state.queue_revision(), revision);
    assert_eq!(state.queue_snapshot().unwrap(), tasks);
    assert_eq!(
        TaskStorage::open(data_dir.join("tasks.sqlite"))
            .unwrap()
            .load_tasks()
            .unwrap(),
        tasks
    );
    drop(state);
    std::fs::remove_dir_all(data_dir).unwrap();
}

#[test]
fn deferred_commit_checks_the_frozen_selection_and_preserves_the_queue_id() {
    use bdl_core::planner::streams::{ManualStreams, StreamKey};
    use bdl_core::planner::{DownloadOptions, plan_queue_selection};
    let dir = tempfile::tempdir().unwrap();
    let mut tree = video_tree();
    let part = &mut tree.groups[0].items[0].parts[0];
    let id = part.id.clone();
    part.streams.push(profiled_media_stream(
        MediaKind::Video,
        StreamQuality::Quality(80),
        StreamCodec::Hevc,
        200_000,
        "https://example.invalid/one",
    ));
    let manual = ManualStreams {
        part_id: id.clone(),
        video: Some(StreamKey {
            quality: 80,
            codec: StreamCodec::Hevc,
            bandwidth: Some(200_000),
        }),
        audio: None,
    };
    let mut options = DownloadOptions::new(dir.path().join("downloads"));
    manual.workflow("mkv").apply(&mut options).unwrap();
    options.manual_streams = Some(manual.clone());
    let mut task = plan_queue_selection(&tree, &[id], &Default::default(), &options, None, 0)
        .unwrap()
        .remove(0);
    // A persisted row's identity is fixed at enqueue, independently of the
    // planner's current ID format and duplicate-copy suffixes.
    task.id = "task:persisted:copy:2".into();
    let state = test_state_with_tasks(dir.path(), vec![task]);
    let queued = state.take_next_startable_task().unwrap().unwrap();
    let token = state.register_task_cancel_token(&queued.id).unwrap();
    let planned = queued
        .media_selection
        .deferred
        .as_ref()
        .unwrap()
        .plan(&tree)
        .unwrap()
        .unwrap();
    let commit = |task| {
        state.commit_queued_download(
            &queued,
            Some(task),
            DuplicateNamingStrategy::OverwriteExisting,
            &token,
        )
    };
    let revision = state.queue_revision();
    let mut unrelated = planned.clone();
    unrelated.id.push_str(":different");
    assert!(commit(unrelated).is_err());
    let mut different = planned.clone();
    different.media_selection.manual_streams = None;
    assert!(commit(different).is_err());
    assert_eq!(state.queue_revision(), revision);
    let ready = commit(planned).unwrap().unwrap();
    assert_eq!(ready.id, queued.id);
    assert_eq!(ready.status, TaskStatus::Downloading);
    assert_eq!(ready.media_selection.manual_streams, Some(manual));
    assert!(ready.resources.iter().all(|r| r.id.starts_with(&queued.id)));
    assert!(
        ready
            .media_selection
            .artifacts
            .iter()
            .filter_map(|a| a.resource_id.as_ref())
            .all(|id| ready.resources.iter().any(|r| &r.id == id))
    );
    assert_eq!(state.storage.lock().unwrap().load_tasks().unwrap(), [ready]);
}

#[test]
fn redownload_reclaims_skipped_danmaku_without_overwriting_an_unowned_file() {
    use bdl_core::model::{AssetKind, DerivedAsset, FetchPolicy};
    use bdl_core::planner::{DownloadOptions, plan_selected_parts};
    use bdl_core::workflow::DownloadWorkflow;

    let dir = tempfile::tempdir().unwrap();
    let mut tree = video_tree();
    let part = &mut tree.groups[0].items[0].parts[0];
    part.streams = vec![
        media_stream(MediaKind::Video, "https://cdn.example/video.m4s"),
        media_stream(MediaKind::Audio, "https://cdn.example/audio.m4s"),
    ];
    part.assets.push(DerivedAsset::with_urls(
        AssetKind::Danmaku,
        FetchPolicy::OnDemand,
        "xml",
        vec!["https://cdn.example/danmaku.xml".into()],
        vec![],
    ));
    let selected = [part.id.clone()];
    let mut workflow = DownloadWorkflow::default();
    workflow.danmaku.enabled = true;
    workflow.danmaku.format = "ass".into();
    workflow.danmaku.retain_original = true;
    let mut options = DownloadOptions::new(dir.path().to_owned());
    workflow.apply(&mut options).unwrap();
    let mut task = plan_selected_parts(&tree, &selected, &options)
        .unwrap()
        .remove(0);
    let planned = task.media_selection.artifacts.clone();
    let ass = planned
        .iter()
        .find(|a| a.path.extension().unwrap() == "ass")
        .unwrap();
    let id = task.id.clone();
    task.status = TaskStatus::Muxing;
    let state = test_state_with_tasks(dir.path(), vec![task]);
    let token = state.register_task_cancel_token(&id).unwrap();
    let verified = state
        .verify_task_outputs(&id, std::slice::from_ref(&ass.path))
        .unwrap();
    assert!(!verified.file_paths().contains(&ass.path));
    state.complete_download_part(&id, &token).unwrap().unwrap();
    state.clear_task_cancel_token(&id).unwrap();

    std::fs::create_dir_all(ass.path.parent().unwrap()).unwrap();
    std::fs::write(&ass.path, b"other file").unwrap();
    assert!(state.retry_task(&id).is_err());
    assert_eq!(std::fs::read(&ass.path).unwrap(), b"other file");
    assert!(
        !state
            .task_snapshot(&id)
            .unwrap()
            .file_paths()
            .contains(&ass.path)
    );
    std::fs::remove_file(&ass.path).unwrap();

    let retried = state.retry_task(&id).unwrap();
    assert!(retried.file_paths().contains(&ass.path));
    assert_eq!(retried.media_selection.artifacts, planned);
    assert_eq!(
        state.storage.lock().unwrap().load_tasks().unwrap(),
        [retried]
    );
}

#[test]
fn retry_does_not_consume_another_downloads_retained_input() {
    let dir = tempfile::tempdir().unwrap();
    let mut task = task_with_id("done");
    task.status = TaskStatus::Completed;
    task.output_path = dir.path().join("movie.mkv");
    task.media_selection.workflow = Some(Default::default());
    let mut video = resource_with_status(ResourceStatus::Completed);
    video.target_path = dir.path().join("movie.video.m4s");
    video.temp_path = dir.path().join("movie.video.m4s.bdlpart");
    std::fs::write(&video.target_path, b"previous track").unwrap();
    task.resources.push(video);
    let state = test_state_with_tasks(dir.path(), vec![task.clone()]);
    let revision = state.queue_revision();
    assert!(state.retry_task(&task.id).is_err());
    let batch = state
        .bulk_update_tasks(
            std::slice::from_ref(&task.id),
            QueueAction::Retry(ManualRetry::RefreshUrls),
        )
        .unwrap();
    assert_eq!(batch.failed.len(), 1);
    assert!(batch.updated.is_empty());
    assert_eq!(state.queue_revision(), revision);
    assert_eq!(state.task_snapshot(&task.id).unwrap(), task);
    assert_eq!(
        std::fs::read(&task.resources[0].target_path).unwrap(),
        b"previous track"
    );
    assert_eq!(state.storage.lock().unwrap().load_tasks().unwrap(), [task]);
}

#[test]
fn user_actions_and_failed_only_retry_follow_the_same_rules_in_single_and_bulk_calls() {
    use TaskStatus::*;
    let statuses = [
        Waiting,
        Parsing,
        Downloading,
        MuxQueued,
        Muxing,
        Completed,
        Failed,
        Paused,
        Cancelled,
    ];
    for (action, allowed, expected) in [
        (
            QueueAction::Pause,
            vec![Waiting, Parsing, Downloading, MuxQueued],
            Paused,
        ),
        (
            QueueAction::Cancel,
            vec![Waiting, Parsing, Downloading, MuxQueued, Paused],
            Cancelled,
        ),
        (QueueAction::Resume, vec![Paused], Waiting),
        (
            QueueAction::Retry(ManualRetry::ReuseUrls),
            vec![Completed, Failed, Cancelled],
            Waiting,
        ),
        (
            QueueAction::Retry(ManualRetry::FailedOnly),
            vec![Failed],
            Waiting,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let tasks = statuses
            .iter()
            .map(|status| {
                let mut task = task_with_id(&format!("{status:?}"));
                task.status = *status;
                task.output_path = dir.path().join(format!("{status:?}.mp4"));
                task
            })
            .collect::<Vec<_>>();
        let single = test_state_with_tasks(&dir.path().join("single"), tasks.clone());
        let batch = test_state_with_tasks(&dir.path().join("batch"), tasks.clone());
        for task in &tasks {
            let outcome = match action {
                QueueAction::Retry(mode) => single.retry_task_with_mode(&task.id, mode),
                _ => single.update_task_status(&task.id, expected),
            };
            assert_eq!(
                outcome.is_ok(),
                allowed.contains(&task.status),
                "{action:?} on {:?}",
                task.status
            );
        }
        let ids = tasks.iter().rev().map(|t| t.id.clone()).collect::<Vec<_>>();
        let result = batch.bulk_update_tasks(&ids, action).unwrap();
        assert_eq!(result.updated.len(), allowed.len());
        assert_eq!(result.failed.len(), tasks.len() - allowed.len());
        assert!(result.updated.iter().all(|t| t.status == expected));
        assert_eq!(batch.queue_revision(), 1);
        let after = single.queue_snapshot().unwrap();
        assert_eq!(batch.queue_snapshot().unwrap(), after);
        assert_eq!(queue_ids(&after), queue_ids(&tasks));
        // Waiting for the mux permit is a runtime-only subdivision of Downloading.
        let mut durable = after;
        for task in &mut durable {
            if task.status == MuxQueued {
                task.status = Downloading;
            }
        }
        assert_eq!(batch.storage.lock().unwrap().load_tasks().unwrap(), durable);
        assert_eq!(
            single.storage.lock().unwrap().load_tasks().unwrap(),
            durable
        );
    }
}

#[test]
fn scheduler_failure_stops_transfers_without_disturbing_a_resume_schedule_or_final_mux() {
    use TaskStatus::*;
    for reject in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut tasks = [
            Parsing,
            Downloading,
            MuxQueued,
            Muxing,
            Waiting,
            Paused,
            Completed,
        ]
        .map(|status| {
            let mut task = task_with_id(&format!("{status:?}"));
            task.status = status;
            task
        })
        .to_vec();
        let mut scheduled = task_with_id("scheduled");
        scheduled.status = Waiting;
        scheduled.scheduled_at = Some(Utc::now() + chrono::Duration::hours(1));
        tasks.push(scheduled);
        let state = test_state_with_tasks(dir.path(), tasks.clone());
        let load = || state.storage.lock().unwrap().load_tasks().unwrap();
        let durable = load();
        let tokens = tasks
            .iter()
            .map(|task| state.register_task_cancel_token(&task.id).unwrap())
            .collect::<Vec<_>>();
        if reject {
            rusqlite::Connection::open(dir.path().join("tasks.sqlite")).unwrap()
                .execute_batch("CREATE TRIGGER reject_pause BEFORE UPDATE ON tasks WHEN OLD.id = 'MuxQueued' BEGIN SELECT RAISE(ABORT, 'injected shutdown failure'); END;").unwrap();
        }
        let outcome = state.pause_worker_transfers();
        for (task, token) in tasks.iter().zip(tokens) {
            assert_eq!(
                token.is_cancelled(),
                matches!(task.status, Parsing | Downloading | MuxQueued)
            );
        }
        if reject {
            assert!(outcome.is_err());
            assert_eq!(state.queue_revision(), 0);
            assert_eq!(load(), durable);
        } else {
            let changed = outcome.unwrap();
            assert_eq!(queue_ids(&changed), ["Parsing", "Downloading", "MuxQueued"]);
            assert_eq!(state.queue_revision(), 1);
            for task in &mut tasks[..3] {
                task.status = Paused;
            }
            assert_eq!(load(), tasks);
        }
        assert_eq!(state.queue_snapshot().unwrap(), tasks);
    }
}

#[test]
fn scheduler_drain_finishes_the_current_mux_but_does_not_start_another_part() {
    let dir = tempfile::tempdir().unwrap();
    let mut post = task_with_id("post");
    post.status = TaskStatus::Muxing;
    let mut next = post.clone();
    next.output_path = "downloads/second.mp4".into();
    post.media_selection.post = Some(Box::new(bdl_core::queue::PostDownload {
        pending: Default::default(),
        replay: [next].into(),
        finished: Vec::new(),
        total: 2,
    }));
    let state = test_state_with_tasks(dir.path(), vec![post]);
    let token = state.register_task_cancel_token("post").unwrap();
    assert!(state.pause_worker_transfers().unwrap().is_empty());
    assert_eq!(state.task_status("post").unwrap(), TaskStatus::Muxing);
    let row = state
        .complete_download_part("post", &token)
        .unwrap()
        .unwrap();
    assert_eq!(row.status, TaskStatus::Paused);
    let finished = &row.media_selection.post.as_ref().unwrap().finished;
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].status, TaskStatus::Completed);
    assert_eq!(state.storage.lock().unwrap().load_tasks().unwrap(), [row]);
}

#[test]
fn bulk_queue_commit_integrates_storage_rollback_cancellation_and_partial_ids() {
    let data_dir = temp_state_dir();
    let tasks = (0..500)
        .map(|index| {
            let mut task = task_with_id(&format!("task:{index}"));
            task.status = TaskStatus::Waiting;
            task
        })
        .collect::<Vec<_>>();
    let state = test_state_with_tasks(&data_dir, tasks.clone());
    let token = state.register_task_cancel_token("task:0").unwrap();
    let db = rusqlite::Connection::open(data_dir.join("tasks.sqlite")).unwrap();
    db.execute_batch("CREATE TRIGGER reject_last BEFORE UPDATE ON tasks WHEN OLD.id = 'task:499' BEGIN SELECT RAISE(ABORT, 'injected batch failure'); END;").unwrap();
    let mut ids = tasks.iter().map(|task| task.id.clone()).collect::<Vec<_>>();
    assert!(state.bulk_update_tasks(&ids, QueueAction::Pause).is_err());
    assert_eq!(state.queue_snapshot().unwrap(), tasks);
    assert_eq!(
        TaskStorage::open(data_dir.join("tasks.sqlite"))
            .unwrap()
            .load_tasks()
            .unwrap(),
        tasks
    );
    assert!(!token.is_cancelled());
    db.execute_batch("DROP TRIGGER reject_last;").unwrap();
    ids.extend(["missing".into(), "task:0".into()]);
    let started = std::time::Instant::now();
    let result = state.bulk_update_tasks(&ids, QueueAction::Pause).unwrap();
    eprintln!("500-task batch commit: {:?}", started.elapsed());
    assert_eq!(result.updated.len(), 500);
    assert_eq!(result.failed.len(), 1);
    assert!(token.is_cancelled());
    assert_eq!(
        TaskStorage::open(data_dir.join("tasks.sqlite"))
            .unwrap()
            .load_tasks()
            .unwrap(),
        state.queue_snapshot().unwrap()
    );
    drop(db);
    drop(state);
    std::fs::remove_dir_all(data_dir).unwrap();
}

#[tokio::test]
#[ignore = "live Bilibili probe: set BDL_TEST_SHORT_URL and BDL_TEST_SHORT_BVID"]
async fn short_link_live_parse_source() {
    let input = std::env::var("BDL_TEST_SHORT_URL").expect("BDL_TEST_SHORT_URL");
    let bvid = std::env::var("BDL_TEST_SHORT_BVID").expect("BDL_TEST_SHORT_BVID");
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let result = state.parse_source(&input, false).await;
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
    let tree = result.expect("short link should resolve through the application entry");
    assert_eq!(tree.source.kind, SourceKind::Video);
    assert!(
        tree.groups
            .iter()
            .flat_map(|group| &group.items)
            .flat_map(|item| &item.parts)
            .any(|part| part.bvid.as_deref() == Some(bvid.as_str()))
    );
}

#[tokio::test]
async fn short_links_reach_redirect_validation_before_source_dispatch() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let error = state
        .parse_source("https://user:secret@b23.tv/abc", false)
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("short link redirected outside supported"),
        "short links must reach the redirect resolver, got: {error}"
    );
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
#[ignore = "live Bilibili probe: set BDL_TEST_SHARE_URL, BDL_TEST_SHARE_KIND and BDL_TEST_SHARE_ID"]
async fn shared_container_live_parse_source() {
    let input = std::env::var("BDL_TEST_SHARE_URL").expect("BDL_TEST_SHARE_URL");
    let kind = std::env::var("BDL_TEST_SHARE_KIND").expect("BDL_TEST_SHARE_KIND");
    let id = std::env::var("BDL_TEST_SHARE_ID").expect("BDL_TEST_SHARE_ID");
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    if std::env::var("BDL_TEST_USE_SAVED_ACCOUNT").as_deref() == Ok("1") {
        let cookie = SecureStore::new(&data_dir)
            .load_cookie()
            .expect("saved account credential should be readable")
            .expect("saved account cookie should exist");
        state.import_cookie(&cookie).expect("cookie should import");
        let account = state
            .verify_account()
            .await
            .expect("saved account session should verify");
        assert!(account.logged_in, "saved account session has expired");
    }
    let result = state.parse_source_with_options(&input, false, true).await;
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
    let tree = result.expect("share should resolve through the application entry");
    assert_eq!(super::source_kind_name(tree.source.kind), kind);
    assert_eq!(tree.source.id.0, id);
    assert!(tree.source.loaded_count > 0);
    println!(
        "source={} loaded={} total={:?} has_more={}",
        tree.source.id.0, tree.source.loaded_count, tree.source.total_count, tree.source.has_more
    );
}

#[test]
fn startup_data_dir_uses_legacy_state_only_when_preferred_state_is_absent() {
    let root = temp_state_dir();
    let preferred = root.join("preferred");
    let legacy = root.join("legacy");
    std::fs::create_dir_all(&legacy).expect("legacy directory should be created");
    std::fs::write(legacy.join("tasks.sqlite"), []).expect("legacy marker should be written");

    assert_eq!(select_startup_data_dir(&preferred, &legacy), legacy);

    std::fs::create_dir_all(&preferred).expect("preferred directory should be created");
    std::fs::write(preferred.join("settings.json"), "{}")
        .expect("preferred marker should be written");
    assert_eq!(select_startup_data_dir(&preferred, &legacy), preferred);

    let state = AppState::new(&preferred, root.join("downloads")).unwrap();
    let mut task = task_with_id("task:owned");
    task.status = TaskStatus::Waiting;
    let record = serde_json::json!({
        "id": "preparing", "title": "playlist", "source_id": "source", "input": "fixture",
        "origin": "parse", "status": "preparing", "processed": 0, "total": 3, "created": 0,
        "created_task_ids": null, "skipped_existing": 0, "duplicates": [], "created_at": "2026-01-01",
    });
    state
        .storage
        .lock()
        .unwrap()
        .save_preparation_record("preparing", "preparing", &record)
        .unwrap();
    for processed in 1..=2 {
        state
            .enqueue_prepared_tasks(
                vec![task.clone()],
                DuplicateTaskPolicy::Skip,
                DuplicateNamingStrategy::AppendSuffix,
                "preparing",
                |outcome| {
                    Ok(bdl_core::storage::PreparationWrite::Batch {
                        processed,
                        skipped_existing: outcome.duplicates.len(),
                    })
                },
            )
            .unwrap();
    }
    state.take_next_startable_task().unwrap().unwrap();
    assert!(matches!(
        AppState::new(&preferred, root.join("downloads")),
        Err(bdl_core::BdlError::QueueInUse)
    ));
    assert_eq!(
        state.task_status("task:owned").unwrap(),
        TaskStatus::Downloading
    );
    let persisted = TaskStorage::open(preferred.join("tasks.sqlite"))
        .unwrap()
        .load_tasks()
        .unwrap();
    assert_eq!(persisted[0].status, TaskStatus::Downloading);
    drop(state);
    let reopened = AppState::new(&preferred, root.join("downloads")).unwrap();
    assert_eq!(
        reopened.task_status("task:owned").unwrap(),
        TaskStatus::Paused
    );
    let job = reopened.preparation_jobs().pop().unwrap();
    assert_eq!(
        job.status,
        crate::preparation::PreparationStatus::Interrupted
    );
    assert_eq!(
        (job.processed, job.created, job.skipped_existing),
        (2, 1, 1)
    );
    assert_eq!(job.created_task_ids.unwrap(), ["task:owned"]);
    assert!(
        reopened
            .storage
            .lock()
            .unwrap()
            .preparation_batches("preparing")
            .unwrap()
            .is_empty()
    );
    drop(reopened);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn append_new_tasks_skips_existing_and_incoming_duplicate_ids() {
    let mut queue = TaskQueue::from(vec![
        task_with_id("task:video:fixture:part:one"),
        task_with_id("task:video:fixture:part:one"),
    ]);
    assert_eq!(queue.len(), 1);
    let inserted = queue.new_tasks(vec![
        task_with_id("task:video:fixture:part:one"),
        task_with_id("task:video:fixture:part:two"),
        task_with_id("task:video:fixture:part:two"),
    ]);

    queue.append(inserted.iter().cloned());
    assert_eq!(
        queue_ids(&queue),
        ["task:video:fixture:part:one", "task:video:fixture:part:two"]
    );
    assert_eq!(queue_ids(&inserted), ["task:video:fixture:part:two"]);
}

#[test]
fn resumed_task_waits_for_previous_attempt_to_exit() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:refresh");
    task.status = TaskStatus::Downloading;
    task.resources = vec![resource_with_status(ResourceStatus::Downloading)];
    let pending_refresh = task.clone();
    let state = test_state_with_tasks(&data_dir, vec![task]);
    let token = state.register_task_cancel_token("task:refresh").unwrap();
    state
        .update_task_status("task:refresh", TaskStatus::Paused)
        .unwrap();
    assert!(token.is_cancelled());
    state
        .update_task_status("task:refresh", TaskStatus::Waiting)
        .unwrap();
    assert!(state.take_next_startable_task().unwrap().is_none());
    let stale = media_stream(MediaKind::Video, "https://example.invalid/stale.m4s");
    assert!(
        state
            .replace_task_media_urls(&pending_refresh, Some(&stale), None)
            .is_err()
    );
    let updated = state
        .update_resource_status("task:refresh", "resource:video", ResourceStatus::Failed)
        .unwrap();
    assert_eq!(updated.resources[0].status, ResourceStatus::Pending);
    assert_eq!(
        updated.resources[0].current_urls,
        pending_refresh.resources[0].current_urls
    );
    assert!(
        state
            .finish_task_attempt("task:refresh", TaskStatus::Failed, &token, None)
            .unwrap()
            .is_none()
    );
    state.clear_task_cancel_token("task:refresh").unwrap();
    assert_eq!(
        state.take_next_startable_task().unwrap().unwrap().id,
        "task:refresh"
    );
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn active_attempt_can_retry_and_mux_failure_is_recorded() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:refresh");
    task.status = TaskStatus::Downloading;
    task.resources = vec![
        resource_with_status(ResourceStatus::Completed),
        resource_with_status(ResourceStatus::Failed),
    ];
    task.resources[1].id = "resource:audio".into();
    let state = test_state_with_tasks(&data_dir, vec![task]);
    let token = state.register_task_cancel_token("task:refresh").unwrap();
    let retried = state
        .finish_task_attempt("task:refresh", TaskStatus::Waiting, &token, None)
        .unwrap()
        .unwrap();
    assert_eq!(retried.status, TaskStatus::Waiting);
    assert_eq!(retried.resources[0].status, ResourceStatus::Completed);
    assert_eq!(retried.resources[1].status, ResourceStatus::Pending);
    state.clear_task_cancel_token("task:refresh").unwrap();
    assert_eq!(
        state
            .take_next_startable_task_at(Utc::now())
            .unwrap()
            .unwrap()
            .status,
        TaskStatus::Downloading
    );
    let token = state.register_task_cancel_token("task:refresh").unwrap();
    let waiting = state
        .transition_post_processing(
            "task:refresh",
            TaskStatus::Downloading,
            TaskStatus::MuxQueued,
            &token,
        )
        .unwrap()
        .unwrap();
    assert_eq!(waiting.status, TaskStatus::MuxQueued);
    let paused = state
        .update_task_status("task:refresh", TaskStatus::Paused)
        .unwrap();
    assert_eq!(paused.status, TaskStatus::Paused);
    assert_eq!(paused.resources[0].status, ResourceStatus::Completed);
    assert!(token.is_cancelled());
    assert!(
        state
            .transition_post_processing(
                "task:refresh",
                TaskStatus::MuxQueued,
                TaskStatus::Muxing,
                &token,
            )
            .unwrap()
            .is_none()
    );
    state.clear_task_cancel_token("task:refresh").unwrap();
    state
        .update_task_status("task:refresh", TaskStatus::Waiting)
        .unwrap();
    let resumed = state.take_next_startable_task().unwrap().unwrap();
    assert_eq!(resumed.status, TaskStatus::Downloading);
    assert!(
        state
            .update_task_status("task:refresh", TaskStatus::Waiting)
            .is_err()
    );
    assert!(state.retry_task("task:refresh").is_err());
    assert_eq!(
        state
            .bulk_update_tasks(
                &["task:refresh".into()],
                QueueAction::Retry(ManualRetry::ReuseUrls)
            )
            .unwrap()
            .failed
            .len(),
        1
    );
    let token = state.register_task_cancel_token("task:refresh").unwrap();
    let revision = state.queue_revision();
    state
        .transition_post_processing(
            "task:refresh",
            TaskStatus::Downloading,
            TaskStatus::Muxing,
            &token,
        )
        .unwrap()
        .unwrap();
    assert!(state.queue_revision() > revision);
    token.cancel(); // Pause during muxing is ignored; a real mux failure still counts.
    let problem = crate::command_error::CommandError::coded(
        bdl_core::public_error::ErrorCode::MediaFfmpegMissing,
        "ffmpeg",
    );
    let entry = problem.task_log("task:refresh", "mux");
    let failed = state
        .finish_task_attempt("task:refresh", TaskStatus::Failed, &token, Some(&entry))
        .unwrap()
        .unwrap();
    assert_eq!(failed.status, TaskStatus::Failed);
    drop(state);
    let reopened = TaskStorage::open(data_dir.join("tasks.sqlite")).unwrap();
    assert_eq!(reopened.load_tasks().unwrap()[0].status, TaskStatus::Failed);
    assert_eq!(
        reopened.load_task_logs("task:refresh", 1).unwrap()[0].problem,
        entry.problem
    );
    drop(reopened);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn late_refresh_result_preserves_stopped_task() {
    for status in [TaskStatus::Paused, TaskStatus::Cancelled] {
        for next in [TaskStatus::Waiting, TaskStatus::Failed] {
            let data_dir = temp_state_dir();
            let mut task = task_with_id("task:refresh");
            task.status = TaskStatus::Downloading;
            let state = test_state_with_tasks(&data_dir, vec![task]);
            let token = state.register_task_cancel_token("task:refresh").unwrap();
            state.cancel_running_task("task:refresh").unwrap();
            state.update_task_status("task:refresh", status).unwrap();
            assert!(
                state
                    .finish_task_attempt("task:refresh", next, &token, None)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(state.task_status("task:refresh").unwrap(), status);
            drop(state);
            let _ = std::fs::remove_dir_all(data_dir);
        }
    }
}

#[test]
fn enqueue_rechecks_newly_completed_output_using_naming_preference() {
    for strategy in [
        DuplicateNamingStrategy::SkipExisting,
        DuplicateNamingStrategy::AppendSuffix,
        DuplicateNamingStrategy::OverwriteExisting,
    ] {
        let data_dir = temp_state_dir();
        let state = test_state_with_tasks(&data_dir, Vec::new());
        let mut task = task_with_id("task:new");
        task.output_path = data_dir.join("same.mp4");
        let path = task.output_path.clone();
        // Planning already finished when an earlier task creates this file.
        std::fs::write(&path, b"existing video").unwrap();
        let result = state
            .enqueue_tasks_with_duplicate_policy(vec![task], DuplicateTaskPolicy::Skip, strategy)
            .unwrap();
        match strategy {
            DuplicateNamingStrategy::SkipExisting => {
                assert!(result.inserted.is_empty());
                assert_eq!(result.skipped_existing, 1);
            }
            DuplicateNamingStrategy::AppendSuffix => {
                assert_ne!(result.inserted[0].output_path, path)
            }
            DuplicateNamingStrategy::OverwriteExisting => {
                assert_eq!(result.inserted[0].output_path, path)
            }
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"existing video");
        drop(state);
        let _ = std::fs::remove_dir_all(data_dir);
    }
}

#[test]
fn separate_enqueue_calls_reserve_same_named_outputs_and_resources() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let mut inserted = Vec::new();
    for id in ["task:first", "task:second"] {
        let mut task = task_with_id(id);
        task.status = TaskStatus::Waiting;
        task.output_path = data_dir.join("same.mp4");
        let mut resource = resource_with_status(ResourceStatus::Pending);
        resource.id = format!("{id}:resource:video");
        resource.target_path = data_dir.join("same.video.m4s");
        resource.temp_path = data_dir.join("same.video.m4s.bdlpart");
        task.resources.push(resource);
        inserted.extend(
            state
                .enqueue_tasks_with_duplicate_policy(
                    vec![task],
                    DuplicateTaskPolicy::Skip,
                    DuplicateNamingStrategy::AppendSuffix,
                )
                .unwrap()
                .inserted,
        );
    }
    assert_eq!(inserted.len(), 2);
    assert_ne!(inserted[0].output_path, inserted[1].output_path);
    assert_ne!(
        inserted[0].resources[0].target_path,
        inserted[1].resources[0].target_path
    );
    assert_ne!(
        inserted[0].resources[0].temp_path,
        inserted[1].resources[0].temp_path
    );
    assert_eq!(inserted[1].id, "task:second");
    assert_eq!(inserted[1].resources[0].id, "task:second:resource:video");
    drop(state);
    let persisted = TaskStorage::open(data_dir.join("tasks.sqlite"))
        .unwrap()
        .load_tasks()
        .unwrap();
    assert_eq!(persisted.len(), 2);
    assert_ne!(persisted[0].output_path, persisted[1].output_path);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn duplicate_policy_ask_returns_matches_without_partial_insertion() {
    let data_dir = temp_state_dir();
    let existing = task_with_id("task:source:part");
    let state = test_state_with_tasks(&data_dir, vec![existing]);

    let result = state
        .enqueue_tasks_with_duplicate_policy(
            vec![task_with_id("task:source:part")],
            DuplicateTaskPolicy::Ask,
            DuplicateNamingStrategy::SkipExisting,
        )
        .expect("duplicate preflight should succeed");

    assert!(result.requires_confirmation);
    assert!(result.inserted.is_empty());
    assert_eq!(result.duplicates[0].existing_task_id, "task:source:part");
    assert_eq!(state.queue_snapshot().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn deferred_copy_requested_by_user_never_skips_the_original_at_planning_time() {
    use bdl_core::planner::{DownloadOptions, plan_queue_selection};
    let dir = tempfile::tempdir().unwrap();
    let mut tree = video_tree();
    let part = &mut tree.groups[0].items[0].parts[0];
    part.streams = vec![
        media_stream(MediaKind::Video, "https://example.invalid/video"),
        media_stream(MediaKind::Audio, "https://example.invalid/audio"),
    ];
    let id = part.id.clone();
    let mut options = DownloadOptions::new(dir.path().to_owned());
    options.duplicate_naming_strategy = DuplicateNamingStrategy::SkipExisting;
    let queued = plan_queue_selection(&tree, &[id], &Default::default(), &options, None, 0)
        .unwrap()
        .remove(0);
    let mut finished = queued
        .media_selection
        .deferred
        .as_ref()
        .unwrap()
        .plan(&tree)
        .unwrap()
        .unwrap();
    finished.status = TaskStatus::Completed;
    let original = finished.output_path.clone();
    std::fs::create_dir_all(original.parent().unwrap()).unwrap();
    std::fs::write(&original, b"saved").unwrap();
    let state = test_state_with_tasks(dir.path(), vec![finished]);
    let result = state
        .enqueue_tasks_with_duplicate_policy(
            vec![queued],
            DuplicateTaskPolicy::Create,
            options.duplicate_naming_strategy,
        )
        .unwrap();
    assert_eq!(result.inserted.len(), 1);
    let copy = state.take_next_startable_task().unwrap().unwrap();
    assert!(copy.id.ends_with(":copy:1"));
    let frozen = copy.media_selection.deferred.as_ref().unwrap();
    let planned = frozen
        .plan(&tree)
        .unwrap()
        .expect("explicit extra copy should be planned");
    let token = state.register_task_cancel_token(&copy.id).unwrap();
    let bound = state
        .commit_queued_download(
            &copy,
            Some(planned),
            frozen.options.duplicate_naming_strategy,
            &token,
        )
        .unwrap()
        .unwrap();
    assert_eq!(bound.id, copy.id);
    assert_ne!(bound.output_path, original);
    assert!(bound.resources.iter().all(|r| r.id.starts_with(&bound.id)));
    assert_eq!(std::fs::read(original).unwrap(), b"saved");
    assert_eq!(
        state.storage.lock().unwrap().load_tasks().unwrap(),
        state.queue_snapshot().unwrap()
    );
}

#[test]
fn whole_post_copy_keeps_one_queue_identity_and_distinct_part_files_across_replay() {
    use bdl_core::planner::{DownloadOptions, plan_queue_selection};
    let dir = tempfile::tempdir().unwrap();
    let mut tree = video_tree();
    tree.source.kind = SourceKind::Uploader;
    for part in &mut tree.groups[0].items[0].parts {
        part.streams = vec![
            media_stream(MediaKind::Video, "https://example.invalid/video"),
            media_stream(MediaKind::Audio, "https://example.invalid/audio"),
        ];
    }
    let id = tree.groups[0].items[0].parts[0].id.clone();
    let options = DownloadOptions::new(dir.path().to_owned());
    let planned = plan_queue_selection(&tree, &[id], &Default::default(), &options, None, 0)
        .unwrap()
        .remove(0);
    let mut original = planned.clone();
    original.status = TaskStatus::Paused;
    let state = test_state_with_tasks(dir.path(), vec![original.clone()]);
    state
        .enqueue_tasks_with_duplicate_policy(
            vec![planned],
            DuplicateTaskPolicy::Create,
            options.duplicate_naming_strategy,
        )
        .unwrap();
    let queued = state.take_next_startable_task().unwrap().unwrap();
    let copy_id = queued.id.clone();
    assert_eq!(queued.logical_id(), original.id);
    let token = state.register_task_cancel_token(&copy_id).unwrap();
    let parts = queued
        .media_selection
        .deferred
        .as_ref()
        .unwrap()
        .post_parts(&tree);
    let mut row = state
        .stage_post_parts(&queued, parts, &token)
        .unwrap()
        .unwrap();
    let mut outputs = Vec::new();
    for number in 1..=2 {
        let frozen = row.media_selection.deferred.as_ref().unwrap();
        let plan = frozen.plan(&tree).unwrap().unwrap();
        let bound = state
            .commit_queued_download(
                &row,
                Some(plan),
                frozen.options.duplicate_naming_strategy,
                &token,
            )
            .unwrap()
            .unwrap();
        assert_eq!(bound.id, copy_id);
        let prefix = format!("{copy_id}:p:{number}:");
        assert!(!bound.resources.is_empty());
        assert!(bound.resources.iter().all(|r| r.id.starts_with(&prefix)));
        outputs.push(bound.output_path);
        state
            .transition_post_processing(
                &copy_id,
                TaskStatus::Downloading,
                TaskStatus::Muxing,
                &token,
            )
            .unwrap()
            .unwrap();
        row = state
            .complete_download_part(&copy_id, &token)
            .unwrap()
            .unwrap();
    }
    assert_ne!(outputs[0], outputs[1]);
    assert_eq!(row.status, TaskStatus::Completed);
    assert_eq!(row.media_selection.post.as_ref().unwrap().finished.len(), 1);
    assert_eq!(
        state.storage.lock().unwrap().load_tasks().unwrap(),
        state.queue_snapshot().unwrap()
    );
    state.clear_task_cancel_token(&copy_id).unwrap();
    let replay = state.retry_task(&copy_id).unwrap();
    assert_eq!(replay.id, copy_id);
    assert_eq!(replay.output_path, outputs[0]);
    assert_eq!(
        replay.media_selection.post.as_ref().unwrap().replay[0].output_path,
        outputs[1]
    );
    assert_eq!(state.task_snapshot(&original.id).unwrap(), original);
    assert_eq!(
        state.storage.lock().unwrap().load_tasks().unwrap(),
        state.queue_snapshot().unwrap()
    );
}

#[test]
fn immediate_copy_reserves_all_files_and_keeps_normal_policy_for_other_rows() {
    use bdl_core::queue::DownloadExportTarget;
    for strategy in [
        DuplicateNamingStrategy::OverwriteExisting,
        DuplicateNamingStrategy::SkipExisting,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut finished = task_with_id("source");
        finished.status = TaskStatus::Completed;
        finished.output_path = dir.path().join("original.mp4");
        let mut copy = finished.clone();
        copy.status = TaskStatus::Waiting;
        copy.export_target = Some(DownloadExportTarget::DocumentTree {
            tree_uri: "content://fixture/tree".into(),
            relative_path: "media/original.mp4".into(),
            duplicate_naming_strategy: strategy,
            document_uri: None,
        });
        let mut video = resource_with_intent_status(
            "source",
            DownloadResourceIntent::Video,
            ResourceStatus::Pending,
        );
        video.target_path = dir.path().join("original.video.m4s");
        video.temp_path = dir.path().join("original.video.m4s.bdlpart");
        copy.resources = vec![video];
        let saved_track = dir.path().join("original (1).video.m4s");
        std::fs::write(&saved_track, b"previous track").unwrap();
        let mut other = task_with_id("other");
        other.status = TaskStatus::Waiting;
        other.output_path = dir.path().join("different.mp4");
        std::fs::write(&other.output_path, b"different").unwrap();
        let state = test_state_with_tasks(dir.path(), vec![finished]);
        let result = state
            .enqueue_tasks_with_duplicate_policy(
                vec![copy, other.clone()],
                DuplicateTaskPolicy::Create,
                strategy,
            )
            .unwrap();
        let copy = task_by_id(&result.inserted, "source:copy:1");
        let Some(DownloadExportTarget::DocumentTree {
            relative_path,
            duplicate_naming_strategy,
            ..
        }) = &copy.export_target
        else {
            panic!("missing export")
        };
        assert_eq!(
            *duplicate_naming_strategy,
            DuplicateNamingStrategy::AppendSuffix
        );
        assert_eq!(relative_path, "media/original (2).mp4");
        assert_eq!(copy.output_path, dir.path().join("original (2).mp4"));
        assert_eq!(
            copy.resources[0].target_path,
            dir.path().join("original (2).video.m4s")
        );
        assert_eq!(std::fs::read(&saved_track).unwrap(), b"previous track");
        if strategy == DuplicateNamingStrategy::SkipExisting {
            assert_eq!(result.skipped_existing, 1);
            assert_eq!(result.inserted.len(), 1);
        } else {
            assert_eq!(task_by_id(&result.inserted, "other"), &other);
        }
        assert_eq!(
            state.storage.lock().unwrap().load_tasks().unwrap(),
            state.queue_snapshot().unwrap()
        );
    }
}

#[test]
fn duplicate_policy_create_reserves_path_and_rekeys_task_resources_atomically() {
    let data_dir = temp_state_dir();
    let existing = task_with_id("task:source:part");
    let existing_copy = task_with_id("task:source:part:copy:1");
    let state = test_state_with_tasks(&data_dir, vec![existing, existing_copy]);
    let mut planned = task_with_id("task:source:part");
    planned.resources = vec![DownloadResource {
        id: "task:source:part:resource:video".to_owned(),
        kind: DownloadResourceKind::Video,
        intent: DownloadResourceIntent::Video,
        current_urls: vec!["https://example.invalid/video.m4s".to_owned()],
        headers: Vec::new(),
        target_path: PathBuf::from("downloads/fixture.video.m4s"),
        temp_path: PathBuf::from("downloads/fixture.video.m4s.bdlpart"),
        status: ResourceStatus::Pending,
    }];

    let original = serde_json::json!({ "id": "job", "status": "preparing" });
    state
        .storage
        .lock()
        .unwrap()
        .save_preparation_record("job", "preparing", &original)
        .unwrap();
    let db = rusqlite::Connection::open(data_dir.join("tasks.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_preparation BEFORE UPDATE ON task_preparations
        BEGIN SELECT RAISE(ABORT, 'preparation write failed'); END;",
    )
    .unwrap();
    let commit = || {
        state.enqueue_prepared_tasks(
            vec![planned.clone()],
            DuplicateTaskPolicy::Create,
            DuplicateNamingStrategy::AppendSuffix,
            "job",
            |outcome| {
                Ok(bdl_core::storage::PreparationWrite::Snapshot {
                    status: "completed",
                    record: serde_json::json!({
                        "id": "job", "status": "completed", "created": outcome.inserted.len()
                    }),
                })
            },
        )
    };
    assert!(commit().is_err());
    assert_eq!(state.queue_snapshot().unwrap().len(), 2);
    let task_count: usize = db
        .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(task_count, 2);
    assert_eq!(
        state.storage.lock().unwrap().preparation_records().unwrap(),
        vec![original]
    );
    db.execute_batch("DROP TRIGGER reject_preparation;")
        .unwrap();

    let result = commit().expect("duplicate copy and preparation should be committed together");
    let status: String = db
        .query_row(
            "SELECT status FROM task_preparations WHERE id = 'job'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(status, "completed");
    drop(db);

    assert_eq!(result.inserted[0].id, "task:source:part:copy:2");
    assert!(result.inserted[0].output_path.ends_with("fixture (1).mp4"));
    assert_eq!(
        result.inserted[0].resources[0].id,
        "task:source:part:copy:2:resource:video"
    );
    assert!(
        result.inserted[0].resources[0]
            .target_path
            .ends_with("fixture (1).video.m4s")
    );
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn recovery_persists_only_changed_rows_and_leaves_completed_history_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tasks.sqlite");
    let mut storage = TaskStorage::open(&path).unwrap();
    let mut done = task_with_id("done");
    done.status = TaskStatus::Completed;
    let mut running = task_with_id("running");
    running.status = TaskStatus::Downloading;
    storage
        .replace_tasks(&[done.clone(), running.clone()])
        .unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER leave_done_alone BEFORE UPDATE ON tasks WHEN OLD.id='done' BEGIN SELECT RAISE(ABORT, 'unexpected unrelated write'); END;").unwrap();
    let (tasks, recovered) = super::QueueState::load(&mut storage, false).unwrap();
    assert_eq!(recovered.task_ids, ["running"]);
    running.status = TaskStatus::Paused;
    assert_eq!(tasks, [done, running]);
    assert_eq!(tasks, storage.load_tasks().unwrap());
}

#[test]
fn prepare_startup_recovery_pauses_interrupted_tasks_by_default() {
    let mut interrupted = task_with_id("task:interrupted");
    interrupted.status = TaskStatus::Downloading;
    interrupted.refresh_intent = Some(DownloadTaskRefreshIntent {
        input: DownloadTaskRefreshInput::VideoAid { aid: 123 },
        cid: 42,
        page_number: None,
        cover_url: None,
        duration_seconds: None,
    });
    interrupted.media_selection.audio_codec = Some("aac".to_owned());
    interrupted.resources = vec![
        resource_with_status(ResourceStatus::Downloading),
        resource_with_intent_status(
            &interrupted.id,
            DownloadResourceIntent::Audio,
            ResourceStatus::Completed,
        ),
        resource_with_intent_status(
            &interrupted.id,
            DownloadResourceIntent::Subtitle,
            ResourceStatus::Pending,
        ),
    ];
    let before = interrupted.clone();
    let mut completed = task_with_id("task:completed");
    completed.status = TaskStatus::Completed;
    let mut pending_mux = task_with_id("task:pending-mux");
    pending_mux.status = TaskStatus::MuxQueued;
    pending_mux.resources = vec![resource_with_status(ResourceStatus::Completed)];
    let mut queue = vec![interrupted, completed, pending_mux];

    let snapshot = prepare_startup_recovery(&mut queue, false, |_, _| Ok(())).unwrap();

    assert_eq!(snapshot.task_ids, ["task:interrupted", "task:pending-mux"]);
    assert!(!snapshot.auto_recovery_enabled);
    assert_eq!(queue[0].status, TaskStatus::Paused);
    assert_eq!(queue[0].resources[0].status, ResourceStatus::Pending);
    assert!(queue[0].resources[0].current_urls.is_empty());
    assert_eq!(
        queue[0].resources[0].temp_path,
        before.resources[0].temp_path
    );
    assert_eq!(queue[0].resources[1..], before.resources[1..]);
    assert_eq!(queue[0].refresh_intent, before.refresh_intent);
    assert_eq!(queue[0].media_selection, before.media_selection);
    assert_eq!(queue[1].status, TaskStatus::Completed);
    assert_eq!(queue[2].status, TaskStatus::Paused);
    assert_eq!(queue[2].resources[0].status, ResourceStatus::Completed);
}

#[test]
fn prepare_startup_recovery_queues_interrupted_tasks_when_auto_enabled() {
    let mut waiting = task_with_id("task:waiting");
    waiting.status = TaskStatus::Waiting;
    let mut paused = task_with_id("task:paused");
    paused.status = TaskStatus::Paused;
    let mut queue = vec![waiting, paused];

    let snapshot = prepare_startup_recovery(&mut queue, true, |_, _| Ok(())).unwrap();

    assert_eq!(snapshot.task_ids, ["task:waiting"]);
    assert!(snapshot.auto_recovery_enabled);
    assert_eq!(queue[0].status, TaskStatus::Waiting);
    assert_eq!(queue[1].status, TaskStatus::Paused);
}

#[test]
fn prepare_startup_recovery_preserves_scheduled_waiting_tasks() {
    let mut scheduled = task_with_id("task:scheduled");
    scheduled.status = TaskStatus::Waiting;
    scheduled.scheduled_at = Some(Utc::now() + chrono::Duration::hours(1));
    let mut queue = vec![scheduled];

    let snapshot = prepare_startup_recovery(&mut queue, false, |_, _| Ok(())).unwrap();

    assert!(snapshot.task_ids.is_empty());
    assert_eq!(queue[0].status, TaskStatus::Waiting);
    assert!(queue[0].scheduled_at.is_some());
}

#[test]
fn load_account_snapshot_uses_saved_summary_without_secure_store_access() {
    let data_dir = temp_state_dir();
    std::fs::create_dir_all(&data_dir).expect("temp data dir should be created");
    let mut storage =
        TaskStorage::open(data_dir.join("tasks.sqlite")).expect("storage should open");
    let expected = AccountSummary {
        logged_in: true,
        name: Some("BDL user".to_owned()),
        avatar_url: None,
        mid: Some("42".to_owned()),
        vip_label: None,
    };
    storage
        .save_account_summary(&expected)
        .expect("summary should save");

    let account = load_account_snapshot(&storage).expect("load account");

    assert_eq!(account, expected);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn parse_client_reuses_session_and_invalidates_after_account_change() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let first = state.shared_resolver_client().unwrap();
    let second = state.shared_resolver_client().unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    state.logout().unwrap();
    let changed = state.shared_resolver_client().unwrap();
    assert!(!std::sync::Arc::ptr_eq(&first, &changed));
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn imported_session_persists_only_login_fields_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let state = test_state_with_tasks(dir.path(), Vec::new());
    let store = state.session.secure_store.clone();
    let header = "DedeUserID=42; SESSDATA=fixture==; bili_jct=fixture; buvid3=device";
    let raw = format!(
        "Cookie: settings={}; {header}; preference=local",
        "x".repeat(4096)
    );
    let summary = state.import_cookie(&raw).unwrap();
    assert_eq!(summary.mid.as_deref(), Some("42"));
    assert_eq!(store.load_cookie().unwrap().as_deref(), Some(header));
    assert_eq!(
        state.account_credentials().unwrap().1.as_deref(),
        Some(header)
    );
    drop(state);

    let state =
        AppState::new_with_secure_store(dir.path(), dir.path().join("downloads"), store.clone())
            .unwrap();
    assert_eq!(state.account().unwrap(), summary);
    assert_eq!(
        state.account_credentials().unwrap().1.as_deref(),
        Some(header)
    );
    assert!(state.import_cookie("SESSDATA=missing-csrf").is_err());
    assert_eq!(state.account().unwrap(), summary);
    assert_eq!(store.load_cookie().unwrap().as_deref(), Some(header));
    state.logout().unwrap();
    assert!(store.load_cookie().unwrap().is_none());
}

#[test]
fn failed_account_persistence_keeps_current_credentials_and_pending_qr() {
    let dir = tempfile::tempdir().unwrap();
    let state = test_state_with_tasks(dir.path(), Vec::new());
    state
        .import_cookie("DedeUserID=12; SESSDATA=fixture-1; bili_jct=fixture")
        .unwrap();
    let before = state.account().unwrap();
    let revision = state.account_revision();
    let cookie = state.account_credentials().unwrap().1;
    let generation = state.begin_qr_login("request").unwrap();
    state.register_qr_login(generation, "pending").unwrap();
    let transaction = rusqlite::Connection::open(dir.path().join("tasks.sqlite")).unwrap();
    transaction.execute_batch("CREATE TRIGGER reject_change BEFORE INSERT ON account_summary BEGIN SELECT RAISE(ABORT, 'injected account failure'); END;").unwrap();
    assert!(
        state
            .import_cookie("DedeUserID=42; SESSDATA=fixture-2; bili_jct=fixture")
            .is_err()
    );
    assert_eq!(state.account_revision(), revision);
    assert_eq!(state.account().unwrap(), before);
    assert!(state.account_credentials().unwrap().1 == cookie);
    assert!(state.session.secure_store.load_cookie().unwrap() == cookie);
    assert_eq!(state.qr_login_generation("pending").unwrap(), generation);
    state.logout().unwrap();
    assert!(state.qr_login_generation("pending").is_err());
}

#[test]
fn cold_account_read_never_caches_a_rolled_back_credential() {
    use std::sync::mpsc;
    use std::time::Duration;
    struct NotifyingStore {
        inner: SecureStore,
        saved: mpsc::Sender<()>,
    }
    impl crate::secure_store::CredentialBackend for NotifyingStore {
        fn load_cookie(&self) -> bdl_core::BdlResult<Option<String>> {
            self.inner.load_cookie()
        }
        fn save_cookie(&self, value: &str) -> bdl_core::BdlResult<()> {
            self.inner.save_cookie(value)?;
            self.saved.send(()).unwrap();
            Ok(())
        }
        fn clear_cookie(&self) -> bdl_core::BdlResult<()> {
            self.inner.clear_cookie()
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let mut state = test_state_with_tasks(dir.path(), Vec::new());
    let initial = "DedeUserID=12; SESSDATA=fixture-1; bili_jct=fixture";
    let summary = state.import_cookie(initial).unwrap();
    let inner = SecureStore::in_memory();
    inner.save_cookie(initial).unwrap();
    let (saved, change) = mpsc::channel();
    state.session = super::AccountSession::new(
        summary,
        SecureStore::from_backend(NotifyingStore { inner, saved }),
    );
    let db = rusqlite::Connection::open(dir.path().join("tasks.sqlite")).unwrap();
    db.execute_batch("CREATE TRIGGER reject_login BEFORE INSERT ON account_summary BEGIN SELECT RAISE(ABORT, 'injected'); END;").unwrap();
    std::thread::scope(|scope| {
        // Stop the writer after the credential store write, before the SQLite decision.
        let lock = state.storage.lock().unwrap();
        let writer = scope
            .spawn(|| state.import_cookie("DedeUserID=42; SESSDATA=fixture-2; bili_jct=fixture"));
        change.recv_timeout(Duration::from_secs(5)).unwrap();
        let (send, read) = mpsc::channel();
        let reference = &state;
        let reader = scope.spawn(move || {
            let cookie = reference.account_credentials().unwrap().1;
            send.send(()).unwrap();
            cookie
        });
        let _ = read.recv_timeout(Duration::from_millis(150));
        drop(lock);
        assert!(writer.join().unwrap().is_err());
        assert!(reader.join().unwrap().as_deref() == Some(initial));
        assert!(state.account_credentials().unwrap().1.as_deref() == Some(initial));
    });
}

#[test]
fn account_session_mutations_advance_the_library_revision() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let initial = state.account_revision();

    state
        .import_cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf")
        .expect("fixture account should import");
    let imported = state.account_revision();
    state.logout().expect("fixture account should log out");
    let logged_out = state.account_revision();

    assert!(imported > initial);
    assert!(logged_out > imported);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn parse_all_without_limit_continues_beyond_the_legacy_hundred_item_cap() {
    assert!(should_continue_loading(true, 100, None));
    assert!(should_continue_loading(true, 149, None));
    assert!(!should_continue_loading(false, 150, None));
    assert!(should_continue_loading(true, 99, Some(100)));
    assert!(!should_continue_loading(true, 100, Some(100)));
}

#[test]
fn committed_resume_wakes_idle_queue_even_when_observers_fail() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("paused");
    task.status = TaskStatus::Paused;
    let state = test_state_with_tasks(&data_dir, vec![task]);
    state
        .update_task_status("paused", TaskStatus::Waiting)
        .unwrap();
    let error = crate::command_error::CommandError::coded(
        bdl_core::public_error::ErrorCode::PlatformEventFailed,
        "injected",
    );
    crate::transfer_events::wake_after_commit(Err(error.clone()), Err(error), || {
        assert!(state.try_start_queue_worker());
        state
            .take_next_startable_task_at(Utc::now())
            .unwrap()
            .unwrap();
        state.finish_queue_worker();
    });
    assert_eq!(
        state.task_snapshot("paused").unwrap().status,
        TaskStatus::Downloading
    );
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn redownload_reserves_all_paths_until_the_new_writer_finishes() {
    let data_dir = temp_state_dir();
    let mut first = task_with_id("first");
    first.status = TaskStatus::Completed;
    first.resources = vec![resource_with_status(ResourceStatus::Completed)];
    let mut second = first.clone();
    second.id = "second".into();
    second.resources[0].id = "second-video".into();
    let mut temp_collision = task_with_id("temp-collision");
    temp_collision
        .output_path
        .clone_from(&first.resources[0].temp_path);
    temp_collision.status = TaskStatus::Completed;
    let state = test_state_with_tasks(&data_dir, vec![first, second, temp_collision]);
    let changes = state
        .bulk_update_tasks(
            &["first".into(), "second".into()],
            QueueAction::Retry(ManualRetry::ReuseUrls),
        )
        .unwrap();
    assert_eq!(changes.updated.len(), 1);
    assert_eq!(changes.failed[0].0, "second");
    let active = state
        .take_next_startable_task_at(Utc::now())
        .unwrap()
        .unwrap();
    assert_eq!(active.id, "first");
    assert!(state.retry_task("second").is_err());
    assert!(state.retry_task("temp-collision").is_err());
    assert!(
        state
            .take_next_startable_task_at(Utc::now())
            .unwrap()
            .is_none()
    );
    let token = state.register_task_cancel_token("first").unwrap();
    assert_eq!(
        state
            .complete_download_part("first", &token)
            .unwrap()
            .unwrap()
            .status,
        TaskStatus::Completed
    );
    state.clear_task_cancel_token("first").unwrap();
    state.retry_task("second").unwrap();
    assert_eq!(
        state
            .take_next_startable_task_at(Utc::now())
            .unwrap()
            .unwrap()
            .id,
        "second"
    );
    drop(state);
    let persisted = TaskStorage::open(data_dir.join("tasks.sqlite"))
        .unwrap()
        .load_tasks()
        .unwrap();
    assert_eq!(
        task_by_id(&persisted, "temp-collision").status,
        TaskStatus::Completed
    );
    assert_eq!(
        task_by_id(&persisted, "second").status,
        TaskStatus::Downloading
    );
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn refresh_retry_discards_stale_media_before_pickup_without_losing_completed_resources() {
    let data_dir = temp_state_dir();
    let mut failed = task_with_id("expired");
    failed.refresh_intent = Some(DownloadTaskRefreshIntent {
        input: DownloadTaskRefreshInput::VideoBvid {
            bvid: "BV1refresh11".into(),
        },
        cid: 42,
        page_number: None,
        cover_url: None,
        duration_seconds: None,
    });
    failed.resources = vec![
        resource_with_intent_status(
            "expired",
            DownloadResourceIntent::Video,
            ResourceStatus::Failed,
        ),
        resource_with_intent_status(
            "expired",
            DownloadResourceIntent::Cover,
            ResourceStatus::Completed,
        ),
    ];
    failed.resources[0].headers.push(HeaderPair {
        name: "Referer".into(),
        value: "https://example.invalid".into(),
    });
    let state = test_state_with_tasks(&data_dir, vec![failed.clone()]);
    let changes = state
        .bulk_update_tasks(
            std::slice::from_ref(&failed.id),
            QueueAction::Retry(ManualRetry::RefreshUrls),
        )
        .unwrap();
    assert_eq!(changes.updated.len(), 1);
    let claimed = state
        .take_next_startable_task_at(Utc::now())
        .unwrap()
        .unwrap();
    assert!(claimed.can_resolve_media_urls());
    assert_eq!(claimed.resources[0].status, ResourceStatus::Pending);
    assert!(claimed.resources[0].current_urls.is_empty());
    assert!(claimed.resources[0].headers.is_empty());
    assert_eq!(claimed.resources[1], failed.resources[1]);
    let video = media_stream(MediaKind::Video, "https://example.invalid/new.m4s");
    let ready = state
        .replace_task_media_urls(&claimed, Some(&video), None)
        .unwrap();
    assert_eq!(
        ready.resources[0].current_urls,
        ["https://example.invalid/new.m4s"]
    );
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn persisted_queue_management_workflows_survive_reload() {
    let data_dir = temp_state_dir();
    let mut waiting = task_with_id("task:waiting");
    waiting.status = TaskStatus::Waiting;
    waiting.resources = vec![resource_with_intent_status(
        "task:waiting",
        DownloadResourceIntent::Video,
        ResourceStatus::Pending,
    )];

    let mut paused = task_with_id("task:paused");
    paused.status = TaskStatus::Paused;
    paused.resources = vec![resource_with_intent_status(
        "task:paused",
        DownloadResourceIntent::Video,
        ResourceStatus::Paused,
    )];

    let mut failed = task_with_id("task:failed");
    failed.status = TaskStatus::Failed;
    failed.resources = vec![
        resource_with_intent_status(
            "task:failed",
            DownloadResourceIntent::Video,
            ResourceStatus::Completed,
        ),
        resource_with_intent_status(
            "task:failed",
            DownloadResourceIntent::Audio,
            ResourceStatus::Failed,
        ),
    ];

    let mut refresh = task_with_id("task:refresh");
    refresh.status = TaskStatus::Failed;
    refresh.resources = vec![
        resource_with_intent_status(
            "task:refresh",
            DownloadResourceIntent::Video,
            ResourceStatus::Failed,
        ),
        resource_with_intent_status(
            "task:refresh",
            DownloadResourceIntent::Audio,
            ResourceStatus::Failed,
        ),
    ];

    let mut completed = task_with_id("task:completed");
    completed.status = TaskStatus::Completed;
    completed.resources = vec![resource_with_intent_status(
        "task:completed",
        DownloadResourceIntent::Video,
        ResourceStatus::Completed,
    )];

    let mut remove = task_with_id("task:remove");
    remove.status = TaskStatus::Paused;

    let mut muxing = task_with_id("task:muxing");
    muxing.status = TaskStatus::Muxing;

    let mut tasks = vec![waiting, paused, failed, refresh, completed, remove, muxing];
    for (index, task) in tasks.iter_mut().enumerate() {
        task.output_path = data_dir.join(format!("output-{index}.mp4"));
    }
    let state = test_state_with_tasks(&data_dir, tasks);

    let paused_task = state
        .update_task_status("task:waiting", TaskStatus::Paused)
        .expect("waiting task should pause");
    assert_eq!(paused_task.status, TaskStatus::Paused);

    for (id, status) in [
        ("task:muxing", TaskStatus::Muxing),
        ("task:completed", TaskStatus::Completed),
    ] {
        assert!(state.update_task_status(id, TaskStatus::Paused).is_err());
        assert_eq!(state.task_status(id).unwrap(), status);
    }

    let resumed_task = state
        .update_task_status("task:paused", TaskStatus::Waiting)
        .expect("paused task should resume to waiting");
    assert_eq!(resumed_task.status, TaskStatus::Waiting);
    assert_eq!(resumed_task.resources[0].status, ResourceStatus::Pending);

    let cancel_token = state
        .register_task_cancel_token("task:waiting")
        .expect("cancel token should register");
    assert!(!cancel_token.is_cancelled());
    assert!(
        state
            .cancel_running_task("task:waiting")
            .expect("running task should cancel")
    );
    assert!(cancel_token.is_cancelled());

    let retried_task = state
        .retry_task("task:failed")
        .expect("failed task should retry");
    assert_eq!(retried_task.status, TaskStatus::Waiting);
    assert_eq!(retried_task.resources[0].status, ResourceStatus::Completed);
    assert_eq!(retried_task.resources[1].status, ResourceStatus::Pending);

    let old_refresh = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(state.refresh_task_media_urls(
            "task:refresh",
            crate::parse_pacing::CooldownBehavior::Report,
        ))
        .unwrap_err();
    assert!(old_refresh.to_string().contains("重新创建任务"));
    let video = media_stream(MediaKind::Video, "https://cdn.example/new-video.m4s");
    let mut audio = media_stream(MediaKind::Audio, "https://cdn.example/new-audio.m4s");
    audio.bandwidth = Some(192_000);
    let refreshed_task = state
        .replace_task_media_urls(
            &state.task_snapshot("task:refresh").unwrap(),
            Some(&video),
            Some(&audio),
        )
        .expect("refresh should replace media urls");
    assert_eq!(
        refreshed_task.media_selection.audio_bandwidth,
        Some(192_000)
    );
    assert_eq!(
        refreshed_task.resources[0].current_urls,
        ["https://cdn.example/new-video.m4s"]
    );
    assert_eq!(
        refreshed_task.resources[1].current_urls,
        ["https://cdn.example/new-audio.m4s"]
    );
    let refreshed_retry = state
        .retry_task("task:refresh")
        .expect("refreshed task should retry");
    assert_eq!(refreshed_retry.status, TaskStatus::Waiting);

    assert!(
        state
            .remove_task("task:remove")
            .expect("task should remove")
    );
    for task_id in state
        .queue_snapshot()
        .expect("queue snapshot should load")
        .into_iter()
        .filter(|task| task.status == TaskStatus::Completed)
        .map(|task| task.id)
        .collect::<Vec<_>>()
    {
        assert!(state.remove_task(&task_id).expect("completed task removed"));
    }

    drop(state);

    let reloaded = TaskStorage::open(data_dir.join("tasks.sqlite"))
        .expect("storage should reopen")
        .load_tasks()
        .expect("tasks should reload");
    assert!(reloaded.iter().all(|task| task.id != "task:remove"));
    assert!(
        reloaded
            .iter()
            .all(|task| task.status != TaskStatus::Completed)
    );

    let failed = task_by_id(&reloaded, "task:failed");
    assert_eq!(failed.status, TaskStatus::Waiting);
    assert_eq!(failed.resources[0].status, ResourceStatus::Completed);
    assert_eq!(failed.resources[1].status, ResourceStatus::Pending);

    let refresh = task_by_id(&reloaded, "task:refresh");
    assert_eq!(refresh.status, TaskStatus::Waiting);
    assert_eq!(
        refresh.resources[0].current_urls,
        ["https://cdn.example/new-video.m4s"]
    );
    assert_eq!(
        refresh.resources[1].current_urls,
        ["https://cdn.example/new-audio.m4s"]
    );

    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn queue_skips_future_scheduled_tasks_until_they_are_due() {
    let data_dir = temp_state_dir();
    let now = Utc::now();
    let mut scheduled = task_with_id("task:scheduled");
    scheduled.status = TaskStatus::Waiting;
    scheduled.scheduled_at = Some(now + chrono::Duration::minutes(5));
    let mut immediate = task_with_id("task:immediate");
    immediate.status = TaskStatus::Waiting;
    let state = test_state_with_tasks(&data_dir, vec![scheduled, immediate]);

    let started = state
        .take_next_startable_task_at(now)
        .expect("queue lookup should succeed")
        .expect("the immediate task should start");

    assert_eq!(started.id, "task:immediate");
    let due = state
        .take_next_startable_task_at(now + chrono::Duration::minutes(5))
        .expect("due queue lookup should succeed")
        .expect("scheduled task should fill another worker slot");
    assert_eq!(due.id, "task:scheduled");
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn scheduled_wakeups_include_each_future_waiting_time_once() {
    let data_dir = temp_state_dir();
    let now = Utc::now();
    let first_at = now + chrono::Duration::minutes(5);
    let second_at = now + chrono::Duration::minutes(10);

    let mut first = task_with_id("task:first");
    first.status = TaskStatus::Waiting;
    first.scheduled_at = Some(first_at);
    let mut duplicate = task_with_id("task:duplicate");
    duplicate.status = TaskStatus::Waiting;
    duplicate.scheduled_at = Some(first_at);
    let mut second = task_with_id("task:second");
    second.status = TaskStatus::Waiting;
    second.scheduled_at = Some(second_at);
    let mut due = task_with_id("task:due");
    due.status = TaskStatus::Waiting;
    due.scheduled_at = Some(now);
    let mut paused = task_with_id("task:paused");
    paused.status = TaskStatus::Paused;
    paused.scheduled_at = Some(second_at + chrono::Duration::minutes(5));

    let state = test_state_with_tasks(&data_dir, vec![second, paused, duplicate, due, first]);

    let wakeups = state
        .scheduled_wakeups_at(now)
        .expect("scheduled wakeups should be available");

    assert_eq!(wakeups, vec![first_at, second_at]);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn pausing_a_scheduled_task_clears_its_schedule() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:scheduled");
    task.status = TaskStatus::Waiting;
    task.scheduled_at = Some(Utc::now() + chrono::Duration::minutes(5));
    let state = test_state_with_tasks(&data_dir, vec![task]);

    let paused = state
        .update_task_status("task:scheduled", TaskStatus::Paused)
        .expect("scheduled task should pause");

    assert_eq!(paused.scheduled_at, None);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn clearing_a_schedule_makes_the_task_startable_immediately() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:scheduled");
    task.status = TaskStatus::Waiting;
    task.scheduled_at = Some(Utc::now() + chrono::Duration::minutes(5));
    let state = test_state_with_tasks(&data_dir, vec![task]);

    let updated = state
        .set_task_schedule("task:scheduled", None)
        .expect("schedule should clear");

    assert_eq!(updated.scheduled_at, None);
    assert!(updated.can_start_at(Utc::now()));
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn paused_task_can_receive_a_persisted_speed_limit() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:limited");
    task.status = TaskStatus::Paused;
    let state = test_state_with_tasks(&data_dir, vec![task]);

    let updated = state
        .set_task_speed_limit("task:limited", Some(2 * 1024 * 1024))
        .expect("paused task should accept a speed limit");

    assert_eq!(updated.speed_limit_bytes_per_second, Some(2 * 1024 * 1024));
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn downloading_task_rejects_a_speed_limit_change() {
    let data_dir = temp_state_dir();
    let mut task = task_with_id("task:active");
    task.status = TaskStatus::Downloading;
    let state = test_state_with_tasks(&data_dir, vec![task]);

    let error = state
        .set_task_speed_limit("task:active", Some(2 * 1024 * 1024))
        .expect_err("active task should not change speed limit in place");

    assert!(error.to_string().contains("暂停"));
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test(start_paused = true)]
async fn successive_settings_updates_reach_the_active_global_limiter() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    let active_limiter = state.global_limiter();

    for limit in [4, 8, 2] {
        state
            .edit_settings(|settings| {
                settings.global_speed_limit_bytes_per_second = Some(limit);
                Ok(())
            })
            .unwrap();
        active_limiter.acquire(limit).await;
    }

    let started = tokio::time::Instant::now();
    active_limiter.acquire(2).await;
    assert_eq!(started.elapsed(), std::time::Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
async fn settings_update_wakes_a_waiting_worker_and_exposes_the_latest_snapshot() {
    let data_dir = temp_state_dir();
    let state = test_state_with_tasks(&data_dir, Vec::new());
    state
        .edit_settings(|settings| {
            settings.concurrent_tasks = 3;
            Ok(())
        })
        .unwrap();
    let previous = state.shared_settings().unwrap();
    let previous_path = previous.ffmpeg_path.clone();
    // A GUI edit made before the concurrency change sends only the field it edited.
    state
        .edit_settings(|settings| {
            settings.apply_patch(serde_json::Map::from_iter([(
                "ffmpeg_path".into(),
                serde_json::json!("C:/tools/ffmpeg.exe"),
            )]))
        })
        .unwrap();
    tokio::time::timeout(
        std::time::Duration::from_millis(100),
        state.wait_for_queue_change(),
    )
    .await
    .expect("a sleeping queue worker should be notified");

    let latest = state.settings().expect("latest settings should load");
    assert_eq!(previous.ffmpeg_path, previous_path);
    let committed = state.shared_settings().unwrap();
    assert_eq!(committed.as_ref(), &latest);
    assert_eq!(latest.concurrent_tasks, 3);
    assert_eq!(latest.ffmpeg_path.as_deref(), Some("C:/tools/ffmpeg.exe"));
    let persisted = super::load_settings(&state.settings_path).unwrap();
    assert_eq!(persisted, latest);
    let invalid = serde_json::Map::from_iter([("settings_schema_version".into(), 1.into())]);
    assert!(
        state
            .edit_settings(|settings| settings.apply_patch(invalid))
            .is_err()
    );
    assert_eq!(super::load_settings(&state.settings_path).unwrap(), latest);
    assert_eq!(state.shared_settings().unwrap(), committed);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let locked_file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&state.settings_path)
            .unwrap();
        assert!(
            state
                .edit_settings(|settings| {
                    settings.concurrent_tasks = 9;
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(super::load_settings(&state.settings_path).unwrap(), latest);
        assert_eq!(state.settings().unwrap(), latest);
        drop(locked_file);
    }
    drop(state);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[test]
fn forced_hydration_refreshes_cached_audio_only_media() {
    let mut tree = uploader_tree();
    let part = &mut tree.groups[0].items[0].parts[0];
    part.cid = Some(123);
    part.streams = vec![media_stream(
        MediaKind::Audio,
        "https://cdn.example/audio.m4s",
    )];
    let id = part.id.clone();
    assert!(
        missing_stream_resolution()
            .requests(&tree, std::slice::from_ref(&id))
            .unwrap()
            .is_empty()
    );
    let enqueue = crate::download_resolution::DownloadResolution::for_selection(
        crate::download_resolution::SelectionPreparation::Enqueue,
        &bdl_core::planner::DownloadOptions::new("downloads".into()),
    );
    assert!(
        enqueue
            .requests(&tree, std::slice::from_ref(&id))
            .unwrap()
            .is_empty()
    );
    let refresh = crate::download_resolution::DownloadResolution::for_url_refresh()
        .requests(&tree, &[id])
        .unwrap();
    assert_eq!(refresh.len(), 1);
    assert_eq!(refresh[0].target_cid, Some(123));
}

#[test]
fn selected_hydration_requests_returns_unique_selected_placeholders() {
    let tree = uploader_tree();
    let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());
    let requests = missing_stream_resolution()
        .requests(
            &tree,
            &[
                placeholder.clone(),
                placeholder.clone(),
                PartId("part:missing".to_owned()),
            ],
        )
        .expect("hydration requests should be valid");

    assert_eq!(
        requests,
        vec![PartHydrationRequest {
            part_id: placeholder,
            input: ClassifiedInput::VideoBvid("BV1xx411c7mD".to_owned()),
            target_cid: None,
        }]
    );
}

#[test]
fn selected_hydration_requests_builds_episode_request_for_bangumi() {
    let tree = episode_tree(SourceKind::Bangumi, "bangumi");
    let placeholder = PartId("part:bangumi:123:456:789".to_owned());

    let requests = missing_stream_resolution()
        .requests(&tree, std::slice::from_ref(&placeholder))
        .expect("hydration requests should be valid");

    assert_eq!(
        requests,
        vec![PartHydrationRequest {
            part_id: placeholder,
            input: ClassifiedInput::Bangumi {
                raw_url: "https://www.bilibili.com/bangumi/play/ep456".to_owned(),
            },
            target_cid: Some(789),
        }]
    );
}

#[test]
fn hydrate_placeholder_part_expands_video_parts_and_preserves_list_metadata() {
    let mut tree = uploader_tree();
    let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());

    let hydrated_ids = hydrate_placeholder_part(&mut tree, &placeholder, None, video_tree())
        .expect("placeholder should hydrate");

    assert_eq!(
        hydrated_ids,
        vec![
            PartId("part:BV1xx411c7mD:62131".to_owned()),
            PartId("part:BV1xx411c7mD:62132".to_owned()),
        ]
    );

    let item = &tree.groups[0].items[0];
    assert_eq!(item.id.0, "item:uploader:1001:BV1xx411c7mD");
    assert_eq!(item.owner_name.as_deref(), Some("fixture owner"));
    assert_eq!(item.publish_date.as_deref(), Some("2025-12-31"));
    assert_eq!(
        item.cover_url.as_deref(),
        Some("https://example.invalid/list-cover.jpg")
    );
    assert_eq!(item.parts.len(), 2);
    assert_eq!(item.parts[0].cid, Some(62131));
    assert_eq!(item.parts[1].cid, Some(62132));
}

#[test]
fn hydrated_list_item_accepts_its_original_placeholder_selection() {
    let mut tree = uploader_tree();
    let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());
    let hydrated_ids = hydrate_placeholder_part(&mut tree, &placeholder, None, video_tree())
        .expect("placeholder should hydrate");

    let selected = normalize_selected_part_ids(&tree, std::slice::from_ref(&placeholder));

    assert_eq!(selected, hydrated_ids);
    assert!(
        selected
            .iter()
            .all(|part_id| find_part(&tree, part_id).is_some()),
        "the planner must only receive part IDs present in the hydrated tree"
    );
}

#[test]
fn hydrate_known_part_keeps_selection_on_matching_cid() {
    let mut tree = uploader_tree();
    let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());

    let hydrated_ids = hydrate_placeholder_part(&mut tree, &placeholder, Some(62132), video_tree())
        .expect("placeholder should hydrate to requested cid");

    assert_eq!(
        hydrated_ids,
        vec![PartId("part:BV1xx411c7mD:62132".to_owned())]
    );
}

#[test]
fn list_estimate_then_download_respects_selected_scope() {
    for (kind, expected_count) in [
        (SourceKind::WatchLater, 1),
        (SourceKind::Favorite, 1),
        (SourceKind::Collection, 2),
    ] {
        let mut tree = uploader_tree();
        tree.source.kind = kind;
        let placeholder = PartId("part:watch_later:170001".into());
        tree.groups[0].items[0].id = ItemId("item:watch_later:170001".into());
        tree.groups[0].items[0].parts[0].id = placeholder.clone();
        let mut hydrated = video_tree();
        for part in &mut hydrated.groups[0].items[0].parts {
            part.streams = vec![
                media_stream(MediaKind::Video, "https://cdn.example/video.m4s"),
                media_stream(MediaKind::Audio, "https://cdn.example/audio.m4s"),
            ];
        }
        // Size estimation hydrates the cached source before the download request.
        let hydrated_ids =
            hydrate_placeholder_part(&mut tree, &placeholder, None, hydrated).unwrap();
        let selected = normalize_selected_part_ids(&tree, &[placeholder]);
        let tasks = bdl_core::planner::plan_selected_parts(
            &tree,
            &selected,
            &bdl_core::planner::DownloadOptions::new(PathBuf::from("downloads")),
        )
        .expect("download after estimate must use the hydrated parts");
        assert_eq!(selected, hydrated_ids);
        assert_eq!(tasks.len(), expected_count);
        assert_eq!(tasks[0].refresh_intent.as_ref().unwrap().cid, 62131);
    }
}

#[test]
fn hydrate_known_part_preserves_streams_for_previously_hydrated_parts() {
    let mut tree = video_tree();
    tree.groups[0].items[0].parts[0].streams = vec![media_stream(
        MediaKind::Video,
        "https://cdn.example/p1-video.m4s",
    )];
    let selected_part = tree.groups[0].items[0].parts[1].id.clone();

    let mut hydrated = video_tree();
    hydrated.groups[0].items[0].parts[1].streams = vec![media_stream(
        MediaKind::Video,
        "https://cdn.example/p2-video.m4s",
    )];

    hydrate_placeholder_part(&mut tree, &selected_part, Some(62132), hydrated)
        .expect("known part should hydrate without replacing its siblings");

    let streams = tree.groups[0].items[0]
        .parts
        .iter()
        .map(|part| part.streams.first().map(|stream| stream.urls[0].as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        streams,
        vec![
            Some("https://cdn.example/p1-video.m4s"),
            Some("https://cdn.example/p2-video.m4s"),
        ]
    );
}

#[test]
fn remap_selected_part_ids_expands_placeholder_to_hydrated_parts() {
    let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());
    let mut selected = vec![PartId("part:other".to_owned()), placeholder.clone()];

    remap_selected_part_ids(
        &mut selected,
        &placeholder,
        &[
            PartId("part:BV1xx411c7mD:62131".to_owned()),
            PartId("part:BV1xx411c7mD:62132".to_owned()),
        ],
    );

    assert_eq!(
        selected,
        vec![
            PartId("part:other".to_owned()),
            PartId("part:BV1xx411c7mD:62131".to_owned()),
            PartId("part:BV1xx411c7mD:62132".to_owned()),
        ]
    );
}

#[test]
fn next_page_request_advances_from_current_page_state() {
    let request = next_page_request(&uploader_tree()).expect("next page should exist");

    assert_eq!(
        request,
        PageRequest {
            page_number: 2,
            page_size: 30,
        }
    );
}

#[test]
fn browsed_page_keeps_sequential_cursor_and_existing_items() {
    let mut tree = uploader_tree();
    tree.source.has_more = true;
    let first = tree.groups[0].items[0].clone();
    let mut page = next_uploader_tree();
    page.groups[0].page.as_mut().unwrap().page_number = 8;
    page.source.has_more = false;
    merge_browsed_page(&mut tree, page.clone()).unwrap();
    assert_eq!(next_page_request(&tree).unwrap().page_number, 2);
    assert!(tree.source.has_more);
    assert_eq!(tree.groups[0].items[0], first);
    assert_eq!(tree.groups[0].items.len(), 2);
    merge_browsed_page(&mut tree, page).unwrap();
    assert_eq!(tree.groups[0].items.len(), 2);
}

#[test]
fn append_source_page_merges_items_and_updates_cumulative_page_state() {
    let mut tree = uploader_tree();

    append_source_page(&mut tree, next_uploader_tree()).expect("page should append");

    assert_eq!(tree.source.loaded_count, 2);
    assert_eq!(tree.source.total_count, Some(45));
    assert!(tree.source.has_more);
    assert_eq!(tree.groups[0].items.len(), 2);

    let page = tree.groups[0]
        .page
        .as_ref()
        .expect("page state should exist");
    assert_eq!(page.page_number, 2);
    assert_eq!(page.page_size, 30);
    assert_eq!(page.loaded_count, 2);
    assert_eq!(page.total_count, Some(45));
    assert!(page.has_more);
}

#[test]
fn append_source_page_stops_when_api_page_has_no_more() {
    let mut tree = uploader_tree();
    let mut next = next_uploader_tree();
    next.source.has_more = false;

    append_source_page(&mut tree, next).expect("page should append");

    assert!(!tree.source.has_more);
    assert!(
        !tree.groups[0]
            .page
            .as_ref()
            .expect("page state should exist")
            .has_more
    );
}

#[test]
fn task_media_refresh_ids_uses_durable_refresh_intent_before_task_id() {
    let mut task = task_with_id("task:opaque");
    task.refresh_intent = Some(DownloadTaskRefreshIntent {
        input: DownloadTaskRefreshInput::VideoBvid {
            bvid: "BV1refresh11".to_owned(),
        },
        cid: 42,
        page_number: None,
        cover_url: None,
        duration_seconds: None,
    });

    let ids = task_media_refresh_ids(&task).expect("refresh intent should be used");

    assert_eq!(
        ids.input,
        ClassifiedInput::VideoBvid("BV1refresh11".to_owned())
    );
    assert_eq!(ids.cid, 42);
}

#[test]
fn task_media_refresh_ids_extracts_bvid_and_cid_from_legacy_task_id() {
    let task = task_with_id("task:video:av333290567:part:BV1ZA411g7Sb:346910923");

    let ids = task_media_refresh_ids(&task).expect("task id should contain media ids");

    assert_eq!(
        ids.input,
        ClassifiedInput::VideoBvid("BV1ZA411g7Sb".to_owned())
    );
    assert_eq!(ids.cid, 346910923);
}

#[test]
fn task_media_refresh_ids_extracts_aid_and_cid_from_legacy_task_id() {
    let task = task_with_id("task:video:av333290567:part:av333290567:346910923");

    let ids = task_media_refresh_ids(&task).expect("task id should contain media ids");

    assert_eq!(ids.input, ClassifiedInput::VideoAid(333290567));
    assert_eq!(ids.cid, 346910923);
}

#[test]
fn task_media_refresh_ids_extracts_bangumi_episode_and_cid_from_legacy_task_id() {
    let task = task_with_id("task:bangumi:123:part:bangumi:123:456:789");

    let ids = task_media_refresh_ids(&task).expect("task id should contain media ids");

    assert_eq!(
        ids.input,
        ClassifiedInput::Bangumi {
            raw_url: "https://www.bilibili.com/bangumi/play/ep456".to_owned(),
        }
    );
    assert_eq!(ids.cid, 789);
}

#[test]
fn task_media_refresh_ids_extracts_cheese_episode_and_cid_from_legacy_task_id() {
    let task = task_with_id("task:cheese:123:part:cheese:123:456:789");

    let ids = task_media_refresh_ids(&task).expect("task id should contain media ids");

    assert_eq!(
        ids.input,
        ClassifiedInput::Cheese {
            raw_url: "https://www.bilibili.com/cheese/play/ep456".to_owned(),
        }
    );
    assert_eq!(ids.cid, 789);
}

#[test]
fn select_task_stream_prefers_saved_quality_and_codec() {
    let mut part = video_tree().groups[0].items[0].parts[0].clone();
    part.streams = vec![
        profiled_media_stream(
            MediaKind::Video,
            StreamQuality::Quality(80),
            StreamCodec::Avc,
            2_000_000,
            "https://cdn.example/video-80-avc.m4s",
        ),
        profiled_media_stream(
            MediaKind::Video,
            StreamQuality::Quality(64),
            StreamCodec::Hevc,
            1_800_000,
            "https://cdn.example/video-64-hevc.m4s",
        ),
        profiled_media_stream(
            MediaKind::Video,
            StreamQuality::Quality(64),
            StreamCodec::Avc,
            1_500_000,
            "https://cdn.example/video-64-avc.m4s",
        ),
    ];

    let mut selection = DownloadTaskMediaSelection {
        video_quality: "64".into(),
        video_codec: "hevc".into(),
        video_bandwidth: Some(1_800_000),
        audio_quality: "30280".into(),
        audio_codec: Some("eac3".into()),
        ..Default::default()
    };
    let selected = selection
        .stream_for_refresh(&part, MediaKind::Video)
        .expect("matching stream should be selected");

    assert_eq!(selected.urls, ["https://cdn.example/video-64-hevc.m4s"]);
    part.streams = vec![
        profiled_media_stream(
            MediaKind::Audio,
            StreamQuality::Quality(30280),
            StreamCodec::Aac,
            999,
            "https://cdn.example/aac.m4s",
        ),
        profiled_media_stream(
            MediaKind::Audio,
            StreamQuality::Quality(30280),
            StreamCodec::Eac3,
            100,
            "https://cdn.example/eac3.m4s",
        ),
    ];
    assert_eq!(
        selection
            .stream_for_refresh(&part, MediaKind::Audio)
            .unwrap()
            .codec,
        StreamCodec::Eac3
    );
    selection.audio_codec = Some("flac".into());
    assert!(
        selection
            .stream_for_refresh(&part, MediaKind::Audio)
            .is_none()
    );
}

#[test]
fn completed_queue_snapshot_uses_persisted_history_and_keeps_queue_order() {
    let dir = std::env::temp_dir().join(format!("bdl-completion-times-{}", uuid::Uuid::new_v4()));
    let mut done = task_with_id("done");
    done.status = TaskStatus::Muxing;
    let active = task_with_id("active");
    let state = test_state_with_tasks(&dir, vec![done, active.clone()]);
    let db = rusqlite::Connection::open(dir.join("tasks.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_history BEFORE INSERT ON history
        BEGIN SELECT RAISE(ABORT, 'history write failed'); END;",
    )
    .unwrap();
    let token = state.register_task_cancel_token("done").unwrap();
    assert!(state.complete_download_part("done", &token).is_err());
    assert_eq!(state.task_status("done").unwrap(), TaskStatus::Muxing);
    let on_disk: String = db
        .query_row("SELECT status FROM tasks WHERE id = 'done'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        serde_json::from_str::<TaskStatus>(&on_disk).unwrap(),
        TaskStatus::Muxing
    );
    db.execute_batch("DROP TRIGGER reject_history;").unwrap();
    drop(db);
    let done = state
        .complete_download_part("done", &token)
        .unwrap()
        .unwrap();
    let history = state
        .storage
        .lock()
        .unwrap()
        .load_completed_records()
        .unwrap();
    state
        .storage
        .lock()
        .unwrap()
        .save_completed_record(&active, &[])
        .unwrap();
    let expected = &history
        .iter()
        .find(|r| r.task_id == done.id)
        .unwrap()
        .completed_at;
    let snapshot = state.queue_snapshot_with_completion().unwrap();
    assert_eq!(snapshot[0].overview.id, "done");
    assert_eq!(snapshot[0].completed_at.as_ref(), Some(expected));
    assert_eq!(snapshot[1].overview.id, "active");
    assert!(snapshot[1].completed_at.is_none());
    let serialized = serde_json::to_value(&snapshot[0]).unwrap();
    assert_eq!(serialized["id"], "done");
    assert_eq!(serialized["completed_at"], expected.as_str());
    assert!(serialized.get("task").is_none());
    assert!(serialized["media_selection"].get("nfo_metadata").is_none());
    assert!(serialized["media_selection"].get("workflow").is_none());
    drop(state);
    std::fs::remove_dir_all(dir).unwrap();
}

fn task_with_id(id: &str) -> DownloadTask {
    DownloadTask {
        id: id.to_owned(),
        title: "fixture task".to_owned(),
        source_id: "video:fixture".to_owned(),
        status: TaskStatus::Failed,
        resources: Vec::new(),
        output_path: PathBuf::from("downloads/fixture.mp4"),
        export_target: None,
        refresh_intent: None,
        media_selection: DownloadTaskMediaSelection::default(),
        scheduled_at: None,
        speed_limit_bytes_per_second: None,
    }
}

fn resource_with_status(status: ResourceStatus) -> DownloadResource {
    DownloadResource {
        id: "resource:video".to_owned(),
        kind: DownloadResourceKind::Video,
        intent: DownloadResourceIntent::Video,
        current_urls: vec!["https://example.invalid/video.m4s".to_owned()],
        headers: Vec::new(),
        target_path: PathBuf::from("downloads/video.m4s"),
        temp_path: PathBuf::from("downloads/video.m4s.bdlpart"),
        status,
    }
}

fn resource_with_intent_status(
    task_id: &str,
    intent: DownloadResourceIntent,
    status: ResourceStatus,
) -> DownloadResource {
    let suffix = format!("{intent:?}").to_ascii_lowercase();
    let task_slug = task_id.replace(':', "-");
    DownloadResource {
        id: format!("{task_id}:resource:{suffix}"),
        kind: match intent {
            DownloadResourceIntent::Video => DownloadResourceKind::Video,
            DownloadResourceIntent::Audio => DownloadResourceKind::Audio,
            DownloadResourceIntent::Cover
            | DownloadResourceIntent::Subtitle
            | DownloadResourceIntent::Danmaku
            | DownloadResourceIntent::Nfo => DownloadResourceKind::Asset,
        },
        intent,
        current_urls: vec![format!("https://cdn.example/old-{suffix}.m4s")],
        headers: Vec::new(),
        target_path: PathBuf::from(format!("downloads/{task_slug}-{suffix}.m4s")),
        temp_path: PathBuf::from(format!("downloads/{task_slug}-{suffix}.m4s.bdlpart")),
        status,
    }
}

fn media_stream(kind: MediaKind, url: &str) -> MediaStream {
    profiled_media_stream(kind, StreamQuality::Best, StreamCodec::Avc, 1_000_000, url)
}

fn profiled_media_stream(
    kind: MediaKind,
    quality: StreamQuality,
    codec: StreamCodec,
    bandwidth: u64,
    url: &str,
) -> MediaStream {
    MediaStream {
        id: format!("stream:{kind:?}").to_ascii_lowercase(),
        kind,
        quality,
        codec,
        bandwidth: Some(bandwidth),
        details: Default::default(),
        urls: vec![url.to_owned()],
        headers: vec![HeaderPair {
            name: "Referer".to_owned(),
            value: "https://www.bilibili.com".to_owned(),
        }],
        acquired_at: Utc::now(),
    }
}

#[test]
fn aggregated_failure_survives_command_storage_and_export_with_redaction() {
    let data_dir = temp_state_dir();
    let task_id = "task:diagnostic";
    let state = test_state_with_tasks(&data_dir, vec![task_with_id(task_id)]);
    let sources = (1..=3)
        .map(|source| {
            format!(
                "source={source} {} cause=source-{source}-end",
                "x".repeat(3500)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let failure = crate::command_error::CommandError::from(bdl_core::BdlError::classified(
        bdl_core::public_error::ErrorCode::DownloadBodyFailed,
        format!(
            "[stage=fetch_resource code=response_body_failed] {sources}\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token"
        ),
    ));
    state
        .append_task_log(failure.task_log(task_id, "download_video"))
        .expect("diagnostic should persist");
    let log = crate::diagnostic_export::redact_log(state.task_logs(task_id, 10).unwrap().remove(0));
    for source in 1..=3 {
        assert!(log.message.contains(&format!("cause=source-{source}-end")));
    }
    assert!(!log.message.contains("private-cookie"));
    assert!(!log.message.contains("private-token"));
    assert!(!log.message.contains("<truncated>"));
    state
        .append_operation_error(
            failure.problem.as_deref(),
            "selection_create_tasks",
            &failure.code,
            &failure.message,
            failure.detail.as_deref(),
            &serde_json::json!({"app_version":"fixture"}),
        )
        .unwrap();
    drop(state);
    let reopened = TaskStorage::open(data_dir.join("tasks.sqlite")).unwrap();
    let persisted = reopened.operation_errors(20).unwrap();
    assert_eq!(persisted[0].problem.as_ref(), failure.problem.as_deref());
    assert_eq!(log.problem.as_ref(), failure.problem.as_deref());
    let detail = persisted[0].detail.as_deref().unwrap();
    for source in 1..=3 {
        assert!(detail.contains(&format!("cause=source-{source}-end")));
    }
    assert!(!detail.contains("private-cookie"));
    assert!(!detail.contains("private-token"));
    drop(reopened);
    std::fs::remove_dir_all(data_dir).expect("test data should be removed");
}

fn test_state_with_tasks(data_dir: &std::path::Path, tasks: Vec<DownloadTask>) -> AppState {
    std::fs::create_dir_all(data_dir).expect("temp data dir should be created");
    let mut storage =
        TaskStorage::open(data_dir.join("tasks.sqlite")).expect("storage should open");
    storage
        .replace_tasks(&tasks)
        .expect("tasks should persist before state is created");

    AppState {
        parse_pacer: Default::default(),
        parse_control: Default::default(),
        resolver_client: Default::default(),
        queue: super::QueueState::new(tasks, Default::default()),
        storage: Mutex::new(storage),
        preparations: Default::default(),
        settings: Mutex::new(std::sync::Arc::new(AppSettings::default())),
        global_limiter: std::sync::Arc::new(BandwidthLimiter::new(None)),
        settings_path: data_dir.join("settings.json"),
        data_dir: data_dir.to_path_buf(),
        session: super::AccountSession::new(AccountSummary::default(), SecureStore::in_memory()),
        mobile_storage: crate::mobile_storage::MobileStorage::unsupported(),
        media_mux: crate::media_mux::MediaMuxBackend::platform_default(),
        task_execution: crate::task_execution::TaskExecutionBackend::noop(),
        _queue_owner: super::lock_queue_directory(data_dir).unwrap(),
    }
}

fn task_by_id<'a>(tasks: &'a [DownloadTask], task_id: &str) -> &'a DownloadTask {
    tasks
        .iter()
        .find(|task| task.id == task_id)
        .expect("task should exist")
}

fn queue_ids(tasks: &[DownloadTask]) -> Vec<&str> {
    tasks.iter().map(|task| task.id.as_str()).collect()
}

fn temp_state_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();

    std::env::temp_dir().join(format!("bdl-state-{nanos}"))
}

fn uploader_tree() -> NormalizedSourceTree {
    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: None,
            id: SourceId("uploader:1001:videos".to_owned()),
            kind: SourceKind::Uploader,
            input: "https://space.bilibili.com/1001/video".to_owned(),
            title: "fixture owner 的投稿".to_owned(),
            loaded_count: 1,
            total_count: Some(1),
            has_more: false,
        },
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId("group:uploader:1001:videos".to_owned()),
            kind: "uploader_videos".to_owned(),
            title: "fixture owner 的投稿".to_owned(),
            items: vec![NormalizedItem {
                statistics: None,
                list_structure: None,
                episode_number: None,
                collection: None,
                nfo_metadata: Default::default(),
                id: ItemId("item:uploader:1001:BV1xx411c7mD".to_owned()),
                title: "fixture upload".to_owned(),
                owner_name: Some("fixture owner".to_owned()),
                owner_avatar_url: None,
                owner_mid: Some(1001),
                publish_date: Some("2025-12-31".to_owned()),
                cover_url: Some("https://example.invalid/list-cover.jpg".to_owned()),
                duration_seconds: Some(62),
                parts: vec![NormalizedPart {
                    id: PartId("part:uploader:1001:BV1xx411c7mD".to_owned()),
                    title: "fixture upload".to_owned(),
                    aid: Some(170001),
                    bvid: Some("BV1xx411c7mD".to_owned()),
                    cid: None,
                    duration_seconds: Some(62),
                    streams: Vec::new(),
                    assets: Vec::new(),
                }],
            }],
            page: Some(PageState {
                page_number: 1,
                page_size: 30,
                loaded_count: 1,
                total_count: Some(45),
                has_more: true,
            }),
        }],
    }
}

fn episode_tree(kind: SourceKind, label: &str) -> NormalizedSourceTree {
    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: None,
            id: SourceId(format!("{label}:123")),
            kind,
            input: format!("https://www.bilibili.com/{label}/play/ss123"),
            title: "fixture source".to_owned(),
            loaded_count: 1,
            total_count: Some(1),
            has_more: false,
        },
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId(format!("group:{label}:123")),
            kind: label.to_owned(),
            title: "fixture source".to_owned(),
            items: vec![NormalizedItem {
                statistics: None,
                list_structure: None,
                episode_number: None,
                collection: None,
                nfo_metadata: Default::default(),
                id: ItemId(format!("item:{label}:123:456")),
                title: "fixture episode".to_owned(),
                owner_name: None,
                owner_avatar_url: None,
                owner_mid: None,
                publish_date: None,
                cover_url: None,
                duration_seconds: Some(62),
                parts: vec![NormalizedPart {
                    id: PartId(format!("part:{label}:123:456:789")),
                    title: "fixture episode".to_owned(),
                    aid: Some(170001),
                    bvid: None,
                    cid: Some(789),
                    duration_seconds: Some(62),
                    streams: Vec::new(),
                    assets: Vec::new(),
                }],
            }],
            page: None,
        }],
    }
}

fn next_uploader_tree() -> NormalizedSourceTree {
    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: None,
            id: SourceId("uploader:1001:videos".to_owned()),
            kind: SourceKind::Uploader,
            input: "https://space.bilibili.com/1001/video".to_owned(),
            title: "fixture owner 的投稿".to_owned(),
            loaded_count: 1,
            total_count: Some(45),
            has_more: true,
        },
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId("group:uploader:1001:videos".to_owned()),
            kind: "uploader_videos".to_owned(),
            title: "fixture owner 的投稿".to_owned(),
            items: vec![NormalizedItem {
                statistics: None,
                list_structure: None,
                episode_number: None,
                collection: None,
                nfo_metadata: Default::default(),
                id: ItemId("item:uploader:1001:BV1yy411c7mD".to_owned()),
                title: "fixture upload page 2".to_owned(),
                owner_name: Some("fixture owner".to_owned()),
                owner_avatar_url: None,
                owner_mid: Some(1001),
                publish_date: None,
                cover_url: None,
                duration_seconds: None,
                parts: vec![NormalizedPart {
                    id: PartId("part:uploader:1001:BV1yy411c7mD".to_owned()),
                    title: "fixture upload page 2".to_owned(),
                    aid: Some(170002),
                    bvid: Some("BV1yy411c7mD".to_owned()),
                    cid: None,
                    duration_seconds: None,
                    streams: Vec::new(),
                    assets: Vec::new(),
                }],
            }],
            page: Some(PageState {
                page_number: 2,
                page_size: 30,
                loaded_count: 1,
                total_count: Some(45),
                has_more: true,
            }),
        }],
    }
}

fn video_tree() -> NormalizedSourceTree {
    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: None,
            id: SourceId("video:BV1xx411c7mD".to_owned()),
            kind: SourceKind::Video,
            input: "BV1xx411c7mD".to_owned(),
            title: "fixture upload".to_owned(),
            loaded_count: 1,
            total_count: Some(1),
            has_more: false,
        },
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId("group:BV1xx411c7mD".to_owned()),
            kind: "video".to_owned(),
            title: "fixture upload".to_owned(),
            items: vec![NormalizedItem {
                statistics: None,
                list_structure: None,
                episode_number: None,
                collection: None,
                nfo_metadata: Default::default(),
                id: ItemId("item:BV1xx411c7mD".to_owned()),
                title: "fixture upload".to_owned(),
                owner_name: None,
                owner_avatar_url: None,
                owner_mid: None,
                publish_date: None,
                cover_url: None,
                duration_seconds: None,
                parts: vec![
                    NormalizedPart {
                        id: PartId("part:BV1xx411c7mD:62131".to_owned()),
                        title: "P1".to_owned(),
                        aid: Some(170001),
                        bvid: Some("BV1xx411c7mD".to_owned()),
                        cid: Some(62131),
                        duration_seconds: Some(30),
                        streams: Vec::new(),
                        assets: Vec::new(),
                    },
                    NormalizedPart {
                        id: PartId("part:BV1xx411c7mD:62132".to_owned()),
                        title: "P2".to_owned(),
                        aid: Some(170001),
                        bvid: Some("BV1xx411c7mD".to_owned()),
                        cid: Some(62132),
                        duration_seconds: Some(32),
                        streams: Vec::new(),
                        assets: Vec::new(),
                    },
                ],
            }],
            page: None,
        }],
    }
}
