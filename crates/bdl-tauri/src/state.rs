use crate::queue_view::QueueTaskSnapshot;
use bdl_core::public_error::ErrorCode;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdl_core::account::{
    AccountLibraryFolderKind, AccountLibraryPage, AccountSummary, ImportedCookie,
    account_library_page, verify_cookie_session,
};
use bdl_core::error::IoResultExt;
use bdl_core::fetcher::{BandwidthLimiter, FetchCancelToken};
use bdl_core::ids::PartId;
use bdl_core::input::{ClassifiedInput, classify_input};
use bdl_core::model::{
    MediaKind, MediaStream, NormalizedPart, NormalizedSourceTree, SourceKind, StreamQuality,
};
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::queue::{
    DownloadResourceIntent, DownloadTask, DownloadTaskMediaSelection, DownloadTaskRefreshInput,
    DownloadTaskRefreshIntent, DuplicateTaskPolicy, PostDownload, QueueLogEntry, ResourceStatus,
    TaskStatus,
};
use bdl_core::resolver::bangumi::BangumiResolver;
use bdl_core::resolver::cheese::CheeseResolver;
use bdl_core::resolver::collection::{CollectionResolver, SeriesResolver};
use bdl_core::resolver::favorite::FavoriteResolver;
use bdl_core::resolver::paged::PageRequest;
use bdl_core::resolver::source::SourceResolver;
use bdl_core::resolver::uploader::UploaderResolver;
use bdl_core::resolver::video::VideoResolver;
use bdl_core::resolver::{ResolveOptions, Resolver};
use bdl_core::settings::{AppSettings, ProxyMode, validate_speed_limit};
use bdl_core::storage::{PreparationWrite, TaskStorage};
use bdl_core::{BdlError, BdlResult};
use chrono::{DateTime, Utc};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::download_resolution::DownloadResolution;
use crate::media_mux::MediaMuxBackend;
use crate::mobile_storage::MobileStorage;
#[cfg(test)]
use crate::parse_session::{PartHydrationRequest, find_part};
use crate::parse_session::{
    append_source_page, cheese_season_id, collection_ids, favorite_media_id, next_page_request,
    series_ids, uploader_mid,
};
#[cfg(test)]
use crate::parse_session::{
    hydrate_placeholder_part, merge_browsed_page, normalize_selected_part_ids,
    remap_selected_part_ids, should_continue_loading,
};
pub use crate::queue_coordinator::{
    DuplicateTaskEnqueueResult, DuplicateTaskMatch, StartupRecoverySnapshot,
};
use crate::queue_coordinator::{
    ManualRetry, RetryReservations, TaskQueue, clear_media_urls, ignores_status_transition,
    prepare_duplicate_copies, prepare_startup_recovery, reserve_queued_paths,
    reset_interrupted_resources, reset_task_for_retry, validate_restart,
};
use crate::secure_store::SecureStore;
use crate::task_execution::TaskExecutionBackend;

pub struct AppState {
    pub(crate) parse_pacer: crate::parse_pacing::ParsePacer,
    pub(crate) parse_control: crate::parse_control::ParseControl,
    resolver_client: Mutex<Option<CachedResolverClient>>,
    pub(crate) queue: Mutex<TaskQueue>,
    pub(crate) storage: Mutex<TaskStorage>,
    pub(crate) preparations: crate::preparation::PreparationRegistry,
    settings: Mutex<SettingsSnapshot>,
    global_limiter: Arc<BandwidthLimiter>,
    settings_path: PathBuf,
    data_dir: PathBuf,
    account: Mutex<AccountSnapshot>,
    account_cookie: Mutex<AccountCookieCache>,
    account_session_revision: AtomicU64,
    account_mutation: Mutex<()>,
    qr_generation: AtomicU64,
    qr_login: Mutex<Option<(String, u64, u64)>>,
    qr_request: Mutex<Option<String>>,
    queue_worker_active: AtomicBool,
    last_queue_start: Mutex<Option<Instant>>,
    queue_changed: Notify,
    queue_revision: AtomicU64,
    pub(crate) queue_cancellations: Mutex<HashMap<String, FetchCancelToken>>,
    pub(crate) removals: Mutex<HashSet<String>>,
    pub(crate) removal_previews: Mutex<crate::file_removal::PreviewStore>,
    pub(crate) file_cleanup_active: AtomicBool,
    startup_recovery: Mutex<StartupRecoverySnapshot>,
    secure_store: SecureStore,
    mobile_storage: MobileStorage,
    media_mux: MediaMuxBackend,
    task_execution: TaskExecutionBackend,
    _queue_owner: fs::File,
}

struct CachedResolverClient {
    account_revision: u64,
    proxy_mode: ProxyMode,
    proxy_url: Option<String>,
    client: Arc<bpi_rs::BpiClient>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AccountCookieCache {
    Unloaded,
    Loaded(Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreparedSelection {
    pub tree: NormalizedSourceTree,
    pub part_ids: Vec<PartId>,
    pub tree_updated: bool,
    pub(crate) prepared_for_enqueue: HashSet<PartId>,
}

pub(crate) struct QueueEdit<'a> {
    current: std::sync::MutexGuard<'a, TaskQueue>,
    next: Vec<DownloadTask>,
}

impl std::ops::Deref for QueueEdit<'_> {
    type Target = Vec<DownloadTask>;
    fn deref(&self) -> &Self::Target {
        &self.next
    }
}

impl std::ops::DerefMut for QueueEdit<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.next
    }
}

impl AppState {
    pub fn new(
        preferred_data_dir: impl Into<PathBuf>,
        default_download_dir: impl Into<PathBuf>,
    ) -> BdlResult<Self> {
        Self::new_inner(
            preferred_data_dir,
            default_download_dir,
            None,
            None,
            None,
            None,
        )
    }

    pub fn new_with_secure_store(
        preferred_data_dir: impl Into<PathBuf>,
        default_download_dir: impl Into<PathBuf>,
        secure_store: SecureStore,
    ) -> BdlResult<Self> {
        Self::new_inner(
            preferred_data_dir,
            default_download_dir,
            Some(secure_store),
            None,
            None,
            None,
        )
    }

    pub fn new_with_platform_backends(
        preferred_data_dir: impl Into<PathBuf>,
        default_download_dir: impl Into<PathBuf>,
        secure_store: SecureStore,
        mobile_storage: MobileStorage,
        media_mux: MediaMuxBackend,
        task_execution: TaskExecutionBackend,
    ) -> BdlResult<Self> {
        Self::new_inner(
            preferred_data_dir,
            default_download_dir,
            Some(secure_store),
            Some(mobile_storage),
            Some(media_mux),
            Some(task_execution),
        )
    }

    fn new_inner(
        preferred_data_dir: impl Into<PathBuf>,
        default_download_dir: impl Into<PathBuf>,
        secure_store: Option<SecureStore>,
        mobile_storage: Option<MobileStorage>,
        media_mux: Option<MediaMuxBackend>,
        task_execution: Option<TaskExecutionBackend>,
    ) -> BdlResult<Self> {
        let preferred_data_dir = preferred_data_dir.into();
        let legacy_data_dir = std::env::current_dir()?.join(".bdl");
        let default_data_dir = select_startup_data_dir(&preferred_data_dir, &legacy_data_dir);
        let settings_path = default_data_dir.join("settings.json");
        let mut settings = load_settings(&settings_path)?;
        if settings.download_dir.is_none() {
            settings.download_dir =
                Some(default_download_dir.into().to_string_lossy().into_owned());
        }
        let data_dir = settings
            .data_dir
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or(default_data_dir);
        let queue_owner = lock_queue_directory(&data_dir)?;
        let mut storage = TaskStorage::open(data_dir.join("tasks.sqlite"))?;
        let mut queue = storage.load_tasks()?;
        let startup_recovery = prepare_startup_recovery(&mut queue, settings.startup_auto_recovery);
        if !startup_recovery.task_ids.is_empty() {
            storage.replace_tasks(&queue)?;
        }
        let preparations = crate::preparation::PreparationRegistry::restore(&mut storage)?;
        let account = load_account_snapshot(&storage)?;
        let account_cookie = if account.logged_in {
            AccountCookieCache::Unloaded
        } else {
            AccountCookieCache::Loaded(None)
        };
        let secure_store = secure_store.unwrap_or_else(|| SecureStore::new(&data_dir));
        let mobile_storage = mobile_storage.unwrap_or_else(MobileStorage::unsupported);
        let media_mux = media_mux.unwrap_or_else(MediaMuxBackend::platform_default);
        let task_execution = task_execution.unwrap_or_else(TaskExecutionBackend::noop);

        Ok(Self {
            parse_pacer: Default::default(),
            parse_control: Default::default(),
            resolver_client: Default::default(),
            queue: Mutex::new(queue.into()),
            storage: Mutex::new(storage),
            preparations,
            global_limiter: Arc::new(BandwidthLimiter::new(
                settings.global_speed_limit_bytes_per_second,
            )),
            settings: Mutex::new(settings),
            settings_path,
            data_dir,
            account: Mutex::new(account),
            account_cookie: Mutex::new(account_cookie),
            account_session_revision: AtomicU64::new(0),
            account_mutation: Mutex::new(()),
            qr_generation: AtomicU64::new(0),
            qr_login: Mutex::new(None),
            qr_request: Mutex::new(None),
            queue_worker_active: AtomicBool::new(false),
            last_queue_start: Mutex::new(None),
            queue_changed: Notify::new(),
            queue_revision: AtomicU64::new(0),
            queue_cancellations: Mutex::new(HashMap::new()),
            removals: Default::default(),
            removal_previews: Default::default(),
            file_cleanup_active: AtomicBool::new(false),
            startup_recovery: Mutex::new(startup_recovery),
            secure_store,
            mobile_storage,
            media_mux,
            task_execution,
            _queue_owner: queue_owner,
        })
    }

    pub async fn parse_source(
        &self,
        input: &str,
        fetch_streams: bool,
    ) -> BdlResult<NormalizedSourceTree> {
        self.parse_source_with_options(input, fetch_streams, false)
            .await
    }

