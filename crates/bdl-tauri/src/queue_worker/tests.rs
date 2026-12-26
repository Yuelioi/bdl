use super::*;
use crate::command_error::CommandError;
use crate::media_mux::{MediaMuxBackend, MediaMuxBackendImpl};
use crate::parse_pacing::ParsePacer;
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::public_error::ErrorCode;
use bdl_core::queue::{
    DownloadResource, DownloadResourceKind, DownloadTaskMediaSelection, DuplicateTaskPolicy,
    QueueLogEntry,
};
use bdl_core::settings::ProxyMode;
use bdl_core::storage::TaskStorage;
use bdl_core::workflow::{DownloadArtifact, DownloadWorkflow};
use futures::FutureExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[test]
fn dropping_an_unpolled_attempt_releases_its_pickup_slot() {
    let root = std::env::temp_dir().join(format!("bdl-attempt-{}", uuid::Uuid::new_v4()));
    drop(bdl_core::storage::TaskStorage::open(root.join("state/tasks.sqlite")).unwrap());
    let state = AppState::new(root.join("state"), root.join("downloads")).unwrap();
    let token = state.register_task_cancel_token("picked").unwrap();
    state.cancel_running_task("picked").unwrap();
    assert!(token.is_cancelled());
    // Re-registration at first poll must not replace the cancelled token.
    assert!(
        state
            .register_task_cancel_token("picked")
            .unwrap()
            .is_cancelled()
    );
    let guard = AttemptGuard {
        state: &state,
        task_id: "picked".into(),
    };
    let unpolled = async move {
        let _attempt = guard;
    };
    drop(unpolled);
    assert!(!state.cancel_running_task("picked").unwrap());
    drop(state);
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn dropping_a_waiter_for_the_next_part_releases_its_priority() {
    let root = tempfile::tempdir().unwrap();
    drop(TaskStorage::open(root.path().join("state/tasks.sqlite")).unwrap());
    let state = AppState::new(root.path().join("state"), root.path().join("downloads")).unwrap();
    let slots = QueueSlots::new(&state);
    slots.set_download_limit(1);
    let mut continuing = slots.try_start().unwrap();
    drop(continuing.try_post_process().unwrap());
    let busy = slots.try_start().unwrap();
    let token = FetchCancelToken::new();
    let mut waiting = Box::pin(continuing.continue_download(&token));
    assert!(futures::poll!(&mut waiting).is_pending());
    drop(busy);
    assert!(!slots.can_start_new_download());
    drop(waiting);
    assert!(slots.can_start_new_download());
}

#[tokio::test(start_paused = true)]
async fn refresh_cooldown_does_not_block_sibling_and_can_be_cancelled() {
    let pacer = ParsePacer::default();
    let restricted = pacer
        .run(
            None,
            async { Err::<(), _>(bdl_core::BdlError::Bpi("HTTP 429".into())) },
            |_| false,
        )
        .await;
    assert!(restricted.is_err());
    let token = FetchCancelToken::new();
    let mut running = FuturesUnordered::new();
    let started = Instant::now();
    running.push(
        async {
            cancellable_refresh(
                &token,
                pacer.run_observed(
                    None,
                    crate::parse_pacing::CooldownBehavior::Wait,
                    async {
                        panic!("cancelled refresh must not send a request");
                        #[allow(unreachable_code)]
                        Ok(())
                    },
                    |_| false,
                    |_| {},
                ),
            )
            .await
            .map(|result| result.unwrap())
        }
        .boxed(),
    );
    running.push(
        async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Some(())
        }
        .boxed(),
    );
    assert_eq!(running.next().await, Some(Some(())));
    assert_eq!(started.elapsed(), Duration::from_secs(1));
    token.cancel();
    assert_eq!(running.next().await, Some(None));
    assert_eq!(started.elapsed(), Duration::from_secs(1));
    // Cancellation drops the resolver future and releases the shared gate.
    pacer
        .run_observed(
            None,
            crate::parse_pacing::CooldownBehavior::Wait,
            async { Ok(()) },
            |_| false,
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(started.elapsed(), Duration::from_secs(60));
}

#[tokio::test]
async fn cancelled_refresh_wins_over_ready_result() {
    let token = FetchCancelToken::new();
    token.cancel();
    assert_eq!(cancellable_refresh(&token, async { 42 }).await, None);
}

#[derive(Default)]
struct Recorder<'a> {
    states: Mutex<Vec<TaskStatus>>,
    logs: AtomicUsize,
    pause_queued: Option<&'a AppState>,
}

