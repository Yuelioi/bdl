//! 用户空间、关注、创作记录与历史。历史进度 -1 表示播完，增量、等级上限和状态均保留有符号值。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Articles {
    pub count: u64,
    pub pn: u64,
    pub ps: u64,
    pub articles: Option<Vec<super::article::Article>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ArticleCollections {
    pub total: u64,
    pub lists: Option<Vec<super::article::Collection>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Audio {
    #[serde(rename = "curPage")]
    pub cur_page: u64,
    #[serde(rename = "pageCount")]
    pub page_count: u64,
    #[serde(rename = "pageSize")]
    pub page_size: u64,
    #[serde(rename = "totalSize")]
    pub total_size: u64,
    pub data: Option<Vec<super::audio::Song>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Season {
    pub info: SeasonInfo,
    pub medias: Option<Vec<SeasonMedia>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SeasonInfo {
    pub id: u64,
    pub media_count: u64,
    pub title: String,
    pub cover: String,
    pub intro: String,
    pub season_type: Option<i64>,
    pub upper: Publisher,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SeasonMedia {
    pub id: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub duration: u64,
    pub pubtime: i64,
    pub upper: Publisher,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Publisher {
    pub mid: u64,
    pub name: String,
    pub face: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct LegacyFeed {
    pub has_more: i64,
    pub cards: Option<Vec<DynamicItem>>,
    pub next_offset: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct DynamicItem {
    pub card: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Events {
    pub total: u64,
    pub items: Option<Vec<Event>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Event {
    pub id: u64,
    pub name: String,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ExperienceLog {
    pub count: u64,
    pub list: Option<Vec<ExperienceEntry>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ExperienceEntry {
    pub delta: i64,
    pub reason: String,
    pub time: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MoralLog {
    pub count: u64,
    pub moral: i64,
    pub list: Option<Vec<MoralEntry>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MoralEntry {
    pub delta: i64,
    pub reason: String,
    pub time: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Relationships {
    pub re_version: u64,
    pub list: Option<Vec<Account>>,
    pub total: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MutualRelationships {
    pub re_version: String,
    pub list: Option<Vec<Account>>,
    pub total: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Account {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub sign: String,
    pub mtime: i64,
    pub attribute: i64,
    pub special: i64,
    pub tag: Option<Vec<i64>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Relation {
    pub relation: Direction,
    pub be_relation: Direction,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Direction {
    pub mid: u64,
    pub attribute: i64,
    pub special: i64,
    pub mtime: i64,
    pub tag: Option<Vec<i64>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct HistoryEntry {
    pub aid: u64,
    pub cid: u64,
    pub bvid: String,
    pub title: String,
    pub pic: String,
    pub business: String,
    pub owner: Publisher,
    pub duration: u64,
    pub view_at: i64,
    pub progress: i64,
    pub device: Option<i64>,
    pub favorite: Option<bool>,
    pub page: Option<HistoryPart>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct HistoryPart {
    pub cid: u64,
    pub page: u64,
    pub part: String,
    pub duration: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct JuryMember {
    pub status: i64,
    pub apply_status: i64,
    pub allow_apply: bool,
    pub case_total: u64,
    pub term_end: i64,
    pub uname: Option<String>,
    pub face: Option<String>,
    pub err_msg: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct FeaturedVideo {
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub pic: String,
    pub cid: Option<u64>,
    pub duration: Option<u64>,
    pub pubdate: Option<i64>,
    pub reason: Option<String>,
    pub desc: Option<String>,
    pub owner: Option<Publisher>,
    pub stat: Option<super::bangumi::VideoStats>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct MediaList {
    pub has_more: bool,
    pub total_count: u64,
    pub next_start_key: String,
    pub media_list: Option<Vec<Media>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Media {
    pub id: u64,
    #[serde(rename = "bv_id")]
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub intro: String,
    pub link: Option<String>,
    pub short_link: Option<String>,
    pub duration: u64,
    pub pubtime: i64,
    pub progress_percent: Option<i64>,
    pub upper: Option<Publisher>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Profile {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub sign: String,
    pub level: u64,
    pub moral: i64,
    pub follower: u64,
    pub following: u64,
    pub level_exp: Level,
    pub vip: Option<Vip>,
    pub official: Option<Official>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Level {
    pub current_level: u64,
    pub current_exp: u64,
    pub current_min: u64,
    pub next_exp: i64,
    pub level_up: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Vip {
    pub status: i64,
    pub r#type: i64,
    pub due_date: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Official {
    pub r#type: i64,
    pub role: i64,
    pub title: String,
    pub desc: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Courses {
    pub page: super::search::CoursePage,
    pub items: Option<Vec<Course>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Course {
    pub season_id: u64,
    pub title: String,
    pub cover: Option<String>,
    pub link: Option<String>,
    pub subtitle: Option<String>,
    pub ep_count: Option<u64>,
    pub play: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Reservation {
    pub id: u64,
    pub title: String,
    pub stime: i64,
    pub etime: i64,
    pub total: Option<u64>,
    pub is_follow: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct FanRanking {
    pub summary: Summary,
    pub rank_list: RankList,
    pub source: Option<Sources>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Summary {
    pub total: u64,
    pub active: Option<i64>,
    pub inc: Option<i64>,
    pub act_diff: Option<i64>,
    pub live_coin: Option<i64>,
    pub inter: Option<i64>,
    pub new_inter: Option<i64>,
    pub medal: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankList {
    pub video_play: Option<Vec<RankedFollower>>,
    pub video_act: Option<Vec<RankedFollower>>,
    pub dynamic_act: Option<Vec<RankedFollower>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankedFollower {
    pub mid: u64,
    pub photo: String,
    pub uname: String,
    pub relation: i64,
    pub receive_date: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Sources {
    pub article: Option<i64>,
    pub audio: Option<i64>,
    pub live: Option<i64>,
    pub main: Option<i64>,
    pub other: Option<i64>,
    pub space: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct LikeImage {
    pub up_like_img: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Questions {
    pub up_info: Creator,
    pub identity_state: i64,
    pub up_open_state: i64,
    pub up_qa_state: i64,
    pub server_time: i64,
    pub allow_private: bool,
    pub is_all: bool,
    pub qa_list: Option<Vec<Question>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Creator {
    pub mid: u64,
    pub nickname: String,
    pub face: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Question {
    pub qa_id: u64,
    pub question: Option<String>,
    pub answer: Option<String>,
    pub ctime: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tags {
    pub pn: u64,
    pub ps: u64,
    pub total: u64,
    pub tags: Option<Vec<Tag>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tag {
    pub tag_id: u64,
    pub tag_name: String,
    pub cover: String,
}
