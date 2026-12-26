use crate::public_error::ErrorCode;
use std::ffi::OsString;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use async_trait::async_trait;
use flate2::read::{DeflateDecoder, ZlibDecoder};
use futures::{StreamExt, future::try_join_all};
use reqwest::header::{
    CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, HeaderMap, HeaderName, HeaderValue,
    LAST_MODIFIED, RANGE,
};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Mutex, Notify, OnceCell};
use tokio::time::Instant;

use crate::error::IoResultExt;
use crate::error::{BdlError, BdlResult};
use crate::queue::DownloadResource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchConfig {
    pub max_retries: usize,
    pub proxy_mode: crate::settings::ProxyMode,
    pub proxy_url: Option<String>,
    pub segment_count: usize,
    pub speed_limit_bytes_per_second: Option<u64>,
}

impl Default for FetchConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            proxy_mode: crate::settings::ProxyMode::System,
            proxy_url: None,
            segment_count: 1,
            speed_limit_bytes_per_second: None,
        }
    }
}

#[derive(Debug)]
pub struct BandwidthLimiter {
    bytes_per_second: AtomicU64,
    state: Mutex<BandwidthLimiterState>,
}

#[derive(Debug)]
struct BandwidthLimiterState {
    configured_bytes_per_second: u64,
    available_bytes: f64,
    last_refill: Instant,
}

impl BandwidthLimiter {
    pub fn new(bytes_per_second: Option<u64>) -> Self {
        let bytes_per_second = bytes_per_second.unwrap_or_default();
        Self {
            bytes_per_second: AtomicU64::new(bytes_per_second),
            state: Mutex::new(BandwidthLimiterState {
                configured_bytes_per_second: bytes_per_second,
                available_bytes: bytes_per_second as f64,
                last_refill: Instant::now(),
            }),
        }
    }

    pub fn set_limit(&self, bytes_per_second: Option<u64>) {
        self.bytes_per_second
            .store(bytes_per_second.unwrap_or_default(), Ordering::Relaxed);
    }

