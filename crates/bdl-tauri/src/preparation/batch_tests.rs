use super::*;
use crate::download_resolution::ResolvedDownload;
use bdl_core::model::SourceKind;
use serde_json::json;

fn open(dir: &tempfile::TempDir) -> AppState {
    drop(bdl_core::storage::TaskStorage::open(dir.path().join("tasks.sqlite")).unwrap());
    AppState::new_with_secure_store(
        dir.path(),
        dir.path().join("downloads"),
        crate::secure_store::SecureStore::in_memory(),
    )
    .unwrap()
}

fn tree(kind: SourceKind, names: &[&str]) -> NormalizedSourceTree {
    let items: Vec<_> = names
        .iter()
        .map(|name| {
            json!({
                "id": format!("item:{name}"), "title": name,
                "parts": [{"id": format!("part:{name}"), "title": name, "bvid": format!("BV{name}"),
                           "streams": [], "assets": []}]
            })
        })
        .collect();
    serde_json::from_value(json!({
        "source": {"kind": kind, "id": "fixture", "input": "fixture", "title": "fixture",
                   "loaded_count": items.len(), "has_more": false},
        "groups": [{"id": "group", "kind": "fixture", "title": "fixture", "items": items}]
    }))
    .unwrap()
}

fn visible(id: &PartId) -> BdlResult<ResolvedDownload> {
    let name = id.0.strip_prefix("part:").unwrap();
    let mut source = tree(SourceKind::Video, &[name]);
    let part = &mut source.groups[0].items[0].parts[0];
    part.id.0.push_str(":123");
    part.cid = Some(123);
    part.streams = serde_json::from_value(json!([{
        "id": "stream", "kind": "video", "codec": "avc", "quality": {"kind":"quality","value":80},
        "urls": ["https://example.invalid/fixture"], "headers": [], "acquired_at": Utc::now()
    }]))
    .unwrap();
    Ok(ResolvedDownload::Source(source))
}

fn resolve(id: &PartId) -> BdlResult<ResolvedDownload> {
    let code = match id.0.as_str() {
        "part:hidden" | "part:private" => ErrorCode::ParseVideoUnavailable,
        "part:upstream" => ErrorCode::ParseUpstreamFailed,
        "part:timeout" => ErrorCode::NetworkTimeout,
        "part:login" => ErrorCode::AccountLoginRequired,
        "part:disk" => ErrorCode::FileDiskFull,
        "part:rate" => ErrorCode::SourceRateLimited,
        "part:unreached" => panic!("continued past a blocking error"),
        _ => return visible(id),
    };
    // Same text for every code to catch accidental message-based classification.
    Err(BdlError::classified(
        code,
        "video view returned code=62002: 稿件不可见 SESSDATA=fixture-secret",
    ))
}

fn input_for(state: &AppState, kind: SourceKind, names: &[&str]) -> PreparationInput {
    let request = SelectionCreateTasksRequest {
        source_id: "fixture".into(),
        part_ids: names.iter().map(|name| format!("part:{name}")).collect(),
        output_dir: Some(
            state
                .data_dir()
                .join("downloads")
                .to_string_lossy()
                .into_owned(),
        ),
        media_mode: Some("video_only".into()),
        duplicate_policy: DuplicateTaskPolicy::Ask,
        ..Default::default()
    };
    let mut input = build_input(
        state,
        request,
        tree(kind, names),
        uuid::Uuid::new_v4().to_string(),
    )
    .unwrap();
    input.context.resolve_fixture = Some(resolve);
    input
}

async fn submit(state: &AppState, input: PreparationInput) -> CommandResult<PreparationJob> {
    let (job, token) = register(state, &input, "library".into())?;
    let result = run(state, input, token, |_| async {}).await;
    state
        .task_execution()
        .set_preparation_active(&job.id, false)
        .unwrap();
    result?;
    Ok(state
        .preparation_jobs()
        .into_iter()
        .find(|entry| entry.id == job.id)
        .unwrap())
}