    async fn parse_source_with_options(
        &self,
        input: &str,
        fetch_streams: bool,
        expand_video_collection: bool,
    ) -> BdlResult<NormalizedSourceTree> {
        let classified = classify_input(input)?;
        let options = ResolveOptions { fetch_streams };
        let tree = self
            .parse_pacer
            .run_retry(
                None,
                crate::parse_pacing::CooldownBehavior::Report,
                || {
                    let classified = classified.clone();
                    async move {
                        // Short links have no source kind until their redirect is expanded.
                        // Dispatch the resolved identity so video collection expansion and
                        // paged sources behave exactly like their full URLs.
                        let classified = match classified {
                            ClassifiedInput::ShortUrl(url) => {
                                let (proxy_mode, proxy_url) = self.resolver_proxy()?;
                                SourceResolver::from_bpi_client(self.shared_resolver_client()?)
                                    .expand_short_url_with_proxy(
                                        &url,
                                        proxy_mode,
                                        proxy_url.as_deref(),
                                    )
                                    .await?
                            }
                            input => input,
                        };
                        let tree = match classified.source_kind() {
                            SourceKind::Video if expand_video_collection => {
                                let resolver = self.video_resolver()?;
                                if let Some(collection) =
                                    resolver.collection_hint(&classified).await?
                                {
                                    self.collection_resolver()?
                                        .resolve_video_collection(collection)
                                        .await?
                                } else {
                                    resolver.resolve(classified, options).await?
                                }
                            }
                            SourceKind::Video => {
                                self.video_resolver()?.resolve(classified, options).await?
                            }
                            SourceKind::Favorite => {
                                self.favorite_resolver()?
                                    .resolve(classified, options)
                                    .await?
                            }
                            SourceKind::Uploader => {
                                self.uploader_resolver()?
                                    .resolve(classified, options)
                                    .await?
                            }
                            SourceKind::Collection => {
                                self.collection_resolver()?
                                    .resolve(classified, options)
                                    .await?
                            }
                            SourceKind::Series => {
                                self.series_resolver()?.resolve(classified, options).await?
                            }
                            SourceKind::Bangumi => {
                                self.bangumi_resolver()?
                                    .resolve(classified, options)
                                    .await?
                            }
                            SourceKind::WatchLater => {
                                let account = self.account()?;
                                if !account.logged_in {
                                    return Err(BdlError::Account {
                                        message: "请先登录后读取稍后再看。".into(),
                                    });
                                }
                                let mut tree =
                                    bdl_core::resolver::watch_later::resolve_watch_later(
                                        self.shared_resolver_client()?.as_ref(),
                                    )
                                    .await?;
                                if self.account()?.mid != account.mid || !self.account()?.logged_in
                                {
                                    return Err(BdlError::Account {
                                        message: "账号已切换，请重新加载稍后再看。".into(),
                                    });
                                }
                                tree.source.id = bdl_core::ids::SourceId(format!(
                                    "watch_later:{}",
                                    uuid::Uuid::new_v4()
                                ));
                                tree
                            }
                            SourceKind::Cheese => {
                                self.cheese_resolver()?.resolve(classified, options).await?
                            }
                            _ => self.video_resolver()?.resolve(classified, options).await?,
                        };
                        Ok(tree)
                    }
                },
                |tree| tree.groups.iter().any(|group| group.page.is_some()),
                |_| {},
            )
            .await?;
        Ok(tree)
    }

    pub async fn parse_source_for_workspace(
        &self,
        input: &str,
        fetch_streams: bool,
        expand_video_collection: bool,
    ) -> BdlResult<NormalizedSourceTree> {
        self
            .parse_source_with_options(input, fetch_streams, expand_video_collection)
            .await
            .map_err(|error| error.with_context(format!(
                "[stage=parse_source] request_id={} input={} fetch_streams={fetch_streams} expand_video_collection={expand_video_collection}",
                uuid::Uuid::new_v4(), bdl_core::account::redact_sensitive(input)
            )))
    }

    pub fn enqueue_tasks_with_duplicate_policy(
        &self,
        tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        self.enqueue_tasks(tasks, policy, naming_strategy, |result| {
            self.persist_queue(&[], &result.inserted)
        })
    }

    pub(crate) fn enqueue_prepared_tasks(
        &self,
        tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
        job_id: &str,
        record: impl FnOnce(&DuplicateTaskEnqueueResult) -> BdlResult<PreparationWrite>,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        self.enqueue_tasks(tasks, policy, naming_strategy, |result| {
            let write = record(result)?;
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .append_prepared_tasks(&result.inserted, job_id, write)?;
            Ok(())
        })
    }

    fn enqueue_tasks(
        &self,
        mut tasks: Vec<DownloadTask>,
        policy: DuplicateTaskPolicy,
        naming_strategy: DuplicateNamingStrategy,
        persist: impl FnOnce(&DuplicateTaskEnqueueResult) -> BdlResult<()>,
    ) -> BdlResult<DuplicateTaskEnqueueResult> {
        let mut queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        if self.file_cleanup_active.load(Ordering::SeqCst) {
            return Err(BdlError::classified(
                ErrorCode::QueueCleanupInProgress,
                "正在清理文件，请稍后创建任务。",
            ));
        }
        let duplicates = queue.duplicates(&tasks);

        if policy == DuplicateTaskPolicy::Ask && !duplicates.is_empty() {
            let outcome = DuplicateTaskEnqueueResult {
                inserted: Vec::new(),
                duplicates,
                requires_confirmation: true,
                skipped_existing: 0,
            };
            persist(&outcome)?;
            return Ok(outcome);
        }

        match policy {
            DuplicateTaskPolicy::Skip => {
                let duplicate_ids = duplicates
                    .iter()
                    .map(|duplicate| duplicate.proposed_task_id.as_str())
                    .collect::<HashSet<_>>();
                tasks.retain(|task| !duplicate_ids.contains(task.id.as_str()));
            }
            DuplicateTaskPolicy::Create if !duplicates.is_empty() => {
                tasks = prepare_duplicate_copies(tasks, &queue)?;
            }
            DuplicateTaskPolicy::Ask | DuplicateTaskPolicy::Create => {}
        }

        let planned_count = tasks.len();
        // Deferred tasks reserve their output paths when they start.
        let tasks = if tasks
            .iter()
            .all(|task| task.media_selection.deferred.is_some())
        {
            tasks
        } else {
            let mut reservations = queue.clone();
            let removing = self
                .removals
                .lock()
                .map_err(|_| state_poisoned("removals"))?;
            for task in &mut reservations {
                if removing.contains(&task.id) {
                    task.status = TaskStatus::Cancelled;
                }
            }
            reserve_queued_paths(tasks, &reservations, naming_strategy)?
        };
        let skipped_existing = planned_count - tasks.len();
        let inserted = queue.new_tasks(tasks);
        let outcome = DuplicateTaskEnqueueResult {
            inserted,
            duplicates,
            requires_confirmation: false,
            skipped_existing,
        };
        // This transaction is append-only: no existing row or sort key changes.
        persist(&outcome)?;
        if !outcome.inserted.is_empty() {
            queue.append(outcome.inserted.iter().cloned());
            self.queue_revision.fetch_add(1, Ordering::Release);
        }
        Ok(outcome)
    }

    pub fn try_start_queue_worker(&self) -> bool {
        !self.queue_worker_active.swap(true, Ordering::SeqCst)
    }

    pub fn finish_queue_worker(&self) {
        self.queue_worker_active.store(false, Ordering::SeqCst);
    }

    pub fn notify_queue_changed(&self) {
        self.queue_changed.notify_one();
    }

    pub(crate) fn queue_revision(&self) -> u64 {
        self.queue_revision.load(Ordering::Acquire)
    }

    pub async fn wait_for_queue_change(&self) {
        self.queue_changed.notified().await;
    }

    pub(crate) fn queue_start_deadline(&self) -> BdlResult<Option<Instant>> {
        let interval = Duration::from_secs(self.settings()?.task_start_interval_seconds.into());
        self.last_queue_start
            .lock()
            .map(|started| started.map(|time| time + interval))
            .map_err(|_| state_poisoned("last_queue_start"))
    }

    pub fn take_next_startable_task(&self) -> BdlResult<Option<DownloadTask>> {
        let mut last_start = self
            .last_queue_start
            .lock()
            .map_err(|_| state_poisoned("last_queue_start"))?;
        let interval = Duration::from_secs(self.settings()?.task_start_interval_seconds.into());
        if last_start.is_some_and(|time| time + interval > Instant::now()) {
            return Ok(None);
        }
        let task = self.take_next_startable_task_at(Utc::now())?;
        if task.is_some() {
            *last_start = Some(Instant::now());
        }
        Ok(task)
    }

    pub fn take_next_startable_task_at(
        &self,
        now: DateTime<Utc>,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        if self.file_cleanup_active.load(Ordering::SeqCst) {
            return Ok(None);
        }
        // A paused attempt may still be unwinding after an immediate resume.
        let mut cancellations = self
            .queue_cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?;
        let removals = self
            .removals
            .lock()
            .map_err(|_| state_poisoned("removals"))?;
        let Some(current) = queue.iter_mut().find(|task| {
            task.can_start_at(now)
                && !cancellations.contains_key(&task.id)
                && !removals.contains(&task.id)
        }) else {
            return Ok(None);
        };
        let mut task = current.clone();
        task.status = if task.media_selection.deferred.is_some() {
            TaskStatus::Parsing
        } else {
            TaskStatus::Downloading
        };
        task.scheduled_at = None;
        let task = self.persist_task_update(current, task)?;
        cancellations.insert(task.id.clone(), FetchCancelToken::new());
        Ok(Some(task))
    }

    pub fn has_startable_task(&self) -> BdlResult<bool> {
        if self.file_cleanup_active.load(Ordering::SeqCst) {
            return Ok(false);
        }
        Ok(self
            .queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .iter()
            .any(|task| task.can_start_at(Utc::now())))
    }

    pub(crate) fn sync_download_activity(&self) -> BdlResult<bool> {
        // Serialize the native activity decision with queue writes. An old worker
        // must not switch off protection after a new batch has been enqueued.
        let queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let cancellations = self
            .queue_cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?;
        let active =
            !cancellations.is_empty() || queue.iter().any(|task| task.can_start_at(Utc::now()));
        self.task_execution().set_active(active)?;
        Ok(active)
    }

    pub fn next_scheduled_at(&self) -> BdlResult<Option<DateTime<Utc>>> {
        Ok(self.scheduled_wakeups()?.into_iter().next())
    }

    pub fn scheduled_wakeups(&self) -> BdlResult<Vec<DateTime<Utc>>> {
        self.scheduled_wakeups_at(Utc::now())
    }

    fn scheduled_wakeups_at(&self, now: DateTime<Utc>) -> BdlResult<Vec<DateTime<Utc>>> {
        let mut scheduled = self
            .queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .iter()
            .filter(|task| task.status == TaskStatus::Waiting)
            .filter_map(|task| task.scheduled_at)
            .filter(|scheduled_at| *scheduled_at > now)
            .collect::<Vec<_>>();
        scheduled.sort_unstable();
        scheduled.dedup();
        Ok(scheduled)
    }