    pub async fn acquire(&self, bytes: u64) {
        let mut remaining = bytes as f64;
        while remaining > 0.0 {
            let bytes_per_second = self.bytes_per_second.load(Ordering::Relaxed);
            if bytes_per_second == 0 {
                return;
            }

            let mut state = self.state.lock().await;
            let bytes_per_second = self.bytes_per_second.load(Ordering::Relaxed);
            if bytes_per_second == 0 {
                return;
            }

            let now = Instant::now();
            let capacity = bytes_per_second as f64;
            if state.configured_bytes_per_second != bytes_per_second {
                state.configured_bytes_per_second = bytes_per_second;
                state.available_bytes = capacity;
                state.last_refill = now;
            }

            let replenished = now.duration_since(state.last_refill).as_secs_f64() * capacity;
            state.available_bytes = (state.available_bytes + replenished).min(capacity);
            state.last_refill = now;

            let available = state.available_bytes.min(remaining);
            state.available_bytes -= available;
            remaining -= available;
            if remaining <= 0.0 {
                return;
            }

            let wait_seconds = (remaining / capacity).min(0.1);
            let wait = std::time::Duration::from_secs_f64(wait_seconds);
            tokio::time::sleep(wait).await;
            remaining -= wait_seconds * capacity;
            state.last_refill = Instant::now();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchState {
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
    #[serde(default)]
    pub segment_ranges: Option<Vec<(u64, u64)>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchProgress {
    pub resource_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchOutcome {
    pub bytes_written: u64,
    pub target_path: PathBuf,
}

pub type ProgressSender = UnboundedSender<FetchProgress>;

#[derive(Debug, Clone)]
pub struct FetchCancelToken {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl FetchCancelToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }

        let notified = self.notify.notified();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }
}

impl Default for FetchCancelToken {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RemoteResourceMetadata {
    total_bytes: Option<u64>,
    validators: ObjectValidators,
    content_encoding: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ObjectValidators {
    etag: Option<String>,
    last_modified: Option<String>,
}

impl ObjectValidators {
    fn from_headers(headers: &HeaderMap) -> BdlResult<Self> {
        Ok(Self {
            etag: header_to_string(headers, ETAG)?,
            last_modified: header_to_string(headers, LAST_MODIFIED)?,
        })
    }

    // HEAD may omit validators. A fresh GET can establish them, but once
    // bytes have been accepted all subsequent ranges must agree exactly.
    fn validate_response(&self, response: &reqwest::Response, resuming: bool) -> BdlResult<Self> {
        let actual = Self::from_headers(response.headers())?;
        if ((resuming || self.etag.is_some()) && self.etag != actual.etag)
            || ((resuming || self.last_modified.is_some())
                && self.last_modified != actual.last_modified)
        {
            return Err(fetch_error("下载期间远端文件标识已变化或缺失"));
        }
        Ok(actual)
    }
}

struct SegmentBatch<'a> {
    ranges: &'a [(u64, u64)],
    validators: OnceCell<ObjectValidators>,
    progress: Mutex<Vec<u64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SegmentRequest {
    index: usize,
    start: u64,
    end: u64,
}

struct SegmentFetchRequest<'a> {
    resource: &'a DownloadResource,
    url: &'a str,
    headers: HeaderMap,
    metadata: &'a RemoteResourceMetadata,
    progress: Option<ProgressSender>,
    batch: &'a SegmentBatch<'a>,
    segment: SegmentRequest,
    cancel_token: FetchCancelToken,
}

#[async_trait]
pub trait Fetcher {
    async fn fetch(
        &self,
        resource: &DownloadResource,
        progress: Option<ProgressSender>,
    ) -> BdlResult<FetchOutcome>;
}

#[derive(Debug, Clone)]
pub struct ReqwestFetcher {
    client: Client,
    config: FetchConfig,
    global_limiter: Option<Arc<BandwidthLimiter>>,
    task_limiter: Option<Arc<BandwidthLimiter>>,
    stop_on_restriction: bool,
}

impl ReqwestFetcher {
    /// CLI mode: stop before retries/CDN fallback when the server restricts access.
    pub fn with_stop_on_restriction(mut self) -> Self {
        self.stop_on_restriction = true;
        self
    }
    pub fn new() -> BdlResult<Self> {
        Self::with_config(FetchConfig::default())
    }

    pub fn with_config(config: FetchConfig) -> BdlResult<Self> {
        Self::with_optional_global_limiter(config, None)
    }

    pub fn with_global_limiter(
        config: FetchConfig,
        global_limiter: Arc<BandwidthLimiter>,
    ) -> BdlResult<Self> {
        Self::with_optional_global_limiter(config, Some(global_limiter))
    }

    fn with_optional_global_limiter(
        config: FetchConfig,
        global_limiter: Option<Arc<BandwidthLimiter>>,
    ) -> BdlResult<Self> {
        let client = config
            .proxy_mode
            .configure_client(Client::builder(), config.proxy_url.as_deref())?;

        let client = client
            .connect_timeout(std::time::Duration::from_secs(15))
            .read_timeout(std::time::Duration::from_secs(45))
            .no_deflate()
            .build()
            .map_err(|error| fetch_error(format!("创建下载客户端失败: {error}")))?;

        let task_limiter = config
            .speed_limit_bytes_per_second
            .map(|limit| BandwidthLimiter::new(Some(limit)))
            .map(Arc::new);

        Ok(Self {
            client,
            config,
            global_limiter,
            task_limiter,
            stop_on_restriction: false,
        })
    }
}

#[async_trait]
impl Fetcher for ReqwestFetcher {
    async fn fetch(
        &self,
        resource: &DownloadResource,
        progress: Option<ProgressSender>,
    ) -> BdlResult<FetchOutcome> {
        self.fetch_cancelable(resource, progress, FetchCancelToken::default())
            .await
    }
}

impl ReqwestFetcher {
    pub async fn fetch_cancelable(
        &self,
        resource: &DownloadResource,
        progress: Option<ProgressSender>,
        cancel_token: FetchCancelToken,
    ) -> BdlResult<FetchOutcome> {
        let urls = resource
            .current_urls
            .iter()
            .map(String::as_str)
            .filter(|url| !url.trim().is_empty())
            .collect::<Vec<_>>();
        if urls.is_empty() {
            return Err(BdlError::classified(
                ErrorCode::DownloadNoUrl,
                "资源没有可用下载地址，请重新解析后再试。",
            ));
        }

        let mut last_error = None;
        let mut source_errors = vec![None; urls.len()];
        let attempts = self.config.max_retries + 1;
        let mut attempted = 0;
        for _ in 0..attempts {
            ensure_not_cancelled(&cancel_token)?;
            let mut retryable_error_seen = false;
            for (source_index, url) in urls.iter().enumerate() {
                ensure_not_cancelled(&cancel_token)?;
                attempted += 1;
                match self
                    .fetch_once(resource, url, progress.clone(), cancel_token.clone())
                    .await
                {
                    Ok(outcome) => return Ok(outcome),
                    Err(error) => {
                        if error.is_local_io()
                            || matches!(error.root_cause(), BdlError::Serialization(_))
                        {
                            return Err(error.with_context(format!(
                                "[stage=download_local] resource={} target={} temp={} source={} attempt={} segment_count={} max_retries={} proxy_mode={}",
                                resource.id, resource.target_path.display(), resource.temp_path.display(),
                                source_index + 1, attempted, self.config.segment_count,
                                self.config.max_retries, self.config.proxy_mode.as_str(),
                            )));
                        }
                        if self.stop_on_restriction
                            && matches!(
                                error.public_condition().code,
                                ErrorCode::DownloadForbidden
                                    | ErrorCode::SourceForbidden
                                    | ErrorCode::SourceRateLimited
                                    | ErrorCode::SourceVerificationRequired
                            )
                        {
                            return Err(error);
                        }
                        let message = crate::account::redact_diagnostic(&error.to_string());
                        let host = url::Url::parse(url)
                            .ok()
                            .and_then(|url| url.host_str().map(str::to_owned))
                            .unwrap_or_else(|| "unknown".to_owned());
                        source_errors[source_index] = Some(format!(
                            "source={} host={host}: {message}",
                            source_index + 1
                        ));
                        retryable_error_seen |= !matches!(
                            error.root_cause(),
                            BdlError::DownloadHttp {
                                status: StatusCode::NOT_FOUND,
                                ..
                            }
                        );
                        last_error = Some(error);
                    }
                }
            }
            if !retryable_error_seen {
                break;
            }
        }

        let Some(last_error) = last_error else {
            return Err(fetch_error("没有完成任何下载尝试。"));
        };
        let mut code = last_error.public_condition().code;
        if code == ErrorCode::DownloadForbidden
            && !matches!(
                resource.intent,
                crate::queue::DownloadResourceIntent::Audio
                    | crate::queue::DownloadResourceIntent::Video
            )
        {
            code = ErrorCode::SourceForbidden;
        }
        let message = crate::account::redact_diagnostic(&last_error.to_string());
        let failure_code = match code {
            ErrorCode::DownloadUrlExpired => "media_url_expired",
            ErrorCode::DownloadForbidden | ErrorCode::SourceForbidden => "remote_forbidden",
            ErrorCode::NetworkTimeout => "network_timeout",
            ErrorCode::DownloadBodyFailed => "response_body_failed",
            ErrorCode::NetworkRequestFailed => "network_request_failed",
            ErrorCode::SourceRateLimited => "source_rate_limited",
            ErrorCode::SourceVerificationRequired => "source_verification_required",
            _ => "download_failed",
        };
        let context = format!(
            "[stage=fetch_resource code={failure_code}] 下载 `{}` 失败，已尝试 {attempted} attempts across {} URLs: {message}\n失败时配置: segment_count={} max_retries={} proxy_mode={}\n各下载源最后错误：\n{}",
            resource.id,
            urls.len(),
            self.config.segment_count,
            self.config.max_retries,
            self.config.proxy_mode.as_str(),
            source_errors
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n")
        );
        Err(BdlError::caused_by(code, context, last_error))
    }
}

impl ReqwestFetcher {
    async fn fetch_once(
        &self,
        resource: &DownloadResource,
        url: &str,
        progress: Option<ProgressSender>,
        cancel_token: FetchCancelToken,
    ) -> BdlResult<FetchOutcome> {
        ensure_not_cancelled(&cancel_token)?;
        ensure_parent_dir(&resource.target_path).await?;
        ensure_parent_dir(&resource.temp_path).await?;

        let headers = request_headers(resource)?;
        let mut metadata = self
            .resource_metadata(url, headers.clone(), &cancel_token)
            .await?;
        ensure_not_cancelled(&cancel_token)?;
        if let Some(total) = metadata.total_bytes {
            require_nonempty(total)?;
        }
        let resume_from = if metadata.content_encoding.as_deref() == Some("deflate") {
            remove_if_exists(&resource.temp_path).await?;
            remove_if_exists(&state_path_for(&resource.temp_path)).await?;
            0
        } else {
            resume_offset(&resource.temp_path, &metadata).await?
        };
        if should_fetch_segmented(&metadata, resume_from, self.config.segment_count) {
            return self
                .fetch_segmented(resource, url, headers, metadata, progress, cancel_token)
                .await;
        }

        ensure_not_cancelled(&cancel_token)?;
        let mut request = self.client.get(url).headers(headers);
        if resume_from > 0 {
            request = request.header(RANGE, format!("bytes={resume_from}-"));
        }

        let response = tokio::select! {
            _ = cancel_token.cancelled() => return Err(cancelled_error()),
            response = request.send() => response
                .map_err(|error| request_send_error("请求下载地址失败", &format!("method=GET range_start={resume_from}"), error))?,
        };

        validate_get_status(response.status(), resume_from)?;
        metadata.validators = metadata
            .validators
            .validate_response(&response, resume_from > 0)?;
        if resume_from > 0 || response.status() == StatusCode::PARTIAL_CONTENT {
            let total = metadata
                .total_bytes
                .ok_or_else(|| fetch_error("分段响应缺少资源长度"))?;
            validate_range(&response, resume_from, total.saturating_sub(1), total)?;
        }
        let response_info = response_diagnostic_context(&response);

        if response_uses_deflate(&response, &metadata) {
            return self
                .fetch_deflate_response(resource, response, metadata, progress, cancel_token)
                .await;
        }

        let mut file = open_partial(&resource.temp_path, resume_from).await?;
        let mut downloaded_bytes = resume_from;
        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {
                _ = cancel_token.cancelled() => return Err(cancelled_error()),
                chunk = stream.next() => chunk,
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|error| {
                response_body_error(
                    "读取响应失败",
                    &format!("received={downloaded_bytes} {response_info}"),
                    error,
                )
            })?;
            self.wait_for_bandwidth(chunk.len() as u64, &cancel_token)
                .await?;
            file.write_all(&chunk)
                .await
                .path_context("write_temp", &resource.temp_path)?;
            downloaded_bytes += chunk.len() as u64;

            persist_fetch_progress(&resource.temp_path, &metadata, downloaded_bytes).await?;
            send_progress(&progress, resource, metadata.total_bytes, downloaded_bytes);
        }

        require_nonempty(downloaded_bytes)?;
        file.flush()
            .await
            .path_context("flush_temp", &resource.temp_path)?;
        drop(file);

        if let Some(total_bytes) = metadata.total_bytes
            && downloaded_bytes != total_bytes
        {
            return Err(BdlError::classified(
                ErrorCode::DownloadIncomplete,
                format!("下载长度不完整: expected {total_bytes}, got {downloaded_bytes}"),
            ));
        }

        publish_download(resource, downloaded_bytes, 0, &cancel_token).await?;

        Ok(FetchOutcome {
            bytes_written: downloaded_bytes,
            target_path: resource.target_path.clone(),
        })
    }

    async fn fetch_deflate_response(
        &self,
        resource: &DownloadResource,
        response: reqwest::Response,
        metadata: RemoteResourceMetadata,
        progress: Option<ProgressSender>,
        cancel_token: FetchCancelToken,
    ) -> BdlResult<FetchOutcome> {
        let mut encoded = Vec::new();
        let mut downloaded_bytes = 0_u64;
        let response_info = response_diagnostic_context(&response);
        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {
                _ = cancel_token.cancelled() => return Err(cancelled_error()),
                chunk = stream.next() => chunk,
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|error| {
                response_body_error(
                    "读取压缩响应失败",
                    &format!("received={downloaded_bytes} {response_info}"),
                    error,
                )
            })?;
            self.wait_for_bandwidth(chunk.len() as u64, &cancel_token)
                .await?;
            encoded.extend_from_slice(&chunk);
            downloaded_bytes += chunk.len() as u64;
            send_progress(&progress, resource, metadata.total_bytes, downloaded_bytes);
        }

        if let Some(total_bytes) = metadata.total_bytes
            && downloaded_bytes != total_bytes
        {
            return Err(BdlError::classified(
                ErrorCode::DownloadIncomplete,
                format!("下载长度不完整: expected {total_bytes}, got {downloaded_bytes}"),
            ));
        }

        ensure_not_cancelled(&cancel_token)?;
        let decoded = decode_deflate_body(&encoded)?;
        require_nonempty(decoded.len() as u64)?;
        fs::write(&resource.temp_path, &decoded)
            .await
            .path_context("write_decoded_temp", &resource.temp_path)?;
        publish_download(resource, decoded.len() as u64, 0, &cancel_token).await?;

        Ok(FetchOutcome {
            bytes_written: decoded.len() as u64,
            target_path: resource.target_path.clone(),
        })
    }

    async fn fetch_segmented(
        &self,
        resource: &DownloadResource,
        url: &str,
        headers: HeaderMap,
        metadata: RemoteResourceMetadata,
        progress: Option<ProgressSender>,
        cancel_token: FetchCancelToken,
    ) -> BdlResult<FetchOutcome> {
        ensure_not_cancelled(&cancel_token)?;
        let total_bytes = metadata
            .total_bytes
            .expect("segmented fetch requires content length");
        let ranges = segment_ranges(total_bytes, self.config.segment_count);
        let can_resume_segments =
            segmented_resume_is_valid(&resource.temp_path, &metadata, &ranges).await?;
        let mut resumed_by_segment = vec![0; ranges.len()];
        if can_resume_segments {
            for (index, (start, end)) in ranges.iter().enumerate() {
                let path = segment_path_for(&resource.temp_path, index);
                if let Some(len) = partial_file_len(&path).await? {
                    if len > end - start + 1 {
                        remove_if_exists(&path).await?;
                    } else {
                        resumed_by_segment[index] = len;
                    }
                }
            }
        } else {
            for index in 0..8 {
                remove_if_exists(&segment_path_for(&resource.temp_path, index)).await?;
            }
        }
        let resuming = resumed_by_segment.iter().any(|&bytes| bytes > 0);
        let batch = SegmentBatch {
            ranges: &ranges,
            validators: OnceCell::new_with(resuming.then(|| metadata.validators.clone())),
            progress: Mutex::new(resumed_by_segment),
        };
        remove_if_exists(&resource.temp_path).await?;

        try_join_all(ranges.iter().enumerate().map(|(index, (start, end))| {
            self.fetch_segment(SegmentFetchRequest {
                resource,
                url,
                headers: headers.clone(),
                metadata: &metadata,
                progress: progress.clone(),
                batch: &batch,
                segment: SegmentRequest {
                    index,
                    start: *start,
                    end: *end,
                },
                cancel_token: cancel_token.clone(),
            })
        }))
        .await?;

        ensure_not_cancelled(&cancel_token)?;
        let mut temp_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&resource.temp_path)
            .await
            .path_context("open_stitch_temp", &resource.temp_path)?;
        for (index, (start, end)) in ranges.iter().enumerate() {
            let segment_path = segment_path_for(&resource.temp_path, index);
            let mut segment_file = fs::File::open(&segment_path)
                .await
                .path_context("open_segment_for_stitch", &segment_path)?;
            let copied = tokio::select! {
                _ = cancel_token.cancelled() => return Err(cancelled_error()),
                result = tokio::io::copy(&mut segment_file, &mut temp_file) => result,
            }
            .path_context("stitch_segment", &segment_path)
            .map_err(|error| {
                error.with_context(format!("destination={}", resource.temp_path.display()))
            })?;
            if copied != end - start + 1 {
                return Err(BdlError::classified(
                    ErrorCode::DownloadIncomplete,
                    "分段文件长度异常，已停止拼接，请重试下载。",
                ));
            }
        }
        temp_file
            .flush()
            .await
            .path_context("flush_stitch_temp", &resource.temp_path)?;
        drop(temp_file);

        publish_download(resource, total_bytes, ranges.len(), &cancel_token).await?;
        Ok(FetchOutcome {
            bytes_written: total_bytes,
            target_path: resource.target_path.clone(),
        })
    }

    async fn fetch_segment(&self, request: SegmentFetchRequest<'_>) -> BdlResult<()> {
        let SegmentFetchRequest {
            resource,
            url,
            headers,
            metadata,
            progress,
            batch,
            segment,
            cancel_token,
        } = request;
        ensure_not_cancelled(&cancel_token)?;
        let segment_path = segment_path_for(&resource.temp_path, segment.index);
        let expected_len = segment.end - segment.start + 1;
        // The offset and the pinned object identity come from the same
        // checkpoint snapshot. Each segment owns one progress slot.
        let resume_from = batch.progress.lock().await[segment.index];
        if resume_from == expected_len {
            return Ok(());
        }
        let request_start = segment.start + resume_from;
        let request = self
            .client
            .get(url)
            .headers(headers)
            .header(RANGE, format!("bytes={request_start}-{}", segment.end));
        let response = tokio::select! {
            _ = cancel_token.cancelled() => return Err(cancelled_error()),
            response = request.send() => response
                .map_err(|error| request_send_error("请求分段下载地址失败", &format!("method=GET segment={} range=bytes={request_start}-{}", segment.index, segment.end), error))?,
        };

        if response.status() != StatusCode::PARTIAL_CONTENT {
            return Err(media_http_failure(
                response.status(),
                format!("分段下载请求失败: HTTP {}", response.status()),
            ));
        }
        validate_range(
            &response,
            request_start,
            segment.end,
            metadata.total_bytes.expect("segment length"),
        )?;
        let actual = metadata
            .validators
            .validate_response(&response, resume_from > 0)?;
        // Publish a single checkpoint before any segment is opened for writing.
        // An existing partial batch already has a validated checkpoint.
        let expected = batch
            .validators
            .get_or_try_init(|| async {
                write_fetch_state(
                    &resource.temp_path,
                    &FetchState {
                        total_bytes: metadata.total_bytes,
                        downloaded_bytes: 0,
                        etag: actual.etag.clone(),
                        last_modified: actual.last_modified.clone(),
                        segment_ranges: Some(batch.ranges.to_vec()),
                    },
                )
                .await?;
                Ok::<_, BdlError>(actual.clone())
            })
            .await?;
        if *expected != actual {
            return Err(fetch_error("分段响应的远端文件标识不一致"));
        }
        let response_info = response_diagnostic_context(&response);

        let mut file = open_partial(&segment_path, resume_from).await?;
        let mut downloaded_bytes = resume_from;
        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {
                _ = cancel_token.cancelled() => return Err(cancelled_error()),
                chunk = stream.next() => chunk,
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|error| response_body_error("读取分段响应失败", &format!(
                "segment={} range={request_start}-{} received={downloaded_bytes} {response_info}", segment.index, segment.end
            ), error))?;
            self.wait_for_bandwidth(chunk.len() as u64, &cancel_token)
                .await?;
            if chunk.len() as u64 > expected_len - downloaded_bytes {
                return Err(fetch_error("分段响应超出了请求范围"));
            }
            file.write_all(&chunk)
                .await
                .path_context("write_segment", &segment_path)?;
            downloaded_bytes += chunk.len() as u64;
            let total_downloaded = {
                let mut progress_guard = batch.progress.lock().await;
                progress_guard[segment.index] = downloaded_bytes;
                progress_guard.iter().sum()
            };

            send_progress(&progress, resource, metadata.total_bytes, total_downloaded);
        }
        file.flush()
            .await
            .path_context("flush_segment", &segment_path)?;

        if downloaded_bytes != expected_len {
            return Err(BdlError::classified(
                ErrorCode::DownloadIncomplete,
                format!("分段下载长度不完整: expected {expected_len}, got {downloaded_bytes}"),
            ));
        }

        Ok(())
    }

