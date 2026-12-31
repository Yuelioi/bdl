//! UPOS 视频、音乐投稿素材与封面音频上传。申请上传使用账号登录态，存储节点只收到短期上传授权。
use crate::session::RequestSession;
use futures_util::{StreamExt, stream::FuturesUnordered};
use reqwest::{Client, RequestBuilder, Url, header::HeaderValue};
use sha2::Digest;
use tokio::io::AsyncSeek;

mod checkpoint;
mod line;
mod transfer;

pub use checkpoint::UploadCheckpoint;
use checkpoint::{Binding, State};
pub use line::UploadLine;
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::creativecenter::{CreativeCenterClient, wire};
use crate::ids::Cid;
use crate::{BpiError, BpiResult};

const PREUPLOAD: &str = "https://member.bilibili.com/preupload";
const MAX_CHUNK: u64 = 64 * 1024 * 1024;
const MAX_PARTS: u64 = 100_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Video,
    Song,
    CoverAudio,
}

impl Profile {
    fn name(self) -> &'static str {
        match self {
            Self::Video => "ugcupos/bup",
            Self::Song => "uga/bup",
            Self::CoverAudio => "aicovers/bup",
        }
    }
}

/// 已经合并成功、可用于投稿的素材。它本身不会公开展示。
#[derive(Clone)]
pub struct UploadedVideo {
    pub(crate) filename: String,
    pub(crate) cid: Cid,
}

impl UploadedVideo {
    /// 由预上传服务分配给该素材的标识。
    pub fn cid(&self) -> Cid {
        self.cid
    }

    /// 服务端素材名，不带扩展名。
    pub fn filename(&self) -> &str {
        &self.filename
    }
}

/// 进度仅统计存储服务已经确认接收的字节。全部分片到达后还需合并成功。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UploadProgress {
    /// 已确认上传的字节数。
    pub uploaded: u64,
    /// 源文件字节数。
    pub total: u64,
}

#[derive(Serialize, Deserialize)]
struct Bucket {
    chunk_size: u64,
    auth: String,
    endpoint: String,
    biz_id: u64,
    upos_uri: String,
}

#[derive(Deserialize)]
struct Started {
    // 仅在一次分片上传中使用，不传给网页投稿的推荐接口。
    upload_id: String,
}

struct UploadedMaterial {
    key: String,
    biz_id: u64,
    upos_uri: String,
}

impl UploadedMaterial {
    fn into_video(self) -> BpiResult<UploadedVideo> {
        Ok(UploadedVideo {
            filename: self.key,
            cid: Cid::new(self.biz_id)?,
        })
    }
}

#[derive(Deserialize)]
struct Completed {
    #[serde(rename = "OK")]
    ok: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    part_number: u64,
    e_tag: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Range<'a> {
    upload_id: &'a str,
    chunks: u64,
    total: u64,
    chunk: u64,
    size: usize,
    part_number: u64,
    start: u64,
    end: u64,
}

struct Target {
    url: Url,
    auth: HeaderValue,
    chunk_size: u64,
    material: UploadedMaterial,
}

fn invalid_target() -> BpiError {
    BpiError::unsupported_response("上传节点、分片大小或授权不符合要求")
}

