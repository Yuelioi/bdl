//! 动态信息流和详情使用相同的具名模块。图文详情的有序模块列表属于另一份协议。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DynamicModules {
    pub module_author: Option<Author>,
    pub module_dynamic: Option<Content>,
    pub module_stat: Option<Statistics>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Author {
    pub mid: Option<u64>,
    pub name: Option<String>,
    pub face: Option<String>,
    pub jump_url: Option<String>,
    pub pub_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Content {
    pub desc: Option<Text>,
    pub major: Option<Major>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Text {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Major {
    pub r#type: String,
    pub opus: Option<Opus>,
    pub archive: Option<Video>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Video {
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub desc: Option<String>,
    pub jump_url: Option<String>,
    pub duration_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Opus {
    pub title: Option<String>,
    pub jump_url: String,
    pub summary: Option<Text>,
    pub pics: Option<Vec<Image>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Image {
    pub url: String,
    pub width: u64,
    pub height: u64,
    pub size: f64,
    pub live_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Statistics {
    pub comment: Option<Counter>,
    pub forward: Option<Counter>,
    pub like: Option<Counter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Counter {
    pub count: u64,
    pub status: Option<bool>,
    pub forbidden: Option<bool>,
}