    pub fn set_task_schedule(
        &self,
        task_id: &str,
        scheduled_at: Option<DateTime<Utc>>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue_edit()?;
        self.ensure_not_removing(task_id)?;
        let task = queue
            .iter_mut()
            .find(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    bdl_core::public_error::ErrorCode::QueueTaskMissing,
                    format!("任务 `{task_id}` 不存在。"),
                )
            })?;
        if !matches!(task.status, TaskStatus::Waiting | TaskStatus::Paused) {
            return Err(BdlError::classified(
                ErrorCode::QueueScheduleUnavailable,
                "只有排队中或已暂停的任务可以设置开始时间。",
            ));
        }

        task.status = TaskStatus::Waiting;
        task.scheduled_at = scheduled_at;
        reset_interrupted_resources(&mut task.resources);
        let updated = task.clone();
        self.persist_queue_edit(&mut queue)?;
        Ok(updated)
    }

    pub fn set_task_speed_limit(
        &self,
        task_id: &str,
        speed_limit_bytes_per_second: Option<u64>,
    ) -> BdlResult<DownloadTask> {
        validate_speed_limit(
            speed_limit_bytes_per_second,
            bdl_core::settings::SpeedLimitScope::Task,
        )?;
        let mut queue = self.queue_edit()?;
        let task = queue
            .iter_mut()
            .find(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    bdl_core::public_error::ErrorCode::QueueTaskMissing,
                    format!("任务 `{task_id}` 不存在。"),
                )
            })?;
        if !matches!(
            task.status,
            TaskStatus::Waiting | TaskStatus::Paused | TaskStatus::Failed
        ) {
            return Err(BdlError::classified(
                ErrorCode::QueuePauseBeforeLimit,
                "请先暂停任务，再修改单任务下载限速。",
            ));
        }

        task.speed_limit_bytes_per_second = speed_limit_bytes_per_second;
        let updated = task.clone();
        self.persist_queue_edit(&mut queue)?;
        self.notify_queue_changed();
        Ok(updated)
    }

    pub fn update_task_status(&self, task_id: &str, status: TaskStatus) -> BdlResult<DownloadTask> {
        let mut queue = self.queue_edit()?;
        if status.can_start() {
            self.ensure_not_removing(task_id)?;
        }
        let task_index = queue
            .iter()
            .position(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    bdl_core::public_error::ErrorCode::QueueTaskMissing,
                    format!("任务 `{task_id}` 不存在。"),
                )
            })?;

        let current = queue[task_index].status;
        if status.can_start() {
            validate_restart(current, false)?;
        }
        if ignores_status_transition(current, status) {
            return Ok(queue[task_index].clone());
        }

        queue[task_index].status = status;
        if status.can_start() {
            queue[task_index].scheduled_at = None;
            reset_interrupted_resources(&mut queue[task_index].resources);
        } else if status == TaskStatus::Paused || status.is_terminal() {
            queue[task_index].scheduled_at = None;
        }
        let task = queue[task_index].clone();
        self.persist_queue_edit(&mut queue)?;
        if matches!(status, TaskStatus::Paused | TaskStatus::Cancelled) {
            self.cancel_running_task(task_id)?;
        }
        self.notify_queue_changed();
        Ok(task)
    }

    pub fn register_task_cancel_token(&self, task_id: &str) -> BdlResult<FetchCancelToken> {
        Ok(self
            .queue_cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .entry(task_id.to_owned())
            .or_default()
            .clone())
    }

    pub(crate) fn bulk_update_tasks(
        &self,
        task_ids: &[String],
        status: TaskStatus,
        retry: Option<ManualRetry>,
    ) -> BdlResult<crate::queue_coordinator::QueueMutationResult> {
        let mut queue = self.queue_edit()?;
        let mut reservations = if let Some(mode) = retry {
            let removing = self
                .removals
                .lock()
                .map_err(|_| state_poisoned("removals"))?;
            Some((mode, RetryReservations::new(&queue, &removing)))
        } else {
            None
        };
        let indices: HashMap<_, _> = queue
            .iter()
            .enumerate()
            .map(|(index, task)| (task.id.clone(), index))
            .collect();
        let mut result = crate::queue_coordinator::QueueMutationResult::default();
        let mut seen = HashSet::new();
        for id in task_ids {
            if !seen.insert(id) {
                continue;
            }
            let Some(&index) = indices.get(id) else {
                result.failed.push((
                    id.clone(),
                    bdl_core::BdlError::classified(
                        bdl_core::public_error::ErrorCode::QueueTaskMissing,
                        format!("任务 `{id}` 不存在。"),
                    ),
                ));
                continue;
            };
            if (status.can_start() || retry.is_some())
                && let Err(error) = self.ensure_not_removing(id)
            {
                result.failed.push((id.clone(), error));
                continue;
            }
            let task = &mut queue[index];
            if (status.can_start() || retry.is_some())
                && let Err(error) = validate_restart(task.status, retry.is_some())
            {
                result.failed.push((id.clone(), error));
                continue;
            }
            if let Some((mode, paths)) = &mut reservations {
                if let Err(error) = paths.restart(task, *mode) {
                    result.failed.push((id.clone(), error));
                    continue;
                }
            } else {
                if ignores_status_transition(task.status, status) {
                    result.failed.push((
                        id.clone(),
                        bdl_core::BdlError::classified(
                            bdl_core::public_error::ErrorCode::QueueTransitionBlocked,
                            "任务已开始合并或已完成，无法暂停或取消。",
                        ),
                    ));
                    continue;
                }
                task.status = status;
                task.scheduled_at = None;
                if status.can_start() {
                    reset_interrupted_resources(&mut task.resources);
                }
            }
            result.updated.push(task.clone());
        }
        if retry.is_some() && !result.updated.is_empty() {
            self.persist_manual_retry(&mut queue, &result.updated)?;
        } else {
            self.persist_queue_edit(&mut queue)?;
        }
        if matches!(status, TaskStatus::Paused | TaskStatus::Cancelled)
            && !result.updated.is_empty()
        {
            let cancellations = self
                .queue_cancellations
                .lock()
                .map_err(|_| state_poisoned("queue_cancellations"))?;
            for token in result
                .updated
                .iter()
                .filter_map(|task| cancellations.get(&task.id))
            {
                token.cancel();
            }
        }
        self.notify_queue_changed();
        Ok(result)
    }

    pub fn cancel_running_task(&self, task_id: &str) -> BdlResult<bool> {
        let token = self
            .queue_cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .get(task_id)
            .cloned();
        if let Some(token) = token {
            token.cancel();
            return Ok(true);
        }

        Ok(false)
    }

    pub fn clear_task_cancel_token(&self, task_id: &str) -> BdlResult<()> {
        self.queue_cancellations
            .lock()
            .map_err(|_| state_poisoned("queue_cancellations"))?
            .remove(task_id);
        Ok(())
    }

    pub fn update_resource_status(
        &self,
        task_id: &str,
        resource_id: &str,
        status: ResourceStatus,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let current = queue.get_task_mut(task_id).ok_or_else(|| {
            BdlError::classified(
                bdl_core::public_error::ErrorCode::QueueTaskMissing,
                format!("任务 `{task_id}` 不存在。"),
            )
        })?;
        let mut task = current.clone();
        let resource = task
            .resources
            .iter_mut()
            .find(|resource| resource.id == resource_id)
            .ok_or_else(|| {
                BdlError::classified(
                    ErrorCode::MediaInputMissing,
                    format!("资源 `{resource_id}` 不存在。"),
                )
            })?;

        // Pause, cancel and immediate resume may race a fetch result. Resolve
        // the interrupted resource against the queue under this same lock.
        resource.status = match (current.status, status) {
            (TaskStatus::Waiting, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Pending
            }
            (TaskStatus::Paused, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Paused
            }
            (TaskStatus::Cancelled, ResourceStatus::Downloading | ResourceStatus::Failed) => {
                ResourceStatus::Cancelled
            }
            _ => status,
        };
        self.persist_task_update(current, task)
    }

    pub fn retry_task(&self, task_id: &str) -> BdlResult<DownloadTask> {
        self.retry_task_with_mode(task_id, ManualRetry::ReuseUrls)
    }

    pub(crate) fn retry_task_with_mode(
        &self,
        task_id: &str,
        mode: ManualRetry,
    ) -> BdlResult<DownloadTask> {
        let mut result =
            self.bulk_update_tasks(&[task_id.to_owned()], TaskStatus::Waiting, Some(mode))?;
        if let Some((_, error)) = result.failed.pop() {
            return Err(error);
        }
        result
            .updated
            .pop()
            .ok_or_else(|| BdlError::classified(ErrorCode::QueueTaskMissing, "任务不存在。"))
    }

    fn persist_manual_retry(
        &self,
        queue: &mut QueueEdit<'_>,
        retried: &[DownloadTask],
    ) -> BdlResult<()> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .apply_manual_retry(&queue.current, &queue.next, retried)?;
        self.install_queue_edit(queue);
        Ok(())
    }

    pub(crate) fn reserve_url_refresh(
        &self,
        task_id: &str,
        cancel: &FetchCancelToken,
        limit: u8,
    ) -> BdlResult<Option<u8>> {
        let queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        if cancel.is_cancelled()
            || !queue.iter().any(|task| {
                task.id == task_id
                    && task.status == TaskStatus::Downloading
                    && task.can_resolve_media_urls()
                    && task.resources.iter().any(|resource| {
                        resource.status == ResourceStatus::Failed
                            && matches!(
                                resource.intent,
                                DownloadResourceIntent::Video | DownloadResourceIntent::Audio
                            )
                    })
            })
        {
            return Ok(None);
        }
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .reserve_url_refresh(task_id, limit)
    }

    pub(crate) fn finish_task_attempt(
        &self,
        task_id: &str,
        next: TaskStatus,
        cancel_token: &FetchCancelToken,
        failure: Option<&QueueLogEntry>,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue_edit()?;
        let Some(task) = queue.iter_mut().find(|task| task.id == task_id) else {
            return Ok(None);
        };
        // Check and transition under the same lock as pause/cancel. A late
        // completion must also leave an explicitly resumed/scheduled task alone.
        let can_finish = match (task.status, next) {
            (TaskStatus::Downloading, TaskStatus::Waiting | TaskStatus::Failed)
            | (TaskStatus::Parsing | TaskStatus::MuxQueued, TaskStatus::Failed) => {
                !cancel_token.is_cancelled()
            }
            (TaskStatus::Muxing, TaskStatus::Failed) => true,
            _ => false,
        };
        if !can_finish {
            return Ok(None);
        }
        if next == TaskStatus::Waiting {
            reset_task_for_retry(task);
        } else {
            task.status = next;
        }
        let updated = task.clone();
        if let Some(failure) = failure {
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .apply_queue_failure(&queue.current, &queue.next, failure)?;
            self.install_queue_edit(&mut queue);
        } else {
            self.persist_queue_edit(&mut queue)?;
        }
        Ok(Some(updated))
    }

    pub(crate) async fn refresh_task_media_urls(
        &self,
        task_id: &str,
        cooldown: crate::parse_pacing::CooldownBehavior,
    ) -> BdlResult<DownloadTask> {
        let task = self.task_snapshot(task_id)?;
        let account_revision = self.account_revision();
        let needs_audio = task.resources.iter().any(|resource| {
            resource.intent == DownloadResourceIntent::Audio
                && resource.status != ResourceStatus::Completed
        });
        if needs_audio && task.media_selection.audio_codec.is_none() {
            return Err(BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                "此旧任务未记录音频编码，无法刷新下载地址，请重新创建任务。",
            ));
        }
        let refresh_ids = task_media_refresh_ids(&task)?;
        let refreshed = self
            .resolve_media_input_with_streams(refresh_ids.input, Some(refresh_ids.cid), cooldown)
            .await?;
        let part = find_part_by_cid(&refreshed, refresh_ids.cid).ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueSelectionChanged,
                format!(
                    "刷新下载地址失败：视频解析结果缺少 CID `{}`。",
                    refresh_ids.cid
                ),
            )
        })?;
        let needs_video = task.resources.iter().any(|resource| {
            resource.intent == DownloadResourceIntent::Video
                && resource.status != ResourceStatus::Completed
        });
        let video = if needs_video {
            Some(
                select_task_stream(
                    part,
                    MediaKind::Video,
                    &task.media_selection.video_quality,
                    Some(&task.media_selection.video_codec),
                    task.media_selection.video_bandwidth,
                )
                .ok_or_else(|| {
                    BdlError::classified(
                        ErrorCode::DownloadNoTracks,
                        format!("刷新下载地址失败：`{}` 缺少视频流。", part.title),
                    )
                })?,
            )
        } else {
            None
        };
        let audio = if needs_audio {
            Some(
                select_task_stream(
                    part,
                    MediaKind::Audio,
                    &task.media_selection.audio_quality,
                    task.media_selection.audio_codec.as_deref(),
                    task.media_selection.audio_bandwidth,
                )
                .ok_or_else(|| {
                    BdlError::classified(
                        ErrorCode::DownloadNoTracks,
                        format!("刷新下载地址失败：`{}` 缺少音频流。", part.title),
                    )
                })?,
            )
        } else {
            None
        };

        self.check_account_revision(account_revision)?;
        self.replace_task_media_urls(&task, video, audio)
    }

    pub fn task_status(&self, task_id: &str) -> BdlResult<TaskStatus> {
        self.queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .get_task(task_id)
            .map(|task| task.status)
            .ok_or_else(|| {
                BdlError::classified(
                    bdl_core::public_error::ErrorCode::QueueTaskMissing,
                    format!("任务 `{task_id}` 不存在。"),
                )
            })
    }

    pub fn remove_task(&self, task_id: &str) -> BdlResult<bool> {
        self.remove_idle_task(task_id)
    }

    pub fn queue_overviews(&self) -> BdlResult<Vec<crate::queue_view::TaskOverview>> {
        let queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        Ok(queue
            .iter()
            .map(crate::queue_view::TaskOverview::from)
            .collect())
    }

    pub fn queue_snapshot(&self) -> BdlResult<Vec<DownloadTask>> {
        Ok(self
            .queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .clone())
    }

    pub fn queue_snapshot_with_completion(&self) -> BdlResult<Vec<QueueTaskSnapshot>> {
        let tasks = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let mut times: HashMap<_, _> = self
            .storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .completed_queue_times()?;
        Ok(tasks
            .iter()
            .map(|task| {
                let completed_at = if task.status == TaskStatus::Completed {
                    times.remove(&task.id)
                } else {
                    None
                };
                let mut view = QueueTaskSnapshot::from(task);
                view.completed_at = completed_at;
                view
            })
            .collect())
    }

    pub fn task_snapshot(&self, task_id: &str) -> BdlResult<DownloadTask> {
        self.queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .get_task(task_id)
            .cloned()
            .ok_or_else(|| {
                BdlError::classified(
                    bdl_core::public_error::ErrorCode::QueueTaskMissing,
                    format!("任务 `{task_id}` 不存在。"),
                )
            })
    }

    pub(crate) fn completed_task_snapshots(
        &self,
        ids: &HashSet<String>,
    ) -> BdlResult<Vec<DownloadTask>> {
        Ok(self
            .queue
            .lock()
            .map_err(|_| state_poisoned("queue"))?
            .iter()
            .filter(|task| task.status == TaskStatus::Completed && ids.contains(&task.id))
            .cloned()
            .collect())
    }

    pub(crate) fn commit_queued_download(
        &self,
        queued: &DownloadTask,
        planned: Option<DownloadTask>,
        strategy: DuplicateNamingStrategy,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue_edit()?;
        let Some(index) = queue.iter().position(|task| task.id == queued.id) else {
            return Ok(None);
        };
        let current = &queue[index];
        if token.is_cancelled()
            || current.status != TaskStatus::Parsing
            || current.media_selection.deferred != queued.media_selection.deferred
        {
            return Ok(None);
        }
        if self.file_cleanup_active.load(Ordering::SeqCst) {
            queue[index].status = TaskStatus::Waiting;
            let task = queue[index].clone();
            self.persist_queue_edit(&mut queue)?;
            self.notify_queue_changed();
            return Ok(Some(task));
        }
        if let Some(mut planned) = planned {
            let mut others = queue
                .iter()
                .filter(|task| {
                    task.id != queued.id
                        && (task.media_selection.deferred.is_none()
                            || task
                                .media_selection
                                .post
                                .as_ref()
                                .is_some_and(|post| !post.finished.is_empty()))
                })
                .cloned()
                .collect::<Vec<_>>();
            if let Some(post) = &current.media_selection.post {
                others.extend(post.finished.iter().cloned().map(|mut part| {
                    part.status = TaskStatus::Downloading;
                    part
                }));
                let prefix = format!("{}:p:{}", queued.id, post.total - post.pending.len());
                planned = planned.with_task_id(queued.id.clone(), &prefix)?;
                planned.title.clone_from(&current.title);
                if queued.id != queued.logical_id() {
                    let mut reserved = others.iter().flat_map(DownloadTask::file_paths).collect();
                    let path = bdl_core::naming::unique_path_with_stem_limit(
                        planned.output_path.clone(),
                        &mut reserved,
                        planned.file_stem_byte_limit()?,
                    );
                    planned = planned.with_output_path(path)?;
                }
            } else if planned.id != queued.id {
                let copy_index = queued
                    .id
                    .strip_prefix(&planned.id)
                    .and_then(|suffix| suffix.strip_prefix(":copy:"))
                    .and_then(|index| index.parse().ok())
                    .ok_or_else(|| {
                        BdlError::classified(
                            ErrorCode::QueueSelectionChanged,
                            "下载任务标识已改变。",
                        )
                    })?;
                let mut reserved = others.iter().flat_map(DownloadTask::file_paths).collect();
                let path = bdl_core::naming::unique_path_with_stem_limit(
                    planned.output_path.clone(),
                    &mut reserved,
                    planned.file_stem_byte_limit()?,
                );
                planned = planned.into_duplicate_copy(copy_index, path)?;
            }
            planned.status = TaskStatus::Downloading;
            planned.speed_limit_bytes_per_second = current.speed_limit_bytes_per_second;
            if let Some(mut task) = reserve_queued_paths(vec![planned], &others, strategy)?.pop() {
                task.media_selection
                    .post
                    .clone_from(&current.media_selection.post);
                queue[index] = task;
            } else {
                advance_post(&mut queue[index], false);
            }
        } else {
            advance_post(&mut queue[index], false);
        }
        let task = queue[index].clone();
        self.persist_download_result(&mut queue, &task)?;
        Ok(Some(task))
    }

    pub(crate) fn stage_post_parts(
        &self,
        queued: &DownloadTask,
        parts: Vec<bdl_core::planner::DeferredDownload>,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue_edit()?;
        let Some(task) = queue.iter_mut().find(|task| task.id == queued.id) else {
            return Ok(None);
        };
        if token.is_cancelled()
            || task.status != TaskStatus::Parsing
            || task.media_selection.deferred != queued.media_selection.deferred
        {
            return Ok(None);
        }
        let total = parts.len();
        let mut pending = std::collections::VecDeque::from(parts);
        let first = pending.pop_front().ok_or_else(|| {
            BdlError::classified(ErrorCode::DownloadNoTracks, "该投稿没有可下载的视频。")
        })?;
        task.media_selection.deferred = Some(Box::new(first));
        task.media_selection.post = Some(Box::new(PostDownload {
            pending,
            replay: Default::default(),
            finished: Vec::new(),
            total,
        }));
        let task = task.clone();
        self.persist_queue_edit(&mut queue)?;
        Ok(Some(task))
    }

    pub(crate) fn complete_download_part(
        &self,
        task_id: &str,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue_edit()?;
        let Some(task) = queue.iter_mut().find(|task| task.id == task_id) else {
            return Ok(None);
        };
        if task.status != TaskStatus::Muxing
            && (task.status != TaskStatus::Downloading || token.is_cancelled())
        {
            return Ok(None);
        }
        advance_post(task, true);
        let task = task.clone();
        self.persist_download_result(&mut queue, &task)?;
        Ok(Some(task))
    }

    pub(crate) fn transition_post_processing(
        &self,
        task_id: &str,
        expected: TaskStatus,
        next: TaskStatus,
        token: &FetchCancelToken,
    ) -> BdlResult<Option<DownloadTask>> {
        let mut queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let Some(current) = queue.get_task_mut(task_id) else {
            return Ok(None);
        };
        if current.status != expected || token.is_cancelled() {
            return Ok(None);
        }
        let mut task = current.clone();
        task.status = next;
        self.persist_task_update(current, task).map(Some)
    }

    fn replace_task_media_urls(
        &self,
        expected: &DownloadTask,
        video: Option<&MediaStream>,
        audio: Option<&MediaStream>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let current = queue
            .get_task_mut(&expected.id)
            .ok_or_else(|| BdlError::classified(ErrorCode::QueueTaskMissing, "任务不存在。"))?;
        // A response belongs to the attempt and part it was requested for.
        if current != expected {
            return Err(BdlError::classified(
                ErrorCode::QueueTransitionBlocked,
                "任务已变化，已停止刷新下载地址。",
            ));
        }
        let mut task = current.clone();
        for resource in &mut task.resources {
            let stream = match resource.intent {
                DownloadResourceIntent::Video => video,
                DownloadResourceIntent::Audio => audio,
                DownloadResourceIntent::Cover
                | DownloadResourceIntent::Subtitle
                | DownloadResourceIntent::Danmaku
                | DownloadResourceIntent::Nfo => None,
            };

            if let Some(stream) = stream {
                resource.current_urls.clone_from(&stream.urls);
                resource.headers.clone_from(&stream.headers);
            }
        }

        if let Some(audio) = audio {
            task.media_selection.audio_bandwidth = audio.bandwidth;
        }
        self.persist_task_update(current, task)
    }

    pub fn append_task_log(&self, mut entry: QueueLogEntry) -> BdlResult<QueueLogEntry> {
        entry.message = bdl_core::account::redact_diagnostic(&entry.message);
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .append_task_log(&entry)?;
        Ok(entry)
    }

    pub fn append_operation_error(
        &self,
        problem: Option<&bdl_core::public_error::PublicError>,
        command: &str,
        code: &str,
        message: &str,
        detail: Option<&str>,
        environment: &serde_json::Value,
    ) -> BdlResult<i64> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .append_operation_error(problem, command, code, message, detail, environment)
    }

    pub fn operation_errors(
        &self,
        limit: usize,
    ) -> BdlResult<Vec<bdl_core::storage::OperationErrorRecord>> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .operation_errors(limit)
    }

    pub fn task_logs(&self, task_id: &str, limit: usize) -> BdlResult<Vec<QueueLogEntry>> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .load_task_logs(task_id, limit)
    }

    pub fn task_log_usage(&self) -> BdlResult<(u64, u64, u64)> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .task_log_usage()
    }

    pub fn clear_finished_task_logs(&self) -> BdlResult<bdl_core::storage::TaskLogCleanup> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .clear_finished_task_logs()
    }

    pub fn settings(&self) -> BdlResult<SettingsSnapshot> {
        Ok(self
            .settings
            .lock()
            .map_err(|_| state_poisoned("settings"))?
            .clone())
    }

    pub(crate) fn global_limiter(&self) -> Arc<BandwidthLimiter> {
        self.global_limiter.clone()
    }

    pub fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    pub fn mobile_storage(&self) -> MobileStorage {
        self.mobile_storage.clone()
    }

    pub fn media_mux(&self) -> MediaMuxBackend {
        self.media_mux.clone()
    }

    pub fn task_execution(&self) -> TaskExecutionBackend {
        self.task_execution.clone()
    }

    pub fn update_task_export_target(
        &self,
        task_id: &str,
        export_target: Option<bdl_core::queue::DownloadExportTarget>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue_edit()?;
        let task = queue
            .iter_mut()
            .find(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    ErrorCode::QueueTaskMissing,
                    format!("未找到任务 {task_id}。"),
                )
            })?;
        task.export_target = export_target;
        let updated = task.clone();
        self.persist_queue_edit(&mut queue)?;
        Ok(updated)
    }

    pub fn update_task_file_exports(
        &self,
        task_id: &str,
        export_target: Option<bdl_core::queue::DownloadExportTarget>,
        artifacts: Vec<bdl_core::workflow::DownloadArtifact>,
        owned_document_uris: Vec<String>,
        preserved_document_uris: Vec<String>,
    ) -> BdlResult<DownloadTask> {
        let mut queue = self.queue_edit()?;
        let task = queue
            .iter_mut()
            .find(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    ErrorCode::QueueTaskMissing,
                    format!("未找到任务 {task_id}。"),
                )
            })?;
        task.export_target = export_target;
        task.media_selection.artifacts = artifacts;
        task.media_selection.owned_document_uris = owned_document_uris;
        task.media_selection.preserved_document_uris = preserved_document_uris;
        let updated = task.clone();
        self.persist_queue_edit(&mut queue)?;
        Ok(updated)
    }

    pub fn startup_recovery(&self) -> BdlResult<StartupRecoverySnapshot> {
        Ok(self
            .startup_recovery
            .lock()
            .map_err(|_| state_poisoned("startup_recovery"))?
            .clone())
    }

    pub fn verify_task_outputs(&self, task_id: &str) -> BdlResult<DownloadTask> {
        let mut queue = self.queue_edit()?;
        let task = queue
            .iter_mut()
            .find(|task| task.id == task_id)
            .ok_or_else(|| {
                BdlError::classified(
                    ErrorCode::QueueTaskMissing,
                    format!("未找到任务 {task_id}。"),
                )
            })?;
        task.media_selection.outputs_verified = true;
        let updated = task.clone();
        self.persist_queue_edit(&mut queue)?;
        Ok(updated)
    }

    pub fn clear_startup_recovery(&self) -> BdlResult<StartupRecoverySnapshot> {
        let mut startup_recovery = self
            .startup_recovery
            .lock()
            .map_err(|_| state_poisoned("startup_recovery"))?;
        startup_recovery.task_ids.clear();
        Ok(startup_recovery.clone())
    }

    pub fn edit_settings(
        &self,
        edit: impl FnOnce(&mut SettingsSnapshot) -> BdlResult<()>,
    ) -> BdlResult<SettingsSnapshot> {
        let mut current = self
            .settings
            .lock()
            .map_err(|_| state_poisoned("settings"))?;
        let mut settings = current.clone();
        edit(&mut settings)?;
        let settings = settings.normalized();
        settings.validate()?;
        save_settings(&self.settings_path, &settings)?;
        self.global_limiter
            .set_limit(settings.global_speed_limit_bytes_per_second);
        *current = settings.clone();
        self.notify_queue_changed();
        Ok(settings)
    }

    pub fn account(&self) -> BdlResult<AccountSnapshot> {
        Ok(self
            .account
            .lock()
            .map_err(|_| state_poisoned("account"))?
            .clone())
    }

    pub fn import_cookie(&self, raw_cookie: &str) -> BdlResult<AccountSnapshot> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        self.import_cookie_locked(raw_cookie)
    }

    fn import_cookie_locked(&self, raw_cookie: &str) -> BdlResult<AccountSnapshot> {
        let imported_cookie = ImportedCookie::parse(raw_cookie)?;
        let _resolver = VideoResolver::from_cookie(imported_cookie.as_header())?;
        let account = AccountSummary::from_imported_cookie(&imported_cookie);

        let previous_cookie = self.secure_store.load_cookie()?;
        self.secure_store.save_cookie(imported_cookie.as_header())?;
        let persisted = self
            .storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .save_account_summary(&account);
        if let Err(error) = persisted {
            self.restore_account_cookie(previous_cookie.as_deref(), &error)?;
            return Err(error);
        }
        *self
            .account_cookie
            .lock()
            .map_err(|_| state_poisoned("account_cookie"))? =
            AccountCookieCache::Loaded(Some(imported_cookie.as_header().to_owned()));
        *self.account.lock().map_err(|_| state_poisoned("account"))? = account.clone();
        self.account_session_revision.fetch_add(1, Ordering::SeqCst);
        self.cancel_account_preparations();
        self.cancel_qr_login_locked()?;

        Ok(account)
    }

    pub fn logout(&self) -> BdlResult<AccountSnapshot> {
        self.clear_account_state()
    }

    pub async fn verify_account(&self) -> BdlResult<AccountSnapshot> {
        let (revision, raw_cookie) = {
            let _guard = self
                .account_mutation
                .lock()
                .map_err(|_| state_poisoned("account_mutation"))?;
            (
                self.account_session_revision.load(Ordering::SeqCst),
                self.account_cookie()?,
            )
        };
        let Some(raw_cookie) = raw_cookie else {
            let _guard = self
                .account_mutation
                .lock()
                .map_err(|_| state_poisoned("account_mutation"))?;
            if revision != self.account_session_revision.load(Ordering::SeqCst) {
                return Err(account_session_changed());
            }
            if self.account()?.logged_in {
                return self.clear_account_state_locked();
            }
            return self.account();
        };

        let account = verify_cookie_session(&raw_cookie).await?;
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        if revision != self.account_session_revision.load(Ordering::SeqCst) {
            return Err(account_session_changed());
        }
        if account.logged_in {
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .save_account_summary(&account)?;
            *self.account.lock().map_err(|_| state_poisoned("account"))? = account.clone();
            return Ok(account);
        }

        self.clear_account_state_locked()
    }

    pub async fn playback_history(
        &self,
        cursor: Option<bdl_core::account::PlaybackCursor>,
    ) -> BdlResult<bdl_core::account::PlaybackHistoryPage> {
        let revision = self.account_session_revision.load(Ordering::SeqCst);
        let cookie = self.account_cookie()?.ok_or_else(|| BdlError::Account {
            message: "请先登录，再查看播放历史。".into(),
        })?;
        let page = bdl_core::account::playback_history_page(&cookie, cursor).await?;
        if revision != self.account_session_revision.load(Ordering::SeqCst) {
            return Err(account_session_changed());
        }
        Ok(page)
    }

    pub async fn account_library(
        &self,
        kind: AccountLibraryFolderKind,
        page: u32,
        page_size: u32,
    ) -> BdlResult<AccountLibraryPage> {
        if page == 0 || !(1..=50).contains(&page_size) {
            return Err(BdlError::Account {
                message: "收藏分页参数无效。".to_owned(),
            });
        }
        let revision = self.account_session_revision.load(Ordering::SeqCst);
        let cookie = self.account_cookie()?.ok_or_else(|| BdlError::Account {
            message: "请先登录，再浏览账号内容。".to_owned(),
        })?;
        let mid = ImportedCookie::parse(cookie.clone())?
            .dede_user_id()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| BdlError::Account {
                message: "账号信息尚未验证，请刷新登录状态后重试。".to_owned(),
            })?;
        if revision != self.account_session_revision.load(Ordering::SeqCst) {
            return Err(account_session_changed());
        }

        let result = account_library_page(&cookie, mid, kind, page, page_size).await?;
        if revision != self.account_session_revision.load(Ordering::SeqCst) {
            return Err(account_session_changed());
        }
        Ok(result)
    }

    fn clear_account_state(&self) -> BdlResult<AccountSnapshot> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        self.clear_account_state_locked()
    }

    fn clear_account_state_locked(&self) -> BdlResult<AccountSnapshot> {
        let previous_cookie = self.secure_store.load_cookie()?;
        self.secure_store.clear_cookie()?;
        let persisted = self
            .storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .clear_account_summary();
        if let Err(error) = persisted {
            self.restore_account_cookie(previous_cookie.as_deref(), &error)?;
            return Err(error);
        }
        *self
            .account_cookie
            .lock()
            .map_err(|_| state_poisoned("account_cookie"))? = AccountCookieCache::Loaded(None);
        *self.account.lock().map_err(|_| state_poisoned("account"))? = AccountSnapshot::default();
        self.account_session_revision.fetch_add(1, Ordering::SeqCst);
        self.cancel_account_preparations();
        self.cancel_qr_login_locked()?;

        self.account()
    }

    fn restore_account_cookie(&self, cookie: Option<&str>, cause: &BdlError) -> BdlResult<()> {
        let result = match cookie {
            Some(cookie) => self.secure_store.save_cookie(cookie),
            None => self.secure_store.clear_cookie(),
        };
        result.map_err(|rollback| BdlError::Account {
            message: format!("账号保存失败：{cause}；凭据回滚失败：{rollback}。请重新登录。"),
        })
    }

    pub fn begin_qr_login(&self, request_id: &str) -> BdlResult<u64> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        let generation = self.cancel_qr_login_locked()?;
        *self
            .qr_request
            .lock()
            .map_err(|_| state_poisoned("qr_request"))? = Some(request_id.to_owned());
        Ok(generation)
    }

    pub fn cancel_qr_login(&self, request_id: &str) -> BdlResult<()> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        let matches = self
            .qr_request
            .lock()
            .map_err(|_| state_poisoned("qr_request"))?
            .as_deref()
            == Some(request_id);
        if matches {
            self.cancel_qr_login_locked()?;
        }
        Ok(())
    }

    fn cancel_qr_login_locked(&self) -> BdlResult<u64> {
        let mut login = self
            .qr_login
            .lock()
            .map_err(|_| state_poisoned("qr_login"))?;
        let generation = self.qr_generation.fetch_add(1, Ordering::SeqCst) + 1;
        *login = None;
        *self
            .qr_request
            .lock()
            .map_err(|_| state_poisoned("qr_request"))? = None;
        Ok(generation)
    }

    pub fn register_qr_login(&self, generation: u64, key: &str) -> BdlResult<()> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        let mut login = self
            .qr_login
            .lock()
            .map_err(|_| state_poisoned("qr_login"))?;
        if generation != self.qr_generation.load(Ordering::SeqCst) {
            return Err(account_session_changed());
        }
        *login = Some((
            key.to_owned(),
            generation,
            self.account_session_revision.load(Ordering::SeqCst),
        ));
        Ok(())
    }

    pub fn qr_login_generation(&self, key: &str) -> BdlResult<u64> {
        self.qr_login
            .lock()
            .map_err(|_| state_poisoned("qr_login"))?
            .as_ref()
            .filter(|(current, generation, revision)| {
                current == key
                    && *generation == self.qr_generation.load(Ordering::SeqCst)
                    && *revision == self.account_session_revision.load(Ordering::SeqCst)
            })
            .map(|(_, generation, _)| *generation)
            .ok_or_else(account_session_changed)
    }

    pub fn import_qr_cookie(
        &self,
        key: &str,
        generation: u64,
        cookie: &str,
    ) -> BdlResult<AccountSnapshot> {
        let _guard = self
            .account_mutation
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))?;
        if self.qr_login_generation(key)? != generation {
            return Err(account_session_changed());
        }
        self.import_cookie_locked(cookie)
    }

    pub(crate) fn queue_edit(&self) -> BdlResult<QueueEdit<'_>> {
        let current = self.queue.lock().map_err(|_| state_poisoned("queue"))?;
        let next = current.clone();
        Ok(QueueEdit { current, next })
    }

    pub(crate) fn persist_queue_edit(&self, queue: &mut QueueEdit<'_>) -> BdlResult<()> {
        if **queue.current == queue.next {
            return Ok(());
        }
        self.persist_queue(&queue.current, &queue.next)?;
        self.install_queue_edit(queue);
        Ok(())
    }

    fn persist_download_result(
        &self,
        queue: &mut QueueEdit<'_>,
        task: &DownloadTask,
    ) -> BdlResult<()> {
        if task.status != TaskStatus::Completed {
            return self.persist_queue_edit(queue);
        }
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .apply_queue_completion(&queue.current, &queue.next, task)?;
        self.install_queue_edit(queue);
        Ok(())
    }

    fn install_queue_edit(&self, queue: &mut QueueEdit<'_>) {
        *queue.current = std::mem::take(&mut queue.next).into();
        self.queue_revision.fetch_add(1, Ordering::Release);
    }

    fn persist_task_update(
        &self,
        current: &mut DownloadTask,
        next: DownloadTask,
    ) -> BdlResult<DownloadTask> {
        if *current != next {
            // A task-local update preserves its persisted sort order and touches only changed resources.
            self.persist_queue(std::slice::from_ref(current), std::slice::from_ref(&next))?;
            current.clone_from(&next);
            self.queue_revision.fetch_add(1, Ordering::Release);
        }
        Ok(next)
    }

    pub(crate) fn persist_queue(
        &self,
        previous: &[DownloadTask],
        next: &[DownloadTask],
    ) -> BdlResult<()> {
        self.storage
            .lock()
            .map_err(|_| state_poisoned("storage"))?
            .apply_queue_changes(previous, next)
    }

    pub(crate) async fn append_next_page(
        &self,
        tree: &mut NormalizedSourceTree,
        operation_id: &str,
    ) -> BdlResult<()> {
        let operation = self.parse_control.begin(operation_id, "load_more");
        let request = next_page_request(tree)?;
        operation.target(format!(
            "page_number={} page_size={}",
            request.page_number, request.page_size
        ));
        let next = operation
            .run(self.parse_pacer.run_retry(
                Some(self.settings()?.parse_rules),
                crate::parse_pacing::CooldownBehavior::Report,
                || {
                    let mut next = tree.clone();
                    async move {
                        self.append_next_page_unpaced(&mut next).await?;
                        Ok(next)
                    }
                },
                |_| true,
                |phase| operation.phase(phase),
            ))
            .await?;
        *tree = next;
        Ok(())
    }

    async fn append_next_page_unpaced(&self, tree: &mut NormalizedSourceTree) -> BdlResult<()> {
        let page = self
            .resolve_source_page(tree, next_page_request(tree)?)
            .await?;
        append_source_page(tree, page)
    }

    pub(crate) async fn load_collection_section(
        &self,
        tree: &NormalizedSourceTree,
        group_id: &str,
        operation_id: &str,
    ) -> BdlResult<NormalizedSourceTree> {
        let ids = collection_ids(tree)?;
        let resolver = self.collection_resolver()?;
        let operation = self.parse_control.begin(operation_id, "load_section");
        operation.target(format!(
            "source_id={} group_id={group_id}",
            tree.source.id.0
        ));
        operation
            .run(self.parse_pacer.run_retry(
                Some(self.settings()?.parse_rules),
                crate::parse_pacing::CooldownBehavior::Report,
                || resolver.resolve_section(tree, ids, group_id),
                |_| true,
                |phase| operation.phase(phase),
            ))
            .await
    }

    pub(crate) async fn resolve_source_page(
        &self,
        tree: &NormalizedSourceTree,
        request: PageRequest,
    ) -> BdlResult<NormalizedSourceTree> {
        match tree.source.kind {
            SourceKind::Favorite => {
                let media_id = favorite_media_id(tree)?;
                let next_page = self
                    .favorite_resolver()?
                    .resolve_page(media_id, request)
                    .await?;
                Ok(next_page)
            }
            SourceKind::Uploader => {
                let mid = uploader_mid(tree)?;
                let next_page = self.uploader_resolver()?.resolve_page(mid, request).await?;
                Ok(next_page)
            }
            SourceKind::Collection => {
                let ids = collection_ids(tree)?;
                let next_page = self
                    .collection_resolver()?
                    .resolve_page(ids, request)
                    .await?;
                Ok(next_page)
            }
            SourceKind::Series => {
                let ids = series_ids(tree)?;
                let next_page = self.series_resolver()?.resolve_page(ids, request).await?;
                Ok(next_page)
            }
            SourceKind::Cheese => {
                let season_id = cheese_season_id(tree)?;
                let next_page = self
                    .cheese_resolver()?
                    .resolve_page(season_id, request)
                    .await?;
                Ok(next_page)
            }
            kind => Err(BdlError::UnsupportedSource {
                kind: source_kind_name(kind).to_owned(),
            }),
        }
    }

    async fn resolve_media_input_with_streams(
        &self,
        input: ClassifiedInput,
        target_cid: Option<u64>,
        cooldown: crate::parse_pacing::CooldownBehavior,
    ) -> BdlResult<NormalizedSourceTree> {
        let client = self.shared_resolver_client()?;
        let resolution = DownloadResolution::for_url_refresh();
        self.parse_pacer
            .run_retry(
                None,
                cooldown,
                || resolution.resolve_source(client.clone(), input.clone(), target_cid),
                |_| false,
                |_| {},
            )
            .await
    }

    pub(crate) fn account_revision(&self) -> u64 {
        self.account_session_revision.load(Ordering::SeqCst)
    }

    pub(crate) fn check_account_revision(&self, revision: u64) -> BdlResult<()> {
        if self.account_revision() != revision {
            return Err(BdlError::ParseCancelled {
                context: format!(
                    "[stage=parse_cancelled] cancel_reason=account_changed account_revision={revision} current_account_revision={}",
                    self.account_revision()
                ),
            });
        }
        Ok(())
    }

    pub fn cancel_parse(&self, source_id: &str, reason: crate::parse_control::CancelReason) {
        self.parse_control.cancel(source_id, reason);
    }

    pub fn parse_progress(&self, source_id: &str) -> crate::parse_control::ParseProgress {
        self.parse_control.progress(source_id)
    }

    fn resolver_proxy(&self) -> BdlResult<(ProxyMode, Option<String>)> {
        let settings = self
            .settings
            .lock()
            .map_err(|_| state_poisoned("settings"))?;
        let url = if settings.proxy_mode == ProxyMode::Custom {
            settings.proxy_url.clone()
        } else {
            None
        };
        Ok((settings.proxy_mode, url))
    }

    pub(crate) fn shared_resolver_client(&self) -> BdlResult<Arc<bpi_rs::BpiClient>> {
        let revision = self.account_session_revision.load(Ordering::SeqCst);
        let (proxy_mode, proxy_url) = self.resolver_proxy()?;
        let mut cached = self
            .resolver_client
            .lock()
            .map_err(|_| state_poisoned("resolver_client"))?;
        if let Some(cached) = cached.as_ref().filter(|cached| {
            cached.account_revision == revision
                && cached.proxy_mode == proxy_mode
                && cached.proxy_url == proxy_url
        }) {
            return Ok(cached.client.clone());
        }
        let mut builder = proxy_mode.configure_bilibili_client(
            bpi_rs::BpiClient::builder().timeout(Duration::from_secs(20)),
            proxy_url.as_deref(),
        )?;
        if let Some(cookie) = self.account_cookie()? {
            builder = builder.cookie(cookie);
        }
        let client = Arc::new(
            builder
                .build()
                .map_err(|error| BdlError::Bpi(error.to_string()))?,
        );
        *cached = Some(CachedResolverClient {
            account_revision: revision,
            proxy_mode,
            proxy_url,
            client: client.clone(),
        });
        Ok(client)
    }

    fn video_resolver(&self) -> BdlResult<VideoResolver> {
        Ok(VideoResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn uploader_resolver(&self) -> BdlResult<UploaderResolver> {
        Ok(UploaderResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn favorite_resolver(&self) -> BdlResult<FavoriteResolver> {
        Ok(FavoriteResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn collection_resolver(&self) -> BdlResult<CollectionResolver> {
        Ok(CollectionResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn series_resolver(&self) -> BdlResult<SeriesResolver> {
        Ok(SeriesResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn bangumi_resolver(&self) -> BdlResult<BangumiResolver> {
        Ok(BangumiResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn cheese_resolver(&self) -> BdlResult<CheeseResolver> {
        Ok(CheeseResolver::from_bpi_client(
            self.shared_resolver_client()?,
        ))
    }

    fn account_cookie(&self) -> BdlResult<Option<String>> {
        let revision = self.account_session_revision.load(Ordering::SeqCst);
        {
            let cache = self
                .account_cookie
                .lock()
                .map_err(|_| state_poisoned("account_cookie"))?;
            if let AccountCookieCache::Loaded(cookie) = &*cache {
                return Ok(cookie.clone());
            }
        }

        let loaded = load_persisted_account_cookie(&self.secure_store)?;
        let mut cache = self
            .account_cookie
            .lock()
            .map_err(|_| state_poisoned("account_cookie"))?;

        if revision != self.account_session_revision.load(Ordering::SeqCst) {
            return match &*cache {
                AccountCookieCache::Loaded(cookie) => Ok(cookie.clone()),
                AccountCookieCache::Unloaded => Ok(None),
            };
        }

        match &*cache {
            AccountCookieCache::Loaded(cookie) => Ok(cookie.clone()),
            AccountCookieCache::Unloaded => {
                *cache = AccountCookieCache::Loaded(loaded.clone());
                Ok(loaded)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TaskMediaRefreshIds {
    input: ClassifiedInput,
    cid: u64,
}

pub type SettingsSnapshot = AppSettings;
pub type AccountSnapshot = AccountSummary;

fn state_poisoned(name: &'static str) -> BdlError {
    BdlError::classified(
        ErrorCode::PlatformFailed,
        format!("state lock `{name}` is poisoned"),
    )
}

fn account_session_changed() -> BdlError {
    BdlError::Account {
        message: "账号已切换，请重新加载收藏。".to_owned(),
    }
}

fn select_startup_data_dir(preferred: &std::path::Path, legacy: &std::path::Path) -> PathBuf {
    if has_persisted_state(preferred) || !has_persisted_state(legacy) {
        preferred.to_path_buf()
    } else {
        legacy.to_path_buf()
    }
}

fn has_persisted_state(path: &std::path::Path) -> bool {
    path.join("settings.json").is_file() || path.join("tasks.sqlite").is_file()
}

fn lock_queue_directory(data_dir: &std::path::Path) -> BdlResult<fs::File> {
    fs::create_dir_all(data_dir).path_context("create_queue_directory", data_dir)?;
    let path = data_dir.join("queue.lock");
    // Keep the same inode across restarts. Only the OS lock grants ownership.
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .path_context("open_queue_lock", &path)?;
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(file),
        Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
            Err(BdlError::QueueInUse)
        }
        Err(error) => Err(error).path_context("lock_queue_directory", &path),
    }
}

fn load_settings(path: &PathBuf) -> BdlResult<SettingsSnapshot> {
    match fs::read_to_string(path) {
        Ok(raw) => Ok(serde_json::from_str::<SettingsSnapshot>(&raw)?.normalized()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(SettingsSnapshot::default().normalized())
        }
        Err(error) => Err(error.into()),
    }
}

fn save_settings(path: &std::path::Path, settings: &SettingsSnapshot) -> BdlResult<()> {
    let parent = path.parent().expect("settings file has a data directory");
    fs::create_dir_all(parent).path_context("create_settings_directory", parent)?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).path_context("create_settings_temp", parent)?;
    serde_json::to_writer_pretty(&mut file, settings)?;
    file.as_file()
        .sync_all()
        .path_context("sync_settings", file.path())?;
    file.persist(path)
        .map_err(|error| error.error)
        .path_context("replace_settings", path)?;
    Ok(())
}

fn load_account_snapshot(storage: &TaskStorage) -> BdlResult<AccountSnapshot> {
    Ok(storage
        .load_account_summary()?
        .filter(|account| account.logged_in)
        .unwrap_or_default())
}

fn load_persisted_account_cookie(secure_store: &SecureStore) -> BdlResult<Option<String>> {
    let Some(raw_cookie) = secure_store.load_cookie()? else {
        return Ok(None);
    };

    match ImportedCookie::parse(&raw_cookie) {
        Ok(_) => Ok(Some(raw_cookie)),
        Err(_) => {
            secure_store.clear_cookie()?;
            Ok(None)
        }
    }
}

fn advance_post(task: &mut DownloadTask, completed: bool) {
    let Some(mut post) = task.media_selection.post.take() else {
        task.status = if completed {
            TaskStatus::Completed
        } else {
            TaskStatus::Cancelled
        };
        return;
    };
    if !post.pending.is_empty() || !post.replay.is_empty() {
        if completed {
            let mut finished = task.clone();
            finished.status = TaskStatus::Completed;
            clear_media_urls(&mut finished.resources);
            post.finished.push(finished);
        }
        if let Some(mut next) = post.replay.pop_front() {
            next.status = TaskStatus::Downloading;
            next.speed_limit_bytes_per_second = task.speed_limit_bytes_per_second;
            *task = next;
        } else if let Some(next) = post.pending.pop_front() {
            task.status = TaskStatus::Parsing;
            task.resources.clear();
            task.output_path.clear();
            task.export_target = None;
            task.refresh_intent = None;
            task.media_selection = DownloadTaskMediaSelection {
                workflow: next.options.workflow.clone(),
                deferred: Some(Box::new(next)),
                ..Default::default()
            };
        }
        task.media_selection.post = Some(post);
        return;
    }
    task.status = if completed {
        TaskStatus::Completed
    } else if let Some(mut last) = post.finished.pop() {
        last.speed_limit_bytes_per_second = task.speed_limit_bytes_per_second;
        *task = last;
        TaskStatus::Completed
    } else {
        TaskStatus::Cancelled
    };
    if post.total > 1 || task.status == TaskStatus::Cancelled {
        task.media_selection.post = Some(post);
    }
}

fn task_media_refresh_ids(task: &DownloadTask) -> BdlResult<TaskMediaRefreshIds> {
    if let Some(refresh_intent) = &task.refresh_intent {
        return Ok(task_media_refresh_ids_from_intent(refresh_intent));
    }

    legacy_task_media_refresh_ids(task)
}

fn task_media_refresh_ids_from_intent(
    refresh_intent: &DownloadTaskRefreshIntent,
) -> TaskMediaRefreshIds {
    let input = match &refresh_intent.input {
        DownloadTaskRefreshInput::VideoBvid { bvid } => ClassifiedInput::VideoBvid(bvid.clone()),
        DownloadTaskRefreshInput::VideoAid { aid } => ClassifiedInput::VideoAid(*aid),
        DownloadTaskRefreshInput::BangumiEpisode { ep_id } => ClassifiedInput::Bangumi {
            raw_url: format!("https://www.bilibili.com/bangumi/play/ep{ep_id}"),
        },
        DownloadTaskRefreshInput::CheeseEpisode { ep_id } => ClassifiedInput::Cheese {
            raw_url: format!("https://www.bilibili.com/cheese/play/ep{ep_id}"),
        },
    };

    TaskMediaRefreshIds {
        input,
        cid: refresh_intent.cid,
    }
}

fn legacy_task_media_refresh_ids(task: &DownloadTask) -> BdlResult<TaskMediaRefreshIds> {
    let part_segment = task
        .id
        .split_once(":part:")
        .map(|(_, part_segment)| part_segment)
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少可刷新媒体标识。", task.title),
            )
        })?;

    if let Some(ids) = episode_task_media_refresh_ids(part_segment, "bangumi")? {
        return Ok(ids);
    }

    if let Some(ids) = episode_task_media_refresh_ids(part_segment, "cheese")? {
        return Ok(ids);
    }

    let mut parts = part_segment.split(':');
    let video_key = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少视频 ID，无法刷新下载地址。", task.title),
            )
        })?;
    let cid = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueRefreshMetadataMissing,
                format!("任务 `{}` 缺少 CID，无法刷新下载地址。", task.title),
            )
        })?;
    let input = match classify_input(video_key)? {
        ClassifiedInput::VideoAid(aid) => ClassifiedInput::VideoAid(aid),
        ClassifiedInput::VideoBvid(bvid) => ClassifiedInput::VideoBvid(bvid),
        other => {
            return Err(BdlError::UnsupportedSource {
                kind: source_kind_name(other.source_kind()).to_owned(),
            });
        }
    };

    Ok(TaskMediaRefreshIds { input, cid })
}

fn episode_task_media_refresh_ids(
    part_segment: &str,
    kind: &'static str,
) -> BdlResult<Option<TaskMediaRefreshIds>> {
    let mut parts = part_segment.split(':');
    if parts.next() != Some(kind) {
        return Ok(None);
    }

    let _season_id = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} season ID，无法刷新下载地址。"),
        )
    })?;
    let ep_id = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} ep ID，无法刷新下载地址。"),
        )
    })?;
    let cid = parse_positive_u64(parts.next()).ok_or_else(|| {
        BdlError::classified(
            ErrorCode::QueueRefreshMetadataMissing,
            format!("任务缺少 {kind} CID，无法刷新下载地址。"),
        )
    })?;
    let raw_url = format!("https://www.bilibili.com/{kind}/play/ep{ep_id}");
    let input = match kind {
        "bangumi" => ClassifiedInput::Bangumi { raw_url },
        "cheese" => ClassifiedInput::Cheese { raw_url },
        _ => {
            return Err(BdlError::UnsupportedSource {
                kind: kind.to_owned(),
            });
        }
    };

    Ok(Some(TaskMediaRefreshIds { input, cid }))
}

