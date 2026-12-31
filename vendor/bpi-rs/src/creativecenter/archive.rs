#![doc = include_str!("../../docs/creator-publishing.md")]

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use std::collections::HashSet;

use super::{CreativeCenterClient, publishing::PublishingQuery, wire};
use crate::ids::{Aid, Bvid};
use crate::{BpiError, BpiResult, session::RequestSession};

const SUBMIT: &str = "https://member.bilibili.com/x/vu/web/add/v3";
const EDIT: &str = "https://member.bilibili.com/x/vu/web/edit";

mod edit;
mod resubmit;
mod submit;

pub use edit::{ArchiveEdit, ArchivePart, EditableArchive};
pub use submit::{Copyright, SubmissionPart, SubmitParams, Visibility};

pub(super) fn require_text(field: &'static str, value: &str) -> BpiResult<()> {
    if field == "title" && value.chars().count() > 80 {
        return Err(BpiError::invalid_parameter("title", "标题最多 80 个字符"));
    }
    if value.trim().is_empty() {
        return Err(BpiError::invalid_parameter(field, "不能为空"));
    }
    Ok(())
}

pub(super) fn tag_list(tags: &[&str]) -> BpiResult<String> {
    if tags.len() > 10 {
        return Err(BpiError::invalid_parameter("tag", "最多填写十个标签"));
    }
    if tags.is_empty()
        || tags
            .iter()
            .any(|tag| tag.trim().is_empty() || tag.contains(','))
    {
        return Err(BpiError::invalid_parameter(
            "tag",
            "请逐个传入非空标签，不要在标签中使用逗号",
        ));
    }
    let tags: Vec<_> = tags.iter().map(|tag| tag.trim()).collect();
    if tags.iter().collect::<HashSet<_>>().len() != tags.len() {
        return Err(BpiError::invalid_parameter("tag", "标签不能重复"));
    }
    Ok(tags.join(","))
}

pub(super) fn check_description(desc: &str) -> BpiResult<()> {
    if desc.chars().count() > 2000 {
        return Err(BpiError::invalid_parameter("desc", "简介最多 2000 个字符"));
    }
    Ok(())
}

// 网页端把搜索选中的话题同时写到话题字段和首个标签中。保留原标签，不截断。
fn add_search_topic(
    fields: &mut Map<String, Value>,
    tags: &mut String,
    id: u64,
    name: &str,
) -> BpiResult<()> {
    if id == 0 || fields.get("topic_id").is_some_and(|old| old != 0) {
        return Err(BpiError::invalid_parameter(
            "topic_id",
            "请为尚未选择话题的稿件指定有效话题",
        ));
    }
    *tags = tags_with_topic(tags, name)?;
    // 仅查询时传此标记仍可能只写入标签，网页端在写请求正文中也显式启用话题。
    fields.insert("topic_grey".into(), json!(1));
    fields.insert("topic_id".into(), json!(id));
    fields.insert(
        "topic_detail".into(),
        json!({"from_topic_id": id, "from_source": "arc.web.search"}),
    );
    Ok(())
}

pub(super) fn tags_with_topic(tags: &str, name: &str) -> BpiResult<String> {
    let name = name.trim();
    let mut merged = vec![name];
    merged.extend(tags.split(',').map(str::trim).filter(|&tag| tag != name));
    tag_list(&merged)
}

/// 改标签时，只有明确没有话题才可直接替换。原稿与草稿共用同一校验。
pub(super) fn replace_tags(fields: &Map<String, Value>, tags: String) -> BpiResult<String> {
    let topic = fields.get("topic_id").and_then(Value::as_u64);
    let name = fields
        .get("topic_name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    match (topic, name) {
        (Some(0), None) => Ok(tags),
        (Some(id), Some(name)) if id > 0 => tags_with_topic(&tags, name),
        _ => Err(BpiError::unsupported_response(
            "无法核对原话题，已停止替换标签",
        )),
    }
}