    async fn wait_for_bandwidth(
        &self,
        bytes: u64,
        cancel_token: &FetchCancelToken,
    ) -> BdlResult<()> {
        let acquire = async {
            match (&self.global_limiter, &self.task_limiter) {
                (Some(global), Some(task)) => {
                    tokio::join!(global.acquire(bytes), task.acquire(bytes));
                }
                (Some(limiter), None) | (None, Some(limiter)) => limiter.acquire(bytes).await,
                (None, None) => {}
            }
        };

        tokio::select! {
            _ = cancel_token.cancelled() => Err(cancelled_error()),
            () = acquire => Ok(()),
        }
    }

    async fn resource_metadata(
        &self,
        url: &str,
        headers: HeaderMap,
        cancel_token: &FetchCancelToken,
    ) -> BdlResult<RemoteResourceMetadata> {
        let request = self.client.head(url).headers(headers.clone());
        let response = tokio::select! {
            _ = cancel_token.cancelled() => return Err(cancelled_error()),
            response = request.send() => response
                .map_err(|error| request_send_error("请求资源长度失败", "method=HEAD", error))?,
        };

        if response.status().is_success() {
            return remote_resource_metadata(response.headers(), false);
        }
        if self.stop_on_restriction && matches!(response.status().as_u16(), 403 | 412 | 429) {
            return Err(media_http_failure(
                response.status(),
                format!("请求资源长度失败: HTTP {}", response.status()),
            ));
        }

        let request = self
            .client
            .get(url)
            .headers(headers)
            .header(RANGE, "bytes=0-0");
        let response = tokio::select! {
            _ = cancel_token.cancelled() => return Err(cancelled_error()),
            response = request.send() => response
                .map_err(|error| request_send_error("请求资源长度失败", "method=GET range=bytes=0-0", error))?,
        };

        if !response.status().is_success() {
            return Err(media_http_failure(
                response.status(),
                format!("请求资源长度失败: HTTP {}", response.status()),
            ));
        }

        remote_resource_metadata(
            response.headers(),
            response.status() == StatusCode::PARTIAL_CONTENT,
        )
    }
}

