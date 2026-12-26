//! Single-part format inspection and exact, one-off stream selection.
use super::{DownloadOptions, select_audio_stream, select_video_stream};
use crate::ids::PartId;
use crate::model::{
    MediaKind, MediaStream, NormalizedPart, StreamCodec, StreamDetails, StreamQuality,
};
use crate::{BdlError, BdlResult};
use serde::{Deserialize, Serialize};

/// Match the same properties used to renew a task's URLs. Neither a signed
/// address nor the order in the DASH response is stable across requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamKey {
    pub quality: u32,
    pub codec: StreamCodec,
    pub bandwidth: Option<u64>,
}

impl StreamKey {
    fn matches(&self, stream: &MediaStream) -> bool {
        stream.quality == StreamQuality::Quality(self.quality)
            && stream.codec == self.codec
            && stream.bandwidth == self.bandwidth
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualStreams {
    pub part_id: PartId,
    pub video: Option<StreamKey>,
    pub audio: Option<StreamKey>,
}

impl ManualStreams {
    /// Combining two tracks produces one file. A single track is kept verbatim.
    pub fn workflow(&self, container: &str) -> crate::workflow::DownloadWorkflow {
        let merge = self.video.is_some() && self.audio.is_some();
        let input = |key: &Option<StreamKey>| crate::workflow::MediaInput {
            enabled: key.is_some(),
            save: key.is_some() && !merge,
            ..Default::default()
        };
        let quality = |key: &Option<StreamKey>| {
            key.as_ref()
                .map_or_else(|| "best".into(), |k| k.quality.to_string())
        };
        crate::workflow::DownloadWorkflow {
            video: input(&self.video),
            audio: input(&self.audio),
            quality: quality(&self.video),
            audio_quality: quality(&self.audio),
            merge_media: merge,
            container: container.to_owned(),
            ..Default::default()
        }
    }

    pub(super) fn resolve<'a>(
        &self,
        part: &'a NormalizedPart,
        kind: MediaKind,
    ) -> BdlResult<&'a MediaStream> {
        let label = match kind {
            MediaKind::Video => "视频",
            MediaKind::Audio => "音频",
        };
        if self.part_id == part.id
            && let Some(stream) = self.exact_track(part, kind)
        {
            return Ok(stream);
        }
        Err(BdlError::Planning {
            message: format!("无法匹配所选{label}流，请刷新媒体流详情后重新选择。"),
        })
    }

    fn exact_track<'a>(
        &self,
        part: &'a NormalizedPart,
        kind: MediaKind,
    ) -> Option<&'a MediaStream> {
        let key = match kind {
            MediaKind::Video => self.video.as_ref()?,
            MediaKind::Audio => self.audio.as_ref()?,
        };
        let mut matches = part
            .streams
            .iter()
            .filter(|s| s.kind == kind && key.matches(s));
        let stream = matches.next()?;
        (matches.next().is_none() && !stream.urls.is_empty()).then_some(stream)
    }
}

impl crate::queue::DownloadTaskMediaSelection {
    /// The caller has matched the source and CID. A collection and its
    /// underlying video can use different local part IDs for that same CID.
    pub fn stream_for_refresh<'a>(
        &self,
        part: &'a NormalizedPart,
        kind: MediaKind,
    ) -> Option<&'a MediaStream> {
        if let Some(manual) = &self.manual_streams {
            return manual.exact_track(part, kind);
        }
        let (quality, codec, bandwidth) = match kind {
            MediaKind::Video => (
                self.video_quality.as_str(),
                Some(self.video_codec.as_str()),
                self.video_bandwidth,
            ),
            MediaKind::Audio => (
                self.audio_quality.as_str(),
                self.audio_codec.as_deref(),
                self.audio_bandwidth,
            ),
        };
        let codec = codec.filter(|label| !matches!(*label, "auto" | "none" | "unknown"));
        let quality = match quality {
            "best" => Some(StreamQuality::Best),
            label => label
                .parse::<u32>()
                .ok()
                .filter(|value| *value > 0)
                .map(StreamQuality::Quality),
        };
        part.streams
            .iter()
            .filter(|stream| {
                stream.kind == kind
                    && !stream.urls.is_empty()
                    && codec.is_none_or(|label| stream.codec.as_str() == label)
                    && quality.is_none_or(|value| stream.quality == value)
                    && bandwidth.is_none_or(|value| stream.bandwidth == Some(value))
            })
            .max_by_key(|stream| super::stream_selection_rank(stream))
    }
}

/// Only public metadata crosses the inspection boundary.
#[derive(Debug, Serialize)]
pub struct StreamFormat {
    pub kind: MediaKind,
    pub key: StreamKey,
    pub details: StreamDetails,
    pub preferred: bool,
    pub selectable: bool,
}

pub fn inspect_streams(part: &NormalizedPart, options: &DownloadOptions) -> Vec<StreamFormat> {
    let video = select_video_stream(part, options)
        .ok()
        .filter(|_| options.media_mode.includes_video());
    let audio = select_audio_stream(part, options)
        .ok()
        .filter(|_| options.media_mode.includes_audio());
    part.streams
        .iter()
        .filter_map(|stream| {
            let StreamQuality::Quality(quality) = stream.quality else {
                return None;
            };
            let key = StreamKey {
                quality,
                codec: stream.codec,
                bandwidth: stream.bandwidth,
            };
            let selectable = !stream.urls.is_empty()
                && !matches!(stream.codec, StreamCodec::Unknown | StreamCodec::Auto)
                && part
                    .streams
                    .iter()
                    .filter(|other| other.kind == stream.kind && key.matches(other))
                    .count()
                    == 1;
            Some(StreamFormat {
                kind: stream.kind,
                key,
                details: stream.details.clone(),
                preferred: [video, audio]
                    .into_iter()
                    .flatten()
                    .any(|item| std::ptr::eq(item, stream)),
                selectable,
            })
        })
        .collect()
}
