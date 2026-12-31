//! 投稿可用的话题及创作任务。没有进行中任务时 acts 可为空。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Topics {
    pub maxpage: u64,
    pub topics: Option<Vec<Topic>>,
    pub request_id: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Topic {
    pub topic_id: u64,
    pub topic_name: String,
    pub mission_id: Option<u64>,
    pub arc_play_vv: Option<u64>,
    pub description: Option<String>,
    pub activity_description: Option<String>,
    pub activity_text: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Missions {
    pub version: u64,
    pub pager: Page,
    pub acts: Option<Vec<Mission>>,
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
pub struct Mission {
    pub id: u64,
    pub name: Option<String>,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
}
