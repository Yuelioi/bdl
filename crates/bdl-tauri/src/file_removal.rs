//! Exact, previewed file deletion. Queue records outlive their files, never the reverse.
mod export_cache;
mod records;
use crate::{mobile_storage::DocumentSnapshot, state::AppState};
use bdl_core::public_error::{ErrorCode, ErrorCondition};
use bdl_core::{
    BdlError, BdlResult,
    fetcher::{segment_path_for, state_path_for, state_temp_path_for},
    queue::{DownloadExportTarget, DownloadTask, TaskStatus},
};
pub(crate) use records::RemovalSelection;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

fn error(message: impl Into<String>) -> BdlError {
    BdlError::classified(ErrorCode::FileCleanupFailed, message)
}
fn removal_timeout() -> BdlError {
    error("任务仍在停止或导出，尚未清理任何文件。请稍后重试。")
}

fn lock_error() -> BdlError {
    error("文件清理状态锁不可用。")
}

fn file_io_error(operation: &str, path: &Path, cause: std::io::Error) -> BdlError {
    let code = if cause.kind() == ErrorKind::PermissionDenied {
        "file_access_denied"
    } else {
        "file_io_error"
    };
    #[cfg(windows)]
    let code = match cause.raw_os_error() {
        Some(32 | 33) => "file_in_use",
        Some(19) => "file_read_only",
        Some(21 | 53 | 67 | 1231) => "storage_unavailable",
        Some(112) => "disk_full",
        _ => code,
    };
    let condition = match code {
        "file_in_use" => ErrorCode::FileInUse,
        "file_read_only" => ErrorCode::FileReadOnly,
        "storage_unavailable" => ErrorCode::FileUnavailable,
        "disk_full" => ErrorCode::FileDiskFull,
        _ => ErrorCondition::from_io(&cause).code,
    };
    let detail = format!(
        "[stage=file_cleanup code={code}] {operation}失败：{}；os_error={}；{cause}",
        path.display(),
        cause
            .raw_os_error()
            .map_or_else(|| "none".to_owned(), |code| code.to_string())
    );
    BdlError::caused_by(condition, detail, cause)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
    identity: (u64, u64),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct LocalFile {
    path: PathBuf,
    stamp: FileStamp,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct DocumentFile {
    tree_uri: String,
    snapshot: DocumentSnapshot,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Plan {
    task_ids: Vec<String>,
    files: Vec<LocalFile>,
    documents: Vec<DocumentFile>,
    preserved: Vec<String>,
    roots: Vec<PathBuf>,
}
#[derive(Default)]
pub(crate) struct PreviewStore {
    entries: HashMap<String, (Instant, Plan)>,
}
#[derive(Serialize, Clone, Debug)]
pub struct RemovalPreview {
    pub token: String,
    pub task_ids: Vec<String>,
    pub files: Vec<String>,
    pub file_count: usize,
    pub total_bytes: u64,
    pub preserved: Vec<String>,
    pub roots: Vec<String>,
}
impl RemovalPreview {
    fn from_plan(token: String, plan: &Plan) -> Self {
        let files = plan
            .files
            .iter()
            .map(|f| f.path.to_string_lossy().into_owned())
            .chain(
                plan.documents
                    .iter()
                    .map(|f| f.snapshot.document_uri.clone()),
            )
            .collect::<Vec<_>>();
        Self {
            token,
            task_ids: plan.task_ids.clone(),
            file_count: files.len(),
            files,
            total_bytes: plan.files.iter().map(|f| f.stamp.size).sum::<u64>()
                + plan.documents.iter().map(|f| f.snapshot.size).sum::<u64>(),
            preserved: plan.preserved.clone(),
            roots: plan
                .roots
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        }
    }
}

fn absolute(path: &Path) -> BdlResult<PathBuf> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(error("拒绝清理包含上级目录的路径。"));
    }
    let path = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(path
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect())
}
fn key(path: &Path) -> BdlResult<String> {
    Ok(path_identity(absolute(path)?))
}

fn path_identity(path: PathBuf) -> String {
    let path = fs::canonicalize(&path).unwrap_or(path);
    let value = path.to_string_lossy().into_owned();
    #[cfg(windows)]
    let value = value.to_lowercase();
    value
}

fn is_link(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}
pub(crate) fn validate_ancestors(path: &Path) -> BdlResult<()> {
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if is_link(&metadata) => {
                // macOS installs these root-owned aliases itself. Temporary
                // paths commonly use /var, so rejecting them blocks ordinary
                // file cleanup. Only the exact platform alias is permitted.
                #[cfg(target_os = "macos")]
                {
                    use std::os::unix::fs::MetadataExt;
                    let expected = match ancestor.to_str() {
                        Some("/var") => Some(Path::new("/private/var")),
                        Some("/tmp") => Some(Path::new("/private/tmp")),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        let destination = fs::read_link(ancestor)?;
                        let destination = if destination.is_absolute() {
                            destination
                        } else {
                            Path::new("/").join(destination)
                        };
                        if metadata.uid() == 0 && destination == expected {
                            continue;
                        }
                    }
                }
                // Android's root-owned, platform-managed user-zero alias is part
                // of app_data_dir. Do not generalize this to user-created links.
                #[cfg(target_os = "android")]
                if ancestor == Path::new("/data/user/0")
                    && fs::read_link(ancestor)? == Path::new("/data/data")
                {
                    use std::os::unix::fs::MetadataExt;
                    if metadata.uid() == 0 {
                        continue;
                    }
                }
                return Err(BdlError::classified(
                    ErrorCode::FileUnsafePath,
                    format!("拒绝清理符号链接或目录联接：{}", ancestor.display()),
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound =>
            {
                #[cfg(windows)]
                if ancestor.parent().is_none() {
                    return Err(BdlError::classified(
                        ErrorCode::FileUnavailable,
                        format!(
                            "输出磁盘或共享目录不可访问，尚未清理文件：{}",
                            ancestor.display()
                        ),
                    ));
                }
            }
            Err(e) => return Err(file_io_error("读取路径信息", ancestor, e)),
        }
    }
    Ok(())
}
fn stamp(path: &Path) -> BdlResult<Option<FileStamp>> {
    validate_ancestors(path)?;
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(file_io_error("读取文件信息", path, e)),
    };
    if !metadata.is_file() {
        return Err(error(format!("只允许清理普通文件：{}", path.display())));
    }
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev(), metadata.ino())
    };
    #[cfg(windows)]
    let identity = {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_READ_ATTRIBUTES;
        // Preview needs identity/metadata, never permission to read media data.
        let file = fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .open(path)
            .map_err(|e| file_io_error("读取文件信息", path, e))?;
        windows_identity(&file)?
    };
    #[cfg(not(any(unix, windows)))]
    let identity = (0, 0);
    Ok(Some(FileStamp {
        size: metadata.len(),
        modified: metadata
            .modified()
            .map_err(|e| file_io_error("读取文件时间", path, e))?,
        identity,
    }))
}

