//! 标签与相关动态。标签计数及状态沿用协议的数值含义。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Feed {
    pub has_more: i64,
    pub cards: Option<Vec<super::user::DynamicItem>>,
    pub offset: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Similar {
    pub tag_id: u64,
    pub tag_name: String,
    pub cover: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tag {
    pub tag_id: u64,
    pub tag_name: String,
    pub cover: String,
    pub content: String,
    pub head_cover: Option<String>,
    pub short_content: Option<String>,
    pub state: i64,
    pub r#type: i64,
    pub ctime: i64,
    pub likes: Option<u64>,
    pub hates: Option<u64>,
    pub is_atten: i64,
    pub count: Counts,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Counts {
    pub atten: u64,
    pub r#use: u64,
    pub view: u64,
}