fn response_diagnostic_context(response: &reqwest::Response) -> String {
    let encoding = response
        .headers()
        .get(CONTENT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("identity_or_auto_decoded");
    format!(
        "http_status={} protocol={:?} content_encoding={encoding}",
        response.status().as_u16(),
        response.version()
    )
}

fn request_send_error(phase: &str, context: &str, error: reqwest::Error) -> BdlError {
    let error = error.without_url();
    let code = if error.is_timeout() {
        "network_timeout"
    } else {
        "network_request_failed"
    };
    let condition = if error.is_timeout() {
        ErrorCode::NetworkTimeout
    } else {
        ErrorCode::NetworkRequestFailed
    };
    let detail = crate::account::redact_sensitive(&format!(
        "[stage=request_send code={code}] {phase}: {error}; {context}; is_connect={} is_timeout={} is_request={}; cause={}",
        error.is_connect(),
        error.is_timeout(),
        error.is_request(),
        request_error_causes(&error)
    ));
    BdlError::caused_by(condition, detail, error)
}

fn request_error_causes(error: &reqwest::Error) -> String {
    crate::error::error_causes(error)
}

fn response_body_error(phase: &str, context: &str, error: reqwest::Error) -> BdlError {
    let error = error.without_url();
    let code = if error.is_timeout() {
        "network_timeout"
    } else {
        "response_body_failed"
    };
    let condition = if error.is_timeout() {
        ErrorCode::NetworkTimeout
    } else {
        ErrorCode::DownloadBodyFailed
    };
    let detail = crate::account::redact_sensitive(&format!(
        "[stage=response_body code={code}] {phase}: {error}; {context}; is_decode={} is_body={} is_timeout={}; cause={}",
        error.is_decode(),
        error.is_body(),
        error.is_timeout(),
        request_error_causes(&error)
    ));
    BdlError::caused_by(condition, detail, error)
}

fn remote_resource_metadata(
    headers: &HeaderMap,
    range_probe: bool,
) -> BdlResult<RemoteResourceMetadata> {
    let total_bytes = if range_probe {
        headers
            .get(CONTENT_RANGE)
            .map(|value| {
                value
                    .to_str()
                    .map_err(|error| fetch_error(format!("无效 Content-Range: {error}")))
                    .and_then(content_range_total)
            })
            .transpose()?
    } else {
        headers
            .get(CONTENT_LENGTH)
            .map(|value| {
                value
                    .to_str()
                    .map_err(|error| fetch_error(format!("无效 Content-Length: {error}")))?
                    .parse::<u64>()
                    .map_err(|error| fetch_error(format!("无效 Content-Length: {error}")))
            })
            .transpose()?
    };

    Ok(RemoteResourceMetadata {
        total_bytes,
        validators: ObjectValidators::from_headers(headers)?,
        content_encoding: header_to_string(headers, CONTENT_ENCODING)?
            .map(|value| value.to_ascii_lowercase()),
    })
}

fn require_nonempty(bytes: u64) -> BdlResult<()> {
    if bytes == 0 {
        return Err(BdlError::classified(
            ErrorCode::DownloadIncomplete,
            "下载内容为空。",
        ));
    }
    Ok(())
}

fn validate_range(response: &reqwest::Response, start: u64, end: u64, total: u64) -> BdlResult<()> {
    let actual = response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|v| v.to_str().ok());
    let expected = format!("bytes {start}-{end}/{total}");
    if total == 0
        || start > end
        || end >= total
        || !actual.is_some_and(|value| value.eq_ignore_ascii_case(&expected))
    {
        return Err(fetch_error(format!(
            "Content-Range 与请求不符，预期 {expected}"
        )));
    }
    // Content-Range counts the encoded representation. A partial encoded
    // body is not a prefix or suffix of the decoded file on disk.
    if (start != 0 || end != total - 1)
        && response
            .headers()
            .get_all(CONTENT_ENCODING)
            .iter()
            .any(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return Err(fetch_error("下载分段带有内容编码，无法按原始字节拼接"));
    }
    Ok(())
}

