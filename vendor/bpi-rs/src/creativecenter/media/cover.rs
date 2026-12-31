//! 智能封面任务。创建和启动虽然使用 GET，但均为写操作，不会隐式调用。

use super::{CreativeCenterClient, check_filename, wire};
use crate::ids::Cid;
use crate::{BpiError, BpiResult};
use reqwest::{
    RequestBuilder,
    multipart::{Form, Part},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const CREATE: &str = "https://member.bilibili.com/x/vupre/web/archive/aicover/taskcreate";
const FRAME: &str = "https://member.bilibili.com/x/vupre/web/archive/aicover/upload";
const START: &str = "https://member.bilibili.com/x/vupre/web/archive/aicover/taskstart";
const STATUS: &str = "https://member.bilibili.com/x/vupre/web/archive/aicover/taskquery";

/// 平台返回的一组候选封面。处理中可能只生成了其中一种尺寸。
#[derive(Deserialize)]
pub struct AiCoverCandidate {
    pub state: Option<i32>,
    /// 16:9 封面。
    pub pic: Option<String>,
    /// 4:3 封面。
    pub pic43: Option<String>,
}

/// 查询时的任务状态。SDK 不会代为轮询或修改稿件。
#[derive(Deserialize)]
pub struct AiCoverStatus {
    /// 0 尚未创建，1 待启动，2 处理中，3 已结束，4 失败。
    pub state: i32,
    pub task_id: Option<u64>,
    pub is_game: Option<i32>,
    /// 再次查询前的建议等待毫秒数。
    pub next_poll_ms: Option<u64>,
    pub covers: Option<Vec<AiCoverCandidate>>,
}

/// 已上传的封面生成素材。音频、帧图和 CID 应来自同一视频。
#[derive(Serialize)]
pub struct AiCoverInput<'a> {
    cid: Cid,
    filename: &'a str,
    video_duration: f64,
    type_id: u32,
    voice_url: &'a str,
    video_frames: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    video_title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<u32>,
}

