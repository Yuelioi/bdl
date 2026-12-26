//! Account snapshots and credential changes. The writer serializes QR
//! sessions with login/logout while readers never wait on a network request.
use super::{AccountSnapshot, AppState, state_poisoned};
use crate::secure_store::SecureStore;
use bdl_core::account::{
    AccountLibraryFolderKind, AccountLibraryPage, AccountSummary, ImportedCookie,
    account_library_page, verify_cookie_session,
};
use bdl_core::resolver::video::VideoResolver;
use bdl_core::storage::TaskStorage;
use bdl_core::{BdlError, BdlResult};
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct AccountSession {
    data: Mutex<SessionData>,
    revision: AtomicU64,
    writer: Mutex<QrLogin>,
    pub(super) secure_store: SecureStore,
}

struct SessionData {
    account: AccountSnapshot,
    cookie: AccountCookieCache,
}

#[derive(Default)]
struct QrLogin {
    generation: u64,
    request: Option<String>,
    key: Option<String>,
}

impl QrLogin {
    fn reset(&mut self, request: Option<String>) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.request = request;
        self.key = None;
        self.generation
    }
}

impl AccountSession {
    pub(super) fn new(account: AccountSnapshot, secure_store: SecureStore) -> Self {
        let cookie = if account.logged_in {
            AccountCookieCache::Unloaded
        } else {
            AccountCookieCache::Loaded(None)
        };
        Self {
            data: Mutex::new(SessionData { account, cookie }),
            revision: AtomicU64::new(0),
            writer: Mutex::new(QrLogin::default()),
            secure_store,
        }
    }