#[derive(Debug, Default, Serialize)]
pub struct CleanupResult {
    pub removed_files: usize,
    pub removed_bytes: u64,
    pub unverified_exports: usize,
}

impl CleanupResult {
    fn remove(&mut self, file: &LocalFile) -> BdlResult<()> {
        if delete_file(file)? {
            self.removed_files += 1;
            self.removed_bytes += file.stamp.size;
        }
        Ok(())
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.removed_files += other.removed_files;
        self.removed_bytes += other.removed_bytes;
        self.unverified_exports += other.unverified_exports;
    }
}

/// Validate the entire cache tree before deleting anything. File deletion uses
/// the same identity and ancestor checks as task removal.
pub(crate) fn clear_cache_directory(root: &Path) -> BdlResult<CleanupResult> {
    let root = absolute(root)?;
    let (files, directories) = scan_cache_tree(&root)?;
    let mut removed = CleanupResult::default();
    for file in files {
        removed.remove(&file)?;
    }
    for directory in directories.into_iter().rev().filter(|path| path != &root) {
        validate_ancestors(&directory)?;
        fs::remove_dir(&directory).map_err(|e| file_io_error("清理缓存子目录", &directory, e))?;
    }
    Ok(removed)
}

fn scan_cache_tree(root: &Path) -> BdlResult<(Vec<LocalFile>, Vec<PathBuf>)> {
    validate_ancestors(root)?;
    match fs::symlink_metadata(root) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok((vec![], vec![])),
        Err(e) => return Err(file_io_error("读取缓存目录", root, e)),
        Ok(metadata) if !metadata.is_dir() => return Err(error("缓存入口不是目录。")),
        Ok(_) => {}
    }
    let mut pending = vec![(root.to_owned(), 0usize)];
    let mut directories = Vec::new();
    let mut files = Vec::new();
    while let Some((directory, depth)) = pending.pop() {
        validate_ancestors(&directory)?;
        if depth > 32 || directories.len() + files.len() > 100_000 {
            return Err(error("缓存目录过大或层级过深，尚未清理文件。"));
        }
        directories.push(directory.clone());
        for entry in fs::read_dir(&directory)? {
            let path = entry?.path();
            validate_ancestors(&path)?;
            if fs::symlink_metadata(&path)?.is_dir() {
                pending.push((path, depth + 1));
            } else if let Some(stamp) = stamp(&path)? {
                files.push(LocalFile { path, stamp });
            }
        }
    }
    Ok((files, directories))
}
#[cfg(windows)]
fn windows_identity(file: &fs::File) -> BdlResult<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((
        u64::from(info.dwVolumeSerialNumber),
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    ))
}
fn delete_file(file: &LocalFile) -> BdlResult<bool> {
    let Some(current) = stamp(&file.path)? else {
        return Ok(false);
    };
    if current != file.stamp {
        return Err(BdlError::classified(
            ErrorCode::FileChanged,
            format!("文件已变化，请重新确认：{}", file.path.display()),
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::{
            DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
            FileDispositionInfo, SetFileInformationByHandle,
        };
        let handle = fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&file.path)
            .map_err(|e| file_io_error("打开待删除文件", &file.path, e))?;
        let metadata = handle
            .metadata()
            .map_err(|e| file_io_error("读取文件信息", &file.path, e))?;
        if metadata.permissions().readonly() {
            return Err(BdlError::classified(
                ErrorCode::FileReadOnly,
                format!(
                    "[stage=file_cleanup code=file_read_only] 文件为只读，未删除：{}",
                    file.path.display()
                ),
            ));
        }
        if is_link(&metadata)
            || windows_identity(&handle)? != file.stamp.identity
            || metadata.len() != file.stamp.size
            || metadata.modified()? != file.stamp.modified
        {
            return Err(BdlError::classified(
                ErrorCode::FileChanged,
                "文件已变化，请重新确认。",
            ));
        }
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        if unsafe {
            SetFileInformationByHandle(
                handle.as_raw_handle(),
                FileDispositionInfo,
                &info as *const _ as _,
                std::mem::size_of_val(&info) as u32,
            )
        } == 0
        {
            return Err(file_io_error(
                "删除文件",
                &file.path,
                std::io::Error::last_os_error(),
            ));
        }
    }
    #[cfg(not(windows))]
    {
        fs::remove_file(&file.path).map_err(|e| file_io_error("删除文件", &file.path, e))?;
    }
    Ok(true)
}

pub(crate) fn temporary_paths(task: &DownloadTask) -> Vec<PathBuf> {
    task.file_parts().flat_map(part_temporary_paths).collect()
}

fn part_temporary_paths(task: &DownloadTask) -> Vec<PathBuf> {
    PartPaths::from_task(task).temporary
}

/// Only file names cross the queue lock during record cleanup. Keep unexpected
/// paths for validation and ownership checks, never as deletion candidates.
#[derive(Default)]
struct PartPaths {
    output: PathBuf,
    files: Vec<PathBuf>,
    temporary: Vec<PathBuf>,
    unexpected: Vec<PathBuf>,
}

impl PartPaths {
    fn from_task(task: &DownloadTask) -> Self {
        if task.media_selection.deferred.is_some() {
            return Self::default();
        }
        let mut paths = Self {
            output: task.output_path.clone(),
            files: task.part_file_paths(),
            ..Self::default()
        };
        for resource in &task.resources {
            let mut expected = resource.target_path.as_os_str().to_owned();
            expected.push(".bdlpart");
            if resource.temp_path.as_os_str() != expected {
                paths.unexpected.push(resource.temp_path.clone());
                continue;
            }
            paths.temporary.push(resource.temp_path.clone());
            paths.temporary.push(state_path_for(&resource.temp_path));
            paths
                .temporary
                .push(state_temp_path_for(&resource.temp_path));
            for index in 0..8 {
                paths
                    .temporary
                    .push(segment_path_for(&resource.temp_path, index));
            }
            paths
                .temporary
                .push(resource.target_path.with_extension("m4s.bdl-copy.tmp"));
        }
        for output in &paths.files {
            let extension = output.extension().and_then(|s| s.to_str()).unwrap_or("bin");
            paths
                .temporary
                .push(output.with_extension(format!("{extension}.bdl-copy.tmp")));
        }
        paths.temporary.sort_unstable();
        paths.temporary.dedup();
        paths
    }

    fn into_paths(self) -> impl Iterator<Item = PathBuf> {
        self.files
            .into_iter()
            .chain(self.temporary)
            .chain(self.unexpected)
    }

    fn validate(&self) -> BdlResult<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        let parent = self
            .output
            .parent()
            .ok_or_else(|| error("任务没有有效输出目录。"))?;
        let parent_key = key(parent)?;
        for path in self.files.iter().chain(&self.temporary) {
            let folder = path.parent().ok_or_else(|| error("文件没有有效目录。"))?;
            if folder != parent && fs::symlink_metadata(path).is_ok() && key(folder)? != parent_key
            {
                return Err(error(format!(
                    "文件不在任务输出目录中，拒绝自动清理：{}",
                    path.display()
                )));
            }
        }
        for path in &self.unexpected {
            if fs::symlink_metadata(path).is_ok() {
                return Err(error(
                    "任务的临时路径不是合法的下载临时文件，拒绝自动清理。",
                ));
            }
        }
        Ok(())
    }
}

