//! 弹幕

pub mod action;
pub mod client;
mod density;
pub use density::{DensityBucket, SegmentDensity};
pub mod danmaku_xml;
pub mod history;
pub mod proto;
pub use proto::{DanmakuElement, DanmakuSegment, DanmakuView};

pub mod snapshot;
pub mod thumbup;
pub mod web;

pub use action::{
    DanmakuAdvStateParams, DanmakuBuyAdvParams, DanmakuEditPoolParams, DanmakuEditStateParams,
    DanmakuRecallParams, DanmakuReportParams, DanmakuSendParams, DanmakuThumbupParams,
};
pub use client::DanmakuClient;
pub use danmaku_xml::DanmakuXmlListParams;
pub use history::DanmakuHistoryDatesParams;
pub use snapshot::DanmakuSnapshotParams;
pub use thumbup::DanmakuThumbupStatsParams;
pub use web::{DanmakuHistoryBytesParams, DanmakuSegmentParams, DanmakuWebViewParams};
