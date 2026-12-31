//! 实时接收直播间事件。只连接平台返回的受信任 WSS 节点，建连会发送入场认证和保活心跳。
//! 不发送弹幕，不自动重连。请持续读取事件，使用完毕后关闭连接。

use super::{LiveClient, danmaku::LiveDanmuInfoData};
use crate::{
    BpiError, BpiResult,
    ids::{Mid, RoomId},
    session::RequestSession,
};
use bytes::Bytes;
use futures_util::{SinkExt, Stream, StreamExt, stream};
use std::{collections::VecDeque, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::{Instant, timeout, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{
        Error, Message,
        client::IntoClientRequest,
        handshake::client::Request,
        http::{HeaderValue, header},
        protocol::WebSocketConfig,
    },
};

mod packet;
pub use packet::{LiveCommand, LiveDanmaku, LiveEvent, decode_live_events};

const NETWORK_TIMEOUT: Duration = Duration::from_secs(15);
const HEARTBEAT: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(75);

/// 已完成入场认证的直播间长连接。仅在读取时驱动心跳。释放连接后不会有后台任务。
pub struct LiveSocket<'a> {
    peer: Option<Peer<'a, MaybeTlsStream<TcpStream>>>,
}

impl<'a> LiveSocket<'a> {
    /// 等待下一条事件并维护连接。服务端正常关闭返回 None，协议错误或登录态更改会终止连接。
    pub async fn next_event(&mut self) -> BpiResult<Option<LiveEvent>> {
        let Some(peer) = self.peer.as_mut() else {
            return Ok(None);
        };
        let event = peer.receive().await;
        if !matches!(event, Ok(Some(_))) {
            self.peer = None;
        }
        event
    }

    /// 转为可由 futures_util::StreamExt 消费的异步流。终止错误最多返回一次。
    pub fn into_stream(self) -> impl Stream<Item = BpiResult<LiveEvent>> + Send + 'a {
        stream::unfold(self, |mut socket| async move {
            let next = socket.next_event().await.transpose()?;
            Some((next, socket))
        })
    }

    /// 发送 WebSocket 关闭帧并释放网络连接。
    pub async fn close(mut self) -> BpiResult<()> {
        if let Some(mut peer) = self.peer.take() {
            timeout(NETWORK_TIMEOUT, peer.stream.close(None))
                .await
                .map_err(|_| timeout_error())?
                .map_err(network_error)?;
        }
        Ok(())
    }
}

fn network_error(error: Error) -> BpiError {
    match error {
        Error::Http(response) => BpiError::http(response.status().as_u16()),
        _ => BpiError::network("直播 WebSocket 通信失败"),
    }
}

fn timeout_error() -> BpiError {
    BpiError::network("等待直播连接、认证或心跳回执超时")
}

fn request(info: &LiveDanmuInfoData) -> BpiResult<Request> {
    let invalid = || BpiError::unsupported_response("未收到可信的直播 WSS 节点");
    let address = info.host_list.first().ok_or_else(invalid)?;
    let host = address.host.as_str();
    if !matches!(address.wss_port, 443 | 2245)
        || !host.ends_with(".chat.bilibili.com")
        || host.len() > 253
        || !host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err(invalid());
    }
    let url = format!("wss://{host}:{}/sub", address.wss_port);
    let mut request = url.into_client_request().map_err(|_| invalid())?;
    request.headers_mut().insert(
        header::ORIGIN,
        HeaderValue::from_static("https://live.bilibili.com"),
    );
    request.headers_mut().insert(
        header::USER_AGENT,
        HeaderValue::from_static(crate::client::DEFAULT_USER_AGENT),
    );
    Ok(request)
}

fn auth(session: &RequestSession<'_>, room: RoomId, token: &str) -> BpiResult<Bytes> {
    let account = session.get_account().ok_or_else(BpiError::auth_required)?;
    let uid: Mid = account.dede_user_id.parse()?;
    if token.trim().is_empty() || token.len() > 16 * 1024 {
        return Err(BpiError::unsupported_response("未收到有效的直播入场凭据"));
    }
    let payload = serde_json::json!({
        "uid": uid.get(), "roomid": room.get(), "protover": 3, "type": 2,
        "platform": "web", "buvid": account.buvid3, "key": token,
    });
    packet::encode(7, &serde_json::to_vec(&payload)?)
}

