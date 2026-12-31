//! 演出购票。价格按接口最小货币单位传递，时间为 Unix 秒。仅查询项目不下单。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Project {
    pub id: u64,
    pub name: String,
    pub cover: String,
    pub description: Option<String>,
    pub show_date: Option<String>,
    pub refund_desc: Option<String>,
    pub ticket_desc: Option<String>,
    pub start_time: i64,
    pub end_time: i64,
    pub price_low: u64,
    pub price_high: u64,
    pub sale_flag: Option<String>,
    pub sale_start: Option<i64>,
    pub sale_end: Option<i64>,
    pub venue_id: Option<u64>,
    pub venue_info: Option<Venue>,
    pub screen_list: Vec<Screen>,
    pub guests: Option<Vec<Guest>>,
    pub has_eticket: Option<bool>,
    pub has_paper_ticket: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Venue {
    pub id: u64,
    pub name: String,
    pub province_name: Option<String>,
    pub city_name: Option<String>,
    pub district_name: Option<String>,
    pub address_detail: Option<String>,
    pub traffic: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Screen {
    pub id: u64,
    pub name: String,
    pub start_time: i64,
    pub show_date: Option<String>,
    pub sale_start: Option<i64>,
    pub sale_end: Option<i64>,
    pub clickable: Option<bool>,
    pub ticket_list: Option<Vec<Ticket>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Ticket {
    pub id: u64,
    pub price: u64,
    pub desc: String,
    pub project_id: Option<u64>,
    pub num: Option<u64>,
    pub is_sale: Option<i64>,
    pub is_refund: Option<i64>,
    pub less_lv: Option<i64>,
    pub clickable: Option<bool>,
    pub anonymous_buy: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Guest {
    pub id: u64,
    pub name: String,
    pub guest_id: Option<u64>,
    pub uid: Option<u64>,
    pub description: Option<String>,
    pub guest_img: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct BuyerList {
    pub max_limit: u64,
    pub list: Option<Vec<Buyer>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Buyer {
    pub id: u64,
    pub name: Option<String>,
    pub tel: Option<String>,
    pub personal_id: Option<String>,
    pub id_type: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct OrderToken {
    pub token: String,
    pub token_available_time: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Order {
    pub order_id: u64,
    pub order_id_str: Option<String>,
    pub pay_money: Option<u64>,
    pub total_money: Option<u64>,
    pub expire_time: Option<i64>,
}

/// 展出详情里一个场次、一个票档的标价小计。没有预占库存、配送费或优惠信息。
#[derive(Debug)]
pub struct TicketSubtotal<'a> {
    pub screen: &'a Screen,
    pub ticket: &'a Ticket,
    pub quantity: u32,
    pub subtotal: u64,
}

impl Project {
    /// 根据公开项目数据核对场次、票档和张数，不访问实名信息或发起订单。
    /// 拒绝重复编号和不一致的项目归属。小计与 Ticket::price 使用相同单位。
    pub fn subtotal(
        &self,
        screen_id: u64,
        sku_id: u64,
        quantity: u32,
    ) -> crate::BpiResult<TicketSubtotal<'_>> {
        let invalid = || {
            crate::BpiError::invalid_parameter(
                "screen_id/sku_id/quantity",
                "check screen, ticket and quantity",
            )
        };
        if self.id == 0 || screen_id == 0 || sku_id == 0 || quantity == 0 {
            return Err(invalid());
        }
        let mut screens = self.screen_list.iter().filter(|s| s.id == screen_id);
        let screen = screens.next().ok_or_else(invalid)?;
        let mut tickets = screen
            .ticket_list
            .iter()
            .flatten()
            .filter(|t| t.id == sku_id);
        let ticket = tickets.next().ok_or_else(invalid)?;
        if screens.next().is_some()
            || tickets.next().is_some()
            || ticket.project_id.is_some_and(|id| id != self.id)
        {
            return Err(invalid());
        }
        let subtotal = ticket
            .price
            .checked_mul(u64::from(quantity))
            .ok_or_else(invalid)?;
        Ok(TicketSubtotal {
            screen,
            ticket,
            quantity,
            subtotal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subtotal_requires_an_unambiguous_screen_sku_and_project() {
        let mut p:Project=serde_json::from_value(serde_json::json!({
            "id":10,"name":"demo","cover":"","start_time":1,"end_time":2,"price_low":500,"price_high":600,
            "screen_list":[{"id":2,"name":"day","start_time":1,"ticket_list":[
            {"id":3,"price":550,"desc":"seat","project_id":10,"clickable":false}]}]
        })).unwrap();
        let q = p.subtotal(2, 3, 4).unwrap();
        assert_eq!(q.subtotal, 2200);
        assert_eq!(q.ticket.clickable, Some(false));
        assert!(p.subtotal(2, 3, 0).is_err());
        assert!(p.subtotal(1, 3, 1).is_err());
        assert!(p.subtotal(2, 4, 1).is_err());
        let t = &mut p.screen_list[0].ticket_list.as_mut().unwrap()[0];
        t.project_id = Some(11);
        assert!(p.subtotal(2, 3, 1).is_err());
        let t = &mut p.screen_list[0].ticket_list.as_mut().unwrap()[0];
        t.project_id = Some(10);
        t.price = u64::MAX;
        assert!(p.subtotal(2, 3, 2).is_err());
        p.screen_list.push(p.screen_list[0].clone());
        assert!(p.subtotal(2, 3, 1).is_err());
    }
}
