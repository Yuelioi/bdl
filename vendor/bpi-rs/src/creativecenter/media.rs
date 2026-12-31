//! 投稿素材检查、分区推荐与 AI 封面。每个方法只执行调用方指定的单个步骤。
//! 素材名、上传标识、帧图地址和探测结果可能包含私有信息，请勿写入日志。

use super::{CreativeCenterClient, SubmissionCategory, archive::require_text, wire};
use crate::ids::Cid;
use crate::{BpiError, BpiResult};
use reqwest::{RequestBuilder, multipart::Form};
use serde::Deserialize;
use serde_json::{Value, json};

mod cover;
pub use cover::{AiCoverCandidate, AiCoverInput, AiCoverStatus};

const PREDICT: &str = "https://member.bilibili.com/x/vupre/web/archive/types/predict";
const CHECK_VIDEO: &str = "https://member.bilibili.com/x/vupre/web/archive/videocheck";

/// 平台返回的候选子分区。顺序与服务端一致，调用方决定是否采纳。
#[derive(Deserialize)]
pub struct PartitionPrediction {
    /// 投稿参数 tid。
    pub id: u32,
    pub name: Option<String>,
    /// 对应网页端分区，可能未返回。
    pub human_type: Option<SubmissionCategory>,
}

/// 视频检查结果。服务端受理请求不表示视频通过检查。
#[derive(Deserialize)]
pub struct VideoCheck {
    /// 0 通过，1 需确认，2 阻止投稿。其他值请核查平台说明。
    pub result_type: i32,
    pub error_msg: Option<String>,
}

impl VideoCheck {
    /// 仅当服务端明确返回通过时为真。
    pub fn is_passed(&self) -> bool {
        self.result_type == 0
    }
}

pub(super) fn check_filename(filename: &str) -> BpiResult<()> {
    require_text("filename", filename)?;
    if filename.contains(['/', '\\', '\0', '\r', '\n']) {
        return Err(BpiError::invalid_parameter(
            "filename",
            "请传入平台分配的素材名，不能是本机路径或网址",
        ));
    }
    Ok(())
}

fn check_probe(meta: &Value) -> BpiResult<()> {
    let streams = ["container_meta", "video_meta"]
        .iter()
        .all(|&key| meta[key].as_object().is_some_and(|v| !v.is_empty()));
    let codes = ["probe_code", "meta_status", "defender_code"]
        .iter()
        .all(|&key| meta[key].is_i64());
    if !streams || !codes || !meta["version"].as_str().is_some_and(|s| !s.is_empty()) {
        return Err(BpiError::invalid_parameter(
            "meta",
            "请传入投稿页媒体探测器的完整结果，包含容器、视频流、版本和检查状态",
        ));
    }
    Ok(())
}

/// 按投稿页结构包装实际探测的媒体信息。文件大小单位为字节。
///
/// `meta` 对应网页端媒体探测器的输出，包含 `container_meta`、`video_meta` 和可选的
/// `audio_meta` 等字段。请只提交这段视频的必要元数据，避免携带本机路径及私有标签。
/// 须包含版本、状态和探测结果码。普通 ffprobe 输出无法直接使用，SDK 不代填通过状态。
pub fn video_check_metadata(filename: &str, filesize: u64, meta: &Value) -> BpiResult<Value> {
    check_filename(filename)?;
    if filesize == 0 {
        return Err(BpiError::invalid_parameter(
            "filesize",
            "视频文件大小必须为正数",
        ));
    }
    check_probe(meta)?;
    let mut payload = json!({
        "filename":filename,
        "filesize":filesize,
        "meta":meta,
        "key_frames":[],
        "webVersion":"3.0.0",
        "code":meta["defender_code"]
    });
    for key in [
        "defender_code",
        "probe_code",
        "meta_status",
        "version",
        "ijkffmpeg_version",
    ] {
        if let Some(value) = meta.get(key) {
            payload[key] = value.clone();
        }
    }
    Ok(payload)
}

impl CreativeCenterClient<'_> {
    fn media_post(&self, endpoint: &str) -> BpiResult<(RequestBuilder, String)> {
        let session = self.client.session();
        let csrf = session.csrf()?;
        Ok((session.post(endpoint).query(&[("csrf", &csrf)]), csrf))
    }

    fn predict_request(
        &self,
        title: &str,
        filename: &str,
        upload_id: Option<&str>,
    ) -> BpiResult<RequestBuilder> {
        require_text("title", title)?;
        check_filename(filename)?;
        let (request, csrf) = self.media_post(PREDICT)?;
        let mut form = Form::new()
            .text("title", title.to_owned())
            .text("filename", filename.to_owned())
            .text("csrf", csrf);
        if let Some(id) = upload_id {
            require_text("upload_id", id)?;
            form = form.text("upload_id", id.to_owned());
        }
        Ok(request.multipart(form))
    }

    /// 以标题和平台素材名预测投稿分区，不会修改稿件。
    /// `upload_id` 是网页投稿任务的上下文编号，不是 UPOS 分片传输的临时会话标识。
    /// 没有网页上下文时请传 `None`。
    pub async fn predict_partitions(
        &self,
        title: &str,
        filename: &str,
        upload_id: Option<&str>,
    ) -> BpiResult<Vec<PartitionPrediction>> {
        wire::required(self.predict_request(title, filename, upload_id)?).await
    }

    fn video_check_request(
        &self,
        cid: Cid,
        filename: &str,
        metadata: &Value,
    ) -> BpiResult<RequestBuilder> {
        check_filename(filename)?;
        if !metadata.is_object()
            || metadata["filename"] != filename
            || !metadata["filesize"].as_u64().is_some_and(|n| n > 0)
        {
            return Err(BpiError::invalid_parameter(
                "video_meta_json",
                "请提供与当前素材对应的视频元数据对象",
            ));
        }
        check_probe(&metadata["meta"])?;
        for key in ["defender_code", "probe_code", "meta_status", "version"] {
            if metadata[key] != metadata["meta"][key] {
                return Err(BpiError::invalid_parameter(
                    "video_meta_json",
                    "视频探测结果与外层参数不符",
                ));
            }
        }
        if metadata["code"] != metadata["defender_code"] {
            return Err(BpiError::invalid_parameter(
                "video_meta_json",
                "视频检查状态不一致",
            ));
        }
        let (request, csrf) = self.media_post(CHECK_VIDEO)?;
        Ok(request.json(&json!({
            "cid":cid,
            "filename":filename,
            "video_meta_json":serde_json::to_string(metadata)?,
            "csrf":csrf,
        })))
    }

    /// 提交当前视频的元数据进行检查，不上传文件，不投递稿件。
    /// 可先用 [video_check_metadata] 构造参数，再据 [VideoCheck::result_type] 决定下一步。
    pub async fn check_video(
        &self,
        cid: Cid,
        filename: &str,
        metadata: &Value,
    ) -> BpiResult<VideoCheck> {
        wire::required(self.video_check_request(cid, filename, metadata)?).await
    }
}

#[cfg(test)]
mod tests;
