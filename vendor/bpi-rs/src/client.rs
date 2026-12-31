use std::fmt;
use std::sync::{Arc, Mutex};

use crate::session::{Account, RequestSession, state::Session};
use crate::transport::ReqwestTransport;
use crate::{BpiError, BpiResult};
#[cfg(all(test, feature = "danmaku"))]
use reqwest::header::COOKIE;
use reqwest::header::{HeaderValue, ORIGIN, REFERER, USER_AGENT};
use reqwest::{Client, RequestBuilder};

use crate::sign::wbi::WbiKeyCache;
mod builder;
mod domains;
pub use builder::BpiClientBuilder;
/// 构造 [BpiClientBuilder::proxy] 的代理规则，类型版本与 SDK 内的 HTTP 客户端一致。
pub use reqwest::Proxy;

/// Use BDL's bundled Mozilla roots for API and media requests on every platform.
pub fn with_bundled_roots(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder.tls_certs_only(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().map(|cert| {
        reqwest::Certificate::from_der(cert.as_ref()).expect("bundled root certificate")
    }))
}

pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36";
pub(crate) const DEFAULT_REFERER: &str = "https://www.bilibili.com/";
pub(crate) const DEFAULT_ORIGIN: &str = "https://www.bilibili.com";

/// Bilibili API 客户端。
pub struct BpiClient {
    transport: ReqwestTransport,
    #[cfg(feature = "creativecenter")]
    network: builder::ProxySettings,
    #[cfg(feature = "danmaku")]
    raw_transport: ReqwestTransport,
    session: Mutex<Arc<Session>>,
    user_agent: HeaderValue,
    referer: HeaderValue,
    origin: HeaderValue,
    wbi_key_cache: WbiKeyCache,
}

impl fmt::Debug for BpiClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.session.try_lock().ok();
        let has_account = state.as_ref().map(|s| s.account.is_some());
        let has_cookie_header = state.as_ref().map(|s| s.cookie.is_some());

        f.debug_struct("BpiClient")
            .field("has_account", &has_account)
            .field("has_cookie_header", &has_cookie_header)
            .finish_non_exhaustive()
    }
}

impl BpiClient {
    /// 存储节点只继承出站网络选择，不共享账号、业务请求头或自定义客户端。
    #[cfg(feature = "creativecenter")]
    pub(crate) fn storage_client_builder(&self) -> reqwest::ClientBuilder {
        self.network.client()
    }

    /// 使用默认配置创建自有客户端。
    pub fn new() -> BpiResult<Self> {
        Self::builder().build()
    }

    /// 开始配置客户端。
    pub fn builder() -> BpiClientBuilder {
        BpiClientBuilder::default()
    }

    /// 捕获同一次操作需要的账号、Cookie 和 CSRF。不会持锁等待网络。
    pub fn session(&self) -> RequestSession<'_> {
        RequestSession {
            client: self,
            state: self.session.lock().expect("session mutex poisoned").clone(),
        }
    }

    fn replace_session(&self, state: Session) {
        *self.session.lock().expect("session mutex poisoned") = Arc::new(state);
    }

    #[cfg(feature = "login")]
    pub(crate) fn replace_if_current(
        &self,
        expected: &RequestSession<'_>,
        state: Session,
    ) -> Result<(), BpiError> {
        let mut current = self.session.lock().expect("session mutex poisoned");
        if !Arc::ptr_eq(&current, &expected.state) {
            return Err(BpiError::auth("登录状态已变化，未覆盖当前账号"));
        }
        *current = Arc::new(state);
        Ok(())
    }

    /// 校验后一次性替换全部登录信息。
    pub fn set_account(&self, account: Account) -> BpiResult<()> {
        self.replace_session(Session::from_account(account)?);
        Ok(())
    }

    /// 清除后续请求的登录状态。
    pub fn clear_account(&self) {
        self.replace_session(Session::default());
    }

    /// 仅接受完整的登录信息，校验失败时保留原账号。
    pub fn set_account_from_cookie_str(&self, raw: &str) -> BpiResult<()> {
        let state = Session::from_cookie(raw)?;
        state
            .account
            .as_ref()
            .ok_or_else(|| BpiError::invalid_parameter("account", "登录信息不完整"))?;
        self.replace_session(state);
        Ok(())
    }

    /// 判断是否配置了会话 Cookie，无法据此确定账号仍在线。
    pub fn has_login_cookies(&self) -> bool {
        self.session().has_login_cookies()
    }

    /// 读取当前账号快照。
    pub fn get_account(&self) -> Option<Account> {
        self.session().get_account().cloned()
    }

    /// 自定义写请求建议使用同一份 [Self::session] 同时读取 CSRF 和构建请求。
    pub fn csrf(&self) -> BpiResult<String> {
        self.session().csrf()
    }

    /// 使用此客户端默认的 Bilibili 请求头创建 GET 请求。
    pub fn get(&self, url: &str) -> RequestBuilder {
        self.session().get(url)
    }
    /// 使用此客户端默认的 Bilibili 请求头创建 POST 请求。
    pub fn post(&self, url: &str) -> RequestBuilder {
        self.session().post(url)
    }

    /// 站外公开查询只复用连接和超时配置，不转发账号或站内来源头。
    #[cfg(any(feature = "api", feature = "bangumi"))]
    pub(crate) fn external_get(&self, url: reqwest::Url) -> RequestBuilder {
        self.transport.client().get(url)
    }

    pub(crate) fn request(
        &self,
        state: &Session,
        method: reqwest::Method,
        url: &str,
    ) -> RequestBuilder {
        self.prepare(state, url, self.transport.client().request(method, url))
    }

    #[cfg(feature = "danmaku")]
    pub(crate) fn get_without_response_decoding(&self, url: &str) -> RequestBuilder {
        self.prepare(
            &self.session().state,
            url,
            self.raw_transport.client().get(url),
        )
    }

    fn prepare(&self, state: &Session, url: &str, builder: RequestBuilder) -> RequestBuilder {
        let request = builder
            .header(USER_AGENT, self.user_agent.clone())
            .header(REFERER, self.referer.clone())
            .header(ORIGIN, self.origin.clone());
        state.authorize(url, request)
    }

    pub(crate) fn wbi_key_cache(&self) -> &WbiKeyCache {
        &self.wbi_key_cache
    }

    #[cfg(test)]
    fn cookie_header_for_test(&self) -> Option<String> {
        self.session()
            .state
            .cookie
            .as_ref()
            .and_then(|h| h.to_str().ok())
            .map(str::to_owned)
    }

    #[cfg(test)]
    fn insert_wbi_keys_for_test(
        &self,
        bucket: impl Into<String>,
        keys: crate::sign::wbi::WbiKeys,
    ) -> Result<(), BpiError> {
        self.wbi_key_cache.insert(bucket, keys)
    }

    #[cfg(test)]
    fn wbi_keys_for_test(
        &self,
        bucket: &str,
    ) -> Result<Option<crate::sign::wbi::WbiKeys>, BpiError> {
        self.wbi_key_cache.get(bucket)
    }
}

impl BpiClient {
    /// 从结构化账号配置创建客户端。
    pub fn from_config(config: &Account) -> BpiResult<Self> {
        Self::builder().account(config.clone()).build()
    }
}

#[cfg(test)]
mod tests;
