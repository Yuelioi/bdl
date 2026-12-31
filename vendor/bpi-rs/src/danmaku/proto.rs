//! 直播以外的视频弹幕。字段编号和有符号性按社区维护的
//! [dm.proto](https://github.com/Janson20/bilibili-api-collect-mirror/blob/master/grpc_api/bilibili/community/service/dm/v1/dm.proto)。
//! 服务端新增的字段由 protobuf 解码器跳过。保留原始字节的入口见 DanmakuClient 中的 *_proto 方法。
use crate::{ApiEnvelope, BpiError, BpiResult};
use prost::Message;
use serde::de::IgnoredAny;

/// 一个弹幕分段。每条消息的进度按视频起点的毫秒数表示。
#[derive(Clone, PartialEq, Message)]
pub struct DanmakuSegment {
    #[prost(message, repeated, tag = "1")]
    pub elems: Vec<DanmakuElement>,
    #[prost(int32, tag = "2")]
    pub state: i32,
    #[prost(message, optional, tag = "3")]
    pub ai_flag: Option<FilterFlags>,
    #[prost(message, repeated, tag = "5")]
    pub colorful_src: Vec<ColorResource>,
}

#[derive(Clone, PartialEq, Message)]
pub struct DanmakuElement {
    #[prost(int64, tag = "1")]
    pub id: i64,
    #[prost(int32, tag = "2")]
    pub progress: i32,
    #[prost(int32, tag = "3")]
    pub mode: i32,
    #[prost(int32, tag = "4")]
    pub fontsize: i32,
    #[prost(uint32, tag = "5")]
    pub color: u32,
    #[prost(string, tag = "6")]
    pub mid_hash: String,
    #[prost(string, tag = "7")]
    pub content: String,
    #[prost(int64, tag = "8")]
    pub ctime: i64,
    #[prost(int32, tag = "9")]
    pub weight: i32,
    #[prost(string, tag = "10")]
    pub action: String,
    #[prost(int32, tag = "11")]
    pub pool: i32,
    #[prost(string, tag = "12")]
    pub id_str: String,
    #[prost(int32, tag = "13")]
    pub attr: i32,
    #[prost(string, tag = "22")]
    pub animation: String,
    #[prost(int32, tag = "24")]
    pub colorful: i32,
}

#[derive(Clone, PartialEq, Message)]
pub struct FilterFlags {
    #[prost(message, repeated, tag = "1")]
    pub dm_flags: Vec<FilterFlag>,
}
#[derive(Clone, PartialEq, Message)]
pub struct FilterFlag {
    #[prost(int64, tag = "1")]
    pub dmid: i64,
    #[prost(uint32, tag = "2")]
    pub flag: u32,
}

/// 弹幕视图中的分段配置。
#[derive(Clone, PartialEq, Message)]
pub struct SegmentConfig {
    #[prost(int64, tag = "1")]
    pub page_size: i64,
    #[prost(int64, tag = "2")]
    pub total: i64,
}
#[derive(Clone, PartialEq, Message)]
pub struct FlagConfig {
    #[prost(int32, tag = "1")]
    pub rec_flag: i32,
    #[prost(string, tag = "2")]
    pub rec_text: String,
    #[prost(int32, tag = "3")]
    pub rec_switch: i32,
}
#[derive(Clone, PartialEq, Message)]
pub struct CommandDanmaku {
    #[prost(int64, tag = "1")]
    pub id: i64,
    #[prost(int64, tag = "2")]
    pub oid: i64,
    #[prost(string, tag = "3")]
    pub mid: String,
    #[prost(string, tag = "4")]
    pub command: String,
    #[prost(string, tag = "5")]
    pub content: String,
    #[prost(int32, tag = "6")]
    pub progress: i32,
    #[prost(string, tag = "7")]
    pub ctime: String,
    #[prost(string, tag = "8")]
    pub mtime: String,
    #[prost(string, tag = "9")]
    pub extra: String,
    #[prost(string, tag = "10")]
    pub id_str: String,
}

/// 播放器需要的弹幕总数、分段信息、互动指令与偏好配置。
#[derive(Clone, PartialEq, Message)]
pub struct DanmakuView {
    #[prost(int32, tag = "1")]
    pub state: i32,
    #[prost(string, tag = "2")]
    pub text: String,
    #[prost(string, tag = "3")]
    pub text_side: String,
    #[prost(message, optional, tag = "4")]
    pub segment: Option<SegmentConfig>,
    #[prost(message, optional, tag = "5")]
    pub flag: Option<FlagConfig>,
    #[prost(string, repeated, tag = "6")]
    pub special_dms: Vec<String>,
    #[prost(bool, tag = "7")]
    pub check_box: bool,
    #[prost(int64, tag = "8")]
    pub count: i64,
    #[prost(message, repeated, tag = "9")]
    pub command_dms: Vec<CommandDanmaku>,
    #[prost(message, optional, tag = "10")]
    pub player_config: Option<PlayerConfig>,
    #[prost(string, repeated, tag = "11")]
    pub report_filter_content: Vec<String>,
    #[prost(message, repeated, tag = "12")]
    pub expressions: Vec<Expressions>,
    #[prost(message, repeated, tag = "13")]
    pub post_panel: Vec<PostPanel>,
    #[prost(string, repeated, tag = "14")]
    pub activity_meta: Vec<String>,
}

