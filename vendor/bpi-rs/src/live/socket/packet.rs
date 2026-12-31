//! 直播 WebSocket 数据报。头部按网络字节序编码，一个二进制消息可包含多个或嵌套压缩的数据包。
use crate::{BpiError, BpiResult};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::Deserialize;
use serde_json::Value;

mod compression;

const HEADER: u16 = 16;
pub(super) const MAX_MESSAGE: usize = 2 * 1024 * 1024;
const MAX_EXPANDED: usize = 8 * 1024 * 1024;
const MAX_PACKET_COUNT: usize = 2048;
const MAX_DEPTH: u8 = 3;

/// 已解码的直播事件。认证成功只在手动解码时可见，连接建立后开始接收其余事件。
#[non_exhaustive]
pub enum LiveEvent {
    /// 收到 code 为零的认证回执。
    Authenticated,
    /// 应用层心跳回执中的人气值。
    Popularity(u32),
    /// 命令类型和原始业务字段。可能包含发言人信息，不要直接写入日志。
    Command(LiveCommand),
}

/// 直播命令。所有已知和新命令均保留平台返回的 JSON。
pub struct LiveCommand {
    name: String,
    body: Value,
}

/// 一条文字弹幕，借用命令中的数据。
pub struct LiveDanmaku<'a> {
    /// 弹幕正文。
    pub text: &'a str,
    /// 发言人 ID，匿名或脱敏时可能为零。
    pub uid: u64,
    /// 平台返回的发言人名称，可能被遮盖。
    pub username: &'a str,
}

impl LiveCommand {
    /// 命令主名，例如带后缀的弹幕命令在这里统一为 DANMU_MSG。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 完整的命令 JSON，保留 cmd 及其后缀。
    pub fn body(&self) -> &Value {
        &self.body
    }

    /// 提取弹幕。其他命令返回 None，弹幕自身缺字段或类型错误时返回错误。
    pub fn danmaku(&self) -> BpiResult<Option<LiveDanmaku<'_>>> {
        if self.name != "DANMU_MSG" {
            return Ok(None);
        }
        let info = &self.body["info"];
        Ok(Some(LiveDanmaku {
            text: info[1].as_str().ok_or_else(invalid_command)?,
            uid: info[2][0].as_u64().ok_or_else(invalid_command)?,
            username: info[2][1].as_str().ok_or_else(invalid_command)?,
        }))
    }
}

fn invalid_command() -> BpiError {
    BpiError::parse("直播事件的命令或弹幕格式无效")
}

pub(super) fn encode(operation: u32, payload: &[u8]) -> BpiResult<Bytes> {
    if payload.len() > MAX_MESSAGE - usize::from(HEADER) {
        return Err(BpiError::invalid_parameter("payload", "直播请求体过大"));
    }
    let size = payload.len() + usize::from(HEADER);
    let mut packet = BytesMut::with_capacity(size);
    packet.put_u32(u32::try_from(size).map_err(|_| invalid_packet())?);
    packet.put_u16(HEADER);
    packet.put_u16(1);
    packet.put_u32(operation);
    packet.put_u32(1);
    packet.put_slice(payload);
    Ok(packet.freeze())
}

fn invalid_packet() -> BpiError {
    BpiError::parse("直播包长度、头部或操作码无效")
}

/// 离线解析一条完整的二进制 WebSocket 消息，支持连续包、zlib 和 Brotli。
/// 每条消息最多 2 MiB，嵌套压缩最多 3 层，累计解压最多 8 MiB，最多处理 2048 个包。
/// 任一包损坏时整条消息返回错误，避免接收部分结果。
pub fn decode_live_events(message: &[u8]) -> BpiResult<Vec<LiveEvent>> {
    if message.len() > MAX_MESSAGE {
        return Err(invalid_packet());
    }
    let mut decoder = Decoder {
        remaining: MAX_EXPANDED,
        packets: 0,
        events: Vec::new(),
    };
    decoder.decode(message, 0)?;
    Ok(decoder.events)
}

struct Decoder {
    remaining: usize,
    packets: usize,
    events: Vec<LiveEvent>,
}

impl Decoder {
    fn decode(&mut self, mut input: &[u8], depth: u8) -> BpiResult<()> {
        if input.is_empty() {
            return Err(invalid_packet());
        }
        while !input.is_empty() {
            self.packets += 1;
            if input.len() < usize::from(HEADER) || self.packets > MAX_PACKET_COUNT {
                return Err(invalid_packet());
            }
            let available = input.len();
            let length = usize::try_from(input.get_u32()).map_err(|_| invalid_packet())?;
            let header = input.get_u16();
            let version = input.get_u16();
            let op = input.get_u32();
            input.advance(4);
            if header != HEADER || length < usize::from(HEADER) || length > available {
                return Err(invalid_packet());
            }
            let (body, rest) = input.split_at(length - usize::from(HEADER));
            input = rest;
            match (op, version) {
                (5, 2 | 3) => {
                    if depth >= MAX_DEPTH {
                        return Err(BpiError::parse("直播包压缩层数超限"));
                    }
                    let expanded = compression::expand(version, body, self.remaining)?;
                    self.remaining -= expanded.len();
                    self.decode(&expanded, depth + 1)?;
                }
                (5, 0 | 1) => {
                    let body: Value =
                        serde_json::from_slice(body).map_err(|_| invalid_command())?;
                    let name = body["cmd"]
                        .as_str()
                        .and_then(|s| s.split(':').next())
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(invalid_command)?
                        .to_owned();
                    self.events
                        .push(LiveEvent::Command(LiveCommand { name, body }));
                }
                (3, 1) => {
                    let count = u32::from_be_bytes(body.try_into().map_err(|_| invalid_packet())?);
                    self.events.push(LiveEvent::Popularity(count));
                }
                (8, 0 | 1) => {
                    #[derive(Deserialize)]
                    struct Reply {
                        code: i32,
                    }
                    let reply: Reply =
                        serde_json::from_slice(body).map_err(|_| invalid_packet())?;
                    if reply.code != 0 {
                        return Err(BpiError::from_code(reply.code));
                    }
                    self.events.push(LiveEvent::Authenticated);
                }
                _ => return Err(invalid_packet()),
            }
        }
        Ok(())
    }
}
