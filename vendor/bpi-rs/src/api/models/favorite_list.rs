//! 收藏的专栏、课程和话题。已失效的专栏只有少量元数据。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Articles {
    pub favorites: Option<Vec<Article>>,
    pub page: Page,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Page {
    pub pn: u64,
    pub ps: u64,
    pub total: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Article {
    pub id: u64,
    pub valid: bool,
    pub favorite_time: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub image_urls: Option<Vec<String>>,
    pub publish_time: Option<i64>,
    pub words: Option<u64>,
    pub author: Option<super::article::Author>,
    pub stats: Option<super::article::Stats>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Courses {
    pub items: Option<Vec<Course>>,
    pub page: super::search::CoursePage,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Course {
    pub season_id: u64,
    pub cover: String,
    pub link: String,
    pub status: String,
    pub subtitle: String,
    pub title: String,
    pub ep_count: u64,
    pub page: u64,
    pub play: u64,
    pub ctime: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Topics {
    pub topic_list: TopicList,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct TopicList {
    pub page_info: TopicPage,
    pub topic_items: Option<Vec<super::topic::Topic>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct TopicPage {
    pub cur_page_num: u64,
    pub has_more: Option<bool>,
}
