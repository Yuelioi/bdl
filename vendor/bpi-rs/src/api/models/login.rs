//! 登录和账号保护的协议响应。服务端给出的状态仍须由调用方确认，凭据信息不实现调试输出。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct PasswordKey {
    pub hash: String,
    pub key: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct LoginReceipt {
    pub status: i64,
    pub url: Option<String>,
    pub message: Option<String>,
    pub refresh_token: Option<String>,
    pub timestamp: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct QrCode {
    pub url: String,
    #[serde(rename = "oauthKey")]
    pub oauth_key: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct TvCode {
    pub url: String,
    pub auth_code: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct TvReceipt {
    pub token_info: AppToken,
    pub cookie_info: Option<Cookies>,
    pub mid: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct AppToken {
    pub mid: u64,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Cookies {
    pub cookies: Vec<Cookie>,
    pub domains: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub expires: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Captcha {
    pub token: String,
    pub r#type: Option<String>,
    pub geetest: Option<Challenge>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Challenge {
    pub challenge: String,
    pub gt: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct VerificationInfo {
    pub mid: Option<u64>,
    pub tel: String,
    pub has_pwd: Option<bool>,
    pub has_email: Option<bool>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct SessionReceipt {
    pub refresh_token: String,
    pub url: Option<String>,
    pub timestamp: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Exchange {
    pub exchange_code: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct SmsReceipt {
    pub captcha_key: String,
}

#[non_exhaustive]
pub enum QrState {
    Pending(i32),
    Confirmed { url: String },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum QrData {
    Status(i32),
    Link { url: String },
}

#[derive(Deserialize)]
struct QrResponse {
    status: bool,
    data: QrData,
    code: Option<i32>,
}

pub(crate) fn decode_qr(b: &[u8]) -> crate::BpiResult<QrState> {
    let response: QrResponse = serde_json::from_slice(b)?;

    if let Some(code) = response.code.filter(|v| *v != 0) {
        return Err(crate::BpiError::from_code(code));
    }

    match (response.status, response.data) {
        (true, QrData::Link { url }) if !url.is_empty() => Ok(QrState::Confirmed { url }),
        (false, QrData::Status(code)) => Ok(QrState::Pending(code)),
        _ => Err(crate::BpiError::parse("二维码登录状态和数据矛盾")),
    }
}