fn decode<M: Default + Message>(bytes: &[u8]) -> BpiResult<M> {
    if bytes.is_empty() {
        return Err(BpiError::MissingData);
    }
    // 请求受限时服务器可能返回业务错误 JSON。只按完整的 JSON 文档判断，
    // 单独的首字节 0x0a 本身就是合法的 protobuf 字段标记。
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
        && serde_json::from_slice::<IgnoredAny>(bytes).is_ok()
    {
        ApiEnvelope::<IgnoredAny>::from_slice(bytes)?.ensure_success()?;
        return Err(BpiError::unsupported_response(
            "预期弹幕 Protobuf，收到 JSON",
        ));
    }
    M::decode(bytes).map_err(|_| BpiError::unsupported_response("弹幕 Protobuf 解码失败"))
}

impl DanmakuView {
    pub fn from_slice(bytes: &[u8]) -> BpiResult<Self> {
        decode(bytes)
    }
}
impl DanmakuSegment {
    pub fn from_slice(bytes: &[u8]) -> BpiResult<Self> {
        decode(bytes)
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct ColorResource {
    #[prost(int32, tag = "1")]
    pub kind: i32,
    #[prost(string, tag = "2")]
    pub src: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct PlayerConfig {
    #[prost(bool, tag = "1")]
    pub dm_switch: bool,
    #[prost(bool, tag = "2")]
    pub ai_switch: bool,
    #[prost(int32, tag = "3")]
    pub ai_level: i32,
    #[prost(bool, tag = "4")]
    pub block_top: bool,
    #[prost(bool, tag = "5")]
    pub block_scroll: bool,
    #[prost(bool, tag = "6")]
    pub block_bottom: bool,
    #[prost(bool, tag = "7")]
    pub block_color: bool,
    #[prost(bool, tag = "8")]
    pub block_special: bool,
    #[prost(bool, tag = "9")]
    pub prevent_shade: bool,
    #[prost(bool, tag = "10")]
    pub dmask: bool,
    #[prost(float, tag = "11")]
    pub opacity: f32,
    #[prost(int32, tag = "12")]
    pub dm_area: i32,
    #[prost(float, tag = "13")]
    pub speed_plus: f32,
    #[prost(float, tag = "14")]
    pub font_size: f32,
    #[prost(bool, tag = "15")]
    pub screen_sync: bool,
    #[prost(bool, tag = "16")]
    pub speed_sync: bool,
    #[prost(string, tag = "17")]
    pub font_family: String,
    #[prost(bool, tag = "18")]
    pub bold: bool,
    #[prost(int32, tag = "19")]
    pub font_border: i32,
    #[prost(string, tag = "20")]
    pub draw_type: String,
    #[prost(int32, tag = "21")]
    pub senior_mode_switch: i32,
    #[prost(int32, tag = "22")]
    pub ai_level_v2: i32,
    #[prost(btree_map = "int32, int32", tag = "23")]
    pub ai_level_v2_map: std::collections::BTreeMap<i32, i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PostPanel {
    #[prost(int64, tag = "1")]
    pub start: i64,
    #[prost(int64, tag = "2")]
    pub end: i64,
    #[prost(int64, tag = "3")]
    pub priority: i64,
    #[prost(int64, tag = "4")]
    pub biz_id: i64,
    #[prost(int32, tag = "5")]
    pub biz_type: i32,
}

#[derive(Clone, PartialEq, Message)]
pub struct Expressions {
    #[prost(message, repeated, tag = "1")]
    pub data: Vec<Expression>,
}
#[derive(Clone, PartialEq, Message)]
pub struct Expression {
    #[prost(string, repeated, tag = "1")]
    pub keyword: Vec<String>,
    #[prost(string, tag = "2")]
    pub url: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_wire_fields_and_unknown_extensions() -> BpiResult<()> {
        let bytes = [10, 8, 8, 42, 16, 150, 1, 58, 1, 65, 16, 2, 0xd0, 0x03, 1];
        let segment = DanmakuSegment::from_slice(&bytes)?;
        assert_eq!(segment.elems[0].id, 42);
        assert_eq!(segment.elems[0].progress, 150);
        assert_eq!(segment.elems[0].content, "A");
        assert_eq!(segment.state, 2);
        let view = DanmakuView::from_slice(&[34, 4, 8, 60, 16, 3, 64, 23])?;
        assert_eq!(view.segment.as_ref().unwrap().total, 3);
        assert_eq!(view.count, 23);
        // 换行与左花括号在此处表示字段 1 和长度 123。
        let mut edge = vec![10, 123, 58, 121];
        edge.extend([b'x'; 121]);
        assert_eq!(
            DanmakuSegment::from_slice(&edge)?.elems[0].content.len(),
            121
        );
        Ok(())
    }

    #[test]
    fn rejects_truncated_and_preserves_business_errors() {
        assert!(DanmakuSegment::from_slice(&[10, 7, 8, 1]).is_err());
        assert!(DanmakuView::from_slice(&[]).is_err());
        assert_eq!(
            DanmakuSegment::from_slice(br#" {"code":-101}"#)
                .unwrap_err()
                .code(),
            Some(-101)
        );
        assert!(DanmakuSegment::from_slice(br#"{"code":0,"data":[]}"#).is_err());
    }
}
