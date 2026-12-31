//! 视频和封面上传。调用前须确认当前账号和要上传的素材。

use crate::creativecenter::{CreativeCenterClient, wire};
use crate::{BpiError, BpiResult};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::io::AsyncReadExt;

mod video;
pub use video::{UploadCheckpoint, UploadLine, UploadProgress, UploadedVideo, VideoUploadOptions};

const COVER: &str = "https://member.bilibili.com/x/vu/web/cover/up";
const MAX_COVER: usize = 20 * 1024 * 1024;

/// 上传封面返回的地址。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadCoverData {
    pub url: String,
}

fn invalid_cover() -> BpiError {
    BpiError::invalid_parameter("cover", "请选择非空且不超过 20 MiB 的图片")
}

fn check_mime(mime: &str) -> BpiResult<()> {
    if !mime.strip_prefix("image/").is_some_and(|kind| {
        !kind.is_empty()
            && kind
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    }) {
        return Err(BpiError::invalid_parameter(
            "mime_type",
            "请指定图片 MIME 类型",
        ));
    }
    Ok(())
}

fn check_size(size: u64) -> BpiResult<()> {
    if !(1..=MAX_COVER as u64).contains(&size) {
        return Err(invalid_cover());
    }
    Ok(())
}

fn encoded_cover(mime: &str, input: &str) -> BpiResult<String> {
    let prefix = format!("data:{mime};base64,");
    let base64 = if input.starts_with("data:") {
        input
            .strip_prefix(&prefix)
            .ok_or_else(|| BpiError::invalid_parameter("cover", "图片类型与 data URI 不一致"))?
    } else {
        input
    };
    if base64.len() > MAX_COVER.div_ceil(3) * 4 {
        return Err(invalid_cover());
    }
    let decoded = STANDARD
        .decode(base64)
        .map_err(|_| BpiError::invalid_parameter("cover", "图片 Base64 编码无效"))?;
    check_size(decoded.len() as u64)?;
    Ok(format!("{prefix}{base64}"))
}

fn cover_response(body: &bytes::Bytes) -> BpiResult<UploadCoverData> {
    let data: UploadCoverData = wire::payload(body)?.ok_or(BpiError::MissingData)?;
    if !reqwest::Url::parse(&data.url).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    }) {
        return Err(BpiError::unsupported_response("上传结果缺少有效的封面地址"));
    }
    Ok(data)
}

impl CreativeCenterClient<'_> {
    /// 上传不超过 20 MiB 的封面，接受纯 Base64、完整 data URI 或本机文件路径。
    /// 文件路径可能与 Base64 字符串混淆时请用 [Self::upload_cover_file]。
    pub async fn upload_cover(
        &self,
        mime_type: &str,
        cover: impl AsRef<str>,
    ) -> BpiResult<UploadCoverData> {
        let session = self.client.session();
        session.csrf()?;
        check_mime(mime_type)?;
        let input = cover.as_ref();
        if input.starts_with("data:")
            || input
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
        {
            return Self::send_cover(&session, encoded_cover(mime_type, input)?).await;
        }
        Self::read_and_send_cover(&session, mime_type, input.as_ref()).await
    }

    /// 明确按文件路径上传封面，支持没有扩展名的普通文件。
    pub async fn upload_cover_file(
        &self,
        mime_type: &str,
        path: impl AsRef<Path>,
    ) -> BpiResult<UploadCoverData> {
        let session = self.client.session();
        session.csrf()?;
        check_mime(mime_type)?;
        Self::read_and_send_cover(&session, mime_type, path.as_ref()).await
    }

    async fn read_and_send_cover(
        session: &crate::session::RequestSession<'_>,
        mime_type: &str,
        path: &Path,
    ) -> BpiResult<UploadCoverData> {
        let io_error =
            |err: std::io::Error| BpiError::parse(format!("无法读取封面（{}）", err.kind()));
        let metadata = tokio::fs::metadata(path).await.map_err(io_error)?;
        if !metadata.is_file() {
            return Err(invalid_cover());
        }
        check_size(metadata.len())?;
        let file = tokio::fs::File::open(path).await.map_err(io_error)?;
        let length = usize::try_from(metadata.len()).map_err(|_| invalid_cover())?;
        let mut bytes = Vec::with_capacity(length);
        file.take(MAX_COVER as u64 + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(io_error)?;
        if bytes.len() != length {
            return Err(BpiError::invalid_parameter(
                "cover",
                "读取期间文件大小改变，已停止上传",
            ));
        }
        let cover = format!("data:{mime_type};base64,{}", STANDARD.encode(bytes));
        Self::send_cover(session, cover).await
    }

    async fn send_cover(
        session: &crate::session::RequestSession<'_>,
        cover: String,
    ) -> BpiResult<UploadCoverData> {
        session.ensure_current()?;
        let csrf = session.csrf()?;
        let request = session
            .post(COVER)
            .form(&[("csrf", csrf), ("cover", cover)]);
        cover_response(&wire::send(request).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;

    #[test]
    fn cover_checks_mime_base64_and_decoded_size() -> BpiResult<()> {
        let uri = "data:image/jpeg;base64,/9j/";
        assert_eq!(encoded_cover("image/jpeg", uri)?, uri);
        assert_eq!(encoded_cover("image/jpeg", "/9j/")?, uri);
        assert!(encoded_cover("image/png", uri).is_err());
        assert!(encoded_cover("image/png", "").is_err());
        assert!(encoded_cover("image/png", "xy===").is_err());
        assert!(check_mime("text/plain").is_err());
        assert!(check_mime("image/jpeg;base64").is_err());
        check_size(MAX_COVER as u64)?;
        assert!(check_size(MAX_COVER as u64 + 1).is_err());
        Ok(())
    }

    #[test]
    fn cover_requires_explicit_success_and_address() -> BpiResult<()> {
        for body in [
            r#"{"code":0,"data":{"url":""}}"#,
            r#"{"code":0,"data":{"url":"file:///a.jpg"}}"#,
            r#"{"data":{"url":"https://example.invalid/cover.jpg"}}"#,
            r#"{"code":-101,"data":null}"#,
        ] {
            assert!(cover_response(&Bytes::from(body)).is_err());
        }
        let body =
            Bytes::from_static(br#"{"code":0,"data":{"url":"https://example.invalid/cover.jpg"}}"#);
        assert_eq!(
            cover_response(&body)?.url,
            "https://example.invalid/cover.jpg"
        );
        Ok(())
    }
}