impl<'a> LiveClient<'a> {
    /// 连接真实直播间编号对应的弹幕服务。要求完整登录态，会向平台发送入场认证和心跳。
    /// 连接只接收事件，不会发送弹幕或调用网页观看时长上报接口。
    pub async fn connect_danmaku(&self, room: RoomId) -> BpiResult<LiveSocket<'a>> {
        let session = self.client.session();
        if session.get_account().is_none() {
            return Err(BpiError::auth_required());
        }
        let info = self.danmu_info(room.get(), 0).await?;
        session.ensure_current()?;
        let request = request(&info)?;
        let authentication = auth(&session, room, &info.token)?;
        let config = WebSocketConfig::default()
            .max_frame_size(Some(packet::MAX_MESSAGE))
            .max_message_size(Some(packet::MAX_MESSAGE));
        let (connection, _) = timeout(
            NETWORK_TIMEOUT,
            connect_async_with_config(request, Some(config), true),
        )
        .await
        .map_err(|_| timeout_error())?
        .map_err(network_error)?;
        let peer = timeout(
            NETWORK_TIMEOUT,
            Peer::authenticate(session, connection, authentication),
        )
        .await
        .map_err(|_| timeout_error())??;
        Ok(LiveSocket { peer: Some(peer) })
    }
}

struct Peer<'a, S> {
    session: RequestSession<'a>,
    stream: WebSocketStream<S>,
    queue: VecDeque<LiveEvent>,
    next_heartbeat: Instant,
    deadline: Instant,
}

impl<'a, S: AsyncRead + AsyncWrite + Unpin> Peer<'a, S> {
    async fn authenticate(
        session: RequestSession<'a>,
        mut stream: WebSocketStream<S>,
        authentication: Bytes,
    ) -> BpiResult<Self> {
        session.ensure_current()?;
        stream
            .send(Message::Binary(authentication))
            .await
            .map_err(network_error)?;
        let mut queue = loop {
            session.ensure_current()?;
            match read_frame(&mut stream).await? {
                Frame::Closed => return Err(BpiError::auth("直播认证期间连接已关闭")),
                Frame::Control => continue,
                Frame::Events(events) => break VecDeque::from(events),
            }
        };
        if !matches!(queue.pop_front(), Some(LiveEvent::Authenticated))
            || queue
                .iter()
                .any(|event| matches!(event, LiveEvent::Authenticated))
        {
            return Err(BpiError::auth("直播服务未返回唯一的成功认证回执"));
        }
        session.ensure_current()?;
        let now = Instant::now();
        Ok(Self {
            session,
            stream,
            queue,
            next_heartbeat: now,
            deadline: now + REPLY_TIMEOUT,
        })
    }

    async fn receive(&mut self) -> BpiResult<Option<LiveEvent>> {
        loop {
            self.session.ensure_current()?;
            let now = Instant::now();
            if now >= self.deadline {
                return Err(timeout_error());
            }
            if now >= self.next_heartbeat {
                let packet = packet::encode(2, b"[object Object]")?;
                timeout_at(
                    self.deadline.min(now + NETWORK_TIMEOUT),
                    self.stream.send(Message::Binary(packet)),
                )
                .await
                .map_err(|_| timeout_error())?
                .map_err(network_error)?;
                self.next_heartbeat = now + HEARTBEAT;
                continue;
            }
            if let Some(event) = self.queue.pop_front() {
                return Ok(Some(event));
            }
            let frame = timeout_at(
                self.next_heartbeat.min(self.deadline),
                read_frame(&mut self.stream),
            )
            .await;
            let Ok(frame) = frame else { continue };
            self.session.ensure_current()?;
            match frame? {
                Frame::Closed => return Ok(None),
                Frame::Control => continue,
                Frame::Events(events) => {
                    for event in events {
                        match event {
                            LiveEvent::Authenticated => {
                                return Err(BpiError::auth("收到重复的直播认证回执"));
                            }
                            LiveEvent::Popularity(_) => {
                                self.deadline = Instant::now() + REPLY_TIMEOUT
                            }
                            LiveEvent::Command(_) => {}
                        }
                        self.queue.push_back(event);
                    }
                }
            }
        }
    }
}

enum Frame {
    Closed,
    Control,
    Events(Vec<LiveEvent>),
}

async fn read_frame<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut WebSocketStream<S>,
) -> BpiResult<Frame> {
    match stream.next().await {
        Some(Ok(Message::Binary(data))) => Ok(Frame::Events(decode_live_events(&data)?)),
        Some(Ok(Message::Ping(_))) => {
            // tungstenite 将应答帧加入写队列，显式刷新，避免只读连接延迟发送 Pong。
            stream.flush().await.map_err(network_error)?;
            Ok(Frame::Control)
        }
        Some(Ok(Message::Pong(_))) => Ok(Frame::Control),
        Some(Ok(Message::Close(_))) => match stream.flush().await {
            Ok(()) | Err(Error::ConnectionClosed) => Ok(Frame::Closed),
            Err(e) => Err(network_error(e)),
        },
        None | Some(Err(Error::ConnectionClosed)) => Ok(Frame::Closed),
        Some(Err(e)) => Err(network_error(e)),
        _ => Err(BpiError::unsupported_response("直播事件必须使用二进制帧")),
    }
}

#[cfg(test)]
mod tests;
