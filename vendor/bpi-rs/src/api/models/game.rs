//! 游戏中心详情、榜单、评分、开测时间与关联投稿。编号保留整数，格式化的播放量和日期保留服务端文本。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GameInfo {
    pub game_base_id: u64,
    #[serde(rename = "game_name_v2")]
    pub game_name: String,
    pub title: Option<String>,
    pub icon: String,
    pub desc: Option<String>,
    pub summary: Option<String>,
    pub developer_name: Option<String>,
    pub operator_name: Option<String>,
    pub game_detail_link: Option<String>,
    pub grade: f64,
    pub comment_number: Option<u64>,
    pub valid_comment_number: Option<u64>,
    pub download_count: Option<u64>,
    pub follow_num: Option<u64>,
    pub tag_list: Option<Vec<Tag>>,
    pub tag_name_list: Option<Vec<String>>,
    pub is_followed: Option<bool>,
    pub is_android_online: Option<bool>,
    pub is_ios_online: Option<bool>,
    pub is_pc_online: Option<bool>,
    pub android_game_status: Option<i64>,
    pub ios_game_status: Option<i64>,
    pub pc_game_status: Option<i64>,
    pub android_download_link: Option<String>,
    pub ios_download_link: Option<String>,
    pub pc_download_link: Option<String>,
    pub forum_link: Option<String>,
    pub video_list: Option<Vec<Preview>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Tag {
    pub tag_id: String,
    pub name: String,
    pub r#type: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Preview {
    pub pic: String,
    pub title: Option<String>,
    pub bvid: Option<String>,
    pub r#type: Option<String>,
    pub duration: Option<String>,
    pub publish_time: Option<String>,
    pub view: Option<String>,
    pub danmaku: Option<String>,
    pub aid: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GameDetail {
    pub game_base_id: u64,
    pub title: String,
    pub desc: String,
    pub editor_recommend: Option<String>,
    pub dev_introduction: Option<String>,
    pub forum_link: Option<String>,
    pub android_version: Option<String>,
    pub ios_version: Option<String>,
    pub android_latest_update: Option<String>,
    pub ios_latest_update: Option<String>,
    pub screen_shots: Option<Vec<Screenshot>>,
    pub tag_list: Option<Vec<Tag>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Screenshot {
    pub url: String,
    pub width: u64,
    pub height: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct OfficialAccount {
    pub mid: u64,
    pub uname: String,
    pub face: String,
    pub is_followed: bool,
    pub official_verify: Option<Verification>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Verification {
    pub desc: String,
    pub r#type: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Wiki {
    pub img_link: String,
    pub wiki_link: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GameVideos {
    pub game_name: String,
    pub icon: String,
    pub video_list: Vec<Video>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Video {
    pub aid: u64,
    pub bv_id: String,
    pub title: String,
    pub pic: String,
    pub duration: String,
    pub play: u64,
    pub video_review: u64,
    pub review: u64,
    pub vt: Option<String>,
    pub enable_vt: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RankedGame {
    pub game_base_id: u64,
    pub game_name: String,
    pub icon: String,
    pub game_desc: Option<String>,
    pub game_detail_link: Option<String>,
    pub platform: Option<String>,
    pub developer_name: Option<String>,
    pub category_name: Option<String>,
    pub grade: f64,
    pub tag_list: Option<Vec<Tag>>,
    pub tag_names: Option<Vec<String>>,
    pub valid_comment_number: Option<u64>,
    pub start_test_time: Option<String>,
    pub start_test_type: Option<String>,
    pub is_pay_game: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Ranking {
    HotList(Vec<RankedGame>),
    GoodCommendList(Vec<RankedGame>),
    OrderList(Vec<RankedGame>),
    NewGameList(Vec<RankedGame>),
    BindexList(Vec<RankedGame>),
    ClientGameList(Vec<RankedGame>),
}

impl Ranking {
    pub fn games(&self) -> &[RankedGame] {
        match self {
            Self::HotList(g)
            | Self::GoodCommendList(g)
            | Self::OrderList(g)
            | Self::NewGameList(g)
            | Self::BindexList(g)
            | Self::ClientGameList(g) => g,
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Score {
    pub grade: f64,
    pub comment_number: Option<u64>,
    pub valid_comment_number: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GameComment {
    pub comment_id: u64,
    pub game_base_id: Option<u64>,
    pub uid: Option<u64>,
    pub content: String,
    pub grade: Option<f64>,
    pub user_name: Option<String>,
}

impl GameInfo {
    /// 使用已有数据构造评分摘要，不发起请求。
    pub fn score(&self) -> Score {
        Score {
            grade: self.grade,
            comment_number: self.comment_number,
            valid_comment_number: self.valid_comment_number,
        }
    }
}