fn content_range_total(value: &str) -> BdlResult<u64> {
    value
        .rsplit_once('/')
        .map(|(_, total)| total)
        .filter(|total| *total != "*")
        .ok_or_else(|| fetch_error(format!("无效 Content-Range: {value}")))?
        .parse::<u64>()
        .map_err(|error| fetch_error(format!("无效 Content-Range: {error}")))
}

pub async fn write_fetch_state(temp_path: &Path, state: &FetchState) -> BdlResult<()> {
    let path = state_path_for(temp_path);
    ensure_parent_dir(&path).await?;
    let bytes = serde_json::to_vec(state)
        .map_err(|error| fetch_error(format!("序列化下载状态失败: {error}")))?;
    let temporary = state_temp_path_for(temp_path);
    fs::write(&temporary, bytes)
        .await
        .path_context("write_checkpoint", &temporary)?;
    fs::rename(&temporary, &path)
        .await
        .path_context("publish_checkpoint", &path)?;
    Ok(())
}

async fn persist_fetch_progress(
    temp_path: &Path,
    metadata: &RemoteResourceMetadata,
    downloaded_bytes: u64,
) -> BdlResult<()> {
    write_fetch_state(
        temp_path,
        &FetchState {
            total_bytes: metadata.total_bytes,
            downloaded_bytes,
            etag: metadata.validators.etag.clone(),
            last_modified: metadata.validators.last_modified.clone(),
            segment_ranges: None,
        },
    )
    .await
}