#[tokio::test]
async fn favorites_skip_only_unavailable_items_and_retry_them_without_replaying_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    let names = ["first", "hidden", "private", "last"];
    let mut input = input_for(&state, SourceKind::Favorite, &names);
    input.speed_limit = Some(123456);
    let job = submit(&state, input).await.unwrap();
    assert_eq!(job.status, PreparationStatus::Completed);
    assert_eq!(
        (job.processed, job.total, job.created, job.skipped_existing),
        (4, 4, 2, 0)
    );
    assert_eq!(job.failures.len(), 2);
    assert!(job.can_retry && job.error.is_none());
    assert_eq!(job.failures[0].title, "hidden");
    let tasks = state.queue_snapshot().unwrap();
    assert_eq!(
        tasks
            .iter()
            .map(|task| task.title.as_str())
            .collect::<Vec<_>>(),
        ["first", "last"]
    );
    let records = state.operation_errors(10).unwrap();
    assert_eq!(records.len(), 2);
    let logs = serde_json::to_string(&records).unwrap();
    assert!(logs.contains("item=2/4") && logs.contains("item=3/4") && logs.contains("code=62002"));
    assert!(!logs.contains("fixture-secret"));
    assert!(register_retry(&state, &job.id, Some("part:first"), "invalid").is_err());
    for (part, expected, index) in [
        (Some("part:private"), "part:private", 3),
        (None, "part:hidden", 2),
    ] {
        let (_, mut input, token) = register_retry(&state, &job.id, part, "attempt").unwrap();
        assert!(register_retry(&state, &job.id, None, "another").is_err());
        assert_eq!(input.selected, [PartId(expected.into())]);
        assert_eq!(
            crate::parse_session::find_part(&input.tree, &PartId("part:first".into())),
            None
        );
        assert_eq!(
            input.tree.groups[0]
                .items
                .iter()
                .find(|item| item.parts[0].id.0 == expected)
                .unwrap()
                .nfo_metadata
                .index,
            index
        );
        input.context.resolve_fixture = Some(visible);
        run(&state, input, token, |_| async {}).await.unwrap();
        state
            .task_execution()
            .set_preparation_active("attempt", false)
            .unwrap();
    }
    let job = state.preparation_jobs().pop().unwrap();
    assert!(!job.can_retry && job.failures.is_empty());
    assert_eq!((job.created, job.processed, job.total), (4, 4, 4));
    let queue = state.queue_snapshot().unwrap();
    assert_eq!(queue.len(), 4);
    assert!(
        queue
            .iter()
            .all(|task| task.speed_limit_bytes_per_second == Some(123456))
    );
}

#[tokio::test]
async fn retry_keeps_invisible_entries_until_resolved_and_confirmed_as_existing() {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    let favorite = |names: &[&str]| input_for(&state, SourceKind::Favorite, names);
    let job = submit(&state, favorite(&["first", "hidden"]))
        .await
        .unwrap();
    let current = || {
        state
            .preparation_jobs()
            .into_iter()
            .find(|entry| entry.id == job.id)
            .unwrap()
    };
    let (_, mut input, token) = register_retry(&state, &job.id, None, "still-hidden").unwrap();
    input.context.resolve_fixture = Some(resolve);
    run(&state, input, token, |_| async {}).await.unwrap();
    state
        .task_execution()
        .set_preparation_active("still-hidden", false)
        .unwrap();
    let repeated = current();
    assert_eq!((repeated.failures.len(), repeated.created), (1, 1));
    assert!(repeated.can_retry);

    let mut separate = favorite(&["hidden"]);
    separate.context.resolve_fixture = Some(visible);
    submit(&state, separate).await.unwrap();
    let (_, mut input, token) = register_retry(&state, &job.id, None, "visible").unwrap();
    input.context.resolve_fixture = Some(visible);
    run(&state, input, token, |_| async {}).await.unwrap();
    state
        .task_execution()
        .set_preparation_active("visible", false)
        .unwrap();
    let pending = current();
    assert_eq!(pending.status, PreparationStatus::AwaitingConfirmation);
    assert_eq!(pending.duplicates.len(), 1);
    assert!(pending.failures.is_empty() && !pending.can_retry);
    confirm_prepared(&state, &job.id, DuplicateTaskPolicy::Skip).unwrap();
    let done = current();
    assert_eq!(done.status, PreparationStatus::Completed);
    assert_eq!((done.created, done.skipped_existing), (1, 1));
    assert!(done.failures.is_empty() && !done.can_retry);
    assert_eq!(state.queue_snapshot().unwrap().len(), 2);
}

