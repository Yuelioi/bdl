//! 国际站的番剧编号只在 bilibili.tv 内使用，和国内站 SeasonId 相互独立。
use super::BangumiClient;
use crate::{BilibiliRequest, BpiError, BpiResult};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU64;

const MEDIA: &str = "https://api.bilibili.tv/intl/gateway/web/v2/ogv/media/season_info";

/// 国际版番剧公开资料。播放量等展示文本可能含单位，不按整数解释。
#[derive(Clone, Debug, Deserialize, Serialize)]
#[non_exhaustive]
pub struct InternationalSeason {
    pub season_id: String,
    pub title: String,
    pub origin_name: Option<String>,
    pub description: Option<String>,
    pub season_type: Option<String>,
    pub styles: Option<Vec<InternationalStyle>>,
    pub view: Option<String>,
    pub index_show: Option<String>,
    pub total_episodes_text: Option<String>,
    pub is_finished: Option<bool>,
    pub vertical_cover: Option<String>,
    pub area_names: Option<String>,
    pub player_date: Option<String>,
    pub update_pattern: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[non_exhaustive]
pub struct InternationalStyle {
    pub title: String,
}

#[derive(Deserialize)]
struct Media {
    season: InternationalSeason,
}

impl Media {
    fn checked(self, id: NonZeroU64) -> BpiResult<InternationalSeason> {
        if self.season.season_id != id.to_string() || self.season.title.trim().is_empty() {
            return Err(BpiError::parse("国际版剧集编号或标题未能核对"));
        }
        Ok(self.season)
    }
}

impl BangumiClient<'_> {
    fn public_media(&self, id: NonZeroU64) -> BpiResult<reqwest::RequestBuilder> {
        let url = reqwest::Url::parse(MEDIA).map_err(|_| BpiError::parse("国际版剧集地址无效"))?;
        Ok(self.client.external_get(url).with_user_agent().query(&[
            ("season_id", id.to_string()),
            ("s_locale", "en_US".into()),
            ("platform", "web".into()),
        ]))
    }

    /// 读取 bilibili.tv 的公开资料，不携带国内站登录态，不获取播放地址。
    /// 请用国际站页面的季编号，例如 /en/play/2433174 中的 2433174。
    pub async fn international_season(&self, id: NonZeroU64) -> BpiResult<InternationalSeason> {
        let result: Media = self
            .public_media(id)?
            .send_bpi_payload("bangumi.international.media")
            .await?;
        result.checked(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_only_and_enforces_the_international_identifier() -> BpiResult<()> {
        let client = crate::BpiClient::builder()
            .cookie("DedeUserID=7; SESSDATA=demo; bili_jct=demo; buvid3=demo")
            .build()?;
        let id = NonZeroU64::new(13).unwrap();
        let req = client.bangumi().public_media(id)?.build().unwrap();
        assert_eq!(req.method(), reqwest::Method::GET);
        assert_eq!(req.url().host_str(), Some("api.bilibili.tv"));
        assert_eq!(
            req.url().path(),
            "/intl/gateway/web/v2/ogv/media/season_info"
        );
        assert!(
            req.url()
                .query_pairs()
                .any(|(k, v)| k == "season_id" && v == "13")
        );
        for h in ["cookie", "authorization", "referer", "origin"] {
            assert!(!req.headers().contains_key(h));
        }
        let media = || {
            serde_json::from_str::<Media>(r#"{"season":{"season_id":"13","title":"sample","view":"1.2M","styles":[{"title":"test"}],"view_history":{"position":5}}}"#).unwrap()
        };
        assert!(media().checked(NonZeroU64::new(4).unwrap()).is_err());
        let output = serde_json::to_value(media().checked(id)?)?;
        assert_eq!(output["view"], "1.2M");
        assert!(output.get("view_history").is_none());
        Ok(())
    }
}
