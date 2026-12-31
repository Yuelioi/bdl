//! 首页资源位、频道收藏夹与媒体条目。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct FolderGroup {
    pub id: u64,
    pub name: String,
    pub uri: String,
    #[serde(rename = "mediaListResponse")]
    pub media_list_response: Folders,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Folders {
    pub count: u64,
    pub has_more: bool,
    pub list: Option<Vec<Folder>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Folder {
    pub id: u64,
    pub fid: u64,
    pub title: String,
    pub cover: String,
    pub intro: Option<String>,
    pub link: Option<String>,
    pub media_count: Option<u64>,
    pub is_top: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Resource {
    pub id: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub intro: String,
    pub link: Option<String>,
    pub r#type: i64,
    pub ctime: i64,
    pub pubtime: i64,
    pub duration: u64,
    pub page: u64,
    pub upper: Author,
    pub cnt_info: Counts,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Author {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub jump_link: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Counts {
    pub collect: u64,
    pub danmaku: u64,
    pub play: u64,
    pub reply: u64,
    pub vt: Option<i64>,
}
