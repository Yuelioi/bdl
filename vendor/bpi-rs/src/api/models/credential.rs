//! 登录态刷新端点的回执。不实现调试输出，也不会自动刷新登录或写入账号文件。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct CookieState {
    pub refresh: bool,
    pub timestamp: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RefreshReceipt {
    pub refresh_token: String,
    pub status: Option<i64>,
    pub message: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RefreshPage {
    pub refresh_csrf: String,
}

pub(crate) fn decode_page(bytes: &[u8]) -> crate::BpiResult<RefreshPage> {
    let html =
        std::str::from_utf8(bytes).map_err(|_| crate::BpiError::parse("刷新页面编码错误"))?;

    let token = html
        .split_once(r#"<div id="1-name">"#)
        .and_then(|(_, s)| s.split_once("</div>"))
        .map(|(value, _)| value.trim())
        .filter(|s| !s.is_empty() && !s.contains(['<', '>']))
        .ok_or(crate::BpiError::MissingData)?;

    Ok(RefreshPage {
        refresh_csrf: token.to_owned(),
    })
}
