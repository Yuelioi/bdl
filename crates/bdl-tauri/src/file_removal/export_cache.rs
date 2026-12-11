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
    ) -> BdlResult<usize> {
        let root = work_root(self);
        let checked = if published.is_some() {
            None
        } else {
            let copies = {
                let queue = self.queue.lock().map_err(|_| lock_error())?;
                let Some(task) = queue.iter().find(|t| t.id == id) else {
                    return Ok(0);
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
                return Ok(0);
            }
            Some(checked)
        };
        let queue = self.queue.lock().map_err(|_| lock_error())?;
        let Some(task) = queue.iter().find(|t| t.id == id) else {
            return Ok(0);
        };
        let copies = recorded_copies(&root, task, published)?;
        if copies.is_empty() {
            return Ok(0);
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
        let mut removed = 0;
        for copy in copies {
            if checked
                .as_ref()
                .is_none_or(|c| c.get(&copy.local.path) == Some(&copy))
                && !protected.contains(&key(&copy.local.path)?)
            {
                removed += usize::from(delete_file(&copy.local)?);
            }
        }
        Ok(removed)
    }

    pub(crate) fn clean_export_cache(&self) -> BdlResult<usize> {
        let root = work_root(self);
        validate_ancestors(&root)?;
        let children = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(0),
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
        let mut removed = 0;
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
            if task.status == TaskStatus::Completed && task.export_target.is_some() {
                removed += self.clean_completed_export(&task.id, None)?;
            }
        }
        let Some(tree) = self.settings()?.document_tree_output else {
            return Ok(removed);
        };
        for batch in batches {
            removed += self.clean_orphan_export_batch(&batch, &tree.tree_uri)?;
        }
        Ok(removed)
    }

    fn clean_orphan_export_batch(&self, batch: &Path, tree: &str) -> BdlResult<usize> {
        let (files, dirs) = scan_cache_tree(batch)?;
        let storage = self.mobile_storage();
        let mut removed = 0;
        for file in files {
            let relative = portable_relative_path(
                file.path
                    .strip_prefix(batch)
                    .map_err(|_| error("文件超出导出工作目录。"))?,
            )?;
            let Some(doc) = storage.resolve_document(tree, &relative)? else {
                continue;
            };
            if matches_export(&storage, &file, tree, &doc)? {
                removed += usize::from(delete_file(&file)?);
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
