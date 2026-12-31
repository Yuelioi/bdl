//! 专栏列表条目、作者、分类与互动统计。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub summary: String,
    pub words: u64,
    pub author: Author,
    pub stats: Stats,
    pub category: Option<Category>,
    pub categories: Option<Vec<Category>>,
    pub banner_url: Option<String>,
    pub image_urls: Option<Vec<String>>,
    pub publish_time: i64,
    pub ctime: i64,
    pub mtime: i64,
    pub state: Option<i64>,
    pub score: Option<f64>,
    pub original: Option<i64>,
    pub is_like: Option<bool>,
    pub list: Option<Collection>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Author {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub fans: Option<u64>,
    pub level: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Stats {
    pub view: u64,
    pub like: u64,
    pub reply: u64,
    pub favorite: u64,
    pub share: u64,
    pub coin: u64,
    pub dislike: Option<u64>,
    pub dynamic: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Category {
    pub id: u64,
    pub name: String,
    pub parent_id: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Collection {
    pub id: u64,
    pub mid: u64,
    pub name: String,
    pub summary: Option<String>,
    pub image_url: Option<String>,
    pub articles_count: Option<u64>,
    pub read: Option<u64>,
    pub words: Option<u64>,
    pub publish_time: Option<i64>,
    pub update_time: Option<i64>,
}
