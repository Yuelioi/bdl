// --- API 结构体 ---

use crate::BilibiliRequest;
use crate::BpiError;
use crate::BpiResult;
use crate::message::MessageClient;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::json;
use uuid::Uuid;

/// 未读私信数数据

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SingleUnreadData {
    pub unfollow_unread: u32,
    pub follow_unread: u32,
    pub unfollow_push_msg: u32,
    pub dustbin_push_msg: u32,
    pub dustbin_unread: u32,
    pub biz_msg_unfollow_unread: u32,
    pub biz_msg_follow_unread: u32,
    pub custom_unread: u32,
}

/// 发送私信的响应数据
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SendMsgData {
    pub msg_key: Option<u64>,
    pub e_infos: Option<Vec<EmojiInfo>>,
    pub msg_content: Option<String>,
    pub key_hit_infos: Option<KeyHitInfos>,
}

/// 表情信息
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmojiInfo {
    pub text: String,
    pub uri: String,
    pub size: u32,
    pub gif_url: Option<String>,
}

/// 触发的提示信息
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KeyHitInfos {
    pub toast: Option<String>,
    pub rule_id: Option<u64>,
    pub high_text: Option<Vec<Value>>, // 具体结构待补充
}

/// 发送的图片格式
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Image {
    pub url: String,
    pub height: u64,
    pub width: u64,
    #[serde(rename = "imageType")]
    pub image_type: Option<String>,
    pub original: Option<u64>, // 1 代表是原图
    pub size: f64,
}

/// 私信消息类型
pub enum MessageType {
    /// 文本消息，内容为纯文本
    Text(String),
    /// 图片消息，内容为JSON字符串
    Image(Image),
}

/// 发送私信的参数。
pub struct MessageSendParams {
    receiver_id: u64,
    receiver_type: u32,
    message_type: MessageType,
}

impl MessageSendParams {
    pub fn new(receiver_id: u64, receiver_type: u32, message_type: MessageType) -> BpiResult<Self> {
        if receiver_id == 0 {
            return Err(BpiError::invalid_parameter(
                "receiver_id",
                "id must be non-zero",
            ));
        }
        if !matches!(receiver_type, 1 | 2) {
            return Err(BpiError::invalid_parameter(
                "receiver_type",
                "value must be 1 or 2",
            ));
        }

        if let MessageType::Text(text) = &message_type {
            if text.trim().is_empty() {
                return Err(BpiError::invalid_parameter(
                    "message",
                    "text cannot be blank",
                ));
            }
            if serde_json::to_string(&json!({"content": text}))?.len() > 2000 {
                return Err(BpiError::invalid_parameter(
                    "message",
                    "encoded text exceeds 2000 bytes",
                ));
            }
        }

        Ok(Self {
            receiver_id,
            receiver_type,
            message_type,
        })
    }

    /// 构造文本私信参数。按嵌套 JSON 的 UTF-8 字节数限制长度，保留正文空白。
    pub fn text(receiver_id: u64, text: impl Into<String>) -> BpiResult<Self> {
        Self::new(receiver_id, 1, MessageType::Text(text.into()))
    }

    pub(crate) fn request_parts(
        &self,
        sender_uid: &str,
        csrf: &str,
        dev_id: &str,
        timestamp: i64,
    ) -> BpiResult<SendRequestParts> {
        let msg_type = match self.message_type {
            MessageType::Text(_) => 1,
            MessageType::Image(_) => 2,
        };
        let content = match &self.message_type {
            MessageType::Text(text) => json!({"content": text}).to_string(),
            MessageType::Image(image) => serde_json::to_string(image)?,
        };
        let form = vec![
            ("msg[sender_uid]", sender_uid.into()),
            ("msg[receiver_id]", self.receiver_id.to_string()),
            ("msg[receiver_type]", self.receiver_type.to_string()),
            ("msg[msg_type]", msg_type.to_string()),
            ("msg[msg_status]", "0".into()),
            ("msg[dev_id]", dev_id.into()),
            ("msg[timestamp]", timestamp.to_string()),
            ("msg[new_face_version]", "1".into()),
            ("msg[content]", content),
            ("csrf", csrf.into()),
            ("csrf_token", csrf.into()),
            ("build", "0".into()),
            ("mobi_app", "web".into()),
        ];
        let query = vec![
            ("w_sender_uid", sender_uid.into()),
            ("w_receiver_id", self.receiver_id.to_string()),
            ("w_dev_id", dev_id.into()),
        ];
        Ok(SendRequestParts { form, query })
    }
}