fn parse_positive_u64(value: Option<&str>) -> Option<u64> {
    value?.parse::<u64>().ok().filter(|value| *value > 0)
}

fn find_part_by_cid(tree: &NormalizedSourceTree, cid: u64) -> Option<&NormalizedPart> {
    tree.groups
        .iter()
        .flat_map(|group| &group.items)
        .flat_map(|item| &item.parts)
        .find(|part| part.cid == Some(cid))
}

fn select_task_stream<'a>(
    part: &'a NormalizedPart,
    kind: MediaKind,
    quality_label: &str,
    codec_label: Option<&str>,
    bandwidth: Option<u64>,
) -> Option<&'a MediaStream> {
    let codec = codec_label.filter(|label| !matches!(*label, "auto" | "none" | "unknown"));
    let quality = if quality_label == "best" {
        Some(StreamQuality::Best)
    } else {
        parse_quality_label(quality_label).map(StreamQuality::Quality)
    };
    part.streams
        .iter()
        .filter(|stream| {
            stream.kind == kind
                && codec.is_none_or(|codec| stream_codec_label(stream) == codec)
                && quality.is_none_or(|quality| stream.quality == quality)
                && bandwidth.is_none_or(|bandwidth| stream.bandwidth == Some(bandwidth))
        })
        .max_by_key(|stream| stream_selection_rank(stream))
}