fn task_documents(task: &DownloadTask) -> Vec<(String, String)> {
    let Some(DownloadExportTarget::DocumentTree {
        tree_uri,
        document_uri,
        ..
    }) = &task.export_target
    else {
        return Vec::new();
    };
    document_uri
        .iter()
        .chain(
            task.media_selection
                .artifacts
                .iter()
                .filter_map(|a| a.document_uri.as_ref()),
        )
        .map(|uri| (tree_uri.clone(), uri.clone()))
        .collect()
}
fn document_key(uri: &str) -> BdlResult<String> {
    let uri = url::Url::parse(uri).map_err(|_| error("导出文件 URI 无效。"))?;
    let parts = uri
        .path_segments()
        .ok_or_else(|| error("导出文件 URI 无效。"))?
        .collect::<Vec<_>>();
    let document = parts
        .windows(2)
        .find(|pair| pair[0] == "document")
        .ok_or_else(|| error("导出文件缺少文档标识。"))?[1];
    let document = percent_encoding::percent_decode_str(document)
        .decode_utf8()
        .map_err(|_| error("导出文档标识无效。"))?;
    Ok(format!(
        "{}:{document}",
        uri.host_str()
            .ok_or_else(|| error("导出文件缺少提供程序。"))?
    ))
}
fn validate_task_paths(task: &DownloadTask) -> BdlResult<()> {
    task.file_parts()
        .try_for_each(|part| PartPaths::from_task(part).validate())
}
fn protected_keys<'a>(
    tasks: impl IntoIterator<Item = &'a DownloadTask>,
) -> BdlResult<HashSet<String>> {
    tasks
        .into_iter()
        .flat_map(DownloadTask::file_parts)
        .flat_map(|task| PartPaths::from_task(task).into_paths())
        .map(|path| key(&path))
        .collect()
}
fn add_local(
    plan: &mut Plan,
    path: &Path,
    is_protected: impl FnOnce(&str) -> bool,
    seen: &mut HashSet<String>,
) -> BdlResult<()> {
    let path = absolute(path)?;
    let identity = key(&path)?;
    if !seen.insert(identity.clone()) {
        return Ok(());
    }
    if is_protected(&identity) {
        plan.preserved
            .push(format!("其他任务仍在使用：{}", path.display()));
        return Ok(());
    }
    if let Some(stamp) = stamp(&path)? {
        plan.files.push(LocalFile { path, stamp });
    }
    Ok(())
}