impl Target {
    fn from_bucket(bucket: &Bucket, profile: Profile) -> BpiResult<Self> {
        // 只接受预上传协议的 //主机 形式。上传凭据不能随重定向发送给别的主机。
        let host = bucket
            .endpoint
            .strip_prefix("//")
            .ok_or_else(invalid_target)?;
        if !host.starts_with("upos-")
            || !(host.ends_with(".bilivideo.com") || host.ends_with(".bilivideo.cn"))
            || !host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')
            || !(1..=MAX_CHUNK).contains(&bucket.chunk_size)
            // 视频和单曲必须绑定业务编号，封面音轨只使用 UPOS 地址。
            || (profile != Profile::CoverAudio && bucket.biz_id == 0)
            || bucket.auth.trim().is_empty()
        {
            return Err(invalid_target());
        }
        let path = bucket
            .upos_uri
            .strip_prefix("upos://")
            .ok_or_else(invalid_target)?;
        if !path.contains('/')
            || path
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..")
            || path.contains(['?', '#', '\\', '%'])
        {
            return Err(invalid_target());
        }
        let key = Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(invalid_target)?
            .to_owned();
        let url = Url::parse(&format!("https://{host}/{path}")).map_err(|_| invalid_target())?;
        let mut auth = HeaderValue::from_str(&bucket.auth).map_err(|_| invalid_target())?;
        auth.set_sensitive(true);
        Ok(Self {
            url,
            auth,
            chunk_size: bucket.chunk_size,
            material: UploadedMaterial {
                key,
                biz_id: bucket.biz_id,
                upos_uri: bucket.upos_uri.clone(),
            },
        })
    }
}

fn file_error(error: std::io::Error) -> BpiError {
    BpiError::parse(format!("无法读取素材文件（{}）", error.kind()))
}

fn check_part(body: &bytes::Bytes) -> BpiResult<()> {
    // 空的 HTTP 成功回执没有额外业务状态。非空回执必须明确确认分片。
    if body.is_empty() || body.trim_ascii() == b"MULTIPART_PUT_SUCCESS" {
        return Ok(());
    }
    if body.trim_ascii_start().starts_with(b"{") {
        wire::check_upload(body)?;
    }
    Err(BpiError::unsupported_response("未收到分片上传成功确认"))
}

/// 视频上传设置。默认由平台分配线路，一次传输一个分片。
#[derive(Clone, Debug)]
pub struct VideoUploadOptions {
    parallelism: u8,
    line: Option<UploadLine>,
}

impl Default for VideoUploadOptions {
    fn default() -> Self {
        Self {
            parallelism: 1,
            line: None,
        }
    }
}

impl VideoUploadOptions {
    /// 并发窗口为 1 到 8 个分片，实际缓冲区上限由服务端分片大小决定。
    pub fn with_parallelism(mut self, parts: u8) -> BpiResult<Self> {
        if !(1..=8).contains(&parts) {
            return Err(BpiError::invalid_parameter(
                "parallelism",
                "分片并发数应为 1 到 8",
            ));
        }
        self.parallelism = parts;
        Ok(self)
    }

    /// 指定平台返回的 UPOS 线路。同一上传会话不能切换节点。
    pub fn with_line(mut self, line: UploadLine) -> Self {
        self.line = Some(line);
        self
    }
}

struct UploadPlan<'a> {
    profile: Profile,
    name: &'a str,
    total: u64,
    options: VideoUploadOptions,
}

