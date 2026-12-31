//! 只读巡检中未通过、缺少前提或随后复测通过的记录。
//!
//! 记录描述指定日期的一次检查。没有记录不能推断成功，也不会阻止或改写请求。
//! 查询旧契约时，先看 `note` 区分旧地址和现行业务方法。
//!
//! ```
//! use bpi_rs::verification::{self, Outcome};
//! if let Some(check) = verification::find("login.daily_reward") {
//!     if let Outcome::HttpError(status) = check.outcome {
//!         println!("{} HTTP {status} {}", check.checked_on, check.note);
//!     }
//! }
//! ```

use serde::Serialize;

/// 服务的 HTTP 状态与响应正文中的业务码独立记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "code", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Outcome {
    HttpError(u16),
    ApiError(i32),
    /// 没有满足查询条件的输入，本次没有请求这个入口。
    MissingPrerequisite,
    /// 前一次查询失败，后来使用相同操作复测通过。
    PassedOnRecheck,
}

/// 只含操作级元信息，不包含请求、账号或回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Observation {
    /// 协议表中的规范名或业务契约名。
    pub id: &'static str,
    /// 检查日期，按北京时间记录。
    pub checked_on: &'static str,
    #[serde(flatten)]
    pub outcome: Outcome,
    pub note: &'static str,
}

macro_rules! observations {
    ($($id:literal, $on:literal, $outcome:expr, $note:literal;)*) => {
        /// 本版附带的复查记录。只读静态数据，查询时不会联网。
        pub const OBSERVATIONS: &[Observation] = &[
            $(Observation { id: $id, checked_on: $on, outcome: $outcome, note: $note },)*
        ];
    };
}

use Outcome::{ApiError, HttpError, MissingPrerequisite, PassedOnRecheck};

