//! 直播分区列表。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Rooms {
    pub list: Vec<Room>,
    pub has_more: Option<i64>,
    pub count: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Room {
    pub roomid: u64,
    pub uid: u64,
    pub uname: String,
    pub title: String,
    pub face: Option<String>,
    pub cover: Option<String>,
    pub area_name: Option<String>,
    pub online: Option<u64>,
}
