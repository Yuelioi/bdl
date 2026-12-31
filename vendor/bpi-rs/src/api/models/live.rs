//! 直播间、播放线路、关注、粉丝勋章和礼物。未开播时播放信息可空，直播时间和榜单名次允许负数。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Bag {
    pub time: i64,
    pub list: Option<Vec<BagItem>>,
    pub gift_config: Option<Vec<Gift>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct BagItem {
    pub bag_id: u64,
    pub gift_id: u64,
    pub gift_num: u64,
    pub gift_name: Option<String>,
    pub expire_at: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GuardRanking {
    pub info: GuardPage,
    pub list: Vec<Guard>,
    #[serde(rename = "top3")]
    pub top_three: Option<Vec<Guard>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct GuardPage {
    pub num: u64,
    pub now: u64,
    pub page: u64,
    pub achievement_level: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Guard {
    pub uid: u64,
    pub ruid: u64,
    pub username: String,
    pub face: String,
    pub rank: i64,
    pub guard_level: u64,
    pub guard_sub_level: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalRanking {
    pub list: Vec<RankedMedal>,
    pub own: RankedMedal,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RankedMedal {
    pub uid: u64,
    pub uname: String,
    pub face: String,
    pub rank: i64,
    pub level: u64,
    pub medal_name: Option<String>,
    pub guard_level: Option<u64>,
    pub target_id: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Medals {
    pub total_number: u64,
    pub has_medal: i64,
    pub page_info: MedalPage,
    pub list: Option<Vec<Medal>>,
    pub special_list: Option<Vec<Medal>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalPage {
    pub current_page: u64,
    pub total_page: u64,
    pub next_page: u64,
    pub has_more: bool,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Medal {
    pub room_info: Option<MedalRoom>,
    pub medal_info: MedalInfo,
    pub anchor_info: Option<MedalAnchor>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalRoom {
    pub room_id: u64,
    pub live_status: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalInfo {
    pub medal_id: u64,
    pub level: u64,
    pub medal_name: Option<String>,
    pub intimacy: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct MedalAnchor {
    pub uid: u64,
    pub uname: Option<String>,
    pub face: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct LiveFollows {
    pub total_count: u64,
    pub list: Option<Vec<Followed>>,
    pub recommend_rooms: Option<Vec<Followed>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct OfflineFollows {
    pub total_count: u64,
    pub no_room_count: u64,
    pub has_more: i64,
    pub list: Option<Vec<Followed>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Followed {
    pub uid: u64,
    pub roomid: Option<u64>,
    pub room_id: Option<u64>,
    pub uname: Option<String>,
    pub face: Option<String>,
    pub title: Option<String>,
    pub live_status: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct OnlineRanking {
    #[serde(rename = "onlineNum")]
    pub online_num: u64,
    #[serde(rename = "onlineNumText")]
    pub online_num_text: String,
    #[serde(rename = "OnlineRankItem")]
    pub items: Vec<OnlineUser>,
    #[serde(rename = "ownInfo")]
    pub own_info: Option<OnlineUser>,
    pub tips_text: Option<String>,
    pub value_text: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct OnlineUser {
    pub uid: u64,
    pub name: String,
    pub face: String,
    pub score: i64,
    pub rank: i64,
    pub guard_level: Option<u64>,
    pub wealth_level: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Event {
    pub face: String,
    pub message: String,
    pub name: String,
    pub status: String,
    #[serde(rename = "subData")]
    pub sub_data: Option<EventStats>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct EventStats {
    #[serde(rename = "anchorName")]
    pub anchor_name: Option<String>,
    #[serde(rename = "teamName")]
    pub team_name: Option<String>,
    pub level: Option<i64>,
    pub score: Option<i64>,
    #[serde(rename = "countDown")]
    pub count_down: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct GiftPanel {
    pub max_send_gift: u64,
    pub combo_interval_time: u64,
    pub bag_tab_disable: i64,
    pub room_gift_list: Option<Vec<Gift>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Gift {
    pub id: u64,
    pub name: String,
    pub coin_type: String,
    pub price: i64,
    pub r#type: Option<i64>,
    pub img_basic: Option<String>,
    pub img_dynamic: Option<String>,
    pub desc: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SpecialGifts {
    pub gift_config: Vec<Gift>,
    pub list: Vec<Placement>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Placement {
    pub id: u64,
    pub gift_id: u64,
    pub position: i64,
    pub is_top: Option<i64>,
    pub can_top: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct History {
    pub count: u64,
    pub title: String,
    pub list: Option<Vec<RecentRoom>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct RecentRoom {
    pub uid: u64,
    pub roomid: u64,
    pub uname: String,
    pub face: String,
    pub title: String,
    pub live_status: i64,
    pub area_v2_name: Option<String>,
    pub user_cover: Option<String>,
    pub fans_num: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct CreatorStats {
    pub room_id: u64,
    pub live_time: i64,
    pub bili_coins: i64,
    pub san: i64,
    pub master: Level,
    pub count: Counts,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Level {
    pub current: i64,
    pub level: i64,
    pub next: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Counts {
    pub achieve: u64,
    pub fans_medal: u64,
    pub guard: u64,
    pub title: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Tickets {
    pub free_ticket: TicketBalance,
    pub pay_ticket: TicketBalance,
    pub popular_gift: bool,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct TicketBalance {
    pub exchange: i64,
    pub limit: i64,
    pub num: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Room {
    pub room_info: RoomMetadata,
    pub anchor_info: AnchorInfo,
    pub watched_show: Option<Watched>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RoomMetadata {
    pub room_id: u64,
    pub uid: u64,
    pub short_id: u64,
    pub online: u64,
    pub area_id: u64,
    pub parent_area_id: u64,
    pub title: String,
    pub cover: String,
    pub description: String,
    pub area_name: String,
    pub parent_area_name: String,
    pub tags: String,
    pub live_status: i64,
    pub live_start_time: i64,
    pub live_id: Option<u64>,
    pub keyframe: Option<String>,
    pub background: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Watched {
    pub num: u64,
    pub text_small: String,
    pub text_large: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct AnchorInfo {
    pub base_info: Anchor,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Anchor {
    pub uname: String,
    pub face: String,
    pub gender: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Player {
    pub room_id: u64,
    pub uid: u64,
    pub short_id: u64,
    pub live_status: i64,
    pub live_time: i64,
    pub encrypted: bool,
    pub is_hidden: bool,
    pub is_locked: bool,
    pub is_portrait: bool,
    pub play_url: Option<Streams>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PlayerV2 {
    pub room_id: u64,
    pub uid: u64,
    pub short_id: u64,
    pub live_status: i64,
    pub live_time: i64,
    pub encrypted: bool,
    pub is_hidden: bool,
    pub is_locked: bool,
    pub is_portrait: bool,
    pub playurl_info: Option<PlayInfo>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PlayInfo {
    pub playurl: PlayUrls,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct PlayUrls {
    pub stream: Vec<Stream>,
    pub g_qn_desc: Option<Vec<Quality>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Stream {
    pub protocol_name: String,
    pub format: Vec<StreamFormat>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct StreamFormat {
    pub format_name: String,
    pub codec: Vec<Codec>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Codec {
    pub codec_name: String,
    pub base_url: String,
    pub current_qn: u64,
    pub accept_qn: Vec<u64>,
    pub url_info: Vec<Host>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Host {
    pub host: String,
    pub extra: String,
    pub stream_ttl: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Streams {
    pub current_qn: u64,
    pub durl: Vec<StreamUrl>,
    pub quality_description: Option<Vec<Quality>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct StreamUrl {
    pub url: String,
    pub order: u64,
    pub length: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Quality {
    pub qn: u64,
    pub desc: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Weekly {
    pub list: Vec<WeeklyUser>,
    pub own: WeeklyUser,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct WeeklyUser {
    pub uid: u64,
    pub uname: String,
    pub face: String,
    pub rank: i64,
    pub score: i64,
    pub rank_text: Option<String>,
    pub guard_level: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Guards {
    pub count: u64,
    pub list: Option<Vec<GuardSubscription>>,
    pub pageinfo: GuardPages,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct GuardPages {
    #[serde(rename = "curPage")]
    pub cur_page: u64,
    #[serde(rename = "totalPage")]
    pub total_page: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct GuardSubscription {
    pub room_id: u64,
    pub ruid: u64,
    pub rusername: String,
    pub guard_level: u64,
    pub expired_time: String,
    pub expired_date: String,
    pub live_status: i64,
    pub accompany_days: Option<u64>,
    pub auto_renew: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Account {
    pub uid: u64,
    pub uname: String,
    pub face: String,
    pub gold: i64,
    pub silver: i64,
    #[serde(rename = "billCoin")]
    pub bill_coin: f64,
    pub user_level: i64,
    pub user_intimacy: i64,
    pub user_next_intimacy: i64,
    pub vip: Option<i64>,
    pub svip: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Viewer {
    pub info: ViewerInfo,
    pub relation: Relationship,
    pub wallet: Option<Wallet>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct ViewerInfo {
    pub uid: u64,
    pub uname: String,
    pub uface: String,
    pub main_rank: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Relationship {
    pub is_fans: bool,
    pub is_followed: bool,
    pub is_in_fansclub: bool,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Wallet {
    pub gold: i64,
    pub silver: i64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Reserve {
    pub sid: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct SendGift {
    pub uid: u64,
    pub gift_id: u64,
    pub gift_name: Option<String>,
    pub gift_num: Option<u64>,
    pub total_coin: Option<u64>,
    pub coin_type: Option<String>,
}
