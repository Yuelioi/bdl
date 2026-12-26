//! Application services and source resolution. Queue mutations, persistence,
//! transfer stages and account changes each have a single owner under state/.
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdl_core::account::AccountSummary;
use bdl_core::error::IoResultExt;
use bdl_core::fetcher::BandwidthLimiter;
use bdl_core::ids::PartId;
use bdl_core::input::{ClassifiedInput, classify_input};
use bdl_core::model::{NormalizedSourceTree, SourceKind};
use bdl_core::public_error::ErrorCode;
use bdl_core::queue::QueueLogEntry;
use bdl_core::resolver::bangumi::BangumiResolver;
use bdl_core::resolver::cheese::CheeseResolver;
use bdl_core::resolver::collection::{CollectionResolver, SeriesResolver};
use bdl_core::resolver::favorite::FavoriteResolver;
use bdl_core::resolver::paged::PageRequest;
use bdl_core::resolver::source::SourceResolver;
use bdl_core::resolver::uploader::UploaderResolver;
use bdl_core::resolver::video::VideoResolver;
use bdl_core::resolver::{ResolveOptions, Resolver};
use bdl_core::settings::{AppSettings, ProxyMode};
use bdl_core::storage::TaskStorage;
use bdl_core::{BdlError, BdlResult};

use crate::download_resolution::DownloadResolution;
use crate::media_mux::MediaMuxBackend;
use crate::mobile_storage::MobileStorage;
use crate::parse_session::{
    append_source_page, cheese_season_id, collection_ids, favorite_media_id, next_page_request,
    series_ids, uploader_mid,
};
pub use crate::queue_coordinator::{
    DuplicateTaskEnqueueResult, DuplicateTaskMatch, StartupRecoverySnapshot,
};
use crate::secure_store::SecureStore;
use crate::task_execution::TaskExecutionBackend;

mod account;
mod commits;
mod queue;
mod transfers;

use account::{AccountSession, load_account_snapshot};
use queue::QueueState;

pub struct AppState {
    pub(crate) parse_pacer: crate::parse_pacing::ParsePacer,
    pub(crate) parse_control: crate::parse_control::ParseControl,
    resolver_client: Mutex<Option<CachedResolverClient>>,
    pub(crate) queue: QueueState,
    pub(crate) storage: Mutex<TaskStorage>,
    pub(crate) preparations: crate::preparation::PreparationRegistry,
    settings: Mutex<Arc<SettingsSnapshot>>,
    global_limiter: Arc<BandwidthLimiter>,
    settings_path: PathBuf,
    data_dir: PathBuf,
    session: AccountSession,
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

#[derive(Debug, Clone, PartialEq)]
pub struct PreparedSelection {
    pub tree: NormalizedSourceTree,
    pub part_ids: Vec<PartId>,
    pub tree_updated: bool,
    pub(crate) prepared_for_enqueue: HashSet<PartId>,
}

fn task_missing(id: &str) -> BdlError {
    BdlError::classified(ErrorCode::QueueTaskMissing, format!("任务 {id} 不存在。"))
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
        let (queue, startup_recovery) =
            QueueState::load(&mut storage, settings.startup_auto_recovery)?;
        let preparations = crate::preparation::PreparationRegistry::restore(&mut storage)?;
        let account = load_account_snapshot(&storage)?;
        let secure_store = secure_store.unwrap_or_else(|| SecureStore::new(&data_dir));
        let mobile_storage = mobile_storage.unwrap_or_else(MobileStorage::unsupported);
        let media_mux = media_mux.unwrap_or_else(MediaMuxBackend::platform_default);
        let task_execution = task_execution.unwrap_or_else(TaskExecutionBackend::noop);

        Ok(Self {
            parse_pacer: Default::default(),
            parse_control: Default::default(),
            resolver_client: Default::default(),
            queue: QueueState::new(queue, startup_recovery),
            storage: Mutex::new(storage),
            preparations,
            global_limiter: Arc::new(BandwidthLimiter::new(
                settings.global_speed_limit_bytes_per_second,
            )),
            settings: Mutex::new(Arc::new(settings)),
            settings_path,
            data_dir,
            session: AccountSession::new(account, secure_store),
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
        Ok(self.shared_settings()?.as_ref().clone())
    }

    /// Scheduling and logging read a stable version without cloning all
    /// download and naming presets. Edits publish a new version after saving.
    pub(crate) fn shared_settings(&self) -> BdlResult<Arc<SettingsSnapshot>> {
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

    pub fn edit_settings(
        &self,
        edit: impl FnOnce(&mut SettingsSnapshot) -> BdlResult<()>,
    ) -> BdlResult<SettingsSnapshot> {
        let mut current = self
            .settings
            .lock()
            .map_err(|_| state_poisoned("settings"))?;
        let mut settings = current.as_ref().clone();
        edit(&mut settings)?;
        let settings = settings.normalized();
        settings.validate()?;
        save_settings(&self.settings_path, &settings)?;
        self.global_limiter
            .set_limit(settings.global_speed_limit_bytes_per_second);
        *current = Arc::new(settings.clone());
        self.notify_queue_changed();
        Ok(settings)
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
                Some(self.shared_settings()?.parse_rules),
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
                Some(self.shared_settings()?.parse_rules),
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

    pub fn cancel_parse(&self, source_id: &str, reason: crate::parse_control::CancelReason) {
        self.parse_control.cancel(source_id, reason);
    }

    pub fn parse_progress(&self, source_id: &str) -> crate::parse_control::ParseProgress {
        self.parse_control.progress(source_id)
    }

    fn resolver_proxy(&self) -> BdlResult<(ProxyMode, Option<String>)> {
        let settings = self.shared_settings()?;
        let url = if settings.proxy_mode == ProxyMode::Custom {
            settings.proxy_url.clone()
        } else {
            None
        };
        Ok((settings.proxy_mode, url))
    }

    pub(crate) fn shared_resolver_client(&self) -> BdlResult<Arc<bpi_rs::BpiClient>> {
        let revision = self.account_revision();
        let (proxy_mode, proxy_url) = self.resolver_proxy()?;
        if let Some(cached) = self
            .resolver_client
            .lock()
            .map_err(|_| state_poisoned("resolver_client"))?
            .as_ref()
            .filter(|cached| {
                cached.account_revision == revision
                    && cached.proxy_mode == proxy_mode
                    && cached.proxy_url == proxy_url
            })
        {
            return Ok(cached.client.clone());
        }
        let (revision, cookie) = self.account_credentials()?;
        let mut builder = proxy_mode.configure_bilibili_client(
            bpi_rs::BpiClient::builder().timeout(Duration::from_secs(20)),
            proxy_url.as_deref(),
        )?;
        if let Some(cookie) = cookie {
            builder = builder.cookie(cookie);
        }
        let client = Arc::new(
            builder
                .build()
                .map_err(|error| BdlError::Bpi(error.to_string()))?,
        );
        let mut cached = self
            .resolver_client
            .lock()
            .map_err(|_| state_poisoned("resolver_client"))?;
        self.check_account_revision(revision)?;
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
}

pub type SettingsSnapshot = AppSettings;
pub type AccountSnapshot = AccountSummary;

fn state_poisoned(name: &'static str) -> BdlError {
    BdlError::classified(
        ErrorCode::PlatformFailed,
        format!("state lock `{name}` is poisoned"),
    )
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
mod tests;
