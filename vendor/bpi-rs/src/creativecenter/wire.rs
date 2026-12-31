//! 投稿请求含临时凭据、稿件信息或文件名。错误和日志中不保留请求地址。
use bytes::Bytes;
use reqwest::RequestBuilder;
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub(super) use crate::protocol::decode;
use crate::{BpiError, BpiResult, protocol::Receipt, transport::ReqwestTransport};

pub(super) async fn required<T: DeserializeOwned>(request: RequestBuilder) -> BpiResult<T> {
    payload(&send(request).await?)?.ok_or(BpiError::MissingData)
}

pub(super) async fn send(request: RequestBuilder) -> BpiResult<Bytes> {
    ReqwestTransport::send_private(request).await
}

pub(super) fn payload<T: DeserializeOwned>(body: &Bytes) -> BpiResult<Option<T>> {
    Receipt::Publishing.envelope(body)?.into_optional_payload()
}

/// 上传服务成功时返回专用结构，业务拒绝时仍可能返回平台错误码。
pub(super) fn check_upload(body: &Bytes) -> BpiResult<()> {
    #[derive(Deserialize)]
    struct UploadStatus {
        code: Option<i32>,
        #[serde(rename = "OK")]
        ok: Option<i32>,
    }
    let status: UploadStatus = decode(body)?;
    if let Some(code) = status.code.filter(|&c| c != 0) {
        return Err(BpiError::from_code(code));
    }
    if status.ok.is_some_and(|ok| ok != 1) {
        return Err(BpiError::unsupported_response("上传服务拒绝了请求"));
    }
    Ok(())
}

/// 只允许立即完成的内存操作。测试不创建 Tokio 运行时，也不等待网络或文件事件。
#[cfg(test)]
pub(super) fn offline<T>(work: impl Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};

    let mut context = Context::from_waker(Waker::noop());
    match std::pin::pin!(work).poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("离线模拟必须使用立即就绪的输入和响应"),
    }
}
