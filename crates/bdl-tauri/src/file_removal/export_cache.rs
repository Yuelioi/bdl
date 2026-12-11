//! The Android document tree owns the published file. Only the export worker
//! writes its local staging files under downloads/work/<preparation UUID>.
use super::*;
use bdl_core::queue::portable_relative_path;
use ring::digest::{Context, SHA256};
use std::io::Read;

fn work_root(state: &AppState) -> PathBuf {
    state.data_dir().join("downloads/work")
}

fn batch_dir(root: &Path, path: &Path) -> Option<PathBuf> {
    let mut relative = path.strip_prefix(root).ok()?.components();
    let Component::Normal(name) = relative.next()? else {
        return None;
    };
    if !relative.all(|component| matches!(component, Component::Normal(_))) {
        return None;
    }
    let name = name.to_str()?;
    let uuid = uuid::Uuid::parse_str(name).ok()?;
    (uuid.to_string() == name).then(|| root.join(name))
}

#[derive(PartialEq, Eq)]
struct ExportCopy {
    local: LocalFile,
    tree: String,
    uri: String,
}

fn recorded_copies(
    root: &Path,
    task: &DownloadTask,
    published: Option<&Path>,
) -> BdlResult<Vec<ExportCopy>> {
    let mut copies = Vec::new();
    let mut seen = HashSet::new();
    for part in task.file_parts().filter(|part| {
        part.status == TaskStatus::Completed && published.is_none_or(|p| p == part.output_path)
    }) {
        let Some(DownloadExportTarget::DocumentTree {
            tree_uri,
            document_uri: Some(primary),
            ..
        }) = &part.export_target
        else {
            continue;
        };
        let exported = std::iter::once((&part.output_path, primary)).chain(
            part.media_selection
                .artifacts
                .iter()
                .filter_map(|a| Some((&a.path, a.document_uri.as_ref()?))),
        );
        for (path, uri) in exported {
            if (published.is_none() || part.media_selection.owned_document_uris.contains(uri))
                && batch_dir(root, path).is_some()
                && seen.insert(path)
                && let Some(stamp) = stamp(path)?
            {
                copies.push(ExportCopy {
                    local: LocalFile {
                        path: path.to_owned(),
                        stamp,
                    },
                    tree: tree_uri.clone(),
                    uri: uri.clone(),
                });
            }
        }
    }
    Ok(copies)
}

impl AppState {
    /// Freshly published files already have durable export receipts. On a later
    /// maintenance/removal request, the user may have moved or replaced the export.
    pub(crate) fn clean_completed_export(
        &self,
        id: &str,
        published: Option<&Path>,
    ) -> BdlResult<CleanupResult> {
        let root = work_root(self);
        let checked = if published.is_some() {
            None
        } else {
            let copies = {
                let queue = self.queue.lock().map_err(|_| lock_error())?;
                let Some(task) = queue.iter().find(|t| t.id == id) else {
                    return Ok(CleanupResult::default());
                };
                recorded_copies(&root, task, published)?
            };
            let storage = self.mobile_storage();
            let mut checked = HashMap::new();
            for copy in copies {
                if let Some(doc) = storage.inspect_document(&copy.tree, &copy.uri)?
                    && matches_export(&storage, &copy.local, &copy.tree, &doc)?
                {
                    checked.insert(copy.local.path.clone(), copy);
                }
            }
            if checked.is_empty() {
                return Ok(CleanupResult::default());
            }
            Some(checked)
        };
        let queue = self.queue.lock().map_err(|_| lock_error())?;
        let Some(task) = queue.iter().find(|t| t.id == id) else {
            return Ok(CleanupResult::default());
        };
        let copies = recorded_copies(&root, task, published)?;
        if copies.is_empty() {
            return Ok(CleanupResult::default());
        }
        validate_task_paths(task)?;
        let mut protected = protected_keys(queue.iter().filter(|t| t.id != id))?;
        for part in task
            .file_parts()
            .filter(|p| p.status != TaskStatus::Completed)
        {
            for path in finished_paths(part) {
                protected.insert(key(&path)?);
            }
        }
        let mut removed = CleanupResult::default();
        for copy in copies {
            if checked
                .as_ref()
                .is_none_or(|c| c.get(&copy.local.path) == Some(&copy))
                && !protected.contains(&key(&copy.local.path)?)
            {
                removed.remove(&copy.local)?;
            }
        }
        Ok(removed)
    }