fn parse_quality_label(value: &str) -> Option<u32> {
    value.parse::<u32>().ok().filter(|value| *value > 0)
}

fn stream_selection_rank(stream: &MediaStream) -> (u32, u64) {
    (
        stream_quality_rank(stream.quality),
        stream.bandwidth.unwrap_or_default(),
    )
}

fn stream_quality_rank(quality: StreamQuality) -> u32 {
    match quality {
        StreamQuality::Best => u32::MAX,
        StreamQuality::Quality(value) => value,
    }
}

fn stream_codec_label(stream: &MediaStream) -> &'static str {
    stream.codec.as_str()
}

fn source_kind_name(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Video => "video",
        SourceKind::Bangumi => "bangumi",
        SourceKind::Cheese => "cheese",
        SourceKind::Favorite => "favorite",
        SourceKind::WatchLater => "watch_later",
        SourceKind::Collection => "collection",
        SourceKind::Series => "series",
        SourceKind::Uploader => "uploader",
        SourceKind::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccountCookieCache, AppState, PartHydrationRequest, StartupRecoverySnapshot, TaskQueue,
        append_source_page, hydrate_placeholder_part, load_account_snapshot, merge_browsed_page,
        next_page_request, normalize_selected_part_ids, prepare_startup_recovery,
        remap_selected_part_ids, select_startup_data_dir, select_task_stream,
        should_continue_loading, task_media_refresh_ids,
    };
    use crate::queue_coordinator::ManualRetry;
    use crate::secure_store::SecureStore;
    use chrono::Utc;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    use tokio::sync::Notify;

    fn missing_stream_resolution() -> crate::download_resolution::DownloadResolution {
        crate::download_resolution::DownloadResolution::for_selection(
            crate::download_resolution::SelectionPreparation::MissingStreams,
            &bdl_core::planner::DownloadOptions::new("downloads".into()),
        )
    }

    #[test]
    fn bulk_queue_commit_integrates_storage_rollback_cancellation_and_partial_ids() {
        let data_dir = temp_state_dir();
        let tasks = (0..500)
            .map(|index| task_with_id(&format!("task:{index}")))
            .collect::<Vec<_>>();
        let state = test_state_with_tasks(&data_dir, tasks.clone());
        let token = state.register_task_cancel_token("task:0").unwrap();
        let db = rusqlite::Connection::open(data_dir.join("tasks.sqlite")).unwrap();
        db.execute_batch("CREATE TRIGGER reject_last BEFORE UPDATE ON tasks WHEN OLD.id = 'task:499' BEGIN SELECT RAISE(ABORT, 'injected batch failure'); END;").unwrap();
        let mut ids = tasks.iter().map(|task| task.id.clone()).collect::<Vec<_>>();
        assert!(
            state
                .bulk_update_tasks(&ids, TaskStatus::Paused, None)
                .is_err()
        );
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
        let result = state
            .bulk_update_tasks(&ids, TaskStatus::Paused, None)
            .unwrap();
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
            tree.source.id.0,
            tree.source.loaded_count,
            tree.source.total_count,
            tree.source.has_more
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
        state
            .update_task_status("task:refresh", TaskStatus::Downloading)
            .unwrap();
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
                    TaskStatus::Waiting,
                    Some(ManualRetry::ReuseUrls)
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
        let problem = crate::commands::CommandError::coded(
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
                .enqueue_tasks_with_duplicate_policy(
                    vec![task],
                    DuplicateTaskPolicy::Skip,
                    strategy,
                )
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
        let commit =
            || {
                state.enqueue_prepared_tasks(
                vec![planned.clone()],
                DuplicateTaskPolicy::Create,
                DuplicateNamingStrategy::AppendSuffix,
                "job",
                |outcome| Ok(bdl_core::storage::PreparationWrite::Snapshot {
                    status: "completed",
                    record: serde_json::json!({
                        "id": "job", "status": "completed", "created": outcome.inserted.len()
                    }),
                }),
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

        let snapshot = prepare_startup_recovery(&mut queue, false);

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

        let snapshot = prepare_startup_recovery(&mut queue, true);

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

        let snapshot = prepare_startup_recovery(&mut queue, false);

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
        state
            .account_session_revision
            .fetch_add(1, Ordering::SeqCst);
        let changed = state.shared_resolver_client().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&first, &changed));
        drop(state);
        let _ = std::fs::remove_dir_all(data_dir);
    }

    #[test]
    fn account_session_mutations_advance_the_library_revision() {
        let data_dir = temp_state_dir();
        let state = test_state_with_tasks(&data_dir, Vec::new());
        let initial = state.account_session_revision.load(Ordering::SeqCst);

        state
            .import_cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf")
            .expect("fixture account should import");
        let imported = state.account_session_revision.load(Ordering::SeqCst);
        state.logout().expect("fixture account should log out");
        let logged_out = state.account_session_revision.load(Ordering::SeqCst);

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
        let error = crate::commands::CommandError::coded(
            bdl_core::public_error::ErrorCode::PlatformEventFailed,
            "injected",
        );
        crate::commands::wake_after_commit(Err(error.clone()), Err(error), || {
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
                TaskStatus::Waiting,
                Some(ManualRetry::ReuseUrls),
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
        state
            .update_task_status("first", TaskStatus::Completed)
            .unwrap();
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
                TaskStatus::Waiting,
                Some(ManualRetry::RefreshUrls),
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

        let muxing_task = state
            .update_task_status("task:muxing", TaskStatus::Paused)
            .expect("a committed mux should ignore pause");
        assert_eq!(muxing_task.status, TaskStatus::Muxing);

        let completed_task = state
            .update_task_status("task:completed", TaskStatus::Paused)
            .expect("a completed task should ignore pause");
        assert_eq!(completed_task.status, TaskStatus::Completed);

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
                .all(|part_id| super::find_part(&tree, part_id).is_some()),
            "the planner must only receive part IDs present in the hydrated tree"
        );
    }

    #[test]
    fn hydrate_known_part_keeps_selection_on_matching_cid() {
        let mut tree = uploader_tree();
        let placeholder = PartId("part:uploader:1001:BV1xx411c7mD".to_owned());

        let hydrated_ids =
            hydrate_placeholder_part(&mut tree, &placeholder, Some(62132), video_tree())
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

        let selected =
            select_task_stream(&part, MediaKind::Video, "64", Some("hevc"), Some(1_800_000))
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
            select_task_stream(&part, MediaKind::Audio, "30280", Some("eac3"), None)
                .unwrap()
                .codec,
            StreamCodec::Eac3
        );
        assert!(select_task_stream(&part, MediaKind::Audio, "30280", Some("flac"), None).is_none());
    }

    #[test]
    fn completed_queue_snapshot_uses_persisted_history_and_keeps_queue_order() {
        let dir =
            std::env::temp_dir().join(format!("bdl-completion-times-{}", uuid::Uuid::new_v4()));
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
        let failure = crate::commands::CommandError::from(bdl_core::BdlError::classified(
            bdl_core::public_error::ErrorCode::DownloadBodyFailed,
            format!(
                "[stage=fetch_resource code=response_body_failed] {sources}\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token"
            ),
        ));
        state
            .append_task_log(failure.task_log(task_id, "download_video"))
            .expect("diagnostic should persist");
        let log =
            crate::diagnostic_export::redact_log(state.task_logs(task_id, 10).unwrap().remove(0));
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
            queue: Mutex::new(tasks.into()),
            storage: Mutex::new(storage),
            preparations: Default::default(),
            settings: Mutex::new(AppSettings::default()),
            global_limiter: std::sync::Arc::new(BandwidthLimiter::new(None)),
            settings_path: data_dir.join("settings.json"),
            data_dir: data_dir.to_path_buf(),
            account: Mutex::new(AccountSummary::default()),
            account_cookie: Mutex::new(AccountCookieCache::Loaded(None)),
            account_session_revision: AtomicU64::new(0),
            account_mutation: Mutex::new(()),
            qr_generation: AtomicU64::new(0),
            qr_login: Mutex::new(None),
            qr_request: Mutex::new(None),
            queue_worker_active: AtomicBool::new(false),
            last_queue_start: Mutex::new(None),
            queue_changed: Notify::new(),
            queue_revision: AtomicU64::new(0),
            queue_cancellations: Mutex::new(HashMap::new()),
            startup_recovery: Mutex::new(StartupRecoverySnapshot::default()),
            removals: Default::default(),
            removal_previews: Default::default(),
            file_cleanup_active: AtomicBool::new(false),
            secure_store: SecureStore::in_memory(),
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
}
