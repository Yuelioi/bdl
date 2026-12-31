//! 固定地址的协议绑定。优先使用各业务客户端；用 [typed] 自动选择模型，或用 [Call] 自行指定 serde 类型。
//!
//! ```no_run
//! use bpi_rs::{BpiClient, BpiResult, api};
//! # async fn run() -> BpiResult<()> {
//! let client = BpiClient::new()?;
//! let game = client.typed(api::typed::game::INFO)
//!     .query(&[("game_base_id", 1u64)])?.read().await?;
//! let _name = game.game_name;
//! # Ok(()) }
//! ```
use crate::{
    BpiClient, BpiError, BpiResult, protocol::Receipt, session::RequestSession,
    transport::ReqwestTransport,
};
use reqwest::{
    Method, RequestBuilder, Url,
    multipart::{Form, Part},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod endpoints;
pub use endpoints::*;
pub mod models;
pub mod services;
#[cfg(test)]
mod tests;
pub mod typed;

/// 风险按业务后果划分，不能从 HTTP 方法推断。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Public,
    Private,
    Action,
    Spending,
    Session,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Query,
    Form,
    Json,
    Multipart,
    Path,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signing {
    Plain,
    Wbi,
    App,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Envelope,
    Ticket,
    Bytes,
    Document,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Csrf {
    None,
    Query,
    Body,
}

/// 不含用户数据的请求元信息。字段私有以防调用方替换地址或风险分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    name: &'static str,
    method: &'static str,
    url: &'static str,
    risk: Risk,
    encoding: Encoding,
    csrf: Csrf,
    signing: Signing,
    reply: Reply,
    login: bool,
    fields: &'static str,
    origins: &'static [&'static str],
}
impl Endpoint {
    // 与创作中心的业务客户端保持一致。专用的非 JSON 回执由单独的解码器处理。
    fn receipt(self) -> Receipt {
        if self.url.starts_with("https://member.bilibili.com/") {
            Receipt::Publishing
        } else {
            Receipt::Standard
        }
    }
    fn redact(self, error: BpiError) -> BpiError {
        match error {
            BpiError::Api { code, .. } if self.risk != Risk::Public => BpiError::from_code(code),
            other => other,
        }
    }

    pub fn name(self) -> &'static str {
        self.name
    }
    pub fn method(self) -> &'static str {
        self.method
    }
    pub fn url(self) -> &'static str {
        self.url
    }
    pub fn risk(self) -> Risk {
        self.risk
    }
    pub fn requires_login(self) -> bool {
        self.login
    }
    pub fn encoding(self) -> Encoding {
        self.encoding
    }
    pub fn signing(self) -> Signing {
        self.signing
    }
    pub fn reply(self) -> Reply {
        self.reply
    }
    pub fn is_read(self) -> bool {
        matches!(self.risk, Risk::Public | Risk::Private)
    }
    /// 返回此协议在只读复查清单中的记录。没有记录不代表通过。
    pub fn verification(self) -> Option<&'static crate::verification::Observation> {
        crate::verification::find(self.name())
    }

    /// 查询和正文中的已知字段。上游允许的可选项可能多于此清单。
    pub fn fields(self) -> (&'static str, &'static str) {
        self.fields.split_once('|').expect("字段描述缺少分隔符")
    }
    /// 对应的 bilibili-api-python 协议定义名。多个名称可能共享同一个 HTTP 请求地址。
    pub fn reference_names(self) -> &'static [&'static str] {
        self.origins
    }
    /// 按 Python 定义的文件名和点分隔路径反查入口。
    pub fn from_reference(name: &str) -> Option<Self> {
        ALL.iter().copied().find(|ep| ep.origins.contains(&name))
    }
    pub fn find(name: &str) -> Option<Self> {
        ALL.iter()
            .copied()
            .find(|e| e.name.eq_ignore_ascii_case(name))
    }
}

