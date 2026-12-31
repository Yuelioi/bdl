//! 创作中心视频云草稿。保存与修改均不会调用投递接口，不自动重发。
use super::{
    CreativeCenterClient, SubmitParams, Visibility,
    archive::{check_description, replace_tags, require_text, tag_list},
    wire,
};
use crate::session::RequestSession;
use crate::{BpiError, BpiResult, ids::Cid};
use reqwest::RequestBuilder;
use serde::Deserialize;
use serde_json::{Map, Value, json};

const LIST: &str = "https://member.bilibili.com/x/vupre/web/draft/list";
const VIEW: &str = "https://member.bilibili.com/x/vupre/web/draft/view";
const ADD: &str = "https://member.bilibili.com/x/vupre/web/draft/add";
const UPDATE: &str = "https://member.bilibili.com/x/vupre/web/draft/update";

/// 草稿箱条目。标题与素材信息可能未公开。
#[derive(Deserialize)]
pub struct DraftSummary {
    pub id: u64,
    pub title: String,
    /// 与已上传的视频核对，避免只凭标题选中同名草稿。
    pub cid: Option<Cid>,
    pub cover: Option<String>,
    pub cover43: Option<String>,
    pub duration: Option<u64>,
    pub mtime: Option<i64>,
}

/// 平台可能受理写入但没有返回编号。此时先查列表，切勿直接重发。
#[derive(Default, Deserialize)]
pub struct DraftReceipt {
    pub id: Option<u64>,
}

#[derive(Deserialize)]
pub struct VideoDraft {
    #[serde(flatten)]
    fields: Map<String, Value>,
}

impl VideoDraft {
    /// 云草稿编号，区别于已投稿视频的 AV 号。
    pub fn id(&self) -> Option<u64> {
        self.fields.get("id")?.as_u64().filter(|&v| v != 0)
    }
    pub fn title(&self) -> Option<&str> {
        self.fields.get("title")?.as_str()
    }
    pub fn description(&self) -> Option<&str> {
        self.fields.get("desc")?.as_str()
    }
    pub fn tags(&self) -> Option<&str> {
        self.fields.get("tag")?.as_str()
    }
    /// 草稿的创作声明，以投稿页返回的声明对象为准。
    pub fn creation_statement_id(&self) -> Option<i64> {
        self.fields.get("creation_statement")?.get("id")?.as_i64()
    }
    pub fn cover(&self) -> Option<&str> {
        self.fields.get("cover")?.as_str().filter(|s| !s.is_empty())
    }
    pub fn cover_4_3(&self) -> Option<&str> {
        self.fields
            .get("cover43")?
            .as_str()
            .filter(|s| !s.is_empty())
    }
    /// 草稿中保存的投稿意向。草稿本身尚未投稿。
    pub fn visibility(&self) -> Option<Visibility> {
        match self.fields.get("is_only_self")?.as_u64()? {
            0 => Some(Visibility::Public),
            1 => Some(Visibility::SelfOnly),
            _ => None,
        }
    }
    pub fn part_count(&self) -> usize {
        self.fields
            .get("videos")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    }
    pub fn cid(&self) -> Option<Cid> {
        if self.part_count() != 1 {
            return None;
        }
        Cid::new(self.fields.get("videos")?[0]["cid"].as_u64()?).ok()
    }
    /// 仅供核对素材，不要写入日志。
    pub fn filename(&self) -> Option<&str> {
        if self.part_count() != 1 {
            return None;
        }
        self.fields.get("videos")?[0]["filename"]
            .as_str()
            .filter(|s| !s.is_empty())
    }
    fn check_id(&self, expected: u64) -> BpiResult<()> {
        if self.id() != Some(expected) {
            return Err(BpiError::unsupported_response("草稿编号与请求不一致"));
        }
        Ok(())
    }
}

/// 只更新明确指定的文案或封面。更新前重新读取原草稿。
#[derive(Default)]
pub struct DraftEdit {
    title: Option<String>,
    description: Option<String>,
    tags: Option<String>,
    cover: Option<String>,
    cover43: Option<String>,
}
impl DraftEdit {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_title(mut self, title: impl Into<String>) -> BpiResult<Self> {
        let title = title.into();
        require_text("title", &title)?;
        self.title = Some(title);
        Ok(self)
    }
    /// 替换为纯文本，清除旧的简介提及。
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn with_tags(mut self, tags: &[&str]) -> BpiResult<Self> {
        self.tags = Some(tag_list(tags)?);
        Ok(self)
    }
    pub fn with_cover(mut self, url: impl Into<String>) -> BpiResult<Self> {
        let url = url.into();
        require_text("cover", &url)?;
        self.cover = Some(url);
        Ok(self)
    }
    pub fn with_cover_4_3(mut self, url: impl Into<String>) -> BpiResult<Self> {
        let url = url.into();
        require_text("cover43", &url)?;
        self.cover43 = Some(url);
        Ok(self)
    }
    fn validate(&self) -> BpiResult<()> {
        if self.title.is_none()
            && self.description.is_none()
            && self.tags.is_none()
            && self.cover.is_none()
            && self.cover43.is_none()
        {
            return Err(BpiError::invalid_parameter(
                "edit",
                "请指定要修改的草稿字段",
            ));
        }
        if let Some(d) = &self.description {
            check_description(d)?;
        }
        Ok(())
    }
}

