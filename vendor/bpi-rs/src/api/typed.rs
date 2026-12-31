//! 将固定的接口与响应类型、读取或变更权限绑定。启用对应的 SDK 功能即可复用领域模型。
//!
//! ```no_run
//! use bpi_rs::{BpiClient, BpiResult, api::typed};
//! # async fn demo(client: &BpiClient) -> BpiResult<()> {
//! let game = client.typed(typed::game::INFO)
//!     .query(&[("game_base_id", 94)])?
//!     .read().await?;
//! let _name = game.game_name;
//! # Ok(()) }
//! ```
//!
//! 通过常量构造时，错误的访问方式无法通过编译。按名称查找时可调用
//! [Endpoint::response_model] 取得同一个响应解码器。
//!
//! ```compile_fail
//! use bpi_rs::{BpiClient, api::typed};
//! async fn wrong(client: &BpiClient) {
//!     client.typed(typed::vote::CREATE).read().await;
//! }
//! ```

use super::{Call, Endpoint, Risk, invalid};
use crate::{BpiClient, BpiError, BpiResult, protocol::Receipt};
use reqwest::multipart::Part;
use serde::{
    Serialize,
    de::{DeserializeOwned, IgnoredAny},
};
use std::marker::PhantomData;

mod bindings;
pub use bindings::*;

/// 允许只读调用。只能通过 SDK 声明的常量构造入口。
pub enum Read {}
/// 会话、修改或消费类操作。执行时还需要显式核对风险。
pub enum Operation {}

/// 协议的响应类型 T 与权限 A 由表中声明决定，不能由外部构造或替换。
pub struct TypedEndpoint<T, A> {
    endpoint: Endpoint,
    decode: fn(&[u8]) -> BpiResult<T>,
    access: PhantomData<fn() -> A>,
}
impl<T, A> Copy for TypedEndpoint<T, A> {}
impl<T, A> Clone for TypedEndpoint<T, A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, A> TypedEndpoint<T, A> {
    pub fn endpoint(self) -> Endpoint {
        self.endpoint
    }
    /// 本地解析原始 HTTP 响应体。需先检查 HTTP 状态。
    pub fn decode(self, bytes: &[u8]) -> BpiResult<T> {
        (self.decode)(bytes).map_err(|err| self.endpoint.redact(err))
    }
}

/// 用于按名称查找与离线验证，无需保留数据或打印响应。
#[derive(Clone, Copy)]
pub struct ResponseModel {
    pub name: &'static str,
    validate: fn(&[u8]) -> BpiResult<()>,
}
impl ResponseModel {
    /// 用与强类型调用完全相同的解码器验证响应。
    pub fn validate(self, bytes: &[u8]) -> BpiResult<()> {
        (self.validate)(bytes)
    }
}

/// 该操作只承诺业务码成功，不对可选的附带数据作推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Acknowledged;

fn required<T: DeserializeOwned>(receipt: Receipt, b: &[u8]) -> BpiResult<T> {
    receipt.parse(b)?.into_payload()
}
fn optional<T: DeserializeOwned>(receipt: Receipt, b: &[u8]) -> BpiResult<Option<T>> {
    receipt.parse(b)?.into_optional_payload()
}
fn acknowledge(receipt: Receipt, b: &[u8]) -> BpiResult<Acknowledged> {
    receipt.parse::<IgnoredAny>(b)?.ensure_success()?;
    Ok(Acknowledged)
}

#[must_use]
pub struct TypedCall<'a, T, A> {
    pub(super) request: Call<'a>,
    route: TypedEndpoint<T, A>,
}

impl BpiClient {
    pub fn typed<T, A>(&self, route: TypedEndpoint<T, A>) -> TypedCall<'_, T, A> {
        TypedCall {
            request: self.api(route.endpoint),
            route,
        }
    }
}
impl<T, A> TypedCall<'_, T, A> {
    pub fn params<P: Serialize + ?Sized>(mut self, params: &P) -> BpiResult<Self> {
        self.request = self.request.params(params)?;
        Ok(self)
    }
    pub fn query<P: Serialize + ?Sized>(mut self, params: &P) -> BpiResult<Self> {
        self.request = self.request.query(params)?;
        Ok(self)
    }
    pub fn body<P: Serialize + ?Sized>(mut self, params: &P) -> BpiResult<Self> {
        self.request = self.request.body(params)?;
        Ok(self)
    }
    pub fn file(mut self, part: Part) -> BpiResult<Self> {
        self.request = self.request.file(part)?;
        Ok(self)
    }
    async fn perform(self, risk: Risk) -> BpiResult<T> {
        let bytes = self.request.response(risk).await?.bytes().await?;
        self.route.decode(&bytes).map_err(|err| match err {
            BpiError::Decode { source } => BpiError::response_decode(source, bytes),
            other => other,
        })
    }
}
impl<T> TypedCall<'_, T, Read> {
    /// 请求并解析已声明的只读响应。业务码失败或字段类型不符时返回错误。
    pub async fn read(self) -> BpiResult<T> {
        let ep = self.route.endpoint;
        if !ep.is_read() {
            return Err(invalid("只读调用与接口分类不符"));
        }
        self.perform(ep.risk()).await
    }
}
impl<T> TypedCall<'_, T, Operation> {
    /// 明确指定本次操作授权的风险。网络或解码失败后请先回查，不会自动重发。
    pub async fn execute(self, expected: Risk) -> BpiResult<T> {
        if self.route.endpoint.is_read() {
            return Err(invalid("操作与接口分类不符"));
        }
        self.perform(expected).await
    }
}