type Fields = BTreeMap<String, String>;
fn invalid(msg: &'static str) -> BpiError {
    BpiError::invalid_parameter("api", msg)
}
fn flatten(values: Map<String, Value>) -> BpiResult<Fields> {
    let mut pairs = Fields::new();
    for (k, v) in values {
        let s = match v {
            Value::String(s) => s,
            Value::Null => continue,
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => {
                return Err(invalid(
                    "表单与查询字段只能使用标量，嵌套数据应按接口规则单独序列化",
                ));
            }
        };
        pairs.insert(k, s);
    }
    Ok(pairs)
}
/// 一次性请求。创建时固定账号；不提供 Debug 以免输出登录字段。
#[must_use]
pub struct Call<'a> {
    endpoint: Endpoint,
    session: RequestSession<'a>,
    query: Fields,
    body: Map<String, Value>,
    file: Option<(String, Part)>,
}
impl BpiClient {
    pub fn api(&self, endpoint: Endpoint) -> Call<'_> {
        Call {
            endpoint,
            session: self.session(),
            query: Fields::new(),
            body: Map::new(),
            file: None,
        }
    }
}
impl Call<'_> {
    /// 按协议表把结构体或对象的已知字段分到查询和正文。未知字段请显式使用 query 或 body。
    pub fn params<T: Serialize + ?Sized>(mut self, fields: &T) -> BpiResult<Self> {
        let Value::Object(params) = serde_json::to_value(fields)? else {
            return Err(invalid("参数必须是对象"));
        };
        let (qs, ds) = self.endpoint.fields();
        let mut query = Map::new();
        let mut body = Map::new();
        for (key, value) in params {
            if qs.split(',').any(|k| !k.is_empty() && k == key) {
                query.insert(key, value);
            } else if ds.split(',').any(|k| !k.is_empty() && k == key) {
                if self.endpoint.encoding == Encoding::Multipart
                    && ds.rsplit(',').next() == Some(key.as_str())
                {
                    return Err(invalid("二进制字段请使用 file"));
                }
                body.insert(key, value);
            } else {
                return Err(invalid(
                    "未收录此字段，请检查拼写或用 query 和 body 明确指定位置",
                ));
            }
        }
        self.query.extend(flatten(query)?);
        if !body.is_empty() {
            self = self.body(&body)?;
        }
        Ok(self)
    }
    /// 查询参数使用结构体、映射或键值对切片。调用方传入的值覆盖 URL 里的同名初值。
    pub fn query<T: Serialize + ?Sized>(mut self, fields: &T) -> BpiResult<Self> {
        match serde_json::to_value(fields)? {
            Value::Object(map) => self.query.extend(flatten(map)?),
            Value::Array(pairs) => {
                for pair in pairs {
                    let (k, v): (String, Value) = serde_json::from_value(pair)?;
                    self.query.extend(flatten(Map::from_iter([(k, v)]))?);
                }
            }
            _ => return Err(invalid("请传入查询字段或键值对")),
        }
        Ok(self)
    }
    pub fn body<T: Serialize + ?Sized>(mut self, data: &T) -> BpiResult<Self> {
        if matches!(self.endpoint.encoding, Encoding::Query | Encoding::Path) {
            return Err(invalid("此接口没有请求体"));
        }
        let Value::Object(map) = serde_json::to_value(data)? else {
            return Err(invalid("请求正文必须是对象"));
        };
        self.body.extend(map);
        Ok(self)
    }
    pub fn file(mut self, part: Part) -> BpiResult<Self> {
        if self.endpoint.encoding != Encoding::Multipart || self.file.is_some() {
            return Err(invalid("此接口不接受更多文件"));
        }
        let field = self
            .endpoint
            .fields()
            .1
            .rsplit(',')
            .next()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("缺少上传字段"))?;
        self.file = Some((field.to_owned(), part));
        Ok(self)
    }
    fn guard(&self, expected: Risk) -> BpiResult<()> {
        if self.endpoint.risk != expected {
            return Err(invalid("请核对调用的操作类型和接口风险"));
        }
        self.session.ensure_current()?;
        if self.endpoint.login && !self.session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        Ok(())
    }
    fn url(&mut self) -> BpiResult<Url> {
        let ep = self.endpoint;
        let mut url = Url::parse(ep.url).map_err(|_| invalid("无效的接口地址"))?;
        if ep.encoding == Encoding::Path {
            let path = self
                .query
                .remove("correspondPath")
                .ok_or_else(|| invalid("缺少 correspondPath"))?;
            if path.is_empty() || !path.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid("correspondPath 应为十六进制"));
            }
            url.set_path(&format!("/correspond/1/{path}"));
        }
        // 参考包的 MV 地址携带演示关键词。正式请求按无关键词查询，显式参数优先。
        if ep == audio::AUDIO_INFO_AUDIO_LIST {
            self.query.entry("keyword".to_owned()).or_default();
        }
        for (k, v) in url.query_pairs() {
            self.query
                .entry(k.into_owned())
                .or_insert_with(|| v.into_owned());
        }
        url.set_query(None);
        Ok(url)
    }
    fn prepare(&mut self) -> BpiResult<Url> {
        let url = self.url()?;
        let ep = self.endpoint;
        if ep.signing == Signing::App
            && !["appkey", "sign"].iter().all(|key| {
                self.query.get(*key).is_some_and(|v| !v.is_empty())
                    || self
                        .body
                        .get(*key)
                        .and_then(Value::as_str)
                        .is_some_and(|s| !s.is_empty())
            })
        {
            return Err(invalid("应用接口要求调用方提供已获授权的 appkey 和 sign"));
        }
        // 公开装扮查询允许匿名访问，仅在有登录态时附带本会话的 CSRF。
        if ep.risk == Risk::Public && ep.csrf == Csrf::Query && !self.session.has_login_cookies() {
            self.query.remove("csrf");
            self.query.remove("csrf_token");
        } else if ep.csrf != Csrf::None {
            let token = self.session.csrf()?;
            let (qs, ds) = ep.fields();
            for key in ["csrf", "csrf_token"] {
                let requested = |spec: &str| spec.split(',').any(|k| k == key);
                let query = self.query.remove(key).is_some();
                let body = self.body.remove(key).is_some();
                if query || requested(qs) || (ep.csrf == Csrf::Query && key == "csrf") {
                    self.query.insert(key.into(), token.clone());
                }
                if body || requested(ds) || (ep.csrf == Csrf::Body && key == "csrf") {
                    self.body.insert(key.into(), Value::String(token.clone()));
                }
            }
        }
        Ok(url)
    }
    fn encode(self, url: Url) -> BpiResult<RequestBuilder> {
        let ep = self.endpoint;
        if ep == video::CID_INFO {
            if self.query.len() != 1
                || !self
                    .query
                    .get("cid")
                    .is_some_and(|v| v.parse::<std::num::NonZeroU64>().is_ok())
            {
                return Err(invalid("第三方反查仅接受一个非零 CID"));
            }
            return Ok(self.session.client.external_get(url).query(&self.query));
        }
        let method =
            Method::from_bytes(ep.method.as_bytes()).map_err(|_| invalid("不支持的请求方法"))?;
        let r = self
            .session
            .client
            .request(&self.session.state, method, url.as_str())
            .query(&self.query);
        match ep.encoding {
            Encoding::Form => Ok(r.form(&flatten(self.body)?)),
            Encoding::Json => Ok(r.json(&self.body)),
            Encoding::Multipart => {
                let (key, part) = self.file.ok_or_else(|| invalid("请指定要上传的文件"))?;
                let mut form = Form::new();
                for (k, v) in flatten(self.body)? {
                    form = form.text(k, v)
                }
                Ok(r.multipart(form.part(key, part)))
            }
            Encoding::Query | Encoding::Path => Ok(r),
        }
    }
    async fn build(mut self, expected: Risk) -> BpiResult<RequestBuilder> {
        self.guard(expected)?;
        let url = self.prepare()?;
        if self.endpoint.signing == Signing::Wbi {
            self.query = self
                .session
                .client
                .sign_wbi_params(self.query)
                .await?
                .into_iter()
                .collect();
        }
        self.session.ensure_current()?;
        self.encode(url)
    }
    /// 显式指定与操作一致的风险等级，保留 HTTP 头及二进制输出。调用方负责业务回执校验。
    pub async fn response(self, expected: Risk) -> BpiResult<reqwest::Response> {
        ReqwestTransport::send_checked(self.build(expected).await?).await
    }
    /// 读取二进制弹幕等数据。只读限制与 read 一致。
    pub async fn read_bytes(self) -> BpiResult<bytes::Bytes> {
        if !self.endpoint.is_read() {
            return Err(invalid("只读入口不能执行此操作"));
        }
        let risk = self.endpoint.risk;
        Ok(self.response(risk).await?.bytes().await?)
    }
    /// 业务码、登录态和返回类型均通过校验后才返回数据。
    pub async fn read<T: DeserializeOwned>(self) -> BpiResult<T> {
        if !self.endpoint.is_read() {
            return Err(invalid("只读入口不能执行此操作"));
        }
        let risk = self.endpoint.risk;
        self.execute(risk).await?.ok_or(BpiError::MissingData)
    }
    /// 带业务码的接口。写入前须确认目标账号和参数；失败或中断不会重发。
    pub async fn execute<T: DeserializeOwned>(self, expected: Risk) -> BpiResult<Option<T>> {
        let ep = self.endpoint;
        if !matches!(ep.reply, Reply::Envelope | Reply::Ticket) {
            return Err(invalid("此接口请使用 response 或 read_bytes 读取原始数据"));
        }
        let bytes = self.response(expected).await?.bytes().await?;
        ep.receipt()
            .envelope(&bytes)?
            .into_optional_payload()
            .map_err(|err| ep.redact(err))
    }
}
