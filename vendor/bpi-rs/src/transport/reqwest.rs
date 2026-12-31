use tokio::time::Instant;

use reqwest::{Client, RequestBuilder};

use crate::{BpiError, BpiResult};

use super::{RequestMetadata, ResponseMetadata, TransportResponse, observer};

/// 复用一个连接池，统一检查 HTTP 状态。业务响应由协议层处理。
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: Client,
}

impl ReqwestTransport {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// 需要 Cookie 等响应头的登录接口也使用相同的 HTTP 状态与错误处理。
    pub(crate) async fn send_checked(builder: RequestBuilder) -> BpiResult<reqwest::Response> {
        Self::send_observed(builder, None).await
    }

    async fn send_observed(
        builder: RequestBuilder,
        permit: Option<&mut (dyn observer::RequestPermit + 'static)>,
    ) -> BpiResult<reqwest::Response> {
        let response = builder.send().await?;
        if let Some(permit) = permit {
            permit.observe(response.status().as_u16(), response.headers(), &[])?;
        }
        if !response.status().is_success() {
            return Err(BpiError::http(response.status().as_u16()));
        }
        Ok(response)
    }

    /// 私密请求不得把路径、临时签名、文件名或正文传给日志。
    #[cfg(feature = "creativecenter")]
    pub(crate) async fn send_private(builder: RequestBuilder) -> BpiResult<bytes::Bytes> {
        Ok(Self::send_checked(builder).await?.bytes().await?)
    }

    pub async fn send_request_builder(
        builder: RequestBuilder,
        endpoint: &str,
    ) -> BpiResult<TransportResponse> {
        let retry = if observer::retry_transient_get()
            && RequestMetadata::from_builder(&builder, endpoint)
                .is_some_and(|metadata| metadata.method == reqwest::Method::GET)
        {
            builder.try_clone()
        } else {
            None
        };
        let result = Self::send_once(builder, endpoint).await;
        let transient = result.as_ref().is_err_and(|error| match error {
            BpiError::Transport { source } => source.is_timeout() || source.is_connect(),
            BpiError::Http { status } | BpiError::HttpStatus { status } => {
                matches!(status, 502 | 503 | 504)
            }
            _ => false,
        });
        if transient && let Some(retry) = retry {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            return Self::send_once(retry, endpoint).await;
        }
        result
    }

    async fn send_once(builder: RequestBuilder, endpoint: &str) -> BpiResult<TransportResponse> {
        let mut permit = observer::before().await?;
        tracing::info!(endpoint, "发送请求");
        let start = Instant::now();
        let response = Self::send_observed(builder, permit.as_deref_mut()).await?;
        let status = response.status();
        let observed = permit.map(|permit| (permit, response.headers().clone()));
        let body = response.bytes().await?;
        if let Some((mut permit, headers)) = observed {
            permit.observe(status.as_u16(), &headers, &body)?;
        }
        let duration = start.elapsed();
        tracing::info!(
            endpoint,
            status = status.as_u16(),
            duration_ms = duration.as_millis(),
            "已收到 HTTP 响应"
        );

        Ok(TransportResponse {
            metadata: ResponseMetadata {
                status: status.as_u16(),
                duration,
                api_code: None,
            },
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reqwest_transport_exposes_inner_client() {
        let client = Client::new();
        let transport = ReqwestTransport::new(client);

        let _ = transport.client();
    }
}