struct RemovalGuard<'a> {
    state: &'a AppState,
    ids: Vec<String>,
}
impl Drop for RemovalGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut ids) = self.state.queue.removals.lock() {
            for id in &self.ids {
                ids.remove(id);
            }
        }
        self.state.notify_queue_changed();
    }
}
struct FileCleanupGuard<'a>(&'a AppState);
impl Drop for FileCleanupGuard<'_> {
    fn drop(&mut self) {
        self.0
            .queue
            .cleanup_active
            .store(false, std::sync::atomic::Ordering::SeqCst);
        self.0.notify_queue_changed();
    }
}

impl AppState {
    pub(crate) fn invalidate_task_previews(&self, ids: &[String]) {
        // Removing a task ends its identity even if a later download reuses
        // the same ID and retained output. A poisoned store cannot issue tokens.
        if let Ok(mut store) = self.queue.previews.lock() {
            store
                .entries
                .retain(|_, (_, plan)| !plan.task_ids.iter().any(|id| ids.contains(id)));
        }
    }
    pub(crate) fn ensure_not_removing(&self, task_id: &str) -> BdlResult<()> {
        if self
            .queue
            .cleanup_active
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(BdlError::classified(
                ErrorCode::QueueCleanupInProgress,
                "正在清理文件，请稍后操作。",
            ));
        }
        if self
            .queue
            .removals
            .lock()
            .map_err(|_| lock_error())?
            .contains(task_id)
        {
            return Err(BdlError::classified(
                ErrorCode::QueueCleanupInProgress,
                "任务正在清理文件，请等待操作结束。",
            ));
        }
        Ok(())
    }
    fn removal_guard(&self, ids: &[String]) -> BdlResult<RemovalGuard<'_>> {
        let mut queue = self.queue.lock()?;
        self.claim_removals(&mut queue, ids)
    }

    fn claim_removals(
        &self,
        queue: &mut crate::queue_coordinator::TaskQueue,
        ids: &[String],
    ) -> BdlResult<RemovalGuard<'_>> {
        let mut removing = self.queue.removals.lock().map_err(|_| lock_error())?;
        if ids.iter().any(|id| removing.contains(id)) {
            return Err(BdlError::classified(
                ErrorCode::QueueCleanupInProgress,
                "任务正在清理，请勿重复操作。",
            ));
        }
        for id in ids {
            if queue.get_task(id).is_none() {
                return Err(BdlError::classified(
                    ErrorCode::QueueTaskMissing,
                    "任务不存在，请刷新列表。",
                ));
            }
        }
        let guard = RemovalGuard {
            state: self,
            ids: ids.to_vec(),
        };
        removing.extend(ids.iter().cloned());
        // Pause durably before signalling cancellation. A crash cannot restart
        // a partly deleted task automatically. Mux/export may finish; wait below.
        let changes = ids
            .iter()
            .filter_map(|id| queue.get_task(id))
            .filter(|task| {
                task.status.can_pause()
                    && (task.status != TaskStatus::Waiting
                        || task
                            .file_parts()
                            .any(|p| p.media_selection.deferred.is_none()))
            })
            .cloned()
            .map(|mut task| {
                task.status = TaskStatus::Paused;
                task.scheduled_at = None;
                task
            })
            .collect::<Vec<_>>();
        // Drop the lock before the guard can run on a persistence error.
        drop(removing);
        self.persist_task_batch(queue, &changes, false)?;
        for id in ids {
            self.cancel_running_task(id)?;
        }
        self.notify_queue_changed();
        Ok(guard)
    }
    async fn pending_removals(&self, ids: &[String]) -> BdlResult<HashSet<String>> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        let selected = ids.iter().collect::<HashSet<_>>();
        loop {
            let pending = self
                .queue
                .cancellations
                .lock()
                .map_err(|_| lock_error())?
                .keys()
                .filter(|id| selected.contains(*id))
                .cloned()
                .collect::<HashSet<_>>();
            if pending.is_empty() || tokio::time::Instant::now() >= deadline {
                return Ok(pending);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn wait_idle(&self, ids: &[String]) -> BdlResult<()> {
        if self.pending_removals(ids).await?.is_empty() {
            Ok(())
        } else {
            Err(removal_timeout())
        }
    }
    fn record_cleanup_failure(&self, stage: &str, ids: &[String], failure: BdlError) -> BdlError {
        let problem = failure.public_problem();
        let raw = failure.to_string();
        let code = bdl_core::diagnostics::classify_failure(&raw)
            .map_or("cleanup_failed", |rule| rule.code.as_str());
        let message = bdl_core::account::redact_diagnostic(&format!(
            "[stage={stage} code={code}] 文件清理失败：{raw}"
        ));
        tracing::warn!(stage, code, task_ids = ?ids, detail = %message, "File cleanup failed");
        for id in ids {
            // Keep the original failure even if recording it also fails.
            if let Err(error) = self.append_task_log(bdl_core::queue::QueueLogEntry {
                problem: Some(problem.clone()),
                task_id: id.clone(),
                level: bdl_core::queue::QueueLogLevel::Warning,
                message: message.clone(),
                created_at: chrono::Utc::now().to_rfc3339(),
            }) {
                tracing::warn!(detail = %bdl_core::account::redact_sensitive(&error.to_string()), "Failed to record cleanup failure");
            }
        }
        BdlError::Traced {
            trace_id: problem.trace_id,
            source: Box::new(failure),
        }
    }
    fn task_plan(&self, tasks: &[DownloadTask], ids: &[String]) -> BdlResult<Plan> {
        if ids.is_empty() || ids.len() > 1000 {
            return Err(error("请选择 1 至 1000 个任务。"));
        }
        let mut ids = ids.to_vec();
        ids.sort();
        ids.dedup();
        let others = tasks
            .iter()
            .filter(|t| ids.binary_search(&t.id).is_err())
            .collect::<Vec<_>>();
        let protected = protected_keys(others.iter().copied())?;
        let mut protected_documents = others
            .iter()
            .copied()
            .flat_map(DownloadTask::file_parts)
            .flat_map(task_documents)
            .map(|(_, uri)| document_key(&uri))
            .collect::<BdlResult<HashSet<_>>>()?;
        let authorities = tasks
            .iter()
            .filter(|t| ids.contains(&t.id))
            .flat_map(DownloadTask::file_parts)
            .flat_map(task_documents)
            .filter_map(|(_, uri)| {
                url::Url::parse(&uri)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
            })
            .collect::<HashSet<_>>();
        // A queued export has no receipt yet. Resolve its reserved names only
        // to protect existing documents, never to choose a deletion target.
        for task in others.iter().copied().flat_map(DownloadTask::file_parts) {
            let Some(DownloadExportTarget::DocumentTree {
                tree_uri,
                relative_path,
                ..
            }) = &task.export_target
            else {
                continue;
            };
            if !url::Url::parse(tree_uri)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .is_some_and(|a| authorities.contains(&a))
            {
                continue;
            }
            let mut seen_paths = HashSet::new();
            for path in task.part_file_paths() {
                let relative = if path == task.output_path {
                    relative_path.clone()
                } else {
                    bdl_core::queue::portable_relative_path(&bdl_core::queue::retarget_task_path(
                        &path,
                        &task.output_path,
                        &PathBuf::from(relative_path),
                    )?)?
                };
                if seen_paths.insert(relative.clone())
                    && let Some(document) = self
                        .mobile_storage()
                        .resolve_document(tree_uri, &relative)?
                {
                    protected_documents.insert(document_key(&document.document_uri)?);
                }
            }
        }
        let mut plan = Plan {
            task_ids: ids.clone(),
            files: vec![],
            documents: vec![],
            preserved: vec![],
            roots: vec![],
        };
        let mut seen = HashSet::new();
        let mut seen_documents = HashSet::new();
        let mut selected = Vec::with_capacity(ids.len());
        for id in &ids {
            selected.push(tasks.iter().find(|t| &t.id == id).ok_or_else(|| {
                BdlError::classified(ErrorCode::QueueTaskMissing, "任务不存在，请刷新列表。")
            })?);
        }
        for task in selected.into_iter().flat_map(DownloadTask::file_parts) {
            PartPaths::from_task(task).validate()?;
            // Only recorded file paths, never a folder or a glob based on title.
            for path in task.part_file_paths() {
                add_local(&mut plan, &path, |key| protected.contains(key), &mut seen)?;
            }
            for (tree_uri, uri) in task_documents(task) {
                let identity = document_key(&uri)?;
                if !seen_documents.insert(identity.clone()) {
                    continue;
                }
                let skipped = task.media_selection.preserved_document_uris.contains(&uri)
                    || matches!(
                        &task.export_target,
                        Some(DownloadExportTarget::DocumentTree {
                            duplicate_naming_strategy:
                                bdl_core::naming::DuplicateNamingStrategy::SkipExisting,
                            ..
                        })
                    ) && !task.media_selection.owned_document_uris.contains(&uri);
                if protected_documents.contains(&identity) || skipped {
                    plan.preserved
                        .push(format!("共享或跳过已有的导出文件：{uri}"));
                    continue;
                }
                if let Some(snapshot) = self.mobile_storage().inspect_document(&tree_uri, &uri)? {
                    plan.documents.push(DocumentFile { tree_uri, snapshot });
                }
            }
            if task.export_target.is_some() && task.media_selection.workflow.is_none() {
                plan.preserved
                    .push("旧任务未登记的 Android 导出附件需要在文件管理器中处理。".into());
            }
        }
        plan.files.sort_by(|a, b| a.path.cmp(&b.path));
        plan.documents
            .sort_by(|a, b| a.snapshot.document_uri.cmp(&b.snapshot.document_uri));
        plan.preserved.sort();
        plan.preserved.dedup();
        Ok(plan)
    }
    fn save_preview(&self, plan: Plan) -> BdlResult<RemovalPreview> {
        let mut store = self.queue.previews.lock().map_err(|_| lock_error())?;
        store
            .entries
            .retain(|_, (time, _)| time.elapsed() < Duration::from_secs(300));
        if store.entries.len() >= 16
            && let Some(oldest) = store
                .entries
                .iter()
                .min_by_key(|(_, (time, _))| *time)
                .map(|(key, _)| key.clone())
        {
            store.entries.remove(&oldest);
        }
        let token = uuid::Uuid::new_v4().to_string();
        let preview = RemovalPreview::from_plan(token.clone(), &plan);
        store.entries.insert(token, (Instant::now(), plan));
        Ok(preview)
    }
    fn consume_preview(&self, token: &str) -> BdlResult<Plan> {
        let (time, plan) = self
            .queue
            .previews
            .lock()
            .map_err(|_| lock_error())?
            .entries
            .remove(token)
            .ok_or_else(|| error("清理确认已失效，请重新查看文件列表。"))?;
        if time.elapsed() >= Duration::from_secs(300) {
            return Err(error("清理确认已过期，请重新确认。"));
        }
        Ok(plan)
    }
    pub(crate) fn preview_task_deletion(&self, ids: &[String]) -> BdlResult<RemovalPreview> {
        let queue = self.queue_snapshot()?;
        let result = self
            .task_plan(&queue, ids)
            .and_then(|plan| self.save_preview(plan));
        result.map_err(|error| self.record_cleanup_failure("delete_preview", ids, error))
    }
    pub(crate) async fn delete_task_files(&self, token: &str) -> BdlResult<Vec<String>> {
        let approved = self.consume_preview(token)?;
        let ids = approved.task_ids.clone();
        let result = self.delete_task_files_inner(approved).await;
        result.map_err(|error| self.record_cleanup_failure("delete_files", &ids, error))
    }
    async fn delete_task_files_inner(&self, approved: Plan) -> BdlResult<Vec<String>> {
        if approved.task_ids.is_empty() {
            return Err(error("确认类型不匹配。"));
        }
        let _guard = self.removal_guard(&approved.task_ids)?;
        self.wait_idle(&approved.task_ids).await?;
        // Reserve the deletion window under the enqueue lock, then release it.
        // NEVER hold a queue lock across an Android plugin call: the main
        // thread may be handling another command waiting for that lock.
        let queue = self.queue.lock()?;
        if self
            .queue
            .cleanup_active
            .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            return Err(error("已有文件清理操作，请稍后重试。"));
        }
        let _file_guard = FileCleanupGuard(self);
        let queue = {
            let snapshot = queue.to_vec();
            drop(queue);
            snapshot
        };
        let current = self.task_plan(&queue, &approved.task_ids)?;
        // Missing files are idempotent; new or replaced files need fresh consent.
        if current.files.iter().any(|f| !approved.files.contains(f))
            || current
                .documents
                .iter()
                .any(|f| !approved.documents.contains(f))
        {
            return Err(error(
                "停止任务期间文件已变化，尚未删除文件。请重新查看并确认。",
            ));
        }
        let protected =
            protected_keys(queue.iter().filter(|t| !approved.task_ids.contains(&t.id)))?;
        let mut temps = Plan::default();
        let mut seen = HashSet::new();
        for task in queue.iter().filter(|t| approved.task_ids.contains(&t.id)) {
            for path in temporary_paths(task) {
                add_local(&mut temps, &path, |key| protected.contains(key), &mut seen)?;
            }
        }
        for file in current.files.iter().chain(&temps.files) {
            delete_file(file)?;
        }
        for document in &current.documents {
            self.mobile_storage()
                .delete_document(&document.tree_uri, &document.snapshot)?;
        }
        let mut queue = self.queue.lock()?;
        self.persist_task_removals(&mut queue, &approved.task_ids)?;
        Ok(approved.task_ids)
    }
    fn temp_roots(&self, resources: Vec<PathBuf>) -> BdlResult<Vec<PathBuf>> {
        let mut roots = vec![
            self.data_dir().join("temp"),
            self.data_dir().join("downloads"),
        ];
        if let Some(path) = self.settings()?.download_dir {
            roots.push(PathBuf::from(path));
        }
        roots.extend(resources);
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        for root in roots {
            let root = absolute(&root)?;
            if root.parent().is_none() {
                return Err(error("不能扫描磁盘根目录，请先设置下载文件夹。"));
            }
            validate_ancestors(&root)?;
            if seen.insert(key(&root)?) {
                result.push(root);
            }
        }
        Ok(result)
    }
    pub(crate) fn preview_temp_cleanup(&self) -> BdlResult<RemovalPreview> {
        let queue = self.queue.lock()?;
        let resources = queue
            .iter()
            .flat_map(|task| &task.resources)
            .filter_map(|resource| resource.temp_path.parent().map(Path::to_path_buf))
            .collect();
        let protected = protected_keys(queue.iter())?;
        drop(queue);
        let roots = self.temp_roots(resources)?;
        let mut plan = Plan {
            task_ids: vec![],
            files: vec![],
            documents: vec![],
            preserved: vec![],
            roots: roots.clone(),
        };
        let mut seen = HashSet::new();
        let mut visited = HashSet::new();
        let mut count = 0;
        for root in roots {
            scan_temp(&root, 0, &mut count, &mut visited, &mut |path| {
                add_local(&mut plan, path, |key| protected.contains(key), &mut seen)
            })?;
        }
        self.save_preview(plan)
    }
    pub(crate) fn cleanup_temp_files(&self, token: &str) -> BdlResult<CleanupResult> {
        let plan = self.consume_preview(token)?;
        if !plan.task_ids.is_empty() {
            return Err(error("确认类型不匹配。"));
        }
        let queue = self.queue.lock()?;
        let protected = protected_keys(queue.iter())?;
        let candidates = plan
            .files
            .iter()
            .filter_map(|file| match key(&file.path) {
                Ok(k) if !protected.contains(&k) => Some(Ok(file)),
                Ok(_) => None,
                Err(e) => Some(Err(e)),
            })
            .collect::<BdlResult<Vec<_>>>()?;
        // Revalidate the entire preview before the first unlink.
        for file in &candidates {
            if let Some(current) = stamp(&file.path)?
                && current != file.stamp
            {
                return Err(error("临时文件已变化，请重新预览后清理。"));
            }
        }
        let mut removed = CleanupResult::default();
        for file in candidates {
            removed.remove(file)?;
        }
        Ok(removed)
    }
}

