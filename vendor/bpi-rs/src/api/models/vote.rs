//! 动态投票详情与选项。票数、选择上限与选项数量分开保留。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Vote {
    pub status: i64,
    pub info: VoteInfo,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct VoteInfo {
    pub vote_id: u64,
    pub uid: u64,
    pub title: String,
    pub desc: String,
    pub name: String,
    pub face: Option<String>,
    pub img_url: Option<String>,
    pub status: i64,
    pub r#type: i64,
    pub ctime: i64,
    pub starttime: i64,
    pub endtime: i64,
    pub cnt: u64,
    pub choice_cnt: u64,
    pub options_cnt: u64,
    pub options: Vec<OptionStats>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct OptionStats {
    pub idx: u64,
    pub title: String,
    pub desc: Option<String>,
    pub btn_str: Option<String>,
    pub img_url: Option<String>,
    pub cnt: u64,
}
