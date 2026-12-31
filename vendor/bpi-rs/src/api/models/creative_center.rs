//! 创作中心数据、稿件版本和评论管理。增长量可为负，比例可为小数。仅展示统计量时也保留空报表与无增量的区别。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Revision {
    pub id: u64,
    pub aid: u64,
    pub mid: u64,
    pub bvid: String,
    pub title: String,
    pub content: String,
    pub tag: String,
    pub cover: String,
    pub ctime: i64,
    pub videos: Option<Vec<RevisionPart>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RevisionPart {
    pub aid: u64,
    pub cid: u64,
    pub index: u64,
    pub bvid: String,
    pub title: String,
    pub desc: Option<String>,
    pub filename: Option<String>,
    pub status_desc: Option<String>,
    pub fail_desc: Option<String>,
    pub duration: u64,
    pub status: i64,
    pub ctime: i64,
    pub xcode_state: Option<i64>,
    pub fail_code: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Pages {
    pub archive: Archive,
    pub part_list: Vec<Part>,
    pub accept_ass: bool,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Archive {
    pub aid: u64,
    pub mid: u64,
    pub bvid: String,
    pub title: String,
    pub state: i64,
    pub primary_state: Option<i64>,
    pub primary_region: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Part {
    pub cid: u64,
    pub part_id: u64,
    pub part_name: String,
    pub duration: u64,
    pub status: i64,
    pub dm_modified: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Comments {
    pub page: super::audio::Page,
    pub list: Option<Vec<Reply>>,
    pub always_translate: Option<bool>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Reply {
    pub rpid: u64,
    pub oid: u64,
    pub mid: u64,
    pub bvid: Option<String>,
    pub title: Option<String>,
    pub root: u64,
    pub parent: u64,
    pub like: u64,
    pub count: u64,
    pub ctime: i64,
    pub state: i64,
    pub r#type: i64,
    pub content: Comment,
    pub member: Option<Commenter>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Comment {
    pub message: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Commenter {
    pub mid: String,
    pub uname: String,
    pub avatar: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct DanmakuPage {
    pub page: super::audio::Page,
    pub result: Option<Vec<Danmaku>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Danmaku {
    pub id: u64,
    pub oid: u64,
    pub mid: u64,
    pub msg: String,
    pub progress: i64,
    pub state: i64,
    pub ctime: i64,
    pub mode: Option<i64>,
    pub pool: Option<i64>,
    pub bvid: Option<String>,
    pub title: Option<String>,
    pub uname: Option<String>,
    pub color: Option<String>,
    pub mid_hash: Option<String>,
    pub aid: Option<u64>,
    pub fontsize: Option<u64>,
    pub like_count: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArticleRank {
    pub id: u64,
    pub title: String,
    pub view: Option<u64>,
    pub reply: Option<u64>,
    pub like: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArticleSources {
    pub list: Vec<ArticleSource>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArticleSource {
    pub name: String,
    pub count: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArticlePage {
    pub count: u64,
    pub articles: Option<Vec<ArticleReview>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArticleReview {
    pub id: u64,
    pub title: String,
    pub state: i64,
    pub publish_time: Option<i64>,
    pub ctime: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Trend {
    pub tendency: Vec<Point>,
    pub data_tendency: Option<std::collections::BTreeMap<String, Vec<Point>>>,
    pub tendency_rank: Option<Vec<RankDay>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Point {
    pub date_key: u64,
    pub total_inc: i64,
    pub sub_total_inc: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankDay {
    pub date_key: u64,
    pub arc_ranks: Option<Vec<RankedArchive>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankedArchive {
    pub avid: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub rn: u64,
    pub daily: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Fans {
    pub all_fans: u64,
    pub log_date: u64,
    pub all_fans_acc: i64,
    pub follow: i64,
    pub follow_last: i64,
    pub unfollow: i64,
    pub unfollow_last: i64,
    pub interact_fans: i64,
    pub interact_fans_per: f64,
    pub interact_pass_per: f64,
    pub over_peer_percent: f64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Playback {
    pub arc_play_list: Vec<PlayMetrics>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct PlayMetrics {
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub ctime: i64,
    pub duration: u64,
    pub view: u64,
    pub avg_duration: f64,
    pub avg_play_time_value: f64,
    pub rate: f64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct VideoSources {
    pub play_inc: i64,
    pub audience_proportion: Audience,
    pub play_proportion: Platforms,
    pub single_arc_inc: Option<Vec<ArchiveDelta>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Audience {
    pub fans: f64,
    pub guest: f64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Platforms {
    pub android: f64,
    pub h5: f64,
    pub ios: f64,
    pub pc: f64,
    pub tv: f64,
    pub out: f64,
    pub other: f64,
    pub new_h5: Option<f64>,
    pub new_mobile: Option<f64>,
    pub new_others: Option<f64>,
    pub new_ott: Option<f64>,
    pub new_pc: Option<f64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ArchiveDelta {
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub ptime: i64,
    pub daytime: i64,
    pub incr: i64,
    pub interactive: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Survey {
    pub total_inc: i64,
    pub arc_inc: Option<Vec<ArchiveDelta>>,
    pub type_rank: Option<std::collections::BTreeMap<String, i64>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Comparison {
    pub avs: i64,
    pub fans: i64,
    pub like: i64,
    pub new_fans: i64,
    pub play: i64,
    pub replydm: i64,
    pub avs_mid: f64,
    pub avs_pass_peer: f64,
    pub like_mid: f64,
    pub like_pass_peer: f64,
    pub new_fans_mid: f64,
    pub new_fans_pass_peer: f64,
    pub play_mid: f64,
    pub play_pass_peer: f64,
    pub replydm_mid: f64,
    pub replydm_pass_peer: f64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Overview {
    pub log_date: u64,
    pub play: i64,
    pub play_last: i64,
    pub coin: i64,
    pub coin_last: i64,
    pub comment: i64,
    pub comment_last: i64,
    pub dm: i64,
    pub dm_last: i64,
    pub fan: i64,
    pub fan_last: i64,
    pub fav: i64,
    pub fav_last: i64,
    pub like: i64,
    pub like_last: i64,
    pub share: i64,
    pub share_last: i64,
    pub visitor: Option<i64>,
    pub visitor_last: Option<i64>,
    pub vt: Option<i64>,
    pub vt_last: Option<i64>,
    pub elec: Option<i64>,
    pub elec_last: Option<i64>,
}

/// Web 稿件管理页（/x/web/archives）。该页面没有合集管理页的 season_add_state。
#[derive(Deserialize)]
#[non_exhaustive]
pub struct ManagedVideos {
    pub page: ManagementPage,
    pub arc_audits: Option<Vec<ManagedVideo>>,
    pub play_type: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ManagementPage {
    pub pn: u64,
    pub ps: u64,
    pub count: u64,
}

/// 作者看到的标题、分区、审核状态以及各分 P 编号。
#[derive(Deserialize)]
#[non_exhaustive]
pub struct ManagedVideo {
    #[serde(rename = "Archive")]
    pub archive: ManagedArchive,
    pub stat: Option<ManagedStat>,
    pub cid_list: Option<Vec<u64>>,
    pub state_panel: i64,
    pub open_appeal: i64,
    pub parent_tname: Option<String>,
    pub typename: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ManagedArchive {
    pub mid: u64,
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub desc: String,
    pub tid: u64,
    pub cover: String,
    pub duration: u64,
    pub copyright: i64,
    /// 未开放、审核中等状态可能为负数。
    pub state: i64,
    pub ctime: i64,
    pub dtime: i64,
    /// 仅在稿件管理页明确返回标记时用于识别互动视频。
    pub interactive: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ManagedStat {
    pub aid: u64,
    pub view: u64,
    pub danmaku: u64,
    pub reply: u64,
    pub favorite: u64,
    pub coin: u64,
    pub share: u64,
    pub now_rank: i64,
    pub his_rank: i64,
    pub like: u64,
    pub dislike: u64,
    pub vt: i64,
    pub vv: u64,
}
