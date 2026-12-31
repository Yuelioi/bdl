//! 网络区域。定位结果属于个人信息，不提供调试输出。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct LiveZone {
    pub addr: String,
    pub city: String,
    pub country: String,
    pub isp: String,
    pub province: String,
    pub latitude: String,
    pub longitude: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Zone {
    pub addr: String,
    pub country: String,
    pub isp: String,
    pub province: String,
    pub country_code: i64,
    pub zone_id: i64,
    pub latitude: f64,
    pub longitude: f64,
}
