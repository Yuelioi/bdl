//! 综合搜索、分类搜索、课程及漫画。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct UniversalSearch {
    pub seid: String,
    pub page: u64,
    #[serde(rename = "pagesize")]
    pub page_size: u64,
    #[serde(rename = "numResults")]
    pub num_results: u64,
    #[serde(rename = "numPages")]
    pub num_pages: u64,
    pub result: Option<Vec<SearchSection>>,
    pub suggest_keyword: Option<String>,
    pub top_tlist: Option<std::collections::BTreeMap<String, u64>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SearchSection {
    pub result_type: String,
    pub data: Option<Vec<ResultItem>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ResultItem {
    pub r#type: String,
    pub id: Option<u64>,
    pub aid: Option<u64>,
    pub mid: Option<u64>,
    pub roomid: Option<u64>,
    pub season_id: Option<u64>,
    pub media_id: Option<u64>,
    pub bvid: Option<String>,
    pub title: Option<String>,
    pub pic: Option<String>,
    pub cover: Option<String>,
    pub author: Option<String>,
    pub uname: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub arcurl: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Courses {
    pub items: Vec<Course>,
    pub page: CoursePage,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct CoursePage {
    pub num: u64,
    pub size: u64,
    pub total: u64,
    pub next: bool,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Course {
    #[serde(rename = "seasonId")]
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub up_name: String,
    pub series_id: Option<u64>,
    pub ep_count: Option<u64>,
    pub subtitle: Option<String>,
    pub link: Option<String>,
    pub price_format: Option<String>,
    pub price_format_show: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct MangaSearch {
    pub total_num: u64,
    pub total_page: u64,
    pub list: Option<Vec<Comic>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Comic {
    pub id: u64,
    pub title: String,
    pub real_title: Option<String>,
    pub org_title: Option<String>,
    pub vertical_cover: Option<String>,
    pub horizontal_cover: Option<String>,
    pub author_name: Option<Vec<String>>,
    pub styles: Option<Vec<String>>,
    pub numbers: Option<u64>,
    pub is_finish: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Game {
    pub game_base_id: u64,
    pub game_name: String,
    pub icon: Option<String>,
    pub grade: Option<f64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Channels {
    pub total: u64,
    pub list: Option<Vec<Channel>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Channel {
    pub id: u64,
    pub name: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Trending {
    pub list: Vec<Keyword>,
    pub top_list: Option<Vec<Keyword>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Keyword {
    pub hot_id: u64,
    pub keyword: String,
    pub show_name: String,
    pub icon: Option<String>,
    pub word_type: Option<i64>,
    pub position: Option<u64>,
    pub heat_score: Option<u64>,
    pub score: Option<f64>,
}

#[cfg(feature = "search")]
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TypeResults {
    Items(Vec<Hit>),
    Live(crate::search::LiveData),
}

#[cfg(feature = "search")]
#[derive(Debug)]
#[non_exhaustive]
pub enum Hit {
    Video(Box<crate::search::Video>),
    Article(Box<crate::search::Article>),
    Movie(Box<crate::search::Movie>),
    Bangumi(Box<crate::search::Bangumi>),
    User(Box<crate::search::BiliUser>),
    LiveRoom(Box<crate::search::LiveRoom>),
    Host(Box<crate::search::LiveUser>),
}

#[cfg(feature = "search")]
impl<'de> Deserialize<'de> for Hit {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let item = serde_json::Value::deserialize(d)?;
        match item["type"].as_str() {
            Some("video") => serde_json::from_value(item).map(Self::Video),
            Some("article") => serde_json::from_value(item).map(Self::Article),
            Some("media_ft") => serde_json::from_value(item).map(Self::Movie),
            Some("media_bangumi") => serde_json::from_value(item).map(Self::Bangumi),
            Some("bili_user") => serde_json::from_value(item).map(Self::User),
            Some("live_room") => serde_json::from_value(item).map(Self::LiveRoom),
            Some("live_user") => serde_json::from_value(item).map(Self::Host),
            _ => return Err(D::Error::custom("未知的分类搜索结果类型")),
        }
        .map_err(D::Error::custom)
    }
}