pub(crate) struct SendRequestParts {
    pub form: Vec<(&'static str, String)>,
    pub query: Vec<(&'static str, String)>,
}

impl<'a> MessageClient<'a> {
    /// 发送私信（mutating），需要 Cookie、CSRF 和 WBI；不会自动重试。
    ///
    /// 成功响应可能带提示信息；调用者应核对 msg_key 再确认发送结果。
    /// 网络失败时不要盲目重试，可读取会话记录核对，避免重复发送。
    ///
    /// ```no_run
    /// # async fn example(client: &bpi_rs::BpiClient) -> bpi_rs::BpiResult<()> {
    /// let params = bpi_rs::message::MessageSendParams::text(1_000_001, "收到")?;
    /// let _result = client.message().send(params).await?;
    /// # Ok(()) }
    /// ```
    pub async fn send(&self, params: MessageSendParams) -> BpiResult<SendMsgData> {
        let session = self.client.session();
        let csrf = session.csrf()?;
        let sender_uid = &session
            .get_account()
            .ok_or(BpiError::auth("未登录"))?
            .dede_user_id;
        let dev_id = Uuid::new_v4().to_string();
        let timestamp = Utc::now().timestamp();

        let parts = params.request_parts(sender_uid, &csrf, &dev_id, timestamp)?;
        let signed_params = self.client.sign_wbi_params(parts.query).await?;
        session.ensure_current()?;

        // 发送请求
        session
            .post("https://api.vc.bilibili.com/web_im/v1/web_im/send_msg")
            .query(&signed_params)
            .form(&parts.form)
            .send_bpi_payload("message.private.send")
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::probe::contract::HttpMethod;
    use crate::probe::endpoint_contract::EndpointContract;
    use crate::{ApiEnvelope, BpiResult};

    fn contract() -> BpiResult<EndpointContract> {
        EndpointContract::from_slice(include_bytes!(
            "../../tests/contracts/message/read/single-unread/contract.json"
        ))
    }

    #[test]
    fn message_single_unread_contract_matches_endpoint_request() -> BpiResult<()> {
        let contract = contract()?;

        assert_eq!(contract.name, "message.single_unread");
        assert_eq!(contract.request.method, HttpMethod::Get);
        assert_eq!(
            contract.request.url.as_str(),
            "https://api.vc.bilibili.com/session_svr/v1/session_svr/single_unread"
        );
        assert_eq!(
            contract.request.query.get("build").map(String::as_str),
            Some("0")
        );
        assert_eq!(
            contract.request.query.get("mobi_app").map(String::as_str),
            Some("web")
        );
        assert_eq!(
            contract
                .request
                .query
                .get("unread_type")
                .map(String::as_str),
            Some("0")
        );
        assert_eq!(
            contract
                .request
                .query
                .get("show_unfollow_list")
                .map(String::as_str),
            Some("0")
        );
        assert_eq!(
            contract
                .request
                .query
                .get("show_dustbin")
                .map(String::as_str),
            Some("0")
        );
        assert_eq!(contract.cases.len(), 3);
        assert_eq!(contract.cases[0].response.api_code, Some(-101));
        assert_eq!(
            contract.cases[0].response.error.as_deref(),
            Some("requires_login")
        );
        assert_eq!(
            contract.cases[1].response.rust_model.as_deref(),
            Some("SingleUnreadData")
        );
        Ok(())
    }

    #[test]
    fn message_single_unread_response_fixtures_parse_declared_model() -> BpiResult<()> {
        let err = ApiEnvelope::<serde_json::Value>::from_slice(include_bytes!(
            "../../tests/contracts/message/read/single-unread/responses/anonymous.requires_login.json"
        ))
        .and_then(ApiEnvelope::ensure_success)
        .unwrap_err();
        assert!(err.requires_login());

        let payload = ApiEnvelope::<SingleUnreadData>::from_slice(include_bytes!(
            "../../tests/contracts/message/read/single-unread/responses/authenticated.success.json"
        ))?
        .into_payload()?;

        assert_eq!(payload.follow_unread, 0);
        assert_eq!(payload.unfollow_unread, 0);
        Ok(())
    }

    fn local_probe_body(profile: &str) -> Option<serde_json::Value> {
        let path =
            format!("target/bpi-probe-runs/message/read/single-unread/{profile}.response.json");
        let bytes = std::fs::read(path).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        value
            .get("response")
            .and_then(|response| response.get("body"))
            .cloned()
    }

    #[test]
    fn message_single_unread_model_matches_local_probe_outputs_when_available() -> BpiResult<()> {
        for profile in ["anonymous", "normal", "vip"] {
            let Some(body) = local_probe_body(profile) else {
                continue;
            };

            if profile == "anonymous" {
                let err = serde_json::from_value::<ApiEnvelope<serde_json::Value>>(body)?
                    .ensure_success()
                    .unwrap_err();
                assert!(err.requires_login());
                continue;
            }

            let payload =
                serde_json::from_value::<ApiEnvelope<SingleUnreadData>>(body)?.into_payload()?;
            let _total_unread =
                payload.follow_unread + payload.unfollow_unread + payload.biz_msg_follow_unread;
        }
        Ok(())
    }
}
