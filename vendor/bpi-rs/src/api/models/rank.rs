//! 直播、漫画、番剧及短剧榜单。未上榜的本人条目可能没有分数和排名。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalRank {
    pub list: Vec<RankedUser>,
    pub own: Option<MedalStanding>,
}

/// 本人栏位包含未上榜等文本。榜单中的实际名次仍然按整数解析。
#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalStanding {
    pub uid: u64,
    pub rank: String,
    pub score: i64,
    pub uname: String,
    pub uface: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct LiveRank {
    pub list: Vec<RankedUser>,
    pub own: Option<RankedUser>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankedUser {
    pub uid: u64,
    pub uname: Option<String>,
    pub uface: Option<String>,
    pub r#type: Option<String>,
    pub rank: Option<i64>,
    pub score: Option<i64>,
    pub trend: Option<i64>,
    pub wealth_level: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct LiveHot {
    pub count: u64,
    pub list: Vec<LiveRoom>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct LiveRoom {
    pub rank: i64,
    pub score: i64,
    pub roomid: u64,
    pub uid: u64,
    pub online: u64,
    pub title: String,
    pub uname: String,
    pub face: String,
    pub area_v2_name: String,
    pub live_status: i64,
    pub score_text: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SailingRoom {
    pub uid: u64,
    pub room_id: u64,
    pub online: u64,
    pub uname: String,
    pub title: String,
    pub face: String,
    pub is_verify: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ComicRank {
    pub title: String,
    pub description: String,
    pub current_time: String,
    pub next_time: String,
    pub list: Vec<RankedComic>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RankedComic {
    pub comic_id: u64,
    pub title: String,
    pub vertical_cover: String,
    pub author: Vec<String>,
    pub total: Option<u64>,
    pub last_ep: Option<u64>,
    pub last_rank: Option<i64>,
    pub is_finish: Option<i64>,
    pub comic_introduction: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ComicCategories {
    pub default_id: i64,
    pub list: Vec<ComicCategory>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ComicCategory {
    pub id: i64,
    pub r#type: i64,
    pub name: String,
    pub description: String,
    pub is_new: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PgcRank {
    pub list: Vec<Pgc>,
    pub note: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Pgc {
    pub rank: i64,
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub url: String,
    pub rating: String,
    pub stat: Option<PgcStats>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PgcStats {
    pub view: u64,
    pub danmaku: u64,
    pub follow: u64,
    pub series_follow: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PlayletRank {
    #[serde(rename = "rankInfoList")]
    pub rank_info_list: Vec<Playlet>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Playlet {
    pub rank: i64,
    pub title: Option<String>,
    #[serde(rename = "seasonId")]
    pub season_id: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PlayletPhases {
    #[serde(rename = "editorChoicePhaseId")]
    pub editor_choice_phase_id: u64,
    #[serde(rename = "hotPhaseList")]
    pub hot_phase_list: Vec<Phase>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Phase {
    #[serde(rename = "phaseId")]
    pub phase_id: u64,
    #[serde(rename = "phaseNum")]
    pub phase_num: u64,
    pub date: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Premium {
    pub season_list: Vec<PremiumItem>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PremiumItem {
    pub season_id: u64,
    pub first_ep_id: u64,
    pub rank: i64,
    pub title: String,
    pub cover: String,
    pub url: String,
    pub rating: String,
    pub sub_title: Option<String>,
    pub partition: Option<String>,
}