fn send_progress(
    progress: &Option<ProgressSender>,
    resource: &DownloadResource,
    total_bytes: Option<u64>,
    downloaded_bytes: u64,
) {
    if let Some(sender) = progress {
        let _ = sender.send(FetchProgress {
            resource_id: resource.id.clone(),
            downloaded_bytes,
            total_bytes,
        });
    }
}

fn ensure_not_cancelled(cancel_token: &FetchCancelToken) -> BdlResult<()> {
    if cancel_token.is_cancelled() {
        return Err(cancelled_error());
    }

    Ok(())
}

fn cancelled_error() -> BdlError {
    fetch_error("下载已暂停或取消。")
}

pub fn state_path_for(temp_path: &Path) -> PathBuf {
    auxiliary_path_for(temp_path, ".state")
}

pub fn state_temp_path_for(temp_path: &Path) -> PathBuf {
    auxiliary_path_for(temp_path, ".state.tmp")
}

// Keep existing short-path checkpoints compatible. Long title paths leave too
// little room for suffixes on some Android runtimes; use an internal stable ID.
fn auxiliary_path_for(temp_path: &Path, suffix: &str) -> PathBuf {
    let mut value = OsString::from(temp_path.as_os_str());
    value.push(suffix);
    if value.as_encoded_bytes().len() <= 240 {
        return PathBuf::from(value);
    }
    let id = uuid::Uuid::new_v5(
        &uuid::Uuid::NAMESPACE_OID,
        temp_path.as_os_str().as_encoded_bytes(),
    );
    temp_path.with_file_name(format!(".bdl-{id}{suffix}"))
}

