//! 音乐详情及使用该音乐的视频。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Track {
    pub music_title: String,
    pub music_source: String,
    pub album: String,
    pub artists: Vec<Artist>,
    pub mv_aid: Option<u64>,
    pub mv_cid: Option<u64>,
    pub listen_pv: Option<u64>,
    pub music_hot: Option<u64>,
    pub mv_bvid: Option<String>,
    pub mv_cover: Option<String>,
    pub mv_lyric: Option<String>,
    pub music_publish: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Artist {
    pub mid: u64,
    pub name: String,
    pub face: String,
    pub identity: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Recommendations {
    pub list: Vec<Video>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Video {
    pub aid: u64,
    pub cid: u64,
    pub mid: u64,
    pub bvid: String,
    pub title: String,
    pub cover: String,
    pub up_nick_name: String,
    pub duration: u64,
    pub play: u64,
    pub danmu: u64,
    pub jump_url: Option<String>,
}