observations! {
    "album.DETAIL", "2026-12-27", HttpError(404), "旧地址不可用。用 user().album(...) 在作者相册的指定页核对作品编号。";
    "album.HOMEPAGE_PAINTER_ALBUMS_LIST", "2026-12-27", HttpError(404), "旧绘画列表不可用。话题图集只包含该话题下的内容。";
    "album.HOMEPAGE_PHOTOS_ALBUMS_LIST", "2026-12-27", HttpError(404), "旧摄影列表不可用。话题图集只包含该话题下的内容。";
    "album.HOMEPAGE_RECOMMENDED_PAINTERS", "2026-12-27", HttpError(404), "旧画师推荐不可用。可以从当前图集提取作者，缺少推荐排序。";
    "album.HOMEPAGE_RECOMMENDED_PHOTOS_UPPERS", "2026-12-27", HttpError(404), "旧摄影作者推荐不可用。可以从当前图集提取作者，缺少推荐排序。";
    "album.USER_ALBUMS", "2026-12-27", HttpError(404), "旧地址不可用。用 user().album(...) 按作者编号和页码查相册。";
    "app.SPLASH_BRAND", "2026-12-27", MissingPrerequisite, "缺少应用签名，未发起品牌启动图查询。";
    "audio.LIST_INFO_SONG_LIST", "2026-12-27", HttpError(404), "旧歌单接口不可用。移动网页只包含当前可见的曲目。";
    "bangumi.COLLECTIVE_INFO_OVERSEA", "2026-12-27", HttpError(502), "旧地址返回网关错误。国际站公开资料需使用国际站季编号。";
    "creative_center.DATA_UP_ARTICLE_SOURCE", "2026-12-27", HttpError(404), "缺少专栏阅读来源分布。专栏总览只提供汇总数据。";
    "dynamic.GET_REPOST", "2026-12-27", HttpError(404), "旧地址不可用。用 dynamic().forwards(...) 查询转发列表。";
    "dynamic.LIKES", "2026-12-27", HttpError(404), "旧地址不可用。互动页只能筛选当前页中明确标为赞的记录。";
    "dynamic.detail_pic", "2026-12-27", ApiError(-403), "仅指旧图文契约。现行 dynamic().pics(...) 读取动态详情，已单独验证。";
    "game.COMMENT", "2026-12-27", ApiError(-1203), "游戏详情可查评论数，缺少评论正文。";
    "game.SCORE", "2026-12-27", ApiError(-1203), "游戏详情可查综合评分，缺少各星级分布。";
    "live.gift_types", "2026-12-27", ApiError(-404), "仅指旧礼物契约。现行 live().gift_types() 读取 PC 礼物目录，已单独验证。";
    "live.replay_list", "2026-12-28", PassedOnRecheck, "此前返回业务码 -504。复测成功并在第一页结束，未验证后续页。";
    "live_area.LIST", "2026-12-27", ApiError(-352), "平台限制分区房间列表。分区目录只提供名称和编号。";
    "login.daily_reward", "2026-12-28", HttpError(412), "SDK 巡检的登录和会员检查通过，奖励查询受限。任务进度未知，停止重试。此前 MCP 单独查询曾通过。";
    "manga.DETAIL", "2026-12-27", ApiError(99), "完整作品详情受限。可查搜索概要，章节目录请在官方客户端查看。";
    "manga.EPISODE_IMAGES", "2026-12-27", ApiError(99), "正文图片受限。请使用官方阅读器。";
    "manga.INDEX", "2026-12-27", ApiError(99), "完整索引受限。筛选条件和推荐列表无法确认分类结果。";
    "search.CHANNEL", "2026-12-27", HttpError(404), "频道检索不可用。话题搜索只提供相关内容。";
    "user.DYNAMIC", "2026-12-27", HttpError(404), "旧地址不可用。用 dynamic().space_feed(...) 及新版游标查空间动态。";
    "user.EVENTS", "2026-12-27", HttpError(404), "稿件列表可提供创建和预约时间，不能确认实际公开时间。";
    "user.UPOWER_QA_DETAIL", "2026-12-27", MissingPrerequisite, "缺少有权读取的问题编号，未验证问答详情。";
    "video.PBP", "2026-12-27", HttpError(404), "弹幕分段可计算密度，无法还原官方高能曲线。";
    "video.STAT", "2026-12-27", HttpError(404), "旧地址不可用。用 video().stats(...) 从视频详情读取统计。";
    "video.VIDEO_SNAPSHOT_PVIDEO", "2026-12-27", HttpError(404), "旧地址不可用。用 video().snapshot(...) 查询播放器分镜。";
    "video_tag.GET_HISTORY_LIST", "2026-12-27", HttpError(404), "旧历史列表不可用。按话题编号和新游标查询当前内容。";
    "video_tag.GET_LIST", "2026-12-27", HttpError(404), "旧标签列表不可用。按话题编号查询当前内容。";
    "video_zone.NEW", "2026-12-27", ApiError(-404), "旧分区新稿协议未通过。现行 video_ranking().region_dynamic(...) 已单独验证。";
    "watchroom.INFO", "2026-12-27", MissingPrerequisite, "缺少已授权的一起看房间编号，未验证房间详情。";
    "watchroom.SEASON", "2026-12-27", MissingPrerequisite, "缺少已授权房间返回的片集信息，未验证房间片集。";
}

/// 用操作名查最近一次已记录的结果。`None` 表示本清单没有该项记录。
pub fn find(id: &str) -> Option<&'static Observation> {
    OBSERVATIONS.iter().find(|o| o.id.eq_ignore_ascii_case(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_preserve_wire_layer_and_distinguish_skips_from_rechecks() {
        let encoded = |outcome| serde_json::to_value(outcome).unwrap();
        assert_eq!(
            encoded(HttpError(412)),
            serde_json::json!({"status":"http_error","code":412})
        );
        assert_eq!(
            encoded(ApiError(-404)),
            serde_json::json!({"status":"api_error","code":-404})
        );
        assert_eq!(
            encoded(MissingPrerequisite),
            serde_json::json!({"status":"missing_prerequisite"})
        );
        assert_eq!(
            encoded(PassedOnRecheck),
            serde_json::json!({"status":"passed_on_recheck"})
        );
        assert!(find("unknown.route").is_none());
    }

    #[test]
    fn checks_have_distinct_names_and_resolve_to_read_only_operations() {
        let mut seen = std::collections::HashSet::new();
        for check in OBSERVATIONS {
            assert!(seen.insert(check.id.to_ascii_lowercase()));
            assert_eq!(find(&check.id.to_ascii_lowercase()), Some(check));
            assert!(!check.note.trim().is_empty());
            #[cfg(feature = "api")]
            if let Some(ep) = crate::api::Endpoint::find(check.id) {
                assert!(ep.is_read());
                assert_eq!(ep.verification(), Some(check));
            } else {
                assert!(matches!(
                    check.id,
                    "dynamic.detail_pic"
                        | "live.gift_types"
                        | "live.replay_list"
                        | "login.daily_reward"
                ));
            }
        }
    }
}
