//! 音乐榜单、歌单和推荐位。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ArtistStats {
    pub creations: u64,
    pub fans: u64,
    pub listen: u64,
    pub play: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct MusicVideos {
    pub page: Page,
    pub result: Vec<MusicVideo>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Page {
    pub num: u64,
    pub size: u64,
    pub total: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct MusicVideo {
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub up_mid: u64,
    pub publisher_id: u64,
    pub publisher_name: String,
    pub click: u64,
    pub coin: u64,
    pub dm: u64,
    pub duration: u64,
    pub fav: u64,
    pub archive_state: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Banner {
    pub id: u64,
    pub title: String,
    pub pic: String,
    pub url: String,
    pub name: Option<String>,
    pub intro: Option<String>,
    pub sub_title: Option<String>,
    pub litpic: Option<String>,
    pub pos_num: Option<u64>,
    pub aid: Option<u64>,
    pub epid: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Playlist {
    #[serde(rename = "menuId")]
    pub menu_id: u64,
    pub uid: u64,
    pub title: String,
    pub uname: String,
    pub cover: String,
    pub intro: String,
    pub snum: u64,
    pub r#type: i64,
    pub ctime: i64,
    pub statistic: Statistics,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Statistics {
    pub sid: u64,
    pub play: u64,
    pub collect: u64,
    pub comment: u64,
    pub share: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct MenuTag {
    pub id: u64,
    pub name: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Songs {
    #[serde(rename = "curPage")]
    pub cur_page: u64,
    #[serde(rename = "pageCount")]
    pub page_count: u64,
    #[serde(rename = "totalSize")]
    pub total_size: u64,
    pub data: Vec<Song>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Song {
    pub id: u64,
    pub title: String,
    pub author: String,
    pub cover: String,
    pub uid: Option<u64>,
    pub duration: Option<u64>,
    pub intro: Option<String>,
    pub statistic: Option<Statistics>,
}
