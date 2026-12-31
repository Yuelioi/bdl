//! HTTP 成功只代表收到响应。标准回执先确认业务码，再按成功模型解析数据。
//! 错误回执常有与成功类型不兼容的 data，不能用反序列化错误覆盖业务错误。
use crate::response::RawEnvelope;
use crate::{ApiEnvelope, BpiError, BpiResult};
use bytes::Bytes;
use serde::de::{DeserializeOwned, IgnoredAny};

#[cfg(feature = "creativecenter")]
pub(crate) fn decode<T: DeserializeOwned>(body: &Bytes) -> BpiResult<T> {
    serde_json::from_slice(body).map_err(|err| BpiError::response_decode(err, body.clone()))
}

#[derive(Clone, Copy)]
pub(crate) enum Receipt {
    Standard,
    /// 创作中心只认 code，失败消息可能包含用户输入或临时地址。
    #[cfg(any(feature = "creativecenter", feature = "api"))]
    Publishing,
}

impl Receipt {
    pub(crate) fn envelope<T: DeserializeOwned>(self, body: &Bytes) -> BpiResult<ApiEnvelope<T>> {
        self.parse(body)
            .map_err(|err| BpiError::response_decode(err, body.clone()))
    }

    pub(crate) fn parse<T: DeserializeOwned>(
        self,
        body: &[u8],
    ) -> serde_json::Result<ApiEnvelope<T>> {
        let head: RawEnvelope<IgnoredAny> = serde_json::from_slice(body)?;
        let code = match self {
            Self::Standard => head.business_code(),
            #[cfg(any(feature = "creativecenter", feature = "api"))]
            Self::Publishing => head.code.filter(|_| head.business_code().is_some()),
        }
        .ok_or_else(|| {
            <serde_json::Error as serde::de::Error>::custom(
                "业务状态缺失或冲突，结果未确认，请先核实",
            )
        })?;
        if code == 0 {
            return serde_json::from_slice(body);
        }
        let message = match self {
            Self::Standard => head
                .message
                .or(head.msg)
                .or(head.show_msg)
                .unwrap_or_default(),
            #[cfg(any(feature = "creativecenter", feature = "api"))]
            Self::Publishing => String::new(),
        };
        Ok(ApiEnvelope {
            code,
            data: None,
            message,
            status: head.status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_receipt_never_confirms_a_write() {
        for raw in [
            r#"{}"#,
            r#"{"message":"failure"}"#,
            r#"{"status":false}"#,
            r#"{"data":123}"#,
            r#"{"code":null}"#,
            r#"{"code":0,"errno":-101}"#,
        ] {
            let body = Bytes::from_static(raw.as_bytes());
            assert!(Receipt::Standard.envelope::<u64>(&body).is_err());
            assert!(ApiEnvelope::<u64>::from_slice(&body).is_err());
        }
    }
    #[test]
    fn direct_and_transport_decoders_preserve_the_business_error() -> BpiResult<()> {
        let bytes = Bytes::from_static(br#"{"code":-101,"data":"different error shape"}"#);
        let direct = ApiEnvelope::<u64>::from_slice(&bytes)?;
        let http = Receipt::Standard.envelope::<u64>(&bytes)?;
        for envelope in [direct, http] {
            assert_eq!(envelope.into_payload().unwrap_err().code(), Some(-101));
        }
        Ok(())
    }

    #[test]
    fn optional_refers_to_data_only() -> BpiResult<()> {
        for raw in [r#"{"code":0}"#, r#"{"errno":0,"data":null}"#] {
            let body = Bytes::from_static(raw.as_bytes());
            assert_eq!(
                Receipt::Standard
                    .envelope::<u64>(&body)?
                    .into_optional_payload()?,
                None
            );
        }
        Ok(())
    }
    #[cfg(any(feature = "creativecenter", feature = "api"))]
    #[test]
    fn publishing_requires_code_and_does_not_echo_input() -> BpiResult<()> {
        assert!(
            Receipt::Publishing
                .envelope::<u64>(&Bytes::from_static(br#"{"errno":0}"#))
                .is_err()
        );
        let body = Bytes::from_static(br#"{"code":-101,"message":"private-title","data":false}"#);
        let err = Receipt::Publishing
            .envelope::<u64>(&body)?
            .into_optional_payload()
            .unwrap_err();
        assert_eq!(err.code(), Some(-101));
        assert!(!format!("{err:?}").contains("private-title"));
        Ok(())
    }
}
