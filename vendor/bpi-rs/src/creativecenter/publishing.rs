//! 投稿前的只读查询。推荐结果不会自动写入稿件，选择话题前请查看平台提示。
use reqwest::RequestBuilder;
use serde::Deserialize;

use super::{CreativeCenterClient, wire};
use crate::{BpiError, BpiResult};

const TEMPLATES: &str = "https://member.bilibili.com/x/vupre/web/tpls";
const CATEGORIES: &str = "https://member.bilibili.com/x/vupre/web/archive/human/type2/list";
const CHECK: &str = "https://member.bilibili.com/x/vupre/web/topic/tag/check";
const RECOMMEND: &str = "https://member.bilibili.com/x/vupre/web/tag/recommend";
const TOPICS: &str = "https://member.bilibili.com/x/vupre/web/topic/search";

/// 本人保存的上传模板。模板 ID 和投稿分区 ID 是不同字段。
#[derive(Deserialize)]
pub struct UploadTemplate {
    #[serde(rename = "tid")]
    pub id: u64,
    pub name: String,
    #[serde(rename = "typeid")]
    pub partition_id: u32,
    pub title: String,
    pub tags: String,
    pub description: String,
    /// 1 为自制，2 为转载。实际投稿仍需显式选择来源。
    pub copyright: u32,
    pub is_default: u32,
}

/// 网页端可选的新分区；与投稿必填的子分区 tid 分开使用。
#[derive(Deserialize)]
pub struct SubmissionCategory {
    pub id: u32,
    pub name: String,
}

/// 单个标签的检查结果。请求成功不代表标签可用。
#[derive(Deserialize)]
pub struct TagCheck {
    pub code: i32,
    pub content: String,
}

impl TagCheck {
    /// 仅内层业务状态码为 0 时可用。
    pub fn is_available(&self) -> bool {
        self.code == 0
    }
}

/// 平台推荐的单个标签。
#[derive(Deserialize)]
pub struct RecommendedTag {
    pub tag: String,
    pub checked: i32,
}

/// 搜索返回的话题。选择前应确认关联活动的规则。
#[derive(Deserialize)]
pub struct SubmissionTopic {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub mission_id: u64,
}

/// 话题搜索使用偏移量，不能按页码递增。
#[derive(Deserialize)]
pub struct TopicPageInfo {
    pub offset: u64,
    pub has_more: bool,
}

/// 一页话题及其参与提示。
#[derive(Deserialize)]
pub struct TopicPage {
    pub topics: Vec<SubmissionTopic>,
    pub page_info: TopicPageInfo,
    pub tips: String,
}

#[derive(Deserialize)]
pub(crate) struct TopicResponse {
    result: TopicPage,
}

#[derive(Deserialize)]
pub(crate) struct CategoryResponse {
    type_list: Vec<SubmissionCategory>,
}

pub(super) enum PublishingQuery<'a> {
    Templates,
    Categories,
    Check(&'a str),
    Recommend {
        title: &'a str,
        tid: u32,
    },
    Topics {
        keywords: &'a str,
        offset: u64,
        page_size: u32,
    },
    View(&'a crate::ids::Bvid),
}

impl CreativeCenterClient<'_> {
    pub(super) fn publishing_request(
        &self,
        query: PublishingQuery<'_>,
    ) -> BpiResult<RequestBuilder> {
        Self::publishing_request_for(&self.client.session(), query)
    }

    pub(super) fn publishing_request_for(
        session: &crate::session::RequestSession<'_>,
        query: PublishingQuery<'_>,
    ) -> BpiResult<RequestBuilder> {
        use PublishingQuery::*;
        let request = match query {
            Templates => session.get(TEMPLATES),
            Categories => session.get(CATEGORIES),
            Check(tag) => {
                let tag = super::archive::tag_list(&[tag])?;
                session.get(CHECK).query(&[("tag", tag)])
            }
            Recommend { title, tid } => {
                super::archive::require_text("title", title)?;
                if tid == 0 {
                    return Err(BpiError::invalid_parameter("subtype_id", "请选择子分区"));
                }
                session
                    .get(RECOMMEND)
                    .query(&[("title", title), ("subtype_id", &tid.to_string())])
            }
            Topics {
                keywords,
                offset,
                page_size,
            } => {
                super::archive::require_text("keywords", keywords)?;
                if page_size == 0 {
                    return Err(BpiError::invalid_parameter(
                        "page_size",
                        "每页数量必须大于零",
                    ));
                }
                session.get(TOPICS).query(&[
                    ("keywords", keywords.trim()),
                    ("offset", &offset.to_string()),
                    ("page_size", &page_size.to_string()),
                ])
            }
            View(bvid) => session
                .get("https://member.bilibili.com/x/vupre/web/archive/view")
                .query(&[
                    ("bvid", bvid.as_str()),
                    ("topic_grey", "1"),
                    ("t", &chrono::Utc::now().timestamp_millis().to_string()),
                ]),
        };
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        Ok(request)
    }

    /// 读取本人的投稿模板，不自动套用默认模板。
    pub async fn upload_templates(&self) -> BpiResult<Vec<UploadTemplate>> {
        wire::required(self.publishing_request(PublishingQuery::Templates)?).await
    }

    /// 获取网页端可选的新分区。
    pub async fn submission_categories(&self) -> BpiResult<Vec<SubmissionCategory>> {
        let data: CategoryResponse =
            wire::required(self.publishing_request(PublishingQuery::Categories)?).await?;
        Ok(data.type_list)
    }

    /// 检查单个投稿标签是否可用。
    pub async fn check_tag(&self, tag: &str) -> BpiResult<TagCheck> {
        wire::required(self.publishing_request(PublishingQuery::Check(tag))?).await
    }

    /// 按标题和子分区 ID 取得推荐标签。
    pub async fn recommend_tags(&self, title: &str, tid: u32) -> BpiResult<Vec<RecommendedTag>> {
        wire::required(self.publishing_request(PublishingQuery::Recommend { title, tid })?).await
    }

    /// 按关键字查询投稿话题。首页偏移量为 0，续查使用返回的 offset。
    pub async fn search_topics(
        &self,
        keywords: &str,
        offset: u64,
        page_size: u32,
    ) -> BpiResult<TopicPage> {
        let data: TopicResponse =
            wire::required(self.publishing_request(PublishingQuery::Topics {
                keywords,
                offset,
                page_size,
            })?)
            .await?;
        Ok(data.result)
    }
}

#[cfg(test)]
mod tests;