fn frame_url_valid(value: &str) -> bool {
    // 帧上传返回 BFS 素材标识，直接传给 taskstart，不能换成展示图的 HTTP 地址。
    value
        .strip_prefix("bfs://")
        .and_then(|file| file.strip_suffix(".jpg"))
        .is_some_and(|key| key.len() == 40 && key.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl<'a> AiCoverInput<'a> {
    /// `category_id` 对应网页端的 human_type2。使用封面音频上传返回的 UPOS 地址，
    /// 并按时间顺序传入帧图上传返回的 `bfs://` 标识。
    pub fn new(
        cid: Cid,
        filename: &'a str,
        duration_seconds: f64,
        category_id: u32,
        voice_uri: &'a str,
        frames: &[&str],
    ) -> BpiResult<Self> {
        check_filename(filename)?;
        if !duration_seconds.is_finite() || duration_seconds <= 0.0 {
            return Err(BpiError::invalid_parameter(
                "video_duration",
                "视频时长必须是正数",
            ));
        }
        if category_id == 0 {
            return Err(BpiError::invalid_parameter(
                "type_id",
                "请选择有效的网页分区",
            ));
        }
        if !voice_uri.strip_prefix("upos://").is_some_and(|path| {
            path.contains('/')
                && !path.contains(['?', '#', '\\', '\n', '\r'])
                && path
                    .split('/')
                    .all(|s| !s.is_empty() && s != "." && s != "..")
        }) {
            return Err(BpiError::invalid_parameter(
                "voice_url",
                "请使用上传音频返回的 UPOS 地址",
            ));
        }
        if frames.is_empty() || !frames.iter().all(|v| frame_url_valid(v)) {
            return Err(BpiError::invalid_parameter(
                "video_frames",
                "请提供已上传的视频帧地址",
            ));
        }
        Ok(Self {
            cid,
            filename,
            video_duration: duration_seconds,
            type_id: category_id,
            voice_url: voice_uri,
            video_frames: frames.join(","),
            video_title: None,
            source: None,
        })
    }

    /// 当投稿配置的 aicover_chain 大于零或任务返回 is_game=1 时，设置来源和视频标题。
    pub fn with_source(mut self, source: u32, title: &'a str) -> BpiResult<Self> {
        super::require_text("video_title", title)?;
        self.source = Some(source);
        self.video_title = Some(title);
        Ok(self)
    }
}

impl CreativeCenterClient<'_> {
    fn cover_task_request(
        &self,
        endpoint: &str,
        cid: Cid,
        filename: &str,
    ) -> BpiResult<RequestBuilder> {
        let session = self.client.session();
        check_filename(filename)?;
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        Ok(session
            .get(endpoint)
            .query(&[("cid", cid.to_string().as_str()), ("filename", filename)]))
    }

    /// 只查询一次任务。来源取投稿配置中的 aicover_chain，未启用该功能时传 0。
    pub async fn ai_cover_status(
        &self,
        cid: Cid,
        filename: &str,
        source: u32,
    ) -> BpiResult<AiCoverStatus> {
        let request = self
            .cover_task_request(STATUS, cid, filename)?
            .query(&[("source", source)]);
        wire::required(request).await
    }

    /// 为当前素材创建 AI 封面任务。请先确认账号权限并检查现有任务状态。
    /// 该操作不会上传素材或启动任务。连接中断时请先查询，不要直接重建。
    pub async fn create_ai_cover_task(&self, cid: Cid, filename: &str) -> BpiResult<()> {
        let request = self.cover_task_request(CREATE, cid, filename)?;
        accept_task(request).await
    }

    /// 上传单张用作封面推荐的 JPEG 视频帧。不会替换稿件封面。
    pub async fn upload_ai_cover_frame(&self, jpeg: Vec<u8>) -> BpiResult<String> {
        #[derive(Deserialize)]
        struct Frame {
            url: String,
        }
        if !jpeg.starts_with(&[0xff, 0xd8, 0xff])
            || !jpeg.ends_with(&[0xff, 0xd9])
            || jpeg.len() > 20 * 1024 * 1024
        {
            return Err(BpiError::invalid_parameter(
                "file",
                "请提供不超过 20 MiB 的 JPEG 视频帧",
            ));
        }
        let (request, csrf) = self.media_post(FRAME)?;
        let file = Part::bytes(jpeg)
            .file_name("frame.jpg")
            .mime_str("image/jpeg")?;
        let form = Form::new().part("file", file).text("csrf", csrf);
        let frame: Frame = wire::required(request.multipart(form)).await?;
        if !frame_url_valid(&frame.url) {
            return Err(BpiError::unsupported_response("平台未返回有效的视频帧地址"));
        }
        Ok(frame.url)
    }

    /// 使用已上传的音频和帧图启动一次封面推荐，仅调用方显式调用时才发送。
    /// 返回成功只表示平台受理，请通过 [Self::ai_cover_status] 检查实际生成结果。
    pub async fn start_ai_cover_task(&self, input: &AiCoverInput<'_>) -> BpiResult<()> {
        let session = self.client.session();
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        accept_task(session.get(START).query(input)).await
    }
}

async fn accept_task(request: RequestBuilder) -> BpiResult<()> {
    wire::payload::<Value>(&wire::send(request).await?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BpiClient;
    use std::collections::HashMap;

    #[test]
    fn source_and_materials_are_explicit() -> BpiResult<()> {
        let cid = Cid::new(9)?;
        let frames = [
            "bfs://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg",
            "bfs://bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.jpg",
        ];
        for invalid in [
            "bfs://abc.jpg",
            "bfs://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg?private",
            "bfs://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg,extra",
            "https://i0.hdslb.com/bfs/test/a.jpg",
        ] {
            assert!(!frame_url_valid(invalid));
        }
        let voice = "upos://bucket/test.m4a";
        let input = AiCoverInput::new(cid, "test", 13.5, 22, voice, &frames)?;
        let client = BpiClient::builder().cookie("SESSDATA=test").build()?;
        let creator = client.creativecenter();
        let req = creator.cover_task_request(CREATE, cid, "test")?.build()?;
        assert_eq!(req.url().path(), "/x/vupre/web/archive/aicover/taskcreate");
        assert!(req.url().query_pairs().any(|(k, v)| k == "cid" && v == "9"));
        let req = client.get(START).query(&input).build()?;
        let values: HashMap<_, _> = req.url().query_pairs().collect();
        assert_eq!(values["video_duration"], "13.5");
        assert_eq!(values["type_id"], "22");
        assert_eq!(values["video_frames"], frames.join(","));
        assert_eq!(values["voice_url"], voice);
        assert!(!values.contains_key("source"));
        assert!(!values.contains_key("video_title"));
        let input = input.with_source(1, "示例")?;
        let req = client.get(START).query(&input).build()?;
        let values: HashMap<_, _> = req.url().query_pairs().collect();
        assert_eq!(values["source"], "1");
        assert_eq!(values["video_title"], "示例");
        assert!(AiCoverInput::new(cid, "test", f64::NAN, 22, voice, &frames).is_err());
        assert!(AiCoverInput::new(cid, "test", 1., 22, voice, &[]).is_err());
        assert!(
            AiCoverInput::new(
                cid,
                "test",
                1.,
                22,
                voice,
                &["https://i0.hdslb.com.invalid/a.jpg"]
            )
            .is_err()
        );
        assert!(AiCoverInput::new(cid, "test", 1., 22, "file:///abc.m4a", &frames).is_err());
        Ok(())
    }
}
