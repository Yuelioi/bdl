use serde::{Deserialize, Serialize};

#[cfg(test)]
use super::params::VideoRankingListParams;

// --- 获取分区视频排行榜列表 ---

/// 排行榜、热门与分区列表共用的稿件。不同榜单的扩展字段仍保留在 inner。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankingVideoItem {
    pub aid: u64,
    pub cid: u64,
    pub bvid: String,
    pub title: String,
    pub state: i32,
    pub duration: u64,
    pub owner: RankingOwner,
    pub stat: RankingStat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub others: Option<Vec<RankingVideoItem>>,
    #[serde(flatten)]
    pub inner: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankingOwner {
    pub mid: u64,
    pub name: String,
    pub face: String,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankingStat {
    pub aid: u64,
    pub view: u64,
    pub danmaku: u64,
    pub reply: u64,
    pub favorite: u64,
    pub coin: u64,
    pub share: u64,
    pub like: u64,
    pub dislike: u64,
    pub now_rank: i64,
    pub his_rank: i64,
    pub vt: i64,
    pub vv: u64,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

/// 排行榜列表数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankingListData {
    /// 备注信息
    pub note: String,
    /// 视频列表
    pub list: Vec<RankingVideoItem>,
}

#[cfg(test)]
mod tests {
    use super::super::params::VideoRankingType;
    use super::*;
    use crate::BpiClient;
    use tracing::info;

    #[ignore = "legacy live API test; requires explicit BPI_LIVE_TEST review"]
    #[tokio::test]
    async fn test_video_ranking_list() {
        let bpi = BpiClient::new().expect("client should build");
        // 获取全站排行榜
        let resp = bpi
            .video_ranking()
            .ranking_list(VideoRankingListParams::new())
            .await;

        info!("{:?}", resp);
        assert!(resp.is_ok());

        let data = resp.unwrap();
        info!("note: {}", data.note);
        info!("排行榜视频数: {}", data.list.len());
        if let Some(first_item) = data.list.first() {
            info!(
                "first item: {}",
                serde_json::to_string_pretty(&first_item).unwrap()
            );
        }
    }

    #[ignore = "legacy live API test; requires explicit BPI_LIVE_TEST review"]
    #[tokio::test]
    async fn test_video_ranking_list_with_rid() {
        let bpi = BpiClient::new().expect("client should build");
        // 获取日常分区排行榜 (rid=21)
        let params = VideoRankingListParams::new()
            .with_rid(21)
            .expect("rid is valid");
        let resp = bpi.video_ranking().ranking_list(params).await;

        info!("{:?}", resp);
        assert!(resp.is_ok());

        let data = resp.unwrap();
        info!("note: {}", data.note);
        info!("排行榜视频数: {}", data.list.len());
    }

    #[ignore = "legacy live API test; requires explicit BPI_LIVE_TEST review"]
    #[tokio::test]
    async fn test_video_ranking_list_with_type() {
        let bpi = BpiClient::new().expect("client should build");
        // 获取新人排行榜
        let params = VideoRankingListParams::new().with_type(VideoRankingType::Rookie);
        let resp = bpi.video_ranking().ranking_list(params).await;

        info!("{:?}", resp);
        assert!(resp.is_ok());

        let data = resp.unwrap();
        info!("note: {}", data.note);
        info!("排行榜视频数: {}", data.list.len());
    }
}