/// 投稿或编辑被平台受理。部分回执没有稿件标识，不能据此重新投递。
#[derive(Debug, Deserialize, Default)]
pub struct ArchiveReceipt {
    /// 平台返回的 AV 号。
    pub aid: Option<Aid>,
    /// 平台返回的 BV 号。
    pub bvid: Option<Bvid>,
}

impl CreativeCenterClient<'_> {
    /// 提交新稿件供审核。连接中断或响应无法解析时，请先在稿件列表核实，切勿盲目重发。
    pub async fn submit(&self, params: SubmitParams) -> BpiResult<ArchiveReceipt> {
        params.validate()?;
        Self::write_archive(&self.client.session(), SUBMIT, &params, wire::send).await
    }

    /// 读取本人可编辑的原稿，可能包含尚未公开的信息。
    pub async fn editable_archive(&self, bvid: &Bvid) -> BpiResult<EditableArchive> {
        Self::read_archive(&self.client.session(), bvid, wire::send).await
    }

    async fn read_archive(
        session: &RequestSession<'_>,
        bvid: &Bvid,
        send: impl AsyncFnOnce(reqwest::RequestBuilder) -> BpiResult<bytes::Bytes>,
    ) -> BpiResult<EditableArchive> {
        let request = Self::publishing_request_for(session, PublishingQuery::View(bvid))?;
        let original: EditableArchive =
            wire::payload(&send(request).await?)?.ok_or(BpiError::MissingData)?;
        original.validate(bvid)?;
        if let Some(mid) = original.author_id()
            && let Some(account) = session.get_account()
            && account.dede_user_id != mid.to_string()
        {
            return Err(BpiError::unsupported_response("原稿作者与登录账号不一致"));
        }
        Ok(original)
    }

    /// 重新读取本人原稿、核对 BV 号后编辑，不自动重发。编辑可能触发重新审核。
    pub async fn edit_archive(&self, bvid: &Bvid, edit: ArchiveEdit) -> BpiResult<ArchiveReceipt> {
        self.edit_with(bvid, edit, wire::send).await
    }

    async fn edit_with(
        &self,
        bvid: &Bvid,
        edit: ArchiveEdit,
        mut send: impl AsyncFnMut(reqwest::RequestBuilder) -> BpiResult<bytes::Bytes>,
    ) -> BpiResult<ArchiveReceipt> {
        edit.validate()?;
        let session = self.client.session();
        session.csrf()?;
        let original = Self::read_archive(&session, bvid, &mut send).await?;
        let aid = original.aid();
        session.ensure_current()?;
        let receipt = Self::write_archive(&session, EDIT, &original.into_edit(edit)?, send).await?;
        if receipt.aid.is_some_and(|id| id != aid)
            || receipt.bvid.as_ref().is_some_and(|id| id != bvid)
        {
            return Err(BpiError::unsupported_response(
                "编辑回执与原稿不符，请核对稿件后再操作",
            ));
        }
        Ok(receipt)
    }

    async fn write_archive(
        session: &RequestSession<'_>,
        endpoint: &str,
        body: &impl Serialize,
        send: impl AsyncFnOnce(reqwest::RequestBuilder) -> BpiResult<bytes::Bytes>,
    ) -> BpiResult<ArchiveReceipt> {
        let request = Self::archive_request(session, endpoint, body)?;
        Ok(wire::payload(&send(request).await?)?.unwrap_or_default())
    }

    fn archive_request(
        session: &RequestSession<'_>,
        endpoint: &str,
        body: &impl Serialize,
    ) -> BpiResult<reqwest::RequestBuilder> {
        Ok(session
            .post(endpoint)
            .query(&[
                ("csrf", session.csrf()?),
                ("t", Utc::now().timestamp_millis().to_string()),
            ])
            .json(body))
    }
}

#[cfg(test)]
mod tests;