/// Completed media may come from an older corrupted segmented download. Only
/// those inputs need fetching again; valid completed tracks remain reusable.
pub async fn completed_media_needs_redownload(resource: &DownloadResource) -> BdlResult<bool> {
    if resource.status != crate::queue::ResourceStatus::Completed
        || !matches!(
            resource.intent,
            crate::queue::DownloadResourceIntent::Video
                | crate::queue::DownloadResourceIntent::Audio
        )
    {
        return Ok(false);
    }
    let mut file = match fs::File::open(&resource.target_path).await {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error).path_context("open_media_header", &resource.target_path),
    };
    let mut header = [0; 16];
    let count = file
        .read(&mut header)
        .await
        .path_context("read_media_header", &resource.target_path)?;
    let bytes = &header[..count];
    let iso_bmff = bytes.len() >= 8
        && matches!(
            &bytes[4..8],
            b"ftyp" | b"styp" | b"moov" | b"moof" | b"sidx" | b"free" | b"skip" | b"mdat"
        );
    let other_container = [
        b"FLV".as_slice(),
        b"ID3",
        b"OggS",
        b"fLaC",
        b"RIFF",
        &[0x1a, 0x45, 0xdf, 0xa3],
        &[0, 0, 1],
        &[0, 0, 0, 1],
    ]
    .iter()
    .any(|prefix| bytes.starts_with(prefix));
    let audio_frame = bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0;
    Ok(!(iso_bmff || other_container || audio_frame))
}

fn should_fetch_segmented(
    metadata: &RemoteResourceMetadata,
    resume_from: u64,
    segment_count: usize,
) -> bool {
    metadata.content_encoding.is_none()
        && resume_from == 0
        && segment_count > 1
        && metadata
            .total_bytes
            .is_some_and(|total_bytes| total_bytes > 1)
}

fn response_uses_deflate(response: &reqwest::Response, metadata: &RemoteResourceMetadata) -> bool {
    metadata.content_encoding.as_deref() == Some("deflate")
        || response
            .headers()
            .get(CONTENT_ENCODING)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.eq_ignore_ascii_case("deflate"))
}

fn decode_deflate_body(encoded: &[u8]) -> BdlResult<Vec<u8>> {
    let mut zlib_decoded = Vec::new();
    if ZlibDecoder::new(encoded)
        .read_to_end(&mut zlib_decoded)
        .is_ok()
    {
        return Ok(zlib_decoded);
    }

    let mut raw_decoded = Vec::new();
    DeflateDecoder::new(encoded)
        .read_to_end(&mut raw_decoded)
        .map_err(|error| fetch_error(format!("解压 deflate 响应失败: {error}")))?;
    Ok(raw_decoded)
}

async fn segmented_resume_is_valid(
    temp_path: &Path,
    metadata: &RemoteResourceMetadata,
    ranges: &[(u64, u64)],
) -> BdlResult<bool> {
    let state_path = state_path_for(temp_path);
    let Some(state) = read_fetch_state(&state_path).await? else {
        return Ok(false);
    };
    Ok(state.segment_ranges.as_deref() == Some(ranges) && checkpoint_matches(&state, metadata))
}

fn segment_ranges(total_bytes: u64, segment_count: usize) -> Vec<(u64, u64)> {
    if total_bytes == 0 {
        return Vec::new();
    }

    let max_segments = usize::try_from(total_bytes).unwrap_or(usize::MAX);
    let count = segment_count.clamp(1, 8).min(max_segments);
    let count_u64 = count as u64;
    let base_size = total_bytes / count_u64;
    let remainder = total_bytes % count_u64;
    let mut ranges = Vec::with_capacity(count);
    let mut start = 0_u64;

    for index in 0..count {
        let size = base_size + if (index as u64) < remainder { 1 } else { 0 };
        let end = start + size - 1;
        ranges.push((start, end));
        start = end + 1;
    }

    ranges
}

pub fn segment_path_for(temp_path: &Path, index: usize) -> PathBuf {
    auxiliary_path_for(temp_path, &format!(".seg{index}"))
}