    pub(crate) fn clean_export_cache(
        &self,
        selected_tree: Option<&str>,
    ) -> BdlResult<CleanupResult> {
        let root = work_root(self);
        validate_ancestors(&root)?;
        let children = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(CleanupResult::default()),
            Err(e) => return Err(file_io_error("读取导出工作目录", &root, e)),
        };
        // Take the directory list first. New submissions always allocate fresh UUIDs.
        let mut batches = HashSet::new();
        for entry in children {
            let entry = entry?;
            if entry.file_type()?.is_dir() && batch_dir(&root, &entry.path()).is_some() {
                batches.insert(entry.path());
            }
        }
        for job in self
            .preparation_jobs()
            .iter()
            .filter(|job| job.status.active())
        {
            batches.remove(&root.join(&job.id));
        }
        let mut removed = CleanupResult::default();
        for task in self.queue_snapshot()? {
            for part in task.file_parts() {
                // Deferred parts can have an empty output_path while still reserving a batch.
                for path in
                    part.part_file_paths()
                        .into_iter()
                        .chain(
                            part.media_selection
                                .deferred
                                .iter()
                                .map(|d| d.options.output_dir.clone()),
                        )
                        .chain(
                            part.media_selection.post.iter().flat_map(|p| {
                                p.pending.iter().map(|d| d.options.output_dir.clone())
                            }),
                        )
                {
                    if let Some(batch) = batch_dir(&root, &path) {
                        batches.remove(&batch);
                    }
                }
            }
            if selected_tree.is_none()
                && task.status == TaskStatus::Completed
                && task.export_target.is_some()
            {
                removed.merge(self.clean_completed_export(&task.id, None)?);
            }
        }
        let settings = self.settings()?;
        let tree = selected_tree.or_else(|| {
            settings
                .document_tree_output
                .as_ref()
                .map(|t| t.tree_uri.as_str())
        });
        for batch in batches {
            removed.merge(self.clean_orphan_export_batch(&batch, tree)?);
        }
        Ok(removed)
    }

    fn clean_orphan_export_batch(
        &self,
        batch: &Path,
        tree: Option<&str>,
    ) -> BdlResult<CleanupResult> {
        let (files, dirs) = scan_cache_tree(batch)?;
        let storage = self.mobile_storage();
        let mut removed = CleanupResult::default();
        for file in files {
            // Download fragments are handled by the preview-and-confirm flow.
            if file
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_download_temp)
            {
                continue;
            }
            let relative = portable_relative_path(
                file.path
                    .strip_prefix(batch)
                    .map_err(|_| error("文件超出导出工作目录。"))?,
            )?;
            let Some(tree) = tree else {
                removed.unverified_exports += 1;
                continue;
            };
            let verified = storage
                .resolve_document(tree, &relative)
                .and_then(|doc| match doc {
                    Some(doc) => matches_export(&storage, &file, tree, &doc),
                    None => Ok(false),
                });
            match verified {
                Ok(true) => removed.remove(&file)?,
                Ok(false) => removed.unverified_exports += 1,
                Err(e) if matches!(e.root_cause(), BdlError::Platform { .. }) => {
                    // A revoked tree grant cannot establish that a local copy is redundant.
                    tracing::warn!("Could not verify exported document: {e}");
                    removed.unverified_exports += 1;
                }
                Err(e) => return Err(e),
            }
        }
        for dir in dirs.into_iter().rev() {
            validate_ancestors(&dir)?;
            match fs::remove_dir(&dir) {
                Ok(()) => {}
                Err(e)
                    if matches!(e.kind(), ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound) => {}
                Err(e) => return Err(file_io_error("清理导出工作目录", &dir, e)),
            }
        }
        Ok(removed)
    }
}

fn matches_export(
    storage: &crate::mobile_storage::MobileStorage,
    file: &LocalFile,
    tree: &str,
    doc: &DocumentSnapshot,
) -> BdlResult<bool> {
    if doc.size != file.stamp.size {
        return Ok(false);
    }
    let Some(hash) = storage.document_sha256(tree, &doc.document_uri)? else {
        return Ok(false);
    };
    Ok(hash == file_sha256(&file.path)?
        && storage.inspect_document(tree, &doc.document_uri)?.as_ref() == Some(doc))
}

fn file_sha256(path: &Path) -> BdlResult<String> {
    validate_ancestors(path)?;
    let mut file = fs::File::open(path)?;
    let mut hash = Context::new(&SHA256);
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
