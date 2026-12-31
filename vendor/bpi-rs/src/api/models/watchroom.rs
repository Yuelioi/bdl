//! 一起看房间与当前剧集。房间和成员数据可能涉及私密信息。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RoomInfo {
    pub room_id: u64,
    pub season_id: Option<u64>,
    pub episode_id: Option<u64>,
    pub owner_mid: Option<u64>,
    pub is_open: Option<i64>,
    pub status: Option<i64>,
    pub progress: Option<u64>,
    pub members: Option<Vec<Member>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Member {
    pub mid: u64,
    pub name: Option<String>,
    pub face: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Season {
    pub season_id: u64,
    pub title: Option<String>,
    pub cover: Option<String>,
    pub episodes: Option<Vec<Episode>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Episode {
    pub id: u64,
    pub aid: Option<u64>,
    pub cid: Option<u64>,
    pub title: Option<String>,
    pub long_title: Option<String>,
    pub cover: Option<String>,
}
