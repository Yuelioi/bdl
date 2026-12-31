//! 新话题页。使用搜索结果的 id，旧视频标签和话题的编号不能互换。
use super::{BpiClient, BpiResult, NonZeroU64, Page, models::topic, positive, text};
use crate::api::typed;
use serde_json::json;
use std::num::NonZeroU32;

/// 推荐排序可能需要登录。最新和热门的游标不应混用。
#[derive(Clone, Copy, Debug)]
pub enum TopicOrder {
    Recommended = 1,
    Hot = 2,
    Latest = 3,
}

pub struct Topic<'a> {
    client: &'a BpiClient,
    id: NonZeroU64,
}

impl BpiClient {
    /// 搜索可浏览的话题。投稿时可选的话题请通过创作中心查询。
    pub async fn search_topics(&self, keyword: &str, page: Page) -> BpiResult<topic::TopicSearch> {
        self.typed(typed::topic::SEARCH)
            .params(&json!({
                "keywords":text(keyword)?,"page_num":page.number,"page_size":page.size
            }))?
            .read()
            .await
    }

    /// 使用话题编号构造只读入口，不发起请求。
    pub fn topic(&self, id: u64) -> BpiResult<Topic<'_>> {
        Ok(Topic {
            client: self,
            id: positive(id)?,
        })
    }
}

impl Topic<'_> {
    /// 话题名称、统计与发起人。
    pub async fn info(&self) -> BpiResult<topic::TopicDetail> {
        self.client
            .typed(typed::topic::INFO)
            .params(&json!({"topic_id":self.id}))?
            .read()
            .await
    }

    /// 查询话题下的动态。首页传 None，后续页传同一排序下上一页返回的 offset。
    pub async fn cards(
        &self,
        order: TopicOrder,
        size: NonZeroU32,
        offset: Option<&str>,
    ) -> BpiResult<topic::CardList> {
        let query = json!({
            "topic_id":self.id, "page_size":size, "source":"Web",
            "sort_by":order as u8, "offset":offset.map(text).transpose()?
        });
        let page = self
            .client
            .typed(typed::topic::CARDS)
            .params(&query)?
            .read()
            .await?;
        Ok(page.topic_card_list)
    }
}