impl DownloadObserver for Recorder<'_> {
    fn task_updated(&self, task: &DownloadTask) {
        self.states.lock().unwrap().push(task.status);
        if task.status == TaskStatus::MuxQueued
            && let Some(state) = self.pause_queued
        {
            state
                .update_task_status(&task.id, TaskStatus::Paused)
                .unwrap();
        }
    }

    fn log_appended(&self, _: &QueueLogEntry) -> CommandResult<()> {
        self.logs.fetch_add(1, Ordering::Relaxed);
        Err(CommandError::coded(
            ErrorCode::PlatformEventFailed,
            "observer unavailable",
        ))
    }

    fn progress_sender(&self, _: &str) -> Option<bdl_core::fetcher::ProgressSender> {
        None
    }
}

struct TestMux;

#[async_trait::async_trait]
impl MediaMuxBackendImpl for TestMux {
    async fn mux(
        &self,
        request: &bdl_core::muxer::MuxRequest,
        _: Option<PathBuf>,
    ) -> bdl_core::BdlResult<()> {
        let video = tokio::fs::read(request.video_path.as_ref().unwrap()).await?;
        let audio = tokio::fs::read(request.audio_path.as_ref().unwrap()).await?;
        assert_eq!(video, b"video");
        assert_eq!(audio, b"audio");
        tokio::fs::write(&request.output_path, [video, audio].concat()).await?;
        Ok(())
    }
}