impl<'a> UploadPlan<'a> {
    async fn open(
        session: &RequestSession<'_>,
        path: &'a Path,
        profile: Profile,
        options: VideoUploadOptions,
    ) -> BpiResult<(Self, tokio::fs::File)> {
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| BpiError::invalid_parameter("video", "请使用有效的 UTF-8 文件名"))?;
        if !tokio::fs::metadata(path)
            .await
            .map_err(file_error)?
            .is_file()
        {
            return Err(BpiError::invalid_parameter("file", "请选择普通素材文件"));
        }
        let file = tokio::fs::File::open(path).await.map_err(file_error)?;
        Self::from_file(file, name, profile, options).await
    }

    async fn from_file(
        file: tokio::fs::File,
        name: &'a str,
        profile: Profile,
        options: VideoUploadOptions,
    ) -> BpiResult<(Self, tokio::fs::File)> {
        let metadata = file.metadata().await.map_err(file_error)?;
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(BpiError::invalid_parameter(
                "file",
                "请选择非空的普通素材文件",
            ));
        }
        Ok((
            Self {
                profile,
                name,
                total: metadata.len(),
                options,
            },
            file,
        ))
    }

    fn preupload(&self, session: &RequestSession<'_>) -> BpiResult<RequestBuilder> {
        let request = session
            .get(PREUPLOAD)
            .query(&[
                ("name", self.name),
                ("size", &self.total.to_string()),
                ("r", "upos"),
                ("profile", self.profile.name()),
                ("ssl", "0"),
                (
                    "build",
                    if self.profile == Profile::Song {
                        "2060400"
                    } else {
                        "2140000"
                    },
                ),
            ])
            .timeout(Duration::from_secs(60));
        match self.profile {
            Profile::Video => {
                let request = request.query(&[("version", "2.14.0")]);
                match &self.options.line {
                    Some(line) => line.apply(request),
                    None => Ok(request),
                }
            }
            Profile::Song => Ok(request.query(&[("version", "2.6.0")])),
            Profile::CoverAudio => {
                if !self.name.to_ascii_lowercase().ends_with(".m4a")
                    || self.total > 50 * 1024 * 1024
                {
                    return Err(BpiError::invalid_parameter(
                        "audio",
                        "请选择不超过 50 MiB 的 M4A 音频",
                    ));
                }
                Ok(request.query(&[
                    ("version", "2.14.0.0"),
                    ("webVersion", "2.14.0"),
                    ("threads", "2"),
                ]))
            }
        }
    }

    async fn upload(
        &self,
        session: &RequestSession<'_>,
        reader: impl AsyncRead + Unpin,
        mut progress: impl FnMut(UploadProgress),
        send: impl AsyncFn(RequestBuilder) -> BpiResult<bytes::Bytes>,
    ) -> BpiResult<UploadedMaterial> {
        self.transfer(
            session,
            reader,
            None,
            None,
            |p, _| {
                if p.uploaded > 0 {
                    progress(p);
                }
                Ok(())
            },
            send,
        )
        .await
    }

    async fn resume(
        &self,
        session: &RequestSession<'_>,
        mut reader: impl AsyncRead + AsyncSeek + Unpin,
        previous: Option<&UploadCheckpoint>,
        mut save: impl FnMut(UploadProgress, &UploadCheckpoint) -> BpiResult<()>,
        send: impl AsyncFn(RequestBuilder) -> BpiResult<bytes::Bytes>,
    ) -> BpiResult<UploadedVideo> {
        let binding = Binding::new(session, self.name, &mut reader).await?;
        let state = previous
            .map(|checkpoint| binding.open(checkpoint))
            .transpose()?;
        self.transfer(
            session,
            reader,
            state,
            Some(binding.digest),
            |progress, state| save(progress, &binding.seal(state)?),
            send,
        )
        .await?
        .into_video()
    }
}

