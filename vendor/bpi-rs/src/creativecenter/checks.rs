//! 作者端的投稿权限、声明、话题校验与推荐。所有查询显式调用，不自动参与活动。
use super::{CreativeCenterClient, RecommendedTag, archive::require_text, wire};
use crate::{BpiError, BpiResult};
use chrono::{DateTime, Utc};
use reqwest::RequestBuilder;
use serde::Deserialize;
use std::ops::RangeInclusive;

const WHITE: &str = "https://member.bilibili.com/x/vupre/web/archive/white";
const PRE: &str = "https://member.bilibili.com/x/vupre/web/archive/pre";
const PRECHECK: &str = "https://member.bilibili.com/x/vupre/web/archive/precheck";
const TOPIC: &str = "https://member.bilibili.com/x/vupre/web/topic/info";
const TYPE_CHECK: &str = "https://member.bilibili.com/x/vupre/web/topic/type/check";
const MISSION: &str = "https://member.bilibili.com/x/vupre/web/topic/mission/check";
const TOPIC_RECOMMEND: &str = "https://member.bilibili.com/x/vupre/web/topic/type/v2";

/// 账号权限。None 表示服务端没有提供信息，只有 Some(true) 明确表示允许。
#[derive(Deserialize)]
pub struct SubmissionPermissions {
    pub can_only_self: Option<bool>,
    #[serde(rename = "have_permission_of_p")]
    pub can_submit_multiple_parts: Option<bool>,
    /// 普通视频在投稿页的数量限制。缺失时不能推断账号的上限。
    #[serde(rename = "new_web_edit")]
    pub part_limits: Option<PartLimits>,
    pub recreate: Option<bool>,
    grayscale: Option<FeatureAccess>,
}

/// 分 P 数量限制。编辑时仅新增的分 P 计入单次上限。
#[derive(Deserialize)]
pub struct PartLimits {
    #[serde(rename = "max_count")]
    pub total: Option<usize>,
    #[serde(rename = "single_max_count")]
    pub per_request: Option<usize>,
}

impl PartLimits {
    /// 同时核对新增数量和加入后的总数，未知上限时返回 None。
    pub fn allows(&self, existing: usize, additional: usize) -> Option<bool> {
        let total = self.total?;
        let batch = self.per_request?;
        Some(
            additional <= batch
                && existing
                    .checked_add(additional)
                    .is_some_and(|n| n > 0 && n <= total),
        )
    }
}

#[derive(Deserialize)]
struct FeatureAccess {
    draft_white: Option<DraftAccess>,
}

#[derive(Deserialize)]
struct DraftAccess {
    auth: Option<DraftFlag>,
}

#[derive(Deserialize)]
struct DraftFlag {
    #[serde(rename = "Bool")]
    enabled: Option<bool>,
    #[serde(rename = "Valid")]
    valid: Option<bool>,
}

impl SubmissionPermissions {
    /// 网页端是否向当前账号开放云草稿。
    pub fn can_save_draft(&self) -> Option<bool> {
        let flag = self
            .grayscale
            .as_ref()?
            .draft_white
            .as_ref()?
            .auth
            .as_ref()?;
        if flag.valid == Some(false) {
            return None;
        }
        flag.enabled
    }
}

/// 当前投稿页的声明选项，选项可能为负数。
#[derive(Deserialize)]
pub struct CreationStatement {
    pub id: i32,
    pub content: String,
}

#[derive(Deserialize)]
pub struct StatementOptions {
    pub mark_list: Option<Vec<CreationStatement>>,
}

/// 投稿页展示的子分区，不等同于新版一级分区。
#[derive(Deserialize)]
pub struct Partition {
    pub id: u32,
    pub name: String,
    pub show: Option<bool>,
    pub children: Option<Vec<Partition>>,
}

/// 创作声明与封面资格。保留智能封面的原始授权值及服务通道。
#[derive(Deserialize)]
pub struct SubmissionOptions {
    #[serde(rename = "myinfo")]
    schedule: Option<ScheduleBounds>,
    #[serde(rename = "cover43Auth")]
    pub cover_4_3_allowed: Option<bool>,
    pub ai_cover_auth: Option<i32>,
    pub aicover_chain: Option<u32>,
    pub ab_cover_auth: Option<bool>,
    pub creation_statement_gray: Option<bool>,
    pub neutral_mark: Option<StatementOptions>,
    #[serde(rename = "typelist")]
    pub partitions: Option<Vec<Partition>>,
}

