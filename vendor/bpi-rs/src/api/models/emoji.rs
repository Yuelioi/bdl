//! 表情包面板、已购表情与商店。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Catalog {
    pub all_packages: Vec<Package>,
    pub user_panel_packages: Option<Vec<Package>>,
    pub mall: Option<Mall>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Package {
    pub id: u64,
    pub text: String,
    pub url: String,
    pub r#type: i64,
    pub package_sub_title: Option<String>,
    pub expire_time: Option<i64>,
    pub mtime: Option<i64>,
    pub emote: Option<Vec<Emoji>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Emoji {
    pub id: u64,
    pub package_id: u64,
    pub text: String,
    pub url: String,
    pub r#type: i64,
    pub gif_url: Option<String>,
    pub mtime: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Mall {
    pub title: String,
    pub url: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Panel {
    pub packages: Vec<Package>,
    pub setting: Option<Settings>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Settings {
    pub attr: i64,
    pub focus_pkg_id: u64,
    pub recent_limit: u64,
    pub schema: Option<String>,
}
