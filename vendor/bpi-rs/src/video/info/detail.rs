//! 获取视频超详细信息(Web端)
//!
//! [查看 API 文档](https://github.com/SocialSisterYi/bilibili-API-collect/tree/master/docs/video)

use crate::models::{LevelInfo, Nameplate, Official, OfficialVerify, Pendant, VipLabel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct VideoDetailData {
    #[serde(rename = "View")]
    pub view: View,
    #[serde(rename = "Card")]
    pub card: Card,
    #[serde(rename = "Tags")]
    pub tags: Vec<Tag>,
    #[serde(rename = "Reply")]
    pub reply: Reply,

    #[serde(rename = "Related")]
    pub related: Vec<Related>,

    #[serde(rename = "Spec")]
    pub spec: Option<serde_json::Value>,
    pub hot_share: HotShare,
    pub elec: Option<serde_json::Value>,
    pub emergency: Emergency,

    pub view_addit: ViewAddit,
    pub guide: Option<serde_json::Value>,
    pub query_tags: Option<serde_json::Value>,
    pub participle: Option<serde_json::Value>,
    pub module_ctrl: Option<serde_json::Value>,
    pub replace_recommend: bool,
    pub is_hit_labour_day_activity: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct View {
    pub bvid: String,
    pub aid: i64,
    pub videos: i32,
    pub tid: i32,
    pub tid_v2: i32,
    pub tname: String,
    pub tname_v2: String,
    pub copyright: i32,
    pub pic: String,
    pub title: String,
    pub pubdate: i64,
    pub ctime: i64,
    pub desc: String,
    pub desc_v2: Vec<DescV2>,
    pub state: i32,
    pub duration: i32,
    pub rights: Rights,
    pub owner: Owner,
    pub stat: Stat,
    pub argue_info: ArgueInfo,
    pub dynamic: String,
    pub cid: i64,
    pub dimension: Dimension,
    pub premiere: Option<serde_json::Value>,

    pub teenage_mode: i32,
    pub is_chargeable_season: bool,
    pub is_story: bool,
    pub is_upower_exclusive: bool,
    pub is_upower_play: bool,
    pub is_upower_preview: bool,
    pub enable_vt: i32,
    pub vt_display: String,
    pub is_upower_exclusive_with_qa: bool,
    pub no_cache: bool,
    pub pages: Vec<Page>,

    pub subtitle: Subtitle,
    pub is_season_display: bool,
    pub user_garb: UserGarb,
    pub honor_reply: serde_json::Value,
    pub like_icon: String,
    pub need_jump_bv: bool,
    pub disable_show_up_info: bool,
    pub is_story_play: i32,
    pub is_view_self: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct DescV2 {
    pub raw_text: String,
    #[serde(rename = "type")]
    pub desc_type: i32,
    pub biz_id: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Rights {
    pub bp: i32,
    pub elec: i32,
    pub download: i32,
    pub movie: i32,
    pub pay: i32,
    pub hd5: i32,
    pub no_reprint: i32,
    pub autoplay: i32,
    pub ugc_pay: i32,
    pub is_cooperation: i32,
    pub ugc_pay_preview: i32,
    pub no_background: i32,
    pub clean_mode: i32,
    pub is_stein_gate: i32,
    pub is_360: i32,
    pub no_share: i32,
    pub arc_pay: i32,
    pub free_watch: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Owner {
    pub mid: i64,
    pub name: String,
    pub face: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Stat {
    pub aid: i64,
    pub view: i64,
    pub danmaku: i64,
    pub reply: i64,
    pub favorite: i64,
    pub coin: i64,
    pub share: i64,
    pub now_rank: i32,
    pub his_rank: i32,
    pub like: i64,
    pub dislike: i64,
    pub evaluation: String,
    pub vt: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ArgueInfo {
    pub argue_msg: String,
    pub argue_type: i32,
    pub argue_link: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Dimension {
    pub width: i32,
    pub height: i32,
    pub rotate: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Page {
    pub cid: i64,
    pub page: i32,
    pub from: String,
    pub part: String,
    pub duration: i32,
    pub vid: String,
    pub weblink: String,
    pub dimension: Dimension,
    pub first_frame: Option<String>,
    pub ctime: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Subtitle {
    pub allow_submit: bool,
    pub list: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UserGarb {
    pub url_image_ani_cut: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Card {
    pub card: CardInfo,
    pub space: Space,
    pub following: bool,
    pub archive_count: i32,
    pub article_count: i32,
    pub follower: i32,
    pub like_num: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CardInfo {
    pub mid: String,
    pub name: String,
    pub approve: bool,
    pub sex: String,
    pub rank: String,
    pub face: String,
    pub face_nft: i32,
    pub face_nft_type: i32,
    #[serde(rename = "DisplayRank")]
    pub display_rank: String,
    pub regtime: i64,
    pub spacesta: i32,
    pub birthday: String,
    pub place: String,
    pub description: String,
    pub article: i32,
    pub attentions: Vec<serde_json::Value>,
    pub fans: i32,
    pub friend: i32,
    pub attention: i32,
    pub sign: String,
    pub level_info: LevelInfo,
    pub pendant: Pendant,
    pub nameplate: Nameplate,
    #[serde(rename = "Official")]
    pub official: Official,
    pub official_verify: OfficialVerify,
    pub vip: VIP,
    pub is_senior_member: i32,
    pub name_render: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VIP {
    #[serde(rename = "type")]
    pub vip_type: i32,
    pub status: i32,
    pub due_date: i64,
    pub vip_pay_type: i32,
    pub theme_type: i32,
    pub label: VipLabel,
    pub avatar_subscript: i32,
    pub nickname_color: String,
    pub role: i32,
    pub avatar_subscript_url: String,
    pub tv_vip_status: i32,
    pub tv_vip_pay_type: i32,
    pub tv_due_date: i64,
    pub avatar_icon: AvatarIcon,
    #[serde(rename = "vipType")]
    pub vip_type_alt: i32,
    #[serde(rename = "vipStatus")]
    pub vip_status_alt: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AvatarIcon {
    pub icon_resource: serde_json::Value,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Space {
    pub s_img: String,
    pub l_img: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Tag {
    pub tag_id: i64,
    pub tag_name: String,
    pub music_id: String,
    pub tag_type: String,
    pub jump_url: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Reply {
    pub page: Option<serde_json::Value>,
    pub replies: Vec<ReplyItem>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ReplyItem {
    pub rpid: i64,
    pub oid: i64,
    #[serde(rename = "type")]
    pub reply_type: i32,
    pub mid: i64,
    pub root: i64,
    pub parent: i64,
    pub dialog: i64,
    pub count: i32,
    pub rcount: i32,
    pub state: i32,
    pub fansgrade: i32,
    pub attr: i32,
    pub ctime: i64,
    pub like: i32,
    pub action: i32,
    pub content: Option<serde_json::Value>,
    pub replies: Option<Vec<ReplyItem>>,
    pub assist: i32,
    pub show_follow: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Related {
    pub aid: i64,
    pub videos: i32,
    pub tid: i32,
    pub tname: String,
    pub copyright: i32,
    pub pic: String,
    pub title: String,
    pub pubdate: i64,
    pub ctime: i64,
    pub desc: String,
    pub state: i32,
    pub duration: i32,
    pub mission_id: Option<i32>,
    pub rights: RelatedRights,
    pub owner: Owner,
    pub stat: RelatedStat,
    pub dynamic: String,

    pub cid: i64,
    pub dimension: Dimension,
    pub short_link_v2: String,
    pub up_from_v2: Option<i32>,
    pub first_frame: Option<String>,

    pub pub_location: Option<String>,
    pub cover43: String,
    pub tidv2: i32,
    pub tnamev2: String,
    pub pid_v2: i32,

    pub pid_name_v2: String,
    pub bvid: String,
    pub season_type: i32,
    pub season_id: Option<i32>,
    pub is_ogv: bool,
    pub ogv_info: Option<serde_json::Value>,
    pub rcmd_reason: String,
    pub enable_vt: i32,
    pub ai_rcmd: AIRcmd,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RelatedRights {
    pub bp: i32,
    pub elec: i32,
    pub download: i32,
    pub movie: i32,
    pub pay: i32,
    pub hd5: i32,
    pub no_reprint: i32,
    pub autoplay: i32,
    pub ugc_pay: i32,
    pub is_cooperation: i32,
    pub ugc_pay_preview: i32,
    pub no_background: i32,
    pub arc_pay: i32,
    pub pay_free_watch: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RelatedStat {
    pub aid: i64,
    pub view: i64,
    pub danmaku: i64,
    pub reply: i64,
    pub favorite: i64,
    pub coin: i64,
    pub share: i64,
    pub now_rank: i32,
    pub his_rank: i32,
    pub like: i64,
    pub dislike: i64,
    pub vt: i64,
    pub vv: i64,
    pub fav_g: i32,
    pub like_g: i32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AIRcmd {
    pub id: i64,
    pub goto: String,
    pub trackid: String,
    pub uniq_id: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct HotShare {
    pub show: bool,
    pub list: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Emergency {
    pub no_like: bool,
    pub no_coin: bool,
    pub no_fav: bool,
    pub no_share: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ViewAddit {
    #[serde(rename = "63")]
    pub field_63: bool,
    #[serde(rename = "64")]
    pub field_64: bool,
    #[serde(rename = "69")]
    pub field_69: bool,
    #[serde(rename = "71")]
    pub field_71: bool,
    #[serde(rename = "72")]
    pub field_72: bool,
}

#[cfg(test)]
mod tests {
    use crate::ids::Aid;
    use crate::video::params::VideoDetailParams;
    use crate::{BpiClient, BpiError};

    #[test]
    fn video_counts_can_exceed_32_bits() -> serde_json::Result<()> {
        let wide = 1_i64 << 32;
        let data = serde_json::json!({
            "aid":wide,"view":wide,"danmaku":wide,"reply":wide,"favorite":wide,"coin":wide,
            "share":wide,"now_rank":0,"his_rank":0,"like":wide,"dislike":wide,
            "evaluation":"","vt":-1,"vv":wide,"fav_g":0,"like_g":0
        });
        let main: super::Stat = serde_json::from_value(data.clone())?;
        let other: super::RelatedStat = serde_json::from_value(data)?;
        assert_eq!(
            (main.view, main.vt, other.vv, other.vt),
            (wide, -1, wide, -1)
        );
        Ok(())
    }

    #[test]
    fn reply_identifiers_retain_all_64_bits() -> serde_json::Result<()> {
        let id = i64::from(u32::MAX) + 1;
        let item: super::ReplyItem = serde_json::from_value(serde_json::json!({
            "rpid":id, "oid":id+1, "mid":id+2, "root":id+3, "parent":id+4, "dialog":i64::MAX,
            "type":1, "count":0, "rcount":0, "state":0, "fansgrade":0, "attr":0,
            "ctime":0, "like":0, "action":0, "assist":0, "show_follow":false
        }))?;
        assert_eq!(
            [
                item.rpid,
                item.oid,
                item.mid,
                item.root,
                item.parent,
                item.dialog
            ],
            [id, id + 1, id + 2, id + 3, id + 4, i64::MAX]
        );
        Ok(())
    }

    #[ignore = "legacy live API test; requires explicit BPI_LIVE_TEST review"]
    #[tokio::test]
    async fn test_video_detail() -> Result<(), BpiError> {
        let bpi = BpiClient::new().expect("client should build");

        let data = bpi
            .video()
            .detail(VideoDetailParams::from_aid(Aid::new(10001)?).need_elec(false))
            .await?;

        assert!(!data.view.title.is_empty());

        Ok(())
    }
}
