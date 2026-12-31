//! 音频创作中心。上传授权与草稿信息不提供调试打印。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Category {
    pub dict_id: u64,
    pub type_id: u64,
    pub type_name: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Creator {
    pub mid: u64,
    pub face: String,
    pub name: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Video {
    pub avid: String,
    pub bvid: String,
    pub tid: u64,
    #[serde(rename = "videoCidList")]
    pub video_cid_list: Vec<Part>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Part {
    pub cid: u64,
    pub title: String,
    #[serde(rename = "isAvidCorrelated")]
    pub is_avid_correlated: Option<bool>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Image {
    pub url: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Lyric {
    pub url: String,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Preupload {
    #[serde(rename = "OK")]
    pub ok: i64,
    pub endpoint: String,
    pub upos_uri: String,
    pub auth: String,
    pub chunk_size: Option<u64>,
    pub threads: Option<u64>,
    pub biz_id: Option<u64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct SongReceipt {
    pub sid: u64,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct AlbumReceipt {
    pub menu_id: u64,
}

pub(crate) fn decode_preupload(bytes: &[u8]) -> crate::BpiResult<Preupload> {
    let target: Preupload = serde_json::from_slice(bytes)?;
    if target.ok != 1
        || target.auth.is_empty()
        || target.upos_uri.is_empty()
        || target.endpoint.is_empty()
    {
        return Err(crate::BpiError::parse("预上传授权无效"));
    }
    Ok(target)
}