#[derive(Deserialize)]
struct ScheduleBounds {
    deftime: Option<i64>,
    deftime_end: Option<i64>,
}

impl SubmissionOptions {
    /// 当前账号可选择的定时时刻（UTC，包含两端）。这是请求时的快照，投稿前请重新查询。
    /// 只有两端都明确且顺序有效时才返回范围。
    pub fn schedule_window(&self) -> Option<RangeInclusive<DateTime<Utc>>> {
        let bounds = self.schedule.as_ref()?;
        let first = bounds.deftime.filter(|&ts| ts > 0)?;
        let last = bounds.deftime_end.filter(|&ts| ts >= first)?;
        Some(DateTime::from_timestamp(first, 0)?..=DateTime::from_timestamp(last, 0)?)
    }

    pub fn statements(&self) -> Option<&[CreationStatement]> {
        self.neutral_mark.as_ref()?.mark_list.as_deref()
    }
}

/// 搜索候选的实时详情。需要结合发起方、活动文案和任务状态判断是否参与。
#[derive(Deserialize)]
pub struct TopicInfo {
    pub id: u64,
    pub name: String,
    pub is_valid: bool,
    pub topic_description: String,
    pub mission_id: u64,
    pub mission_state: i32,
    pub activity_text: String,
    pub activity_description: String,
    #[serde(rename = "uname")]
    pub organizer: String,
    pub tips: String,
}

impl TopicInfo {
    /// 投稿页仅在显示发起 UP 主时展示这一提示。
    pub fn organizer_notice(&self) -> Option<&str> {
        (!self.organizer.trim().is_empty() && !self.tips.trim().is_empty())
            .then_some(self.tips.as_str())
    }
}

/// 外层请求成功不代表分区可用，需检查内层 code。
#[derive(Deserialize)]
pub struct TopicPartitionCheck {
    pub code: i32,
    pub content: String,
}

impl TopicPartitionCheck {
    pub fn is_allowed(&self) -> bool {
        self.code == 0
    }
}

#[derive(Deserialize)]
pub struct TopicMission {
    pub mission_id: u64,
    pub state: i32,
    pub content: String,
}
impl TopicMission {
    pub fn is_active(&self) -> bool {
        self.mission_id != 0 && self.state == 1
    }
}

#[derive(Deserialize)]
pub struct RecommendedTopic {
    pub topic_id: u64,
    pub topic_name: String,
    pub topic_description: Option<String>,
    pub mission_id: u64,
    pub activity_text: Option<String>,
    pub activity_description: Option<String>,
    pub show_activity_icon: Option<bool>,
    pub arc_play_vv: Option<u64>,
}

#[derive(Deserialize)]
pub struct TopicRecommendations {
    pub topics: Vec<RecommendedTopic>,
    pub maxpage: u32,
    pub source_type: Option<i32>,
}

/// 可选上传上下文。只有显式提供的字段会发给创作中心，切勿填写本地目录。
#[derive(Default, serde::Serialize)]
pub struct TagContext<'a> {
    pub upload_id: Option<&'a str>,
    pub filename: Option<&'a str>,
    pub description: Option<&'a str>,
    pub cover_url: Option<&'a str>,
}

