//! 漫画书架、推荐、分类和单话元数据。图片索引沿用漫画模块的类型。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Comic {
    pub id: u64,
    pub title: String,
    pub author_name: Vec<String>,
    pub vertical_cover: Option<String>,
    pub horizontal_cover: Option<String>,
    pub evaluate: Option<String>,
    pub is_finish: Option<i64>,
    pub ep_list: Vec<Chapter>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Chapter {
    pub id: u64,
    pub short_title: String,
    pub title: String,
    pub ord: Option<f64>,
    pub is_locked: Option<bool>,
    pub pub_time: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Episode {
    pub comic_id: u64,
    pub comic_title: String,
    pub title: String,
    pub short_title: String,
    pub preview_imgs: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Subscription {
    pub comic_id: u64,
    pub title: String,
    pub author: Vec<String>,
    pub vcover: Option<String>,
    pub hcover: Option<String>,
    pub latest_ep_short_title: Option<String>,
    pub status: i64,
    pub last_ep_id: Option<u64>,
    pub latest_ep_id: Option<u64>,
    pub updated_count: Option<u64>,
    pub has_read_latest_ep: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Recommendations {
    pub seed: String,
    pub list: Vec<Recommended>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Recommended {
    pub comic_id: u64,
    pub title: String,
    pub authors: Vec<String>,
    pub img: Option<String>,
    pub description: Option<String>,
    pub vertical_cover: Option<String>,
    pub last_ep_title: Option<String>,
    pub review_score: Option<f64>,
    pub comment_total: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ComicSummary {
    pub season_id: u64,
    pub title: String,
    pub vertical_cover: String,
    pub author: Option<Vec<String>>,
    pub is_finish: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Filters {
    pub areas: Vec<Label>,
    pub orders: Vec<Label>,
    pub prices: Vec<Label>,
    pub status: Vec<Label>,
    pub styles: Vec<Label>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Label {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Updates {
    pub total: u64,
    pub list: Vec<Update>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Update {
    pub comic_id: u64,
    pub title: String,
    pub vertical_cover: Option<String>,
    pub last_ep_title: Option<String>,
}