impl CreativeCenterClient<'_> {
    /// 上传本机视频并等待分片合并，不会发布稿件。
    pub async fn upload_video(&self, path: impl AsRef<Path>) -> BpiResult<UploadedVideo> {
        self.upload_video_with_progress(path, |_| {}).await
    }

    /// 顺序读取并上传文件，每个分片确认后回调一次。取消时丢弃此异步任务即可停止后续请求。
    /// 请求失败不会自动重新上传、合并或投稿。
    pub async fn upload_video_with_progress(
        &self,
        path: impl AsRef<Path>,
        progress: impl FnMut(UploadProgress),
    ) -> BpiResult<UploadedVideo> {
        self.upload_video_with_options(path, VideoUploadOptions::default(), progress)
            .await
    }

    /// 选择 CDN 和并发数。进度按已确认字节数累计，分片可能乱序到达。
    pub async fn upload_video_with_options(
        &self,
        path: impl AsRef<Path>,
        options: VideoUploadOptions,
        progress: impl FnMut(UploadProgress),
    ) -> BpiResult<UploadedVideo> {
        let session = self.client.session();
        let (plan, file) =
            UploadPlan::open(&session, path.as_ref(), Profile::Video, options).await?;
        plan.upload(&session, file, progress, wire::send)
            .await?
            .into_video()
    }

    /// 上传调用方已核验的文件句柄。始终从头读取，远端只收到指定的素材名。
    /// 适合先确认内容再上传的程序，不会重新解析或打开本地路径。
    pub async fn upload_video_file(
        &self,
        file: tokio::fs::File,
        name: &str,
        options: VideoUploadOptions,
        progress: impl FnMut(UploadProgress),
    ) -> BpiResult<UploadedVideo> {
        let (plan, file) = self.bound_file(file, name, Profile::Video, options).await?;
        plan.upload(&self.client.session(), file, progress, wire::send)
            .await?
            .into_video()
    }

    /// 将已核验的单曲文件上传到音乐投稿区。成功时只返回本次素材的非零业务编号。
    /// 此方法不创建稿件、不发送歌词或封面，不会把节点授权或存储地址暴露给调用方。
    pub async fn upload_song_file(
        &self,
        file: tokio::fs::File,
        name: &str,
        progress: impl FnMut(UploadProgress),
    ) -> BpiResult<std::num::NonZeroU64> {
        let (plan, file) = self
            .bound_file(file, name, Profile::Song, VideoUploadOptions::default())
            .await?;
        let completed = plan
            .upload(&self.client.session(), file, progress, wire::send)
            .await?;
        std::num::NonZeroU64::new(completed.biz_id).ok_or_else(invalid_target)
    }

    async fn bound_file<'n>(
        &self,
        mut file: tokio::fs::File,
        name: &'n str,
        profile: Profile,
        options: VideoUploadOptions,
    ) -> BpiResult<(UploadPlan<'n>, tokio::fs::File)> {
        use tokio::io::AsyncSeekExt;
        let session = self.client.session();
        if !session.has_login_cookies() {
            return Err(BpiError::auth_required());
        }
        if name.trim().is_empty()
            || name.contains(['/', '\\', ':'])
            || name.chars().any(char::is_control)
            || matches!(name, "." | "..")
        {
            return Err(BpiError::invalid_parameter(
                "name",
                "请仅提供素材名，不含路径",
            ));
        }
        file.rewind().await.map_err(file_error)?;
        UploadPlan::from_file(file, name, profile, options).await
    }

    /// 首次上传传入 None。中断后传入最后一次保存的断点，可调整并发数，不能切换线路。
    ///
    /// 回调在会话建立或恢复后及每次分片确认后执行。回调需原子替换旧断点，
    /// 返回错误会停止继续发送。进度到达总长度时断点进入合并阶段，
    /// 不能重发合并请求。成功后请删除断点。全过程不会送审或发稿。
    pub async fn upload_video_resumable(
        &self,
        path: impl AsRef<Path>,
        options: VideoUploadOptions,
        previous: Option<&UploadCheckpoint>,
        save: impl FnMut(UploadProgress, &UploadCheckpoint) -> BpiResult<()>,
    ) -> BpiResult<UploadedVideo> {
        let session = self.client.session();
        let (plan, file) =
            UploadPlan::open(&session, path.as_ref(), Profile::Video, options).await?;
        plan.resume(&session, file, previous, save, wire::send)
            .await
    }

    /// 上传用于 AI 封面推荐的 M4A 音频。音频应从同一视频提取，最大 50 MiB。
    /// 返回的 UPOS 地址供 [crate::creativecenter::media::AiCoverInput] 使用，不会自动启动生成任务。
    pub async fn upload_ai_cover_audio(&self, path: impl AsRef<Path>) -> BpiResult<String> {
        let session = self.client.session();
        let (plan, file) = UploadPlan::open(
            &session,
            path.as_ref(),
            Profile::CoverAudio,
            VideoUploadOptions::default(),
        )
        .await?;
        Ok(plan
            .upload(&session, file, |_| {}, wire::send)
            .await?
            .upos_uri)
    }
}

#[cfg(test)]
mod tests;