fn trim_request(fields: &mut Map<String, Value>) {
    if let Some(videos) = fields.get_mut("videos").and_then(Value::as_array_mut) {
        for part in videos.iter_mut().filter_map(Value::as_object_mut) {
            part.remove("pre_command");
        }
    }
    for key in [
        "csrf",
        "csrf_token",
        "mid",
        "aid",
        "bvid",
        "ctime",
        "mtime",
        "validate",
        "duration",
        "desc_format_id",
        "ai_cover_param",
        "interactive",
        "adorder_good_info_list",
        "live_to_arc",
    ] {
        fields.remove(key);
    }
}
fn draft_body(params: &SubmitParams) -> BpiResult<Value> {
    params.validate()?;
    let mut payload = serde_json::to_value(params)?;
    let fields = payload.as_object_mut().ok_or(BpiError::MissingData)?;
    if fields.get("videos").and_then(Value::as_array).map(Vec::len) != Some(1) {
        return Err(BpiError::invalid_parameter(
            "videos",
            "网页云草稿仅支持单 P 视频",
        ));
    }
    trim_request(fields);
    if fields.contains_key("topic_id") {
        let topic = fields["tag"]
            .as_str()
            .and_then(|s| s.split(',').next())
            .ok_or(BpiError::MissingData)?
            .to_owned();
        fields.insert("topic_name".into(), json!(topic));
        fields.insert("topic_from".into(), json!("search"));
    }
    Ok(payload)
}
fn apply_edit(mut draft: VideoDraft, edit: DraftEdit) -> BpiResult<Value> {
    edit.validate()?;
    if draft.cid().is_none() || draft.filename().is_none() || draft.id().is_none() {
        return Err(BpiError::unsupported_response(
            "草稿编号或单 P 素材信息不完整，已停止修改",
        ));
    }
    let old_title = draft.title().map(str::to_owned);
    let fields = &mut draft.fields;
    trim_request(fields);
    if let Some(t) = edit.title {
        if fields["videos"][0]["title"].as_str() == old_title.as_deref() {
            fields.get_mut("videos").ok_or(BpiError::MissingData)?[0]["title"] = json!(t);
        }
        fields.insert("title".into(), Value::String(t));
    }
    if let Some(d) = edit.description {
        if fields.get("desc_v2").is_some_and(|v| !v.is_null()) {
            fields.insert(
                "desc_v2".into(),
                if d.is_empty() {
                    json!([])
                } else {
                    json!([{"raw_text":d,"type":1,"biz_id":""}])
                },
            );
        }
        fields.insert("desc".into(), Value::String(d));
    }
    if let Some(tags) = edit.tags {
        let tags = replace_tags(fields, tags)?;
        fields.insert("tag".into(), Value::String(tags));
    }
    if let Some(url) = edit.cover {
        fields.insert("cover".into(), Value::String(url));
    }
    if let Some(url) = edit.cover43 {
        fields.insert("cover43".into(), Value::String(url));
    }
    Ok(Value::Object(draft.fields))
}

fn check_draft_id(id: u64) -> BpiResult<()> {
    if id == 0 {
        return Err(BpiError::invalid_parameter("id", "请传入有效草稿编号"));
    }
    Ok(())
}

impl CreativeCenterClient<'_> {
    fn draft_get(session: &RequestSession<'_>, url: &'static str) -> BpiResult<RequestBuilder> {
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        Ok(session.get(url))
    }
    /// 获取本人视频草稿列表，不访问专栏草稿。
    pub async fn drafts(&self) -> BpiResult<Vec<DraftSummary>> {
        wire::required(Self::draft_get(&self.client.session(), LIST)?).await
    }
    /// 只读取指定的云草稿。
    pub async fn draft(&self, id: u64) -> BpiResult<VideoDraft> {
        Self::read_draft(&self.client.session(), id).await
    }

    async fn read_draft(session: &RequestSession<'_>, id: u64) -> BpiResult<VideoDraft> {
        check_draft_id(id)?;
        let draft: VideoDraft =
            wire::required(Self::draft_get(session, VIEW)?.query(&[("id", id)])).await?;
        draft.check_id(id)?;
        if let Some(mid) = draft
            .fields
            .get("mid")
            .and_then(Value::as_u64)
            .filter(|&m| m != 0)
            && let Some(account) = session.get_account()
            && mid.to_string() != account.dede_user_id
        {
            return Err(BpiError::unsupported_response("草稿作者与当前账号不一致"));
        }
        Ok(draft)
    }
    fn draft_post(
        session: &RequestSession<'_>,
        url: &'static str,
        body: &Value,
    ) -> BpiResult<RequestBuilder> {
        Ok(session
            .post(url)
            .query(&[("csrf", session.csrf()?)])
            .json(body))
    }
    /// 保存一个已经上传的单 P 视频。保存草稿不会调用投稿接口。
    pub async fn save_draft(&self, params: &SubmitParams) -> BpiResult<DraftReceipt> {
        let body = draft_body(params)?;
        let bytes = wire::send(Self::draft_post(&self.client.session(), ADD, &body)?).await?;
        Ok(wire::payload(&bytes)?.unwrap_or_default())
    }
    /// 读取目标并只修改指定字段。写入结果不明确时请先回读。
    pub async fn update_draft(&self, id: u64, edit: DraftEdit) -> BpiResult<DraftReceipt> {
        check_draft_id(id)?;
        edit.validate()?;
        let session = self.client.session();
        session.csrf()?;
        let draft = Self::read_draft(&session, id).await?;
        let body = apply_edit(draft, edit)?;
        session.ensure_current()?;
        let bytes = wire::send(Self::draft_post(&session, UPDATE, &body)?).await?;
        let result: DraftReceipt = wire::payload(&bytes)?.unwrap_or_default();
        if result.id.is_some_and(|v| v != id) {
            return Err(BpiError::unsupported_response(
                "草稿回执编号不一致，请先核实修改结果",
            ));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
