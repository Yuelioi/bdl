//! 装扮商城与收藏集。价格和时间按原协议单位保留，未销售和无库存可能用负数表示。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Shelf {
    pub group: String,
    pub offset_info: String,
    pub has_more: i64,
    pub page: Page,
    pub list: Option<Vec<Item>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Page {
    pub pn: u64,
    pub ps: u64,
    pub total: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Search {
    pub pn: u64,
    pub ps: u64,
    pub total: u64,
    pub list: Option<Vec<Item>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Item {
    pub item_id: u64,
    pub name: String,
    pub state: Option<String>,
    pub tag: Option<String>,
    pub group_name: Option<String>,
    pub jump_link: Option<String>,
    pub sale_count_desc: Option<String>,
    pub sale_left_time: Option<i64>,
    pub sale_time_end: Option<i64>,
    pub sale_surplus: Option<i64>,
    pub properties: Option<Properties>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Properties {
    pub image: Option<String>,
    pub image_preview: Option<String>,
    pub dlc_act_id: Option<String>,
    pub dlc_lottery_id: Option<String>,
    pub dlc_act_status: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Collections {
    pub is_more: bool,
    pub site: i64,
    pub list: Vec<Activity>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Activity {
    pub act_id: u64,
    pub lottery_id: u64,
    pub act_name: String,
    pub act_desc: String,
    pub act_pic: String,
    pub act_link: String,
    pub lottery_type: i64,
    pub tag: Option<String>,
    pub sale_price: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Collection {
    pub act_title: String,
    pub act_desc: String,
    pub display_title: Option<String>,
    pub act_square_img: Option<String>,
    pub product_introduce: Option<String>,
    pub cur_time: i64,
    pub start_time: i64,
    pub end_time: i64,
    pub lottery_list: Vec<Lottery>,
    pub related_mids: Option<Vec<String>>,
    pub total_book_cnt: Option<u64>,
    pub total_buy_cnt: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Lottery {
    pub lottery_id: u64,
    pub goods_id: u64,
    pub lottery_name: String,
    pub goods_name: String,
    pub lottery_desc: Option<String>,
    pub lottery_image: Option<String>,
    pub lottery_type: i64,
    pub item_owned_cnt: Option<u64>,
    pub item_total_cnt: Option<u64>,
    pub start_time: i64,
    pub end_time: i64,
    pub price: i64,
    pub discount: Option<Discount>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Discount {
    pub price: i64,
    pub origin_price: i64,
    pub discount_tag: Option<String>,
    pub discount_type: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct LotteryDetail {
    pub lottery_id: u64,
    pub name: String,
    pub total_book_cnt: u64,
    pub is_booked: i64,
    pub item_list: Option<Vec<Prize>>,
    pub collect_list: Option<Redemptions>,
    pub act_rights_infos: Option<Vec<Right>>,
    pub physical_exchange: Option<i64>,
    pub is_fission: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Prize {
    pub item_type: i64,
    /// 卡片信息位于这一层，各奖品并不共享同一个物品编号字段。
    pub card_info: Option<Card>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Card {
    pub card_type_id: u64,
    pub card_name: String,
    pub card_img: String,
    pub card_type: i64,
    pub card_sub_type: Option<i64>,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub video_list: Option<Vec<String>>,
    pub card_scarcity: Option<i64>,
    pub own_count: Option<u64>,
    pub is_limited_card: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Redemptions {
    pub collect_infos: Option<Vec<Redemption>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Redemption {
    pub collect_id: u64,
    pub start_time: i64,
    pub end_time: i64,
    pub redeem_text: String,
    pub redeem_item_type: i64,
    pub redeem_item_id: String,
    pub redeem_item_name: String,
    pub redeem_item_image: String,
    pub owned_item_amount: u64,
    pub require_item_amount: u64,
    pub has_redeemed_cnt: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Right {
    pub range_type: i64,
    pub rights_type: i64,
    pub resource: String,
    pub extra: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Garb {
    pub fan_user: Owner,
    pub suit_items: Option<Vec<Item>>,
    pub unlock_items: Option<Vec<Item>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Owner {
    pub mid: u64,
    pub nickname: String,
    pub avatar: String,
}
