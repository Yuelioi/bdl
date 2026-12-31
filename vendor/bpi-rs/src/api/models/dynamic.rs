//! 动态发布、草稿及旧版互动列表。最新动态详情和转发列表可使用 dynamic 客户端。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Drafts {
    pub drafts: Option<Vec<Draft>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Draft {
    pub draft_id: String,
    pub publish_time: i64,
    pub r#type: i64,
    pub uid: Option<u64>,
    /// 平台保存的草稿 JSON 字符串。可能包含未公开内容，不应直接记录或转发。
    pub request: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct DraftReceipt {
    pub draft_id: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct SubmitCheck {
    pub can_submit: bool,
    pub message: Option<String>,
}