/// A range response is only a suffix. Never recreate a missing prefix or
/// append to one that changed length while waiting on the server.
async fn open_partial(path: &Path, offset: u64) -> BdlResult<fs::File> {
    let file = OpenOptions::new()
        .create(offset == 0)
        .write(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .open(path)
        .await
        .path_context("open_temp", path)?;
    if offset > 0
        && file
            .metadata()
            .await
            .path_context("stat_resume_temp", path)?
            .len()
            != offset
    {
        return Err(BdlError::classified(
            ErrorCode::DownloadIncomplete,
            "续传期间本地断点文件已改变，请重试下载。",
        ));
    }
    Ok(file)
}

/// All three transfer modes share the final length and cancellation checks.
/// Count bytes on disk as well as bytes received before replacing an output.
async fn publish_download(
    resource: &DownloadResource,
    bytes: u64,
    segments: usize,
    token: &FetchCancelToken,
) -> BdlResult<()> {
    ensure_not_cancelled(token)?;
    let actual = partial_file_len(&resource.temp_path).await?;
    if actual != Some(bytes) || bytes == 0 {
        return Err(BdlError::classified(
            ErrorCode::DownloadIncomplete,
            format!("下载临时文件长度异常，已停止替换目标文件。expected={bytes} actual={actual:?}"),
        ));
    }
    ensure_not_cancelled(token)?;
    fs::rename(&resource.temp_path, &resource.target_path)
        .await
        .path_context("rename_temp_to_target", &resource.target_path)?;
    for index in 0..segments {
        remove_if_exists(&segment_path_for(&resource.temp_path, index)).await?;
    }
    remove_if_exists(&state_path_for(&resource.temp_path)).await
}

async fn partial_file_len(path: &Path) -> BdlResult<Option<u64>> {
    match fs::metadata(path).await {
        Ok(meta) if meta.is_file() => Ok(Some(meta.len())),
        Ok(_) => Err(crate::error::file_io_error(
            "stat_resume_temp",
            path,
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "断点路径不是普通文件"),
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(crate::error::file_io_error("stat_resume_temp", path, e)),
    }
}

async fn resume_offset(temp_path: &Path, metadata: &RemoteResourceMetadata) -> BdlResult<u64> {
    let Some(temp_len) = partial_file_len(temp_path).await? else {
        return Ok(0);
    };
    let state_path = state_path_for(temp_path);
    let Some(state) = read_fetch_state(&state_path).await? else {
        return Ok(0);
    };
    // A partial stitch is not a single-stream prefix. Leave the segment
    // checkpoint for fetch_segmented to validate against the current ranges.
    if state.segment_ranges.is_some() {
        return Ok(0);
    }
    if checkpoint_matches(&state, metadata)
        && state.downloaded_bytes == temp_len
        // A checkpoint records bytes written, not a verified final file. Only
        // request a suffix when there are bytes left to request.
        && metadata.total_bytes.is_some_and(|total| temp_len < total)
        && temp_len > 0
    {
        return Ok(temp_len);
    }

    remove_if_exists(temp_path).await?;
    remove_if_exists(&state_path).await?;
    Ok(0)
}

fn checkpoint_matches(state: &FetchState, metadata: &RemoteResourceMetadata) -> bool {
    // A change of validator availability is also a change of identity.
    state.total_bytes == metadata.total_bytes
        && state.etag == metadata.validators.etag
        && state.last_modified == metadata.validators.last_modified
}

async fn read_fetch_state(path: &Path) -> BdlResult<Option<FetchState>> {
    let bytes = match fs::read(path).await {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(crate::error::file_io_error("read_checkpoint", path, e)),
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|error| {
        BdlError::from(error)
            .with_context(format!("[stage=checkpoint_decode] path={}", path.display()))
    })
}

fn request_headers(resource: &DownloadResource) -> BdlResult<HeaderMap> {
    let mut headers = HeaderMap::new();
    for header in &resource.headers {
        let name = HeaderName::from_bytes(header.name.as_bytes())
            .map_err(|error| fetch_error(format!("无效请求头 `{}`: {error}", header.name)))?;
        let value = HeaderValue::from_str(&header.value)
            .map_err(|error| fetch_error(format!("无效请求头 `{}`: {error}", header.name)))?;
        headers.insert(name, value);
    }
    Ok(headers)
}

fn header_to_string(headers: &HeaderMap, name: HeaderName) -> BdlResult<Option<String>> {
    headers
        .get(name)
        .map(|value| {
            value
                .to_str()
                .map(str::to_owned)
                .map_err(|error| fetch_error(format!("无效响应头: {error}")))
        })
        .transpose()
}

fn media_http_failure(status: StatusCode, detail: String) -> BdlError {
    BdlError::DownloadHttp {
        status,
        context: detail,
    }
}

fn validate_get_status(status: StatusCode, resume_from: u64) -> BdlResult<()> {
    if resume_from > 0 && status != StatusCode::PARTIAL_CONTENT {
        return Err(media_http_failure(
            status,
            format!("服务器未按 Range 返回分段响应: HTTP {status}"),
        ));
    }

    if resume_from == 0 && !status.is_success() {
        return Err(media_http_failure(
            status,
            format!("下载请求失败: HTTP {status}"),
        ));
    }

    if resume_from > 0 && !status.is_success() {
        return Err(media_http_failure(
            status,
            format!("续传请求失败: HTTP {status}"),
        ));
    }

    Ok(())
}

async fn ensure_parent_dir(path: &Path) -> BdlResult<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .await
            .path_context("create_download_directory", parent)?;
    }
    Ok(())
}

async fn remove_if_exists(path: &Path) -> BdlResult<()> {
    match fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).path_context("remove_download_temp", path),
    }
}

fn fetch_error(message: impl Into<String>) -> BdlError {
    BdlError::Fetch {
        message: message.into(),
    }
}

#[cfg(test)]
mod directory_tests {
    use super::*;

    #[tokio::test]
    async fn download_directory_is_created_when_fetching_needs_it() {
        let root = std::env::temp_dir().join(format!("bdl-dir-{}", uuid::Uuid::new_v4()));
        let target = root.join("new/nested/video.m4s");
        assert!(!root.exists());
        ensure_parent_dir(&target).await.unwrap();
        assert!(target.parent().unwrap().is_dir());
        fs::remove_dir_all(&root).await.unwrap();
    }

    #[tokio::test]
    async fn download_directory_creation_failure_names_path_and_recovery() {
        let root = std::env::temp_dir().join(format!("bdl-dir-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).await.unwrap();
        let blocker = root.join("file-instead-of-directory");
        fs::write(&blocker, b"preserve").await.unwrap();
        let error = ensure_parent_dir(&blocker.join("video.m4s"))
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(fs::read(&blocker).await.unwrap(), b"preserve");
        fs::remove_dir_all(&root).await.unwrap();
        assert!(
            error.contains("operation=create_download_directory"),
            "{error}"
        );
        assert!(
            error.contains(&blocker.to_string_lossy().to_string()),
            "{error}"
        );
        assert!(error.contains("os_code="), "{error}");
    }
}