/// 话题推荐按页查询，从第 0 页开始。搜索接口则按 offset 翻页。
#[derive(serde::Serialize)]
pub struct TopicRecommendationParams<'a> {
    pub title: &'a str,
    pub type_id: u32,
    pub type_pid: Option<u32>,
    pub pn: u32,
    pub ps: u32,
    pub upload_id: Option<&'a str>,
}
impl<'a> TopicRecommendationParams<'a> {
    pub fn new(title: &'a str, partition_id: u32) -> Self {
        Self {
            title,
            type_id: partition_id,
            type_pid: None,
            pn: 0,
            ps: 10,
            upload_id: None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum TitleKind {
    Archive,
    Part,
}

/// 明确区分标题被拒、预检通过和接口失败。预检不保证过审。
pub enum TitleCheck {
    Accepted,
    Rejected { code: i32, message: String },
}
impl TitleCheck {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }
}

fn title_result(body: &bytes::Bytes) -> BpiResult<TitleCheck> {
    #[derive(Deserialize)]
    struct Response {
        code: i32,
        message: Option<String>,
        msg: Option<String>,
    }
    let response: Response = wire::decode(body)?;
    match response.code {
        0 => Ok(TitleCheck::Accepted),
        code @ 20000..=20999 => Ok(TitleCheck::Rejected {
            code,
            message: response
                .message
                .filter(|t| !t.is_empty())
                .or(response.msg)
                .unwrap_or_default(),
        }),
        code => Err(BpiError::from_code(code)),
    }
}

fn require_partition(id: u32) -> BpiResult<()> {
    if id == 0 {
        return Err(BpiError::invalid_parameter("type_id", "请选择子分区"));
    }
    Ok(())
}

impl CreativeCenterClient<'_> {
    fn private_check(&self, endpoint: &'static str) -> BpiResult<RequestBuilder> {
        let session = self.client.session();
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        Ok(session.get(endpoint))
    }
    fn topic_check(&self, endpoint: &'static str, id: u64) -> BpiResult<RequestBuilder> {
        if id == 0 {
            return Err(BpiError::invalid_parameter("topic_id", "请选择有效话题"));
        }
        Ok(self.private_check(endpoint)?.query(&[("topic_id", id)]))
    }
    /// 查询账号权限，不推断其他账号的权限。
    pub async fn submission_permissions(&self) -> BpiResult<SubmissionPermissions> {
        wire::required(self.private_check(WHITE)?).await
    }
    /// 查询本次会话可见的分区、创作声明和封面资格。
    pub async fn submission_options(&self) -> BpiResult<SubmissionOptions> {
        wire::required(self.private_check(PRE)?).await
    }
    /// 查询话题有效性、发起方提示和活动说明。
    pub async fn topic_info(&self, topic_id: u64) -> BpiResult<TopicInfo> {
        let info: TopicInfo = wire::required(self.topic_check(TOPIC, topic_id)?).await?;
        if info.id != topic_id {
            return Err(BpiError::unsupported_response("话题编号不匹配"));
        }
        Ok(info)
    }
    /// 核对话题能否用于指定子分区，结果请检查 is_allowed()。
    pub async fn check_topic_partition(
        &self,
        topic_id: u64,
        partition_id: u32,
    ) -> BpiResult<TopicPartitionCheck> {
        require_partition(partition_id)?;
        wire::required(
            self.topic_check(TYPE_CHECK, topic_id)?
                .query(&[("type_id", partition_id)]),
        )
        .await
    }
    /// 查看话题的关联活动及状态，不报名活动。
    pub async fn topic_mission(&self, topic_id: u64) -> BpiResult<TopicMission> {
        wire::required(self.topic_check(MISSION, topic_id)?).await
    }
    fn topic_recommendation_request(
        &self,
        params: &TopicRecommendationParams<'_>,
    ) -> BpiResult<RequestBuilder> {
        require_text("title", params.title)?;
        require_partition(params.type_id)?;
        if params.ps == 0 || params.type_pid == Some(0) {
            return Err(BpiError::invalid_parameter(
                "recommendations",
                "页大小和指定的一级分区必须为正数",
            ));
        }
        Ok(self
            .private_check(TOPIC_RECOMMEND)?
            .query(params)
            .query(&[("platform", "pc")]))
    }
    /// 按分区与标题取得候选，推荐结果可能带有活动。
    pub async fn recommend_topics(
        &self,
        params: TopicRecommendationParams<'_>,
    ) -> BpiResult<TopicRecommendations> {
        wire::required(self.topic_recommendation_request(&params)?).await
    }
    /// 仅发送调用方提供的上下文，不读取本地文件。
    pub async fn recommend_tags_with_context(
        &self,
        title: &str,
        tid: u32,
        context: TagContext<'_>,
    ) -> BpiResult<Vec<RecommendedTag>> {
        use super::publishing::PublishingQuery;
        if let Some(name) = context.filename {
            super::media::check_filename(name)?;
        }
        wire::required(
            self.publishing_request(PublishingQuery::Recommend { title, tid })?
                .query(&context),
        )
        .await
    }
    fn title_request(&self, title: &str, kind: TitleKind) -> BpiResult<RequestBuilder> {
        require_text("title", title)?;
        let id = match kind {
            TitleKind::Archive => "1",
            TitleKind::Part => "2",
        };
        Ok(self
            .private_check(PRECHECK)?
            .query(&[("content", title), ("check_item", id)]))
    }
    /// 检查主标题或分 P 标题。即使没有 data，明确的 code=0 也表示通过。
    pub async fn precheck_title(&self, title: &str, kind: TitleKind) -> BpiResult<TitleCheck> {
        title_result(&wire::send(self.title_request(title, kind)?).await?)
    }
}

#[cfg(test)]
mod tests;
