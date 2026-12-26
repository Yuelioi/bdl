use super::*;
use bdl_core::queue::{
    DownloadResource, DownloadResourceIntent, DownloadResourceKind, ResourceStatus,
};
struct Fixture {
    root: PathBuf,
    state: std::sync::Arc<AppState>,
    _cleanup: FixtureCleanup,
}
struct FixtureCleanup(PathBuf);
impl Fixture {
    fn new() -> Self {
        Self::with_storage(crate::mobile_storage::MobileStorage::unsupported())
    }
    fn with_storage(storage: crate::mobile_storage::MobileStorage) -> Self {
        let root = std::env::temp_dir().join(format!("bdl-removal-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("downloads")).unwrap();
        // Force this preferred root even when the developer has legacy
        // .bdl state in the current directory.
        drop(bdl_core::storage::TaskStorage::open(root.join("state/tasks.sqlite")).unwrap());
        let state = AppState::new_with_platform_backends(
            root.join("state"),
            root.join("downloads"),
            crate::secure_store::SecureStore::in_memory(),
            storage,
            crate::media_mux::MediaMuxBackend::unsupported(),
            crate::task_execution::TaskExecutionBackend::noop(),
        )
        .unwrap();
        Self {
            _cleanup: FixtureCleanup(root.clone()),
            root,
            state: std::sync::Arc::new(state),
        }
    }
    fn task(&self, id: &str) -> DownloadTask {
        let target = self.root.join("downloads").join(format!("{id}.video.m4s"));
        let mut temp = target.as_os_str().to_owned();
        temp.push(".bdlpart");
        DownloadTask {
            id: id.into(),
            title: id.into(),
            source_id: "fixture".into(),
            status: TaskStatus::Paused,
            resources: vec![DownloadResource {
                id: format!("{id}:video"),
                kind: DownloadResourceKind::Video,
                intent: DownloadResourceIntent::Video,
                current_urls: vec![],
                headers: vec![],
                target_path: target,
                temp_path: PathBuf::from(temp),
                status: ResourceStatus::Pending,
            }],
            output_path: self.root.join("downloads").join(format!("{id}.mp4")),
            export_target: None,
            refresh_intent: None,
            media_selection: Default::default(),
            scheduled_at: None,
            speed_limit_bytes_per_second: None,
        }
    }
    fn insert(&self, tasks: Vec<DownloadTask>) {
        let mut queue = self.state.queue.lock().unwrap();
        self.state.persist_queue(&queue, &tasks).unwrap();
        *queue = tasks.into();
    }
}
impl Drop for FixtureCleanup {
    fn drop(&mut self) {
        // All fixtures, including link destinations, are inside this unique test root.
        if self.0.parent() == Some(std::env::temp_dir().as_path())
            && self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("bdl-removal-test-")
        {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
fn write(path: &Path) {
    fs::write(path, b"fixture payload").unwrap();
}

#[tokio::test]
#[ignore = "manual sparse removal measurement with unrelated queued files"]
async fn measure_removing_one_completed_record() {
    for size in [100, 1000, 5000] {
        let fixture = Fixture::new();
        let mut tasks = (0..size)
            .map(|i| fixture.task(&format!("id{i}")))
            .collect::<Vec<_>>();
        let selected = &mut tasks[size / 2];
        selected.status = TaskStatus::Completed;
        let output = selected.output_path.clone();
        write(&output);
        let id = selected.id.clone();
        let surviving = tasks[0].resources[0].temp_path.clone();
        write(&surviving);
        fixture.insert(tasks);
        let start = std::time::Instant::now();
        assert!(fixture.state.stop_and_remove_task(&id).await.unwrap());
        eprintln!(
            "removed one completed record in {size} rows in {:?}",
            start.elapsed()
        );
        assert!(surviving.is_file() && output.is_file());
        let rows = fixture.state.queue_snapshot().unwrap();
        assert_eq!(rows.len(), size - 1);
        assert!(rows.iter().all(|t| t.id != id));
        let ids = rows.iter().map(|t| t.id.as_str()).collect::<Vec<_>>();
        assert_durable_ids(&fixture, &ids);
    }
}

#[tokio::test]
#[ignore = "manual queue removal scaling measurement"]
async fn measure_completed_row_removal() {
    for size in [10, 50, 100] {
        let fixture = Fixture::new();
        let tasks = (0..size)
            .map(|i| {
                let mut task = fixture.task(&format!("done{i}"));
                task.status = TaskStatus::Completed;
                write(&task.output_path);
                if i % 5 == 0 {
                    write(&task.resources[0].temp_path);
                }
                task
            })
            .collect::<Vec<_>>();
        fixture.insert(tasks.clone());
        let start = std::time::Instant::now();
        let result = fixture
            .state
            .remove_task_records(RemovalSelection::Completed)
            .await
            .unwrap();
        assert_eq!(result.removed.len(), size);
        assert!(result.failed.is_empty());
        eprintln!("cleared {size} rows in {:?}", start.elapsed());
        assert_durable_ids(&fixture, &[]);
        for task in tasks {
            assert!(task.output_path.is_file());
            assert!(!task.resources[0].temp_path.exists());
        }
    }
}

#[tokio::test]
async fn clear_completed_batches_only_finished_rows_and_respects_shared_paths() {
    let fixture = Fixture::new();
    let mut a = fixture.task("a");
    a.status = TaskStatus::Completed;
    let mut b = fixture.task("b");
    b.status = TaskStatus::Completed;
    let mut other = fixture.task("other");
    other.resources[0]
        .target_path
        .clone_from(&a.resources[0].target_path);
    other.resources[0]
        .temp_path
        .clone_from(&a.resources[0].temp_path);
    fixture.insert(vec![a.clone(), other.clone(), b.clone()]);
    for row in [&a, &b] {
        write(&row.output_path);
        write(&row.resources[0].temp_path);
    }
    let state = &fixture.state;
    let before = state.queue_revision();
    let outcome = state
        .remove_task_records(RemovalSelection::Completed)
        .await
        .unwrap();
    assert_eq!(outcome.removed, ["a", "b"]);
    assert!(outcome.failed.is_empty());
    assert_eq!(state.queue_revision(), before + 1);
    assert_eq!(state.queue_snapshot().unwrap(), [other]);
    assert_durable_ids(&fixture, &["other"]);
    assert!(a.output_path.is_file() && b.output_path.is_file());
    assert!(a.resources[0].temp_path.is_file());
    assert!(!b.resources[0].temp_path.exists());
}

#[tokio::test]
async fn shared_checkpoint_is_deleted_only_when_the_last_record_can_leave() {
    for blocked in [None, Some("a"), Some("b")] {
        let fixture = Fixture::new();
        let mut a = fixture.task("a");
        let mut b = fixture.task("b");
        b.resources[0]
            .target_path
            .clone_from(&a.resources[0].target_path);
        b.resources[0]
            .temp_path
            .clone_from(&a.resources[0].temp_path);
        let temp = a.resources[0].temp_path.clone();
        let segment = segment_path_for(&temp, 1);
        write(&temp);
        write(&segment);
        for task in [&mut a, &mut b] {
            task.status = TaskStatus::Completed;
            write(&task.output_path);
            if blocked == Some(task.id.as_str()) {
                let mut invalid = fixture.task("invalid").resources.remove(0);
                invalid.temp_path = fixture.root.join("unrelated.txt");
                write(&invalid.temp_path);
                task.resources.push(invalid);
            }
        }
        fixture.insert(vec![a.clone(), b.clone()]);
        let result = fixture
            .state
            .remove_task_records(RemovalSelection::Completed)
            .await
            .unwrap();
        assert_eq!(result.removed.len() + result.failed.len(), 2);
        assert_eq!(
            result
                .failed
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            blocked.as_slice()
        );
        assert_durable_ids(&fixture, blocked.as_slice());
        assert!(a.output_path.is_file() && b.output_path.is_file());
        assert_eq!(temp.is_file(), blocked.is_some());
        assert_eq!(segment.is_file(), blocked.is_some());
    }
}

#[tokio::test(start_paused = true)]
async fn slow_attempts_share_one_removal_deadline_and_preserve_only_their_rows() {
    let fixture = Fixture::new();
    let tasks = ["slow-a", "ready", "slow-b"].map(|id| fixture.task(id));
    let ids = tasks.each_ref().map(|t| t.id.clone());
    fixture.insert(tasks.to_vec());
    for task in &tasks {
        write(&task.resources[0].temp_path);
    }
    let tokens =
        ["slow-a", "slow-b"].map(|id| fixture.state.register_task_cancel_token(id).unwrap());
    let start = tokio::time::Instant::now();
    let result = fixture
        .state
        .remove_task_records(RemovalSelection::Requested(&ids))
        .await
        .unwrap();
    assert!((Duration::from_secs(30)..Duration::from_secs(31)).contains(&start.elapsed()));
    assert_eq!(result.removed, ["ready"]);
    assert_eq!(result.failed.len(), 2);
    assert!(tokens.iter().all(|t| t.is_cancelled()));
    assert_durable_ids(&fixture, &["slow-a", "slow-b"]);
    for task in tasks {
        assert_eq!(task.resources[0].temp_path.exists(), task.id != "ready");
    }
    assert!(fixture.state.queue.removals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn deletion_rollback_keeps_queue_order_revision_and_ownership() {
    let fixture = Fixture::new();
    let state = &fixture.state;
    let mut rows = vec![fixture.task("a"), fixture.task("keep"), fixture.task("b")];
    for i in [0, 2] {
        rows[i].status = TaskStatus::Completed;
        write(&rows[i].output_path);
    }
    fixture.insert(rows.clone());
    let revision = state.queue_revision();
    let db = rusqlite::Connection::open(fixture.root.join("state/tasks.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_second BEFORE DELETE ON tasks WHEN OLD.id = 'b'
             BEGIN SELECT RAISE(ABORT, 'stop deletion'); END;",
    )
    .unwrap();
    assert!(
        state
            .remove_task_records(RemovalSelection::Completed)
            .await
            .is_err()
    );
    assert_eq!(state.queue_revision(), revision);
    assert_eq!(state.queue_snapshot().unwrap(), rows);
    assert_durable_ids(&fixture, &["a", "keep", "b"]);
    assert!(state.queue.removals.lock().unwrap().is_empty());
    db.execute_batch("DROP TRIGGER reject_second;").unwrap();
    let removed = state
        .remove_task_records(RemovalSelection::Completed)
        .await
        .unwrap();
    assert_eq!(removed.removed, ["a", "b"]);
    assert_eq!(state.queue_revision(), revision + 1);
    assert_durable_ids(&fixture, &["keep"]);
    assert!(rows[0].output_path.exists() && rows[2].output_path.exists());
}

#[tokio::test]
async fn untrusted_parent_path_blocks_its_own_row_and_preserves_aliased_temp() {
    let fixture = Fixture::new();
    let mut bad = fixture.task("bad");
    let owner = fixture.task("owner");
    let good = fixture.task("good");
    bad.output_path = fixture
        .root
        .join("downloads/../downloads/owner.video.m4s.bdlpart");
    write(&owner.resources[0].temp_path);
    write(&good.resources[0].temp_path);
    fixture.insert(vec![bad.clone(), owner.clone(), good.clone()]);
    let ids = vec![bad.id.clone(), owner.id, good.id];
    let outcome = fixture
        .state
        .remove_task_records(RemovalSelection::Requested(&ids))
        .await
        .unwrap();
    assert_eq!(outcome.removed, ["owner", "good"]);
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].0, bad.id);
    assert!(owner.resources[0].temp_path.exists());
    assert!(!good.resources[0].temp_path.exists());
    assert_durable_ids(&fixture, &["bad"]);
}

#[tokio::test]
async fn batch_removal_reports_invalid_paths_and_missing_ids_without_losing_rows() {
    let fixture = Fixture::new();
    let mut bad = fixture.task("bad");
    bad.resources[0].temp_path = fixture.root.join("not-temporary.txt");
    write(&bad.resources[0].temp_path);
    let good = fixture.task("good");
    write(&good.resources[0].temp_path);
    fixture.insert(vec![bad.clone(), good.clone()]);
    let ids = vec!["bad".into(), "good".into(), "missing".into(), "good".into()];
    let outcome = fixture
        .state
        .remove_task_records(RemovalSelection::Requested(&ids))
        .await
        .unwrap();
    assert_eq!(outcome.removed, ["good"]);
    assert_eq!(outcome.failed.len(), 2);
    assert!(outcome.failed.iter().any(|(id, _)| id == "missing"));
    assert!(outcome.failed.iter().any(|(id, _)| id == "bad"));
    assert!(bad.resources[0].temp_path.exists());
    assert!(!good.resources[0].temp_path.exists());
    assert_durable_ids(&fixture, &["bad"]);
    assert!(fixture.state.queue.removals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn removing_idle_rows_and_deleting_files_advance_the_queue_revision() {
    let fixture = Fixture::new();
    let mut completed = fixture.task("done");
    completed.status = TaskStatus::Completed;
    let paused = fixture.task("paused");
    write(&completed.output_path);
    write(&paused.output_path);
    fixture.insert(vec![completed.clone(), paused.clone()]);
    let state = &fixture.state;
    let before = state.queue_revision();
    assert!(state.stop_and_remove_task(&completed.id).await.unwrap());
    assert!(completed.output_path.exists());
    assert_eq!(state.queue_revision(), before + 1);
    let preview = state
        .preview_task_deletion(std::slice::from_ref(&paused.id))
        .unwrap();
    state.delete_task_files(&preview.token).await.unwrap();
    assert!(!paused.output_path.exists());
    assert_eq!(state.queue_revision(), before + 2);
    assert!(state.queue_snapshot().unwrap().is_empty());
}

#[cfg(windows)]
#[tokio::test]
async fn deletion_failure_records_operation_path_and_system_code_without_losing_task() {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Fixture::new();
    let task = fixture.task("locked-delete");
    write(&task.output_path);
    fixture.insert(vec![task.clone()]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&task.output_path)
        .unwrap();
    let failure = fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap_err();
    assert!(failure.to_string().contains("code=file_in_use"));
    let logs = fixture.state.task_logs(&task.id, 10).unwrap();
    assert!(logs.iter().any(|log| {
        log.level == bdl_core::queue::QueueLogLevel::Warning
            && log.message.contains("stage=delete_files")
            && log.message.contains("os_error=32")
            && log
                .message
                .contains(&task.output_path.display().to_string())
    }));
    assert!(fixture.state.task_snapshot(&task.id).is_ok());
    assert!(task.output_path.exists());
    drop(held);
    fixture.state.stop_and_remove_task(&task.id).await.unwrap();
    assert!(task.output_path.exists());
}

#[cfg(windows)]
#[tokio::test]
async fn readonly_deletion_failure_is_distinct_from_account_permissions() {
    let fixture = Fixture::new();
    let task = fixture.task("readonly-delete");
    write(&task.output_path);
    fixture.insert(vec![task.clone()]);
    let original_permissions = fs::metadata(&task.output_path).unwrap().permissions();
    let mut permissions = original_permissions.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&task.output_path, permissions.clone()).unwrap();
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    let result = fixture.state.delete_task_files(&preview.token).await;
    // Restore only the test-owned file before asserting, including on failure.
    fs::set_permissions(&task.output_path, original_permissions).unwrap();
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("code=file_read_only")
    );
    assert!(fixture.state.task_snapshot(&task.id).is_ok());
    assert!(
        fixture
            .state
            .task_logs(&task.id, 10)
            .unwrap()
            .iter()
            .any(|log| log.message.contains("code=file_read_only"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_system_temp_aliases_allow_files_but_user_links_are_rejected() {
    use std::os::unix::fs::symlink;
    for alias in ["/var/tmp", "/tmp"] {
        let root = Path::new(alias).join(format!("bdl-removal-alias-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("owned.bdlpart");
        write(&file);
        let owned = LocalFile {
            path: file.clone(),
            stamp: stamp(&file).unwrap().unwrap(),
        };
        let link = root.join("user-link");
        symlink(&root, &link).unwrap();
        assert!(stamp(&link.join("owned.bdlpart")).is_err());
        assert!(file.exists());
        assert!(delete_file(&owned).unwrap());
        assert!(!file.exists());
        fs::remove_file(link).unwrap();
        fs::remove_dir(root).unwrap();
    }
}

#[derive(Clone, Default)]
struct DocumentBackend {
    files: std::sync::Arc<std::sync::Mutex<HashMap<String, DocumentSnapshot>>>,
    hashes: std::sync::Arc<std::sync::Mutex<HashMap<String, String>>>,
    refuse_delete: std::sync::Arc<std::sync::atomic::AtomicBool>,
    state: std::sync::Arc<std::sync::Mutex<Option<std::sync::Weak<AppState>>>>,
}
impl crate::mobile_storage::MobileStorageBackend for DocumentBackend {
    fn document_sha256(&self, _: &str, uri: &str) -> BdlResult<Option<String>> {
        Ok(self.hashes.lock().unwrap().get(uri).cloned())
    }
    fn pick_document_tree(
        &self,
        _: bool,
    ) -> BdlResult<Option<bdl_core::settings::DocumentTreeDirectory>> {
        Err(error("unused"))
    }
    fn write_clipboard_text(&self, _: &str) -> BdlResult<()> {
        unreachable!()
    }
    fn save_diagnostic_file(&self, _: &Path) -> BdlResult<bool> {
        unreachable!()
    }
    fn read_clipboard_text(&self) -> BdlResult<String> {
        Err(error("unused"))
    }
    fn save_image_to_gallery(&self, _: &str, _: &str, _: &str) -> BdlResult<String> {
        Err(error("unused"))
    }
    fn export_file(
        &self,
        _: &Path,
        _: &DownloadExportTarget,
    ) -> BdlResult<crate::mobile_storage::ExportResult> {
        Err(error("unused"))
    }
    fn open_exported_file(&self, _: &DownloadExportTarget) -> BdlResult<()> {
        Err(error("unused"))
    }
    fn open_export_directory(&self, _: &DownloadExportTarget) -> BdlResult<()> {
        Err(error("unused"))
    }
    fn inspect_document(&self, _: &str, uri: &str) -> BdlResult<Option<DocumentSnapshot>> {
        if let Some(state) = self
            .state
            .lock()
            .unwrap()
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        {
            assert!(
                state.queue.tasks.try_lock().is_ok(),
                "native bridge cannot run under the queue lock"
            );
        }
        Ok(self.files.lock().unwrap().get(uri).cloned())
    }
    fn resolve_document(
        &self,
        _: &str,
        relative_path: &str,
    ) -> BdlResult<Option<DocumentSnapshot>> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .values()
            .find(|d| {
                Path::new(relative_path)
                    .file_name()
                    .is_some_and(|n| n == d.display_name.as_str())
            })
            .cloned())
    }
    fn delete_document(&self, _: &str, expected: &DocumentSnapshot) -> BdlResult<()> {
        if let Some(state) = self
            .state
            .lock()
            .unwrap()
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        {
            assert!(
                state.queue.tasks.try_lock().is_ok(),
                "native deletion cannot run under the queue lock"
            );
            assert!(
                state
                    .queue
                    .cleanup_active
                    .load(std::sync::atomic::Ordering::SeqCst)
            );
            assert!(state.retry_task("document").is_err());
        }
        if self.refuse_delete.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(error("没有删除权限"));
        }
        let mut files = self.files.lock().unwrap();
        if files
            .get(&expected.document_uri)
            .is_some_and(|file| file != expected)
        {
            return Err(BdlError::classified(ErrorCode::FileChanged, "文件已变化"));
        }
        files.remove(&expected.document_uri);
        Ok(())
    }
}
fn document_task(fixture: &Fixture, id: &str, uri: &str) -> DownloadTask {
    let mut task = fixture.task(id);
    task.export_target = Some(DownloadExportTarget::DocumentTree {
        tree_uri: "content://fixture/tree/root".into(),
        relative_path: "fixture.mp4".into(),
        duplicate_naming_strategy: bdl_core::naming::DuplicateNamingStrategy::SkipExisting,
        document_uri: Some(uri.into()),
    });
    task.media_selection.workflow = Some(Default::default());
    task.media_selection.owned_document_uris.push(uri.into());
    task
}

#[tokio::test]
async fn android_receipts_protect_skips_replacements_and_permission_failures() {
    let backend = DocumentBackend::default();
    let fixture = Fixture::with_storage(crate::mobile_storage::MobileStorage::from_backend(
        backend.clone(),
    ));
    *backend.state.lock().unwrap() = Some(std::sync::Arc::downgrade(&fixture.state));
    let uri = "content://fixture/tree/root/document/root%3Afixture.mp4";
    let snapshot = DocumentSnapshot {
        document_uri: uri.into(),
        display_name: "fixture.mp4".into(),
        size: 10,
        last_modified: 1,
    };
    backend
        .files
        .lock()
        .unwrap()
        .insert(uri.into(), snapshot.clone());
    let mut task = document_task(&fixture, "document", uri);
    fixture.insert(vec![task.clone()]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert_eq!(preview.file_count, 1);
    backend
        .files
        .lock()
        .unwrap()
        .get_mut(uri)
        .unwrap()
        .last_modified = 2;
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
    assert!(backend.files.lock().unwrap().contains_key(uri));
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    backend
        .refuse_delete
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
    assert!(
        bdl_core::storage::TaskStorage::open(fixture.root.join("state/tasks.sqlite"))
            .unwrap()
            .load_tasks()
            .unwrap()
            .iter()
            .any(|t| t.id == task.id)
    );
    task.media_selection.owned_document_uris.clear();
    task.media_selection
        .preserved_document_uris
        .push(uri.into());
    fixture.insert(vec![task.clone()]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert_eq!(preview.file_count, 0);
    assert!(!preview.preserved.is_empty());
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(backend.files.lock().unwrap().contains_key(uri));
    backend
        .refuse_delete
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let task = document_task(&fixture, "owned", uri);
    fixture.insert(vec![task.clone()]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(backend.files.lock().unwrap().is_empty());

    // Reproduce keeping the exported document while removing its queue record.
    let work = fixture.state.data_dir().join("downloads/work");
    let batch = work.join(uuid::Uuid::new_v4().to_string());
    fs::create_dir_all(&batch).unwrap();
    let path = batch.join("fixture.mp4");
    let mut completed = document_task(&fixture, "exported", uri)
        .with_output_path(path.clone())
        .unwrap();
    completed.status = TaskStatus::Completed;
    backend.files.lock().unwrap().insert(
        uri.into(),
        DocumentSnapshot {
            size: 3,
            ..snapshot
        },
    );
    backend.hashes.lock().unwrap().insert(
        uri.into(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    );
    fs::write(&path, b"abc").unwrap();
    fixture.insert(vec![completed.clone()]);
    assert_eq!(
        fixture
            .state
            .clean_completed_export(&completed.id, Some(&path))
            .unwrap()
            .removed_bytes,
        3
    );
    assert!(!path.exists());
    fs::write(&path, b"abc").unwrap();
    fixture
        .state
        .stop_and_remove_task(&completed.id)
        .await
        .unwrap();
    assert!(!path.exists());
    assert!(backend.files.lock().unwrap().contains_key(uri));

    // Old orphaned files are reclaimed only when the selected document has
    // identical bytes. Pending tasks and same-size, different files survive.
    fixture
        .state
        .edit_settings(|settings| {
            settings.document_tree_output = Some(bdl_core::settings::DocumentTreeDirectory {
                tree_uri: "content://fixture/tree/root".into(),
                display_name: "fixture".into(),
            });
            Ok(())
        })
        .unwrap();
    fs::write(&path, b"xyz").unwrap();
    assert_eq!(
        fixture
            .state
            .clean_export_cache(None)
            .unwrap()
            .unverified_exports,
        1
    );
    assert_eq!(fs::read(&path).unwrap(), b"xyz");
    fs::write(&path, b"abc").unwrap();
    completed.status = TaskStatus::Paused;
    fixture.insert(vec![completed]);
    assert_eq!(
        fixture
            .state
            .clean_export_cache(None)
            .unwrap()
            .unverified_exports,
        0
    );
    assert!(path.exists());
    fixture.insert(vec![]);
    fixture
        .state
        .edit_settings(|s| {
            s.document_tree_output = None;
            Ok(())
        })
        .unwrap();
    let pending = fixture.state.clean_export_cache(None).unwrap();
    assert_eq!((pending.removed_bytes, pending.unverified_exports), (0, 1));
    let cleaned = fixture
        .state
        .clean_export_cache(Some("content://fixture/tree/root"))
        .unwrap();
    assert_eq!((cleaned.removed_bytes, cleaned.unverified_exports), (3, 0));
    assert!(
        fixture
            .state
            .settings()
            .unwrap()
            .document_tree_output
            .is_none()
    );
    assert!(!batch.exists());
    assert!(backend.files.lock().unwrap().contains_key(uri));
}

#[test]
fn document_aliases_with_different_tree_grants_have_the_same_identity() {
    assert_eq!(
        document_key("content://fixture/tree/root/document/root%3Afolder%2Ffile.mp4").unwrap(),
        document_key("content://fixture/tree/root%3Afolder/document/root%3Afolder%2Ffile.mp4")
            .unwrap()
    );
}

#[tokio::test]
async fn queued_exports_without_receipts_protect_their_reserved_document_names() {
    let backend = DocumentBackend::default();
    let fixture = Fixture::with_storage(crate::mobile_storage::MobileStorage::from_backend(
        backend.clone(),
    ));
    let uri = "content://fixture/tree/root/document/root%3Afixture.mp4";
    backend.files.lock().unwrap().insert(
        uri.into(),
        DocumentSnapshot {
            document_uri: uri.into(),
            display_name: "fixture.mp4".into(),
            size: 10,
            last_modified: 1,
        },
    );
    let task = document_task(&fixture, "owner", uri);
    let mut queued = document_task(&fixture, "queued", uri);
    queued.export_target = Some(DownloadExportTarget::DocumentTree {
        tree_uri: "content://fixture/tree/root".into(),
        relative_path: "fixture.mp4".into(),
        duplicate_naming_strategy: bdl_core::naming::DuplicateNamingStrategy::OverwriteExisting,
        document_uri: None,
    });
    queued.media_selection.owned_document_uris.clear();
    fixture.insert(vec![task.clone(), queued]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert_eq!(preview.file_count, 0);
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(backend.files.lock().unwrap().contains_key(uri));
}

#[test]
fn expired_confirmation_never_cleans_files() {
    let fixture = Fixture::new();
    let path = fixture.root.join("downloads/expired.bdlpart");
    write(&path);
    let preview = fixture.state.preview_temp_cleanup().unwrap();
    fixture
        .state
        .queue
        .previews
        .lock()
        .unwrap()
        .entries
        .get_mut(&preview.token)
        .unwrap()
        .0 = Instant::now() - Duration::from_secs(301);
    assert!(fixture.state.cleanup_temp_files(&preview.token).is_err());
    assert!(path.exists());
}

#[cfg(windows)]
#[tokio::test]
#[ignore = "requires a bounded junction fixture supplied by local-test/validate-removal-junction.py"]
async fn junction_ancestor_refuses_deletion_without_touching_its_target() {
    let path = PathBuf::from(
        std::env::var("BDL_REMOVAL_JUNCTION_FILE").expect("isolated junction fixture required"),
    );
    let fixture = Fixture::new();
    let mut task = fixture.task("junction");
    task.resources.clear();
    task.output_path = path.clone();
    fixture.insert(vec![task.clone()]);
    assert!(
        fixture
            .state
            .preview_task_deletion(std::slice::from_ref(&task.id))
            .is_err()
    );
    assert!(fixture.state.stop_and_remove_task(&task.id).await.is_err());
    assert!(clear_cache_directory(path.parent().unwrap()).is_err());
    assert!(path.exists());
    let cache = fixture.root.join("state/cache");
    fs::create_dir_all(cache.join("child")).unwrap();
    write(&cache.join("one"));
    write(&cache.join("child/two"));
    let cleaned = clear_cache_directory(&cache).unwrap();
    assert_eq!((cleaned.removed_files, cleaned.removed_bytes), (2, 30));
    assert!(cache.exists());
    assert!(!cache.join("child").exists());
    let cleanup = fixture.root.clone();
    drop(fixture);
    if cleanup.exists() {
        fs::remove_dir_all(cleanup).unwrap();
    }
}

#[tokio::test]
async fn remove_waits_for_attempt_and_cleans_segments_but_keeps_finished_files() {
    let fixture = Fixture::new();
    let mut task = fixture.task("remove");
    task.status = TaskStatus::Waiting;
    fixture.insert(vec![task.clone()]);
    let picked = fixture.state.take_next_startable_task().unwrap().unwrap();
    let token = fixture
        .state
        .register_task_cancel_token(&picked.id)
        .unwrap();
    write(&task.output_path);
    write(&task.resources[0].target_path);
    for path in temporary_paths(&task) {
        write(&path);
    }
    let removal = fixture.state.stop_and_remove_task(&task.id);
    let writer = async {
        while !token.is_cancelled() {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        assert!(fixture.state.task_snapshot(&task.id).is_ok());
        assert!(fixture.state.retry_task(&task.id).is_err());
        assert!(
            fixture
                .state
                .update_task_status(&task.id, TaskStatus::Waiting)
                .is_err()
        );
        // A final write arriving after cancellation is cleaned too.
        write(&segment_path_for(&task.resources[0].temp_path, 7));
        fixture.state.clear_task_cancel_token(&task.id).unwrap();
    };
    let (removed, ()) = tokio::join!(removal, writer);
    assert!(removed.unwrap());
    assert!(task.output_path.is_file());
    assert!(task.resources[0].target_path.is_file());
    assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
    assert!(fixture.state.queue_snapshot().unwrap().is_empty());
}

#[tokio::test]
async fn remove_timeout_preserves_files_and_durable_record() {
    let fixture = Fixture::new();
    let task = fixture.task("timeout");
    fixture.insert(vec![task.clone()]);
    fixture.state.register_task_cancel_token(&task.id).unwrap();
    write(&task.resources[0].temp_path);
    tokio::time::pause();
    assert!(
        fixture
            .state
            .stop_and_remove_task(&task.id)
            .await
            .unwrap_err()
            .to_string()
            .contains("尚未清理")
    );
    assert!(task.resources[0].temp_path.exists());
    assert_eq!(
        fixture.state.queue_snapshot().unwrap()[0].status,
        TaskStatus::Paused
    );
    assert!(fixture.state.queue.removals.lock().unwrap().is_empty());
}

#[tokio::test]
async fn confirmed_deletion_removes_exact_manifest_and_long_path_auxiliaries() {
    let fixture = Fixture::new();
    let mut task = fixture.task(&"long".repeat(35));
    let attachment = task.output_path.with_extension("srt");
    task.media_selection
        .artifacts
        .push(bdl_core::workflow::DownloadArtifact {
            path: attachment.clone(),
            intent: Some(DownloadResourceIntent::Subtitle),
            resource_id: None,
            original: false,
            document_uri: None,
        });
    fixture.insert(vec![task.clone()]);
    for path in task.file_paths().into_iter().chain(temporary_paths(&task)) {
        write(&path);
    }
    let other = fixture.root.join("downloads/unrelated.mp4");
    write(&other);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert!(
        preview
            .files
            .contains(&attachment.to_string_lossy().into_owned())
    );
    assert!(
        fixture
            .state
            .delete_task_files("forged-token")
            .await
            .is_err()
    );
    assert!(task.output_path.exists());
    assert_eq!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .unwrap(),
        vec![task.id.clone()]
    );
    assert!(
        task.file_paths()
            .into_iter()
            .chain(temporary_paths(&task))
            .all(|p| !p.exists())
    );
    assert!(other.exists());
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn replaced_or_new_outputs_need_fresh_consent_before_any_unlink() {
    let fixture = Fixture::new();
    let task = fixture.task("changed");
    fixture.insert(vec![task.clone()]);
    write(&task.output_path);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    fs::write(&task.output_path, b"replacement content").unwrap();
    write(&task.resources[0].temp_path);
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
    assert!(task.output_path.exists());
    assert!(task.resources[0].temp_path.exists());
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    write(&task.resources[0].target_path);
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
    assert!(task.output_path.exists());
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(!task.output_path.exists());
}

#[tokio::test]
async fn shared_paths_remain_until_all_owners_are_explicitly_selected() {
    let fixture = Fixture::new();
    let task = fixture.task("shared");
    let mut other = task.clone();
    other.id = "other".into();
    other.resources[0].id = "other:video".into();
    other.status = TaskStatus::Completed;
    fixture.insert(vec![task.clone(), other.clone()]);
    write(&task.output_path);
    write(&task.resources[0].temp_path);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert_eq!(preview.file_count, 0);
    assert!(!preview.preserved.is_empty());
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(task.output_path.exists());
    assert!(task.resources[0].temp_path.exists());
    let preview = fixture
        .state
        .preview_task_deletion(&[other.id.clone()])
        .unwrap();
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert!(!task.output_path.exists());
}

#[test]
fn orphan_cleanup_covers_segments_and_hashes_and_protects_all_queue_states() {
    let fixture = Fixture::new();
    let task = fixture.task("paused");
    fixture.insert(vec![task.clone()]);
    for path in temporary_paths(&task) {
        write(&path);
    }
    let root = fixture.root.join("downloads");
    let names = [
        "orphan.video.m4s.bdlpart".to_string(),
        "orphan.video.m4s.bdlpart.state".into(),
        "orphan.video.m4s.bdlpart.state.tmp".into(),
        format!(".bdl-{}.state.tmp", uuid::Uuid::new_v4()),
        "orphan.video.m4s.bdlpart.seg0".into(),
        format!(".bdl-{}.seg7", uuid::Uuid::new_v4()),
    ];
    for name in &names {
        write(&root.join(name));
    }
    let unrelated = root.join("orphan.video.m4s.bdlpart.seg0.txt");
    write(&unrelated);
    let preview = fixture.state.preview_temp_cleanup().unwrap();
    assert_eq!(preview.file_count, names.len());
    assert_eq!(
        fixture
            .state
            .cleanup_temp_files(&preview.token)
            .unwrap()
            .removed_bytes,
        preview.total_bytes
    );
    assert!(unrelated.exists());
    assert!(temporary_paths(&task).iter().all(|p| p.exists()));
}

#[test]
fn newly_enqueued_owner_and_modified_temp_are_rechecked_at_confirmation() {
    let fixture = Fixture::new();
    let task = fixture.task("new-owner");
    write(&task.resources[0].temp_path);
    let preview = fixture.state.preview_temp_cleanup().unwrap();
    assert_eq!(preview.file_count, 1);
    fixture.insert(vec![task.clone()]);
    assert_eq!(
        fixture
            .state
            .cleanup_temp_files(&preview.token)
            .unwrap()
            .removed_bytes,
        0
    );
    assert!(task.resources[0].temp_path.exists());
    fixture.insert(vec![]);
    let preview = fixture.state.preview_temp_cleanup().unwrap();
    fs::write(&task.resources[0].temp_path, b"still growing").unwrap();
    assert!(fixture.state.cleanup_temp_files(&preview.token).is_err());
    assert!(task.resources[0].temp_path.exists());
}

#[tokio::test]
async fn directories_outside_paths_and_invalid_temps_never_get_deleted() {
    let fixture = Fixture::new();
    let mut task = fixture.task("directory");
    fixture.insert(vec![task.clone()]);
    fs::create_dir(&task.output_path).unwrap();
    assert!(
        fixture
            .state
            .preview_task_deletion(std::slice::from_ref(&task.id))
            .is_err()
    );
    assert!(task.output_path.is_dir());
    task.output_path = fixture.root.join("downloads/valid.mp4");
    task.resources[0].temp_path = fixture.root.join("precious.txt");
    write(&task.resources[0].temp_path);
    fixture.insert(vec![task.clone()]);
    assert!(fixture.state.stop_and_remove_task(&task.id).await.is_err());
    assert!(task.resources[0].temp_path.exists());
    task.resources[0].target_path = fixture.root.join("outside.m4s");
    write(&task.resources[0].target_path);
    task.resources[0].temp_path = fixture.root.join("outside.m4s.bdlpart");
    fixture.insert(vec![task.clone()]);
    assert!(
        fixture
            .state
            .preview_task_deletion(std::slice::from_ref(&task.id))
            .is_err()
    );
    assert!(task.resources[0].target_path.exists());
}

#[cfg(windows)]
#[tokio::test]
async fn locked_file_failure_keeps_record_for_retry() {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Fixture::new();
    let task = fixture.task("locked");
    fixture.insert(vec![task.clone()]);
    write(&task.output_path);
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&task.output_path)
        .unwrap();
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    assert!(
        fixture
            .state
            .delete_task_files(&preview.token)
            .await
            .is_err()
    );
    assert!(fixture.state.task_snapshot(&task.id).is_ok());
    assert!(task.output_path.exists());
    drop(handle);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
}

fn assert_durable_ids(fixture: &Fixture, expected: &[&str]) {
    let stored = bdl_core::storage::TaskStorage::open(fixture.root.join("state/tasks.sqlite"))
        .unwrap()
        .load_tasks()
        .unwrap();
    let mut ids = stored.iter().map(|t| t.id.as_str()).collect::<Vec<_>>();
    ids.sort();
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(ids, expected);
}

#[tokio::test]
async fn audit_idle_state_matrix_preserves_or_deletes_exact_files_and_durable_records() {
    for status in [
        TaskStatus::Waiting,
        TaskStatus::Parsing,
        TaskStatus::Downloading,
        TaskStatus::Muxing,
        TaskStatus::Completed,
        TaskStatus::Failed,
        TaskStatus::Paused,
        TaskStatus::Cancelled,
    ] {
        for full in [false, true] {
            let fixture = Fixture::new();
            let mut task = fixture.task("selected");
            task.status = status;
            if status == TaskStatus::Waiting {
                task.scheduled_at = Some(chrono::Utc::now() + chrono::Duration::hours(1));
            }
            let other = fixture.task("unselected");
            fixture.insert(vec![task.clone(), other.clone()]);
            for path in task
                .file_paths()
                .into_iter()
                .chain(temporary_paths(&task))
                .chain(other.file_paths())
                .chain(temporary_paths(&other))
            {
                write(&path);
            }
            let unrelated = fixture.root.join("downloads/unrelated.txt");
            write(&unrelated);
            if full {
                let preview = fixture
                    .state
                    .preview_task_deletion(std::slice::from_ref(&task.id))
                    .unwrap();
                fixture
                    .state
                    .delete_task_files(&preview.token)
                    .await
                    .unwrap();
            } else {
                assert!(fixture.state.stop_and_remove_task(&task.id).await.unwrap());
            }
            assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
            assert!(task.file_paths().iter().all(|p| p.exists() != full));
            assert!(
                other
                    .file_paths()
                    .into_iter()
                    .chain(temporary_paths(&other))
                    .all(|p| p.exists())
            );
            assert!(unrelated.is_file());
            assert_durable_ids(&fixture, &["unselected"]);
            eprintln!(
                "AUDIT idle {status:?}, full={full}: exact cleanup and durable queue verified"
            );
        }
    }
}

#[tokio::test]
async fn audit_active_and_paused_unwinding_attempts_cannot_resume_or_recreate_parts() {
    for status in [
        TaskStatus::Downloading,
        TaskStatus::Paused,
        TaskStatus::Muxing,
        TaskStatus::Completed,
    ] {
        for full in [false, true] {
            let fixture = Fixture::new();
            let mut task = fixture.task("active");
            task.status = status;
            fixture.insert(vec![task.clone()]);
            let token = fixture.state.register_task_cancel_token(&task.id).unwrap();
            write(&task.output_path);
            write(&task.resources[0].temp_path);
            let preview = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            let removal = async {
                if full {
                    fixture
                        .state
                        .delete_task_files(&preview.token)
                        .await
                        .map(|_| true)
                } else {
                    fixture.state.stop_and_remove_task(&task.id).await
                }
            };
            let unwind = async {
                token.cancelled().await;
                assert!(task.output_path.is_file());
                assert!(fixture.state.task_snapshot(&task.id).is_ok());
                assert!(fixture.state.retry_task(&task.id).is_err());
                assert!(
                    fixture
                        .state
                        .update_task_status(&task.id, TaskStatus::Waiting)
                        .is_err()
                );
                assert!(fixture.state.set_task_schedule(&task.id, None).is_err());
                assert!(fixture.state.take_next_startable_task().unwrap().is_none());
                tokio::time::sleep(Duration::from_millis(30)).await;
                write(&segment_path_for(&task.resources[0].temp_path, 7));
                fixture.state.clear_task_cancel_token(&task.id).unwrap();
            };
            let (removed, ()) = tokio::join!(removal, unwind);
            assert!(removed.unwrap());
            assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
            assert_eq!(task.output_path.exists(), !full);
            assert_durable_ids(&fixture, &[]);
            eprintln!(
                "AUDIT live {status:?}, full={full}: blocked resume and final segment write cleaned"
            );
        }
    }
}

#[tokio::test]
async fn audit_real_http_resumed_download_stops_before_removal() {
    use bdl_core::fetcher::{FetchConfig, FetchState, ReqwestFetcher, write_fetch_state};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    for full in [false, true] {
        let fixture = Fixture::new();
        let mut task = fixture.task("http-resume");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        task.resources[0].current_urls =
            vec![format!("http://{}/fixture", listener.local_addr().unwrap())];
        fixture.insert(vec![task.clone()]);
        fs::write(&task.resources[0].temp_path, [42; 1024]).unwrap();
        write_fetch_state(
            &task.resources[0].temp_path,
            &FetchState {
                total_bytes: Some(131072),
                downloaded_bytes: 1024,
                etag: Some("\"fixture\"".into()),
                last_modified: None,
                segment_ranges: None,
            },
        )
        .await
        .unwrap();
        fixture
            .state
            .update_task_status(&task.id, TaskStatus::Waiting)
            .unwrap();
        fixture.state.take_next_startable_task().unwrap().unwrap();
        let token = fixture.state.register_task_cancel_token(&task.id).unwrap();
        let server_token = token.clone();
        let server = tokio::spawn(async move {
            for request_index in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    if socket.read(&mut byte).await.unwrap() == 0 {
                        break;
                    }
                    request.extend(byte);
                }
                assert!(request.starts_with(if request_index == 0 { b"HEAD" } else { b"GET " }));
                if request_index == 0 {
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 131072\r\nAccept-Ranges: bytes\r\nETag: \"fixture\"\r\nConnection: close\r\n\r\n").await.unwrap();
                } else {
                    assert!(
                        String::from_utf8_lossy(&request)
                            .to_ascii_lowercase()
                            .contains("range: bytes=1024-")
                    );
                    socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 130048\r\nContent-Range: bytes 1024-131071/131072\r\nETag: \"fixture\"\r\nConnection: close\r\n\r\n").await.unwrap();
                    socket.write_all(&[42; 1024]).await.unwrap();
                    server_token.cancelled().await;
                }
            }
        });
        let download_state = fixture.state.clone();
        let resource = task.resources[0].clone();
        let download_id = task.id.clone();
        let writer = tokio::spawn(async move {
            let fetcher = ReqwestFetcher::with_config(FetchConfig {
                max_retries: 0,
                segment_count: 1,
                ..Default::default()
            })
            .unwrap();
            let result = fetcher.fetch_cancelable(&resource, None, token).await;
            download_state
                .clear_task_cancel_token(&download_id)
                .unwrap();
            result
        });
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if fs::metadata(&task.resources[0].temp_path).is_ok_and(|m| m.len() > 1024) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        if full {
            let preview = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            fixture
                .state
                .delete_task_files(&preview.token)
                .await
                .unwrap();
        } else {
            fixture.state.stop_and_remove_task(&task.id).await.unwrap();
        }
        assert!(writer.await.unwrap().is_err());
        server.await.unwrap();
        assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
        assert!(!task.output_path.exists());
        assert_durable_ids(&fixture, &[]);
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
        eprintln!(
            "AUDIT real HTTP resumed download, full={full}: cancellation finished and files stayed removed"
        );
    }
}

#[tokio::test]
async fn audit_old_confirmation_must_not_delete_recreated_task_with_same_id() {
    for full in [false, true] {
        let fixture = Fixture::new();
        let task = fixture.task("same-id");
        write(&task.output_path);
        fixture.insert(vec![task.clone()]);
        let old = fixture
            .state
            .preview_task_deletion(std::slice::from_ref(&task.id))
            .unwrap();
        if full {
            let current = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            fixture
                .state
                .delete_task_files(&current.token)
                .await
                .unwrap();
            write(&task.output_path);
        } else {
            fixture.state.stop_and_remove_task(&task.id).await.unwrap();
        }
        fixture.insert(vec![task.clone()]);
        assert!(fixture.state.delete_task_files(&old.token).await.is_err());
        assert!(task.output_path.is_file());
        assert_durable_ids(&fixture, &["same-id"]);
    }
}

#[tokio::test]
async fn interrupted_post_pauses_at_the_next_part_if_removal_does_not_commit() {
    let fixture = Fixture::new();
    let mut task = fixture.task("post");
    let mut next = fixture.task("next");
    next.id.clone_from(&task.id);
    task.status = TaskStatus::Muxing;
    task.media_selection.post = Some(Box::new(bdl_core::queue::PostDownload {
        pending: Default::default(),
        replay: [next.clone()].into(),
        finished: Vec::new(),
        total: 2,
    }));
    fixture.insert(vec![task.clone()]);
    let state = &fixture.state;
    let token = state.register_task_cancel_token(&task.id).unwrap();
    let ids = [task.id.clone()];
    let preview = state.preview_task_deletion(&ids).unwrap();
    let finish = async {
        token.cancelled().await;
        write(&task.output_path);
        state
            .complete_download_part(&task.id, &token)
            .unwrap()
            .unwrap();
        state.clear_task_cancel_token(&task.id).unwrap();
    };
    let (result, ()) = tokio::join!(state.delete_task_files(&preview.token), finish);
    assert!(result.is_err());
    assert!(task.output_path.is_file());
    let paused = state.task_snapshot(&task.id).unwrap();
    assert_eq!(paused.status, TaskStatus::Paused);
    assert_eq!(paused.output_path, next.output_path);
    assert_eq!(
        paused.media_selection.post.as_ref().unwrap().finished[0].output_path,
        task.output_path
    );
    let rows = bdl_core::storage::TaskStorage::open(fixture.root.join("state/tasks.sqlite"))
        .unwrap()
        .load_tasks()
        .unwrap();
    assert_eq!(rows, [paused]);
    state
        .update_task_status(&task.id, TaskStatus::Waiting)
        .unwrap();
    let picked = state.take_next_startable_task().unwrap().unwrap();
    assert_eq!(picked.output_path, next.output_path);
}

#[tokio::test]
async fn audit_mux_completion_after_cancel_requires_fresh_confirmation_before_unlink() {
    let fixture = Fixture::new();
    let mut task = fixture.task("muxing");
    task.status = TaskStatus::Muxing;
    fixture.insert(vec![task.clone()]);
    let token = fixture.state.register_task_cancel_token(&task.id).unwrap();
    write(&task.resources[0].target_path);
    write(&task.resources[0].temp_path);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    let mux = async {
        token.cancelled().await;
        write(&task.output_path);
        fixture
            .state
            .complete_download_part(&task.id, &token)
            .unwrap()
            .unwrap();
        fixture.state.clear_task_cancel_token(&task.id).unwrap();
    };
    let (result, ()) = tokio::join!(fixture.state.delete_task_files(&preview.token), mux);
    assert!(result.unwrap_err().to_string().contains("文件已变化"));
    assert!(task.file_paths().iter().all(|p| p.exists()));
    assert!(task.resources[0].temp_path.exists());
    assert_durable_ids(&fixture, &["muxing"]);
    let preview = fixture
        .state
        .preview_task_deletion(std::slice::from_ref(&task.id))
        .unwrap();
    fixture
        .state
        .delete_task_files(&preview.token)
        .await
        .unwrap();
    assert_durable_ids(&fixture, &[]);
}

#[cfg(windows)]
#[tokio::test]
async fn audit_windows_partial_cleanup_error_keeps_record_and_retry_recovers() {
    use std::os::windows::fs::OpenOptionsExt;
    for full in [false, true] {
        let fixture = Fixture::new();
        fixture
            .state
            .edit_settings(|settings| {
                settings.startup_auto_recovery = true;
                Ok(())
            })
            .unwrap();
        let task = fixture.task("partial");
        fixture.insert(vec![task.clone()]);
        write(&task.output_path);
        write(&task.resources[0].target_path);
        write(&task.resources[0].temp_path);
        let blocked = if full {
            task.resources[0].target_path.clone()
        } else {
            state_path_for(&task.resources[0].temp_path)
        };
        write(&blocked);
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&blocked)
            .unwrap();
        let result = if full {
            let preview = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            fixture
                .state
                .delete_task_files(&preview.token)
                .await
                .map(|_| true)
        } else {
            fixture.state.stop_and_remove_task(&task.id).await
        };
        assert!(result.is_err());
        assert!(blocked.is_file());
        let deleted = if full {
            &task.output_path
        } else {
            &task.resources[0].temp_path
        };
        assert!(!deleted.exists());
        assert_durable_ids(&fixture, &["partial"]);
        let Fixture {
            root,
            state,
            _cleanup,
        } = fixture;
        drop(state);
        let restarted = AppState::new_with_platform_backends(
            root.join("state"),
            root.join("downloads"),
            crate::secure_store::SecureStore::in_memory(),
            crate::mobile_storage::MobileStorage::unsupported(),
            crate::media_mux::MediaMuxBackend::unsupported(),
            crate::task_execution::TaskExecutionBackend::noop(),
        )
        .unwrap();
        assert_eq!(restarted.task_status(&task.id).unwrap(), TaskStatus::Paused);
        assert!(!restarted.has_startable_task().unwrap());
        let fixture = Fixture {
            root,
            state: std::sync::Arc::new(restarted),
            _cleanup,
        };
        drop(handle);
        if full {
            let preview = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            fixture
                .state
                .delete_task_files(&preview.token)
                .await
                .unwrap();
        } else {
            fixture.state.stop_and_remove_task(&task.id).await.unwrap();
        }
        assert_durable_ids(&fixture, &[]);
        assert!(temporary_paths(&task).iter().all(|p| !p.exists()));
    }
}

#[cfg(windows)]
#[tokio::test]
async fn audit_windows_unavailable_drive_keeps_records_and_refuses_orphan_scan() {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
    let mask = unsafe { GetLogicalDrives() };
    assert_ne!(mask, 0);
    let letter = (0..26)
        .rev()
        .find(|index| mask & (1 << index) == 0)
        .expect("an unused drive letter for isolated path-only test");
    let fixture = Fixture::new();
    let mut task = fixture.task("offline");
    let folder = PathBuf::from(format!(
        "{}:\\bdl-unused-drive-{}",
        char::from(b'A' + letter as u8),
        uuid::Uuid::new_v4()
    ));
    task.output_path = folder.join("output.mp4");
    task.resources[0].target_path = folder.join("track.m4s");
    task.resources[0].temp_path = folder.join("track.m4s.bdlpart");
    fixture.insert(vec![task.clone()]);
    assert!(
        fixture
            .state
            .preview_task_deletion(std::slice::from_ref(&task.id))
            .is_err()
    );
    assert!(fixture.state.stop_and_remove_task(&task.id).await.is_err());
    assert!(fixture.state.preview_temp_cleanup().is_err());
    assert_durable_ids(&fixture, &["offline"]);
}

#[cfg(windows)]
#[tokio::test]
async fn removing_files_requires_metadata_and_delete_access_but_never_reads_media() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_WRITE};

    for full in [false, true] {
        let fixture = Fixture::new();
        let task = fixture.task("metadata-only");
        fixture.insert(vec![task.clone()]);
        let temp = &task.resources[0].temp_path;
        let handles = [&task.output_path, temp].map(|path| {
            write(path);
            let handle = fs::OpenOptions::new()
                .write(true)
                .share_mode(FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                .open(path)
                .unwrap();
            assert!(fs::read(path).is_err());
            handle
        });
        if full {
            let preview = fixture
                .state
                .preview_task_deletion(std::slice::from_ref(&task.id))
                .unwrap();
            fixture
                .state
                .delete_task_files(&preview.token)
                .await
                .unwrap();
        } else {
            assert!(fixture.state.stop_and_remove_task(&task.id).await.unwrap());
        }
        drop(handles);
        assert_eq!(task.output_path.exists(), !full);
        assert!(!temp.exists());
        assert_durable_ids(&fixture, &[]);
    }
}

#[cfg(windows)]
#[tokio::test]
#[ignore = "requires isolated NTFS permission fixtures via BDL_REMOVAL_PERMISSION_ROOT"]
async fn audit_windows_delete_permissions_and_readonly_keep_durable_records() {
    let root = PathBuf::from(
        std::env::var("BDL_REMOVAL_PERMISSION_ROOT").expect("isolated fixture required"),
    );
    assert!(root.is_absolute());
    for full in [false, true] {
        for case in ["allowed", "denied", "readonly", "unreadable"] {
            let fixture = Fixture::new();
            let mut task = fixture.task(case);
            let folder = root.join(format!("{case}-{}", if full { "full" } else { "remove" }));
            task.output_path = folder.join("output.mp4");
            task.resources[0].target_path = folder.join("track.m4s");
            task.resources[0].temp_path = folder.join("track.m4s.bdlpart");
            fixture.insert(vec![task.clone()]);
            let result = if full {
                let preview = fixture
                    .state
                    .preview_task_deletion(std::slice::from_ref(&task.id))
                    .unwrap();
                fixture
                    .state
                    .delete_task_files(&preview.token)
                    .await
                    .map(|_| true)
            } else {
                fixture.state.stop_and_remove_task(&task.id).await
            };
            if matches!(case, "allowed" | "unreadable") {
                assert!(result.unwrap());
                assert_eq!(task.output_path.exists(), !full);
                assert!(!task.resources[0].temp_path.exists());
                assert_durable_ids(&fixture, &[]);
            } else {
                let err = result.unwrap_err();
                assert!(task.output_path.is_file());
                assert!(task.resources[0].temp_path.is_file());
                assert_durable_ids(&fixture, &[case]);
                assert!(
                    !fixture
                        .state
                        .queue
                        .cleanup_active
                        .load(std::sync::atomic::Ordering::SeqCst)
                );
                assert!(fixture.state.queue.removals.lock().unwrap().is_empty());
                eprintln!(
                    "AUDIT NTFS {case}, full={full}: {err}; files and durable record retained"
                );
            }
        }
    }
}
