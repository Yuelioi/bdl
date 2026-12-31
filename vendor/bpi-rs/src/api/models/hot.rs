//! 热门词条、类型和分页。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Buzzwords {
    pub buzzwords: Vec<Word>,
    pub r#type: Category,
    pub page: super::audio::Page,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Word {
    pub id: u64,
    pub name: String,
    pub picture: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Category {
    pub id: u64,
    pub name: String,
    pub level: i64,
}