#[tokio::test]
async fn an_unavailable_tenth_video_does_not_discard_prepared_or_later_favorites() {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    let mut titles = (1..=367)
        .map(|index| format!("video-{index}"))
        .collect::<Vec<_>>();
    titles[9] = "hidden".into();
    let names = titles.iter().map(String::as_str).collect::<Vec<_>>();
    let job = submit(&state, input_for(&state, SourceKind::Favorite, &names))
        .await
        .unwrap();
    assert_eq!(
        (job.processed, job.total, job.created, job.failures.len()),
        (367, 367, 366, 1)
    );
    assert_eq!(job.failures[0].part_id, "part:hidden");
    let tasks = state.queue_snapshot().unwrap();
    assert_eq!(
        tasks
            .iter()
            .map(|task| task.title.as_str())
            .collect::<Vec<_>>(),
        names
            .into_iter()
            .filter(|name| *name != "hidden")
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn an_interrupted_retry_retains_exactly_the_uncommitted_items() {
    for kind in [SourceKind::Favorite, SourceKind::Series] {
        let dir = tempfile::tempdir().unwrap();
        let state = open(&dir);
        let input = input_for(&state, kind, &["first", "hidden", "private"]);
        let job = submit(&state, input).await.unwrap();
        let (_, mut input, token) = register_retry(&state, &job.id, None, "retry").unwrap();
        input.context.resolve_fixture = Some(|part| {
            if part.0 == "part:private" {
                Err(BdlError::classified(ErrorCode::NetworkTimeout, "timeout"))
            } else {
                visible(part)
            }
        });
        let error = run(&state, input, token, |_| async {}).await.unwrap_err();
        fail_attempt(&state, &job.id, error, 2).unwrap();
        state
            .task_execution()
            .set_preparation_active("retry", false)
            .unwrap();
        let failed = state.preparation_jobs().pop().unwrap();
        assert_eq!(failed.status, PreparationStatus::Failed);
        assert!(failed.can_retry);
        assert_eq!(
            failed.failures.len(),
            if kind == SourceKind::Series { 1 } else { 2 }
        );
        assert_eq!(
            failed.failures.len() + state.queue_snapshot().unwrap().len(),
            3
        );
        let (_, mut input, token) = register_retry(&state, &job.id, None, "again").unwrap();
        input.context.resolve_fixture = Some(visible);
        run(&state, input, token, |_| async {}).await.unwrap();
        state
            .task_execution()
            .set_preparation_active("again", false)
            .unwrap();
        let finished = state.preparation_jobs().pop().unwrap();
        assert_eq!(finished.status, PreparationStatus::Completed);
        assert_eq!(finished.created, 3);
        assert!(finished.error.is_none() && finished.failures.is_empty());
        assert_eq!(state.queue_snapshot().unwrap().len(), 3);
    }
}

#[tokio::test]
async fn all_unavailable_is_visible_after_restart_without_replaying_anything() {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    let job = submit(
        &state,
        input_for(&state, SourceKind::WatchLater, &["hidden", "private"]),
    )
    .await
    .unwrap();
    assert_eq!(
        (job.created, job.skipped_existing, job.processed),
        (0, 0, 2)
    );
    assert!(job.can_retry);
    drop(state);
    let state = open(&dir);
    let job = state.preparation_jobs().pop().unwrap();
    assert_eq!(job.failures.len(), 2);
    assert!(
        job.failures[0]
            .error
            .detail
            .as_deref()
            .unwrap()
            .contains("62002")
    );
    assert!(
        !serde_json::to_string(&job)
            .unwrap()
            .contains("fixture-secret")
    );
    assert!(!job.can_retry);
    assert!(register_retry(&state, &job.id, None, "retry").is_err());
    assert!(state.queue_snapshot().unwrap().is_empty());
}

#[tokio::test]
async fn blocked_batches_and_single_selections_do_not_turn_into_success() {
    for blocker in ["upstream", "timeout", "login", "disk", "rate"] {
        let dir = tempfile::tempdir().unwrap();
        let state = open(&dir);
        let input = input_for(
            &state,
            SourceKind::Favorite,
            &["first", "hidden", blocker, "unreached"],
        );
        let error = submit(&state, input).await.unwrap_err();
        assert_ne!(
            error.problem.unwrap().condition.code,
            ErrorCode::ParseVideoUnavailable
        );
        assert!(state.queue_snapshot().unwrap().is_empty());
        let job = state.preparation_jobs().pop().unwrap();
        assert_eq!((job.processed, job.failures.len()), (2, 1));
    }
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    for (kind, names) in [
        (SourceKind::Favorite, &["hidden"][..]),
        (SourceKind::Video, &["hidden", "unreached"][..]),
    ] {
        let error = submit(&state, input_for(&state, kind, names))
            .await
            .unwrap_err();
        assert_eq!(
            error.problem.unwrap().condition.code,
            ErrorCode::ParseVideoUnavailable
        );
    }
}

#[tokio::test]
async fn immediate_list_submissions_report_the_same_items_without_changing_single_or_blocked_requests()
 {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    for kind in [
        SourceKind::Favorite,
        SourceKind::WatchLater,
        SourceKind::Collection,
        SourceKind::Series,
    ] {
        let input = input_for(&state, kind, &["first", "hidden", "last"]);
        let plan = plan_input(&state, &input, None).await.unwrap();
        assert_eq!(
            (plan.tasks.len(), plan.skipped, plan.unavailable.len()),
            (2, 0, 1)
        );
        assert_eq!(plan.unavailable[0].part_id, "part:hidden");
        for names in [&["hidden"][..], &["first", "upstream", "unreached"][..]] {
            let input = input_for(&state, kind, names);
            assert!(plan_input(&state, &input, None).await.is_err());
        }
    }
}

#[tokio::test]
async fn background_counts_hidden_video_once_and_keeps_the_blocker_pending() {
    let dir = tempfile::tempdir().unwrap();
    let state = open(&dir);
    let mut input = input_for(
        &state,
        SourceKind::Favorite,
        &["first", "hidden", "last", "login", "unreached"],
    );
    input.tree.groups[0].items[1].parts[0].title = "旅行记录".into();
    let ids = input.selected.iter().map(|part| part.0.clone()).collect();
    let (tasks, result) = plan_background_batch(&state, &input, ids, 0).await.unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(
        result.processed_part_ids,
        ["part:first", "part:hidden", "part:last"]
    );
    assert_eq!(result.skipped, 0);
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].part_id, "part:hidden");
    assert_eq!(result.failures[0].title, "旅行记录");
    assert_eq!(
        result.blocked.unwrap().problem.unwrap().condition.code,
        ErrorCode::AccountLoginRequired
    );
    assert_eq!(state.operation_errors(10).unwrap().len(), 2);
}

#[tokio::test]
async fn duplicate_confirmation_keeps_unavailable_items_separate_for_both_commit_modes() {
    for kind in [
        SourceKind::Favorite,
        SourceKind::Series,
        SourceKind::Collection,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let state = open(&dir);
        submit(&state, input_for(&state, kind, &["first"]))
            .await
            .unwrap();
        let pending = submit(
            &state,
            input_for(&state, kind, &["first", "last", "hidden"]),
        )
        .await
        .unwrap();
        assert_eq!(pending.status, PreparationStatus::AwaitingConfirmation);
        assert_eq!((pending.duplicates.len(), pending.failures.len()), (1, 1));
        assert!(!pending.can_retry);
        confirm_prepared(&state, &pending.id, DuplicateTaskPolicy::Skip).unwrap();
        let job = state
            .preparation_jobs()
            .into_iter()
            .find(|j| j.id == pending.id)
            .unwrap();
        assert_eq!(
            (job.created, job.skipped_existing, job.failures.len()),
            (1, 1, 1)
        );
        assert!(job.can_retry);
        state.cancel_account_preparations();
        assert!(register_retry(&state, &job.id, None, "after-switch").is_err());
        assert_eq!(state.queue_snapshot().unwrap().len(), 2);
    }
}
