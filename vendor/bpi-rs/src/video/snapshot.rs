//! 分镜拼图与时间索引。使用播放器当前的 videoshot 协议。
use serde::Deserialize;

pub(crate) const SNAPSHOT_ENDPOINT: &str = "https://api.bilibili.com/x/player/videoshot";

/// 分镜图片按时间排列，每张拼图包含 img_x_len 列、img_y_len 行。
#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct VideoSnapshot {
    /// 每张分镜拼图的地址。
    pub image: Vec<String>,
    pub img_x_len: u64,
    pub img_y_len: u64,
    pub img_x_size: u64,
    pub img_y_size: u64,
    /// 分镜索引数据的地址。
    pub pvdata: String,
    /// 请求 index=1 时返回的分镜时刻，按秒计。
    pub index: Option<Vec<u64>>,
}
