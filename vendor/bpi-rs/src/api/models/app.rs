//! 客户端启动页资源和展示约束。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SplashConfig {
    pub max_time: i64,
    pub min_interval: i64,
    pub pull_interval: i64,
    pub splash_request_id: Option<String>,
    pub keep_ids: Option<Vec<u64>>,
    pub list: Option<Vec<Splash>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Splash {
    pub id: u64,
    pub image: Option<String>,
    pub duration: Option<u64>,
    pub begin_time: Option<i64>,
    pub end_time: Option<i64>,
    pub uri: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct BrandList {
    pub list: Vec<Brand>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Brand {
    pub id: u64,
    pub logo: Option<String>,
    pub splash: Option<String>,
}
