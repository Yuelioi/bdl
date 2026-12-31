//! 分区热门标签与榜单。榜单的 aid 字段是十进制字符串。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tags {
    pub rid: u64,
    pub tags: Vec<Tag>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tag {
    pub tag_id: u64,
    pub tag_name: String,
    pub highlight: i64,
    pub is_atten: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RankEntry {
    pub aid: String,
    pub bvid: String,
    pub title: String,
    pub author: String,
    pub pic: String,
    pub description: String,
    pub duration: String,
    pub mid: u64,
    pub play: u64,
    pub coins: u64,
    pub favorites: u64,
    pub review: u64,
    pub video_review: u64,
    pub pts: i64,
    pub typename: Option<String>,
    pub create: Option<String>,
    pub redirect_url: Option<String>,
}