fn is_download_temp(name: &str) -> bool {
    if name.ends_with(".bdlpart") || name.ends_with(".bdl-copy.tmp") {
        return true;
    }
    let name = if name.ends_with(".state.tmp") {
        &name[..name.len() - 4]
    } else {
        name
    };
    let Some((base, suffix)) = name.rsplit_once('.') else {
        return false;
    };
    let valid_suffix = suffix == "state"
        || suffix
            .strip_prefix("seg")
            .is_some_and(|s| matches!(s, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7"));
    valid_suffix
        && (base.ends_with(".bdlpart")
            || base
                .strip_prefix(".bdl-")
                .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok()))
}
fn scan_temp(
    path: &Path,
    depth: usize,
    count: &mut usize,
    visited: &mut HashSet<String>,
    found: &mut impl FnMut(&Path) -> BdlResult<()>,
) -> BdlResult<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if is_link(&metadata) {
        return Ok(());
    }
    if metadata.is_file() {
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(is_download_temp)
        {
            found(path)?;
        }
        return Ok(());
    }
    if !metadata.is_dir() || !visited.insert(key(path)?) {
        return Ok(());
    }
    if depth > 32 {
        return Err(error("下载目录层级过深，请选择更具体的目录。"));
    }
    for entry in fs::read_dir(path)? {
        *count += 1;
        if *count > 100_000 {
            return Err(error("下载目录过大，请选择更具体的目录。"));
        }
        scan_temp(&entry?.path(), depth + 1, count, visited, found)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
