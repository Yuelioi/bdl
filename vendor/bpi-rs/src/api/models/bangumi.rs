//! 剧集与媒体索引、点评和播放状态。新版播放响应在 result.video_info 下。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Season {
    pub season_id: u64,
    pub media_id: u64,
    pub title: String,
    pub cover: String,
    pub season_title: Option<String>,
    pub subtitle: Option<String>,
    pub evaluate: Option<String>,
    pub actors: Option<String>,
    pub staff: Option<String>,
    pub link: Option<String>,
    pub season_type: Option<i64>,
    pub status: Option<i64>,
    pub total: Option<u64>,
    pub styles: Option<Vec<String>>,
    pub stat: Option<Statistics>,
    pub rating: Option<Rating>,
    pub seasons: Option<Vec<SeasonEntry>>,
    pub episodes: Option<Vec<Episode>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SeasonEntry {
    pub season_id: u64,
    pub media_id: Option<u64>,
    pub season_title: String,
    pub cover: String,
    pub season_type: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Episode {
    pub id: u64,
    pub aid: Option<u64>,
    pub cid: Option<u64>,
    pub title: Option<String>,
    pub long_title: Option<String>,
    pub cover: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Statistics {
    pub views: u64,
    pub danmakus: u64,
    pub coins: u64,
    pub favorite: Option<u64>,
    pub likes: Option<u64>,
    pub reply: Option<u64>,
    pub share: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Rating {
    pub count: u64,
    pub score: f64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct OverseasSeason {
    pub season_id: u64,
    pub title: String,
    pub cover: Option<String>,
    pub evaluate: Option<String>,
    pub episodes: Option<Vec<Episode>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Index {
    pub num: u64,
    pub size: u64,
    pub total: u64,
    pub has_next: i64,
    pub list: Vec<IndexItem>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct IndexItem {
    pub media_id: u64,
    pub season_id: u64,
    pub title: String,
    pub cover: String,
    pub link: String,
    pub badge: Option<String>,
    pub score: Option<String>,
    pub index_show: Option<String>,
    #[serde(rename = "subTitle")]
    pub sub_title: Option<String>,
    pub is_finish: Option<i64>,
    pub season_status: Option<i64>,
    pub season_type: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Reviews {
    pub total: u64,
    pub list: Option<Vec<Review>>,
    pub next: Option<String>,
    pub count: Option<u64>,
    pub folded: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Review {
    pub review_id: u64,
    pub media_id: u64,
    pub mid: u64,
    pub content: String,
    pub title: Option<String>,
    pub url: Option<String>,
    pub progress: Option<String>,
    pub article_id: Option<u64>,
    pub score: f64,
    pub ctime: i64,
    pub mtime: i64,
    pub author: Author,
    pub stat: ReviewStats,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct ReviewStats {
    pub likes: u64,
    pub reply: Option<u64>,
    pub disliked: Option<i64>,
    pub liked: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Author {
    pub mid: u64,
    pub uname: String,
    pub avatar: String,
    pub level: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct SeasonStatus {
    pub views: u64,
    pub coins: u64,
    pub danmakus: u64,
    pub likes: u64,
    pub shares: u64,
    pub follow: u64,
    pub series_follow: Option<u64>,
    pub vt: Option<i64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RelatedVideo {
    pub aid: u64,
    pub cid: u64,
    pub bvid: String,
    pub title: String,
    pub pic: String,
    pub desc: String,
    pub duration: u64,
    pub pubdate: i64,
    pub owner: Owner,
    pub stat: VideoStats,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Owner {
    pub mid: u64,
    pub name: String,
    pub face: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct VideoStats {
    pub view: u64,
    pub like: u64,
    pub coin: u64,
    pub share: u64,
    pub danmaku: u64,
    pub reply: u64,
    pub favorite: u64,
}

#[cfg(feature = "bangumi")]
#[derive(Deserialize)]
#[non_exhaustive]
pub struct Playback {
    pub video_info: crate::bangumi::videostream_url::BangumiVideoStreamData,
}