async fn serve_tracks(listener: TcpListener) {
    for _ in 0..4 {
        let (connection, _) = listener.accept().await.unwrap();
        let mut socket = BufReader::new(connection);
        let mut request = String::new();
        socket.read_line(&mut request).await.unwrap();
        let mut header = String::new();
        while socket.read_line(&mut header).await.unwrap() > 2 {
            header.clear();
        }
        let mut fields = request.split_whitespace();
        let method = fields.next().unwrap();
        let body = match fields.next().unwrap() {
            "/video" => "video",
            "/audio" => "audio",
            path => panic!("unexpected track {path}"),
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        if method == "GET" {
            socket.write_all(body.as_bytes()).await.unwrap();
        }
    }
}

fn fixture_task(dir: &Path, url: &str) -> DownloadTask {
    let output_path = dir.join("movie.mkv");
    let track = |name: &str, intent, kind| DownloadResource {
        id: format!("task:fixture:{name}"),
        kind,
        intent,
        current_urls: vec![format!("{url}/{name}")],
        headers: Vec::new(),
        target_path: dir.join(format!("movie.{name}.m4s")),
        temp_path: dir.join(format!("movie.{name}.m4s.bdlpart")),
        status: ResourceStatus::Pending,
    };
    DownloadTask {
        id: "task:fixture".into(),
        title: "fixture".into(),
        source_id: "video:fixture".into(),
        status: TaskStatus::Waiting,
        resources: vec![
            track(
                "video",
                DownloadResourceIntent::Video,
                DownloadResourceKind::Video,
            ),
            track(
                "audio",
                DownloadResourceIntent::Audio,
                DownloadResourceKind::Audio,
            ),
        ],
        media_selection: DownloadTaskMediaSelection {
            workflow: Some(DownloadWorkflow {
                container: "mkv".into(),
                ..Default::default()
            }),
            artifacts: vec![DownloadArtifact {
                path: output_path.clone(),
                intent: None,
                resource_id: None,
                original: false,
                document_uri: None,
            }],
            ..Default::default()
        },
        output_path,
        export_target: None,
        refresh_intent: None,
        scheduled_at: None,
        speed_limit_bytes_per_second: None,
    }
}

async fn run_fixture(pause_queued: bool) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let database = root.join("tasks.sqlite");
    drop(TaskStorage::open(&database).unwrap());
    let state = AppState::new_with_platform_backends(
        root,
        root.join("downloads"),
        crate::secure_store::SecureStore::in_memory(),
        crate::mobile_storage::MobileStorage::unsupported(),
        MediaMuxBackend::from_impl(TestMux),
        crate::task_execution::TaskExecutionBackend::noop(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let input = fixture_task(root, &format!("http://{}", listener.local_addr().unwrap()));
    let saved = input.resources[0].target_path.clone();
    std::fs::write(&saved, b"saved").unwrap();
    state
        .enqueue_tasks_with_duplicate_policy(
            vec![input],
            DuplicateTaskPolicy::Skip,
            DuplicateNamingStrategy::OverwriteExisting,
        )
        .unwrap();
    let task = state.take_next_startable_task().unwrap().unwrap();
    assert_ne!(task.resources[0].target_path, saved);
    let task_id = task.id.clone();
    let observer = Recorder {
        pause_queued: pause_queued.then_some(&state),
        ..Default::default()
    };
    let slots = QueueSlots::new(&state);
    slots.set_download_limit(1);
    let _busy = pause_queued.then(|| slots.try_start().unwrap().try_post_process().unwrap());
    let guard = AttemptGuard {
        state: &state,
        task_id: task_id.clone(),
    };
    let launch = queue_task_launch_context(
        std::sync::Arc::new(crate::state::SettingsSnapshot {
            proxy_mode: ProxyMode::Direct,
            retry_count: 0,
            segment_count: 1,
            ..state.settings().unwrap()
        }),
        None,
    );
    let attempt = guard.run(&observer, task, slots.try_start().unwrap(), launch);
    tokio::time::timeout(Duration::from_secs(10), async {
        let (result, ()) = tokio::join!(attempt, serve_tracks(listener));
        result.unwrap();
    })
    .await
    .unwrap();

    assert!(slots.can_start_new_download());
    assert!(!state.cancel_running_task(&task_id).unwrap());
    assert_eq!(std::fs::read(saved).unwrap(), b"saved");
    let latest = state.task_snapshot(&task_id).unwrap();
    let db = TaskStorage::open(&database).unwrap();
    assert_eq!(db.load_tasks().unwrap(), std::slice::from_ref(&latest));
    assert!(observer.logs.load(Ordering::Relaxed) > 0);
    let states = observer.states.lock().unwrap();
    let history = db.load_completed_records().unwrap();
    if pause_queued {
        assert_eq!(latest.status, TaskStatus::Paused);
        assert!(states.contains(&TaskStatus::MuxQueued));
        assert!(!states.contains(&TaskStatus::Muxing));
        assert!(!latest.output_path.exists());
        assert!(latest.resources.iter().all(|r| r.target_path.is_file()));
        assert!(history.is_empty());
    } else {
        assert_eq!(latest.status, TaskStatus::Completed);
        assert!(states.ends_with(&[TaskStatus::Muxing, TaskStatus::Completed]));
        assert!(latest.media_selection.outputs_verified);
        assert_eq!(std::fs::read(&latest.output_path).unwrap(), b"videoaudio");
        assert!(
            latest
                .resources
                .iter()
                .all(|r| !r.target_path.exists() && !r.temp_path.exists())
        );
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].task_id, task_id);
    }
}

#[tokio::test]
async fn transfer_preserves_prior_tracks_and_commits_despite_notification_failure() {
    run_fixture(false).await;
}

#[tokio::test]
async fn pause_while_queued_releases_download_and_keeps_inputs() {
    run_fixture(true).await;
}
