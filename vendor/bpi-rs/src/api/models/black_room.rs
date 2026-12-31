//! 小黑屋及风纪委员会。案件编号含非数字字符，不能按整数传递。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct BlockRecord {
    pub id: u64,
    pub uid: u64,
    pub uname: String,
    pub face: String,
    #[serde(rename = "caseId")]
    pub case_id: Option<u64>,
    #[serde(rename = "blockedDays")]
    pub blocked_days: u64,
    #[serde(rename = "commentSum")]
    pub comment_sum: u64,
    #[serde(rename = "blockedForever")]
    pub blocked_forever: i64,
    #[serde(rename = "blockedType")]
    pub blocked_type: i64,
    #[serde(rename = "reasonType")]
    pub reason_type: i64,
    #[serde(rename = "originType")]
    pub origin_type: i64,
    #[serde(rename = "punishType")]
    pub punish_type: i64,
    #[serde(rename = "reasonTypeName")]
    pub reason_type_name: String,
    #[serde(rename = "originTypeName")]
    pub origin_type_name: String,
    #[serde(rename = "punishTypeName")]
    pub punish_type_name: String,
    #[serde(rename = "blockedRemark")]
    pub blocked_remark: String,
    #[serde(rename = "originID")]
    pub origin_id: Option<u64>,
    #[serde(rename = "originContentModify")]
    pub origin_content_modify: Option<String>,
    #[serde(rename = "originTitle")]
    pub origin_title: Option<String>,
    #[serde(rename = "originUrl")]
    pub origin_url: Option<String>,
    #[serde(rename = "punishTitle")]
    pub punish_title: Option<String>,
    pub ctime: i64,
    #[serde(rename = "punishTime")]
    pub punish_time: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct CaseList {
    pub total: u64,
    pub list: Option<Vec<CaseEntry>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct CaseEntry {
    pub case_id: String,
    pub case_type: i64,
    pub status: i64,
    pub vote: i64,
    pub vote_time: i64,
    pub vote_text: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct CaseAssignment {
    pub case_id: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Case {
    pub case_id: String,
    pub case_type: Option<i64>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub case_content: Option<String>,
    pub origin_title: Option<String>,
    pub origin_content: Option<String>,
    pub origin_url: Option<String>,
    pub status: Option<i64>,
    pub vote: Option<i64>,
    pub vote_time: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct OpinionPage {
    pub total: u64,
    pub list: Option<Vec<Opinion>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Opinion {
    pub content: String,
    pub vote: i64,
    pub mid: Option<u64>,
    pub uname: Option<String>,
    pub face: Option<String>,
    pub opid: Option<u64>,
    pub like: Option<u64>,
    pub hate: Option<u64>,
    pub vote_text: Option<String>,
    pub like_status: Option<i64>,
    pub vote_time: Option<i64>,
    pub anonymous: Option<i64>,
}
