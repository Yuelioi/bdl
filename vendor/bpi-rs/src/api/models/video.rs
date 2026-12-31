//! 视频互动、分镜预览及在线人数服务。CID 反查来源于第三方，不发送账号信息。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct CidInfo {
    pub cid: u64,
    pub aid: u64,
    pub page: u64,
    pub title: String,
    pub subtitle: String,
    pub mid: u64,
    pub author: String,
    pub cover: String,
    pub r#type: String,
    pub vid: String,
    pub duration: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Favorite {
    pub favoured: bool,
    pub count: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Interaction {
    pub attention: bool,
    pub dislike: bool,
    pub favorite: bool,
    pub like: bool,
    pub coin: u64,
    pub season_fav: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Triple {
    pub like: bool,
    pub coin: bool,
    pub fav: bool,
    pub multiply: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Subtitle {
    pub subtitle_id: u64,
    pub subtitle_id_str: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Broadcast {
    pub domain: String,
    pub nodes: Vec<String>,
    pub heartbeat: u64,
    pub heartbeat_max: u64,
    pub tcp_port: u16,
    pub ws_port: u16,
    pub wss_port: u16,
    pub wss_port_v2: Option<u16>,
    pub backoff: Backoff,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Backoff {
    pub base_delay: u64,
    pub max_delay: u64,
    pub factor: f64,
    pub jitter: f64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Highlights {
    pub step_sec: f64,
    pub events: Points,
    pub tagstr: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Points {
    pub default: Vec<f64>,
}

pub(crate) fn decode_highlights(bytes: &[u8]) -> crate::BpiResult<Highlights> {
    #[derive(Deserialize)]
    struct Header {
        code: Option<i32>,
    }

    if let Some(code) = serde_json::from_slice::<Header>(bytes)?
        .code
        .filter(|code| *code != 0)
    {
        return Err(crate::BpiError::from_code(code));
    }

    let result: Highlights = serde_json::from_slice(bytes)?;

    if result.step_sec <= 0.0 {
        return Err(crate::BpiError::parse("高能进度条采样间隔无效"));
    }

    Ok(result)
}