    fn data(&self) -> BdlResult<MutexGuard<'_, SessionData>> {
        self.data.lock().map_err(|_| state_poisoned("account"))
    }

    fn writer(&self) -> BdlResult<MutexGuard<'_, QrLogin>> {
        self.writer
            .lock()
            .map_err(|_| state_poisoned("account_mutation"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AccountCookieCache {
    Unloaded,
    Loaded(Option<String>),
}

impl AppState {
    pub fn account(&self) -> BdlResult<AccountSnapshot> {
        Ok(self.session.data()?.account.clone())
    }

    pub fn import_cookie(&self, raw_cookie: &str) -> BdlResult<AccountSnapshot> {
        let mut writer = self.session.writer()?;
        self.import_cookie_locked(&mut writer, raw_cookie)
    }

    fn import_cookie_locked(
        &self,
        writer: &mut QrLogin,
        raw_cookie: &str,
    ) -> BdlResult<AccountSnapshot> {
        let imported = ImportedCookie::parse(raw_cookie)?;
        let _resolver = VideoResolver::from_cookie(imported.as_header())?;
        let account = AccountSummary::from_imported_cookie(&imported);
        self.replace_session(writer, account, Some(imported.as_header().to_owned()))
    }

    pub fn logout(&self) -> BdlResult<AccountSnapshot> {
        let mut writer = self.session.writer()?;
        self.replace_session(&mut writer, AccountSnapshot::default(), None)
    }

    fn replace_session(
        &self,
        writer: &mut QrLogin,
        account: AccountSnapshot,
        cookie: Option<String>,
    ) -> BdlResult<AccountSnapshot> {
        let store = &self.session.secure_store;
        let previous = store.load_cookie()?;
        match &cookie {
            Some(value) => store.save_cookie(value)?,
            None => store.clear_cookie()?,
        }
        let persisted = self
            .storage
            .lock()
            .map_err(|_| state_poisoned("storage"))
            .and_then(|mut storage| {
                if cookie.is_some() {
                    storage.save_account_summary(&account)
                } else {
                    storage.clear_account_summary()
                }
            });
        if let Err(error) = persisted {
            self.restore_account_cookie(previous.as_deref(), &error)?;
            return Err(error);
        }
        {
            let mut data = self.session.data()?;
            data.cookie = AccountCookieCache::Loaded(cookie);
            data.account = account.clone();
            self.session.revision.fetch_add(1, Ordering::SeqCst);
        }
        writer.reset(None);
        self.cancel_account_preparations();
        Ok(account)
    }

    pub async fn verify_account(&self) -> BdlResult<AccountSnapshot> {
        let (revision, raw_cookie) = self.account_credentials()?;
        let verified = match &raw_cookie {
            Some(cookie) => Some(verify_cookie_session(cookie).await?),
            None => None,
        };
        let mut writer = self.session.writer()?;
        if revision != self.account_revision() {
            return Err(account_session_changed());
        }
        if let Some(account) = verified.filter(|account| account.logged_in) {
            self.storage
                .lock()
                .map_err(|_| state_poisoned("storage"))?
                .save_account_summary(&account)?;
            self.session.data()?.account = account.clone();
            return Ok(account);
        }
        if raw_cookie.is_none() && !self.account()?.logged_in {
            return self.account();
        }
        self.replace_session(&mut writer, AccountSnapshot::default(), None)
    }

    pub async fn playback_history(
        &self,
        cursor: Option<bdl_core::account::PlaybackCursor>,
    ) -> BdlResult<bdl_core::account::PlaybackHistoryPage> {
        let (revision, cookie) = self.account_credentials()?;
        let cookie = cookie.ok_or_else(|| BdlError::Account {
            message: "请先登录，再查看播放历史。".into(),
        })?;
        let page = bdl_core::account::playback_history_page(&cookie, cursor).await?;
        if revision != self.account_revision() {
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
        let (revision, cookie) = self.account_credentials()?;
        let cookie = cookie.ok_or_else(|| BdlError::Account {
            message: "请先登录，再浏览账号内容。".to_owned(),
        })?;
        let mid = ImportedCookie::parse(cookie.clone())?
            .dede_user_id()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| BdlError::Account {
                message: "账号信息尚未验证，请刷新登录状态后重试。".to_owned(),
            })?;
        if revision != self.account_revision() {
            return Err(account_session_changed());
        }

        let result = account_library_page(&cookie, mid, kind, page, page_size).await?;
        if revision != self.account_revision() {
            return Err(account_session_changed());
        }
        Ok(result)
    }

    fn restore_account_cookie(&self, cookie: Option<&str>, cause: &BdlError) -> BdlResult<()> {
        let result = match cookie {
            Some(cookie) => self.session.secure_store.save_cookie(cookie),
            None => self.session.secure_store.clear_cookie(),
        };
        result.map_err(|rollback| BdlError::Account {
            message: format!("账号保存失败：{cause}；凭据回滚失败：{rollback}。请重新登录。"),
        })
    }

    pub fn begin_qr_login(&self, request_id: &str) -> BdlResult<u64> {
        Ok(self.session.writer()?.reset(Some(request_id.to_owned())))
    }

    pub fn cancel_qr_login(&self, request_id: &str) -> BdlResult<()> {
        let mut writer = self.session.writer()?;
        if writer.request.as_deref() == Some(request_id) {
            writer.reset(None);
        }
        Ok(())
    }

    pub fn register_qr_login(&self, generation: u64, key: &str) -> BdlResult<()> {
        let mut writer = self.session.writer()?;
        if generation != writer.generation || writer.request.is_none() {
            return Err(account_session_changed());
        }
        writer.key = Some(key.to_owned());
        Ok(())
    }

    pub fn qr_login_generation(&self, key: &str) -> BdlResult<u64> {
        let writer = self.session.writer()?;
        (writer.key.as_deref() == Some(key))
            .then_some(writer.generation)
            .ok_or_else(account_session_changed)
    }

    pub fn import_qr_cookie(
        &self,
        key: &str,
        generation: u64,
        cookie: &str,
    ) -> BdlResult<AccountSnapshot> {
        let mut writer = self.session.writer()?;
        if writer.key.as_deref() != Some(key) || writer.generation != generation {
            return Err(account_session_changed());
        }
        self.import_cookie_locked(&mut writer, cookie)
    }

    pub(crate) fn account_revision(&self) -> u64 {
        self.session.revision.load(Ordering::SeqCst)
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

    /// Cache hits see the last committed pair. A cold load must wait for
    /// credential persistence and its SQLite commit or rollback to finish.
    pub(super) fn account_credentials(&self) -> BdlResult<(u64, Option<String>)> {
        let cached = || -> BdlResult<_> {
            let data = self.session.data()?;
            Ok(match &data.cookie {
                AccountCookieCache::Loaded(cookie) => {
                    Some((self.account_revision(), cookie.clone()))
                }
                AccountCookieCache::Unloaded => None,
            })
        };
        if let Some(credentials) = cached()? {
            return Ok(credentials);
        }
        let _writer = self.session.writer()?;
        if let Some(credentials) = cached()? {
            return Ok(credentials);
        }
        let loaded = load_persisted_account_cookie(&self.session.secure_store)?;
        self.session.data()?.cookie = AccountCookieCache::Loaded(loaded.clone());
        Ok((self.account_revision(), loaded))
    }
}

fn account_session_changed() -> BdlError {
    BdlError::Account {
        message: "账号已切换，请重新加载收藏。".to_owned(),
    }
}

pub(super) fn load_account_snapshot(storage: &TaskStorage) -> BdlResult<AccountSnapshot> {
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
