use super::*;
use crate::{BpiClient, live::danmaku::LiveDanmuInfoHost};
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;
use tokio::io::{DuplexStream, duplex};
use tokio_tungstenite::tungstenite::protocol::Role;

fn client() -> BpiResult<BpiClient> {
    BpiClient::builder()
        .cookie("DedeUserID=17; SESSDATA=fixture-session; bili_jct=fixture-csrf; buvid3=device")
        .build()
}

fn info(host: &str, port: u32) -> LiveDanmuInfoData {
    LiveDanmuInfoData {
        token: "synthetic-token".to_owned(),
        host_list: vec![LiveDanmuInfoHost {
            host: host.to_owned(),
            wss_port: port,
            ws_port: 2244,
            port: 2243,
        }],
    }
}

// 只为内存模拟提供计时器，不启用 Tokio 网络或文件 I/O 驱动。
fn in_memory<T>(work: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(work)
}

#[test]
fn validates_wss_authority_and_excludes_cookies_and_tokens() -> BpiResult<()> {
    for host in [
        "chat.bilibili.com",
        "room.chat.bilibili.com.example.org",
        "room.chat.bilibili.com@attacker.invalid",
        "room.attacker.chat.bilibili.com/path",
        "x#room.chat.bilibili.com",
        "host:123.chat.bilibili.com",
        "x..chat.bilibili.com",
        "-bad.chat.bilibili.com",
        "localhost",
        "127.0.0.1",
    ] {
        assert!(request(&info(host, 2245)).is_err());
    }
    let valid = "broadcastlv.chat.bilibili.com";
    for port in [0, 80, 2244, u32::MAX] {
        assert!(request(&info(valid, port)).is_err());
    }
    for port in [443, 2245] {
        let req = request(&info(valid, port))?;
        assert_eq!(req.uri().scheme_str(), Some("wss"));
        assert_eq!(req.uri().host(), Some(valid));
        assert_eq!(req.uri().port_u16(), Some(u16::try_from(port).unwrap()));
        assert_eq!(req.uri().path(), "/sub");
        assert!(req.uri().query().is_none());
        assert!(!req.headers().contains_key(header::COOKIE));
    }
    let room = RoomId::new(7)?;
    assert!(auth(&client()?.session(), room, " ").is_err());
    assert!(auth(&BpiClient::new()?.session(), room, "token").is_err());
    Ok(())
}

fn frame(version: u16, op: u32, data: &[u8]) -> Vec<u8> {
    let mut msg = packet::encode(op, data).unwrap().to_vec();
    msg[6..8].copy_from_slice(&version.to_be_bytes());
    msg
}

fn zlib(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn brotli(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = brotli::CompressorWriter::new(&mut out, 4096, 4, 20);
        encoder.write_all(bytes).unwrap();
    }
    out
}

#[test]
fn preserves_command_order_in_concatenated_and_nested_packets() -> BpiResult<()> {
    let chat = frame(
        0,
        5,
        br#"{"cmd":"DANMU_MSG:4:0","info":[[],"hello",[17,"tester"]]}"#,
    );
    let unknown = frame(1, 5, br#"{"cmd":"NEW_CMD","data":{"amount":-1}}"#);
    let nested = frame(2, 5, &zlib(&[chat, unknown].concat()));
    let all = [
        frame(1, 8, br#"{"code":0}"#),
        frame(3, 5, &brotli(&nested)),
        frame(1, 3, &u32::MAX.to_be_bytes()),
    ]
    .concat();
    let events = decode_live_events(&all)?;
    let [
        LiveEvent::Authenticated,
        LiveEvent::Command(chat),
        LiveEvent::Command(unknown),
        LiveEvent::Popularity(n),
    ] = events.as_slice()
    else {
        panic!("嵌套数据包顺序不正确")
    };
    assert_eq!(*n, u32::MAX);
    assert_eq!(chat.name(), "DANMU_MSG");
    assert_eq!(chat.body()["cmd"], "DANMU_MSG:4:0");
    let message = chat.danmaku()?.unwrap();
    assert_eq!(
        (message.text, message.uid, message.username),
        ("hello", 17, "tester")
    );
    assert_eq!(unknown.name(), "NEW_CMD");
    assert_eq!(unknown.body()["data"]["amount"], -1);
    assert!(unknown.danmaku()?.is_none());
    let malformed = decode_live_events(&frame(
        0,
        5,
        br#"{"cmd":"DANMU_MSG","info":[0,"body",[-1,"bad"]]}"#,
    ))?;
    let LiveEvent::Command(bad) = &malformed[0] else {
        panic!("应为弹幕指令")
    };
    assert!(bad.danmaku().is_err());
    Ok(())
}

#[test]
fn rejects_truncated_corrupt_and_unbounded_messages() {
    let event = frame(1, 3, &1u32.to_be_bytes());
    let mut invalid = vec![
        vec![],
        vec![0; 15],
        vec![0; 16],
        vec![0; packet::MAX_MESSAGE + 1],
        event[..event.len() - 1].to_vec(),
        event.repeat(2049),
        frame(1, 3, &[0; 3]),
        frame(0, 5, br#"{"cmd":1}"#),
        frame(0, 8, b"{}"),
        frame(7, 5, b"{}"),
        frame(1, 100, b"{}"),
        frame(2, 5, b"broken"),
        frame(3, 5, b"broken"),
        frame(2, 5, &zlib(&vec![0; 8 * 1024 * 1024 + 1])),
    ];
    for (version, encoder) in [(2, zlib as fn(&[u8]) -> Vec<u8>), (3, brotli)] {
        let stream = encoder(&event);
        invalid.push(frame(version, 5, &stream[..stream.len() - 1]));
        invalid.push(frame(version, 5, &[stream, vec![1]].concat()));
        let nested = (0..4).fold(event.clone(), |child, _| {
            frame(version, 5, &encoder(&child))
        });
        invalid.push(nested);
    }
    for header in [0_u16, 15, 17, u16::MAX] {
        let mut bad = event.clone();
        bad[4..6].copy_from_slice(&header.to_be_bytes());
        invalid.push(bad);
    }
    for (n, bad) in invalid.iter().enumerate() {
        assert!(decode_live_events(bad).is_err(), "非法报文 {n} 未被拒绝");
    }
    let denied = decode_live_events(&frame(1, 8, br#"{"code":-101,"message":"private"}"#))
        .err()
        .unwrap();
    assert_eq!(denied.code(), Some(-101));
    assert!(!format!("{denied:?}").contains("private"));
}

// 内存双工流配对两端的真实 tungstenite 编解码器，不访问 DNS 或网络。
async fn pair() -> (WebSocketStream<DuplexStream>, WebSocketStream<DuplexStream>) {
    let (a, b) = duplex(8192);
    (
        WebSocketStream::from_raw_socket(a, Role::Client, None).await,
        WebSocketStream::from_raw_socket(b, Role::Server, None).await,
    )
}

async fn receive(ws: &mut WebSocketStream<DuplexStream>) -> Message {
    timeout(Duration::from_secs(2), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}

#[test]
fn requires_authentication_before_public_events() -> BpiResult<()> {
    in_memory(async {
        let cli = client()?;
        let accepted = frame(1, 8, br#"{"code":0}"#);
        let rejected = frame(1, 8, br#"{"code":-101}"#);
        let early = frame(1, 3, &17u32.to_be_bytes());
        for reply in [rejected, early, [accepted.clone(), accepted].concat()] {
            let (client, mut server) = pair().await;
            server.send(Message::Binary(reply.into())).await.unwrap();
            let token = auth(&cli.session(), RoomId::new(7)?, "fixture")?;
            let result = Peer::authenticate(cli.session(), client, token).await;
            assert!(result.is_err());
        }
        Ok(())
    })
}

#[test]
fn reacts_to_keepalives_and_never_delivers_after_account_change() -> BpiResult<()> {
    in_memory(async {
        let cli = client()?;
        let (client, mut server) = pair().await;
        let initial = [
            frame(1, 8, br#"{"code":0}"#),
            frame(0, 5, br#"{"cmd":"LIVE"}"#),
        ]
        .concat();
        server.send(Message::Binary(initial.into())).await.unwrap();
        let token = auth(&cli.session(), RoomId::new(7)?, "test-token")?;
        let mut peer = Peer::authenticate(cli.session(), client, token).await?;
        let Message::Binary(authentication) = receive(&mut server).await else {
            panic!("认证应为二进制帧")
        };
        assert_eq!(&authentication[8..12], &7u32.to_be_bytes());
        let body: serde_json::Value = serde_json::from_slice(&authentication[16..])?;
        assert_eq!(
            body,
            serde_json::json!({
                "uid":17, "roomid":7, "key":"test-token", "buvid":"device",
                "type":2,"protover":3,"platform":"web"
            })
        );
        assert!(
            matches!(peer.receive().await?,Some(LiveEvent::Command(cmd)) if cmd.name()=="LIVE")
        );
        let Message::Binary(pulse) = receive(&mut server).await else {
            panic!("心跳应为二进制帧")
        };
        assert_eq!(&pulse[8..12], &2u32.to_be_bytes());
        server
            .send(Message::Ping(Bytes::from_static(b"ping")))
            .await
            .unwrap();
        let next = [
            frame(1, 3, &89u32.to_be_bytes()),
            frame(0, 5, br#"{"cmd":"DANMU_MSG"}"#),
        ]
        .concat();
        server.send(Message::Binary(next.into())).await.unwrap();
        assert!(matches!(
            peer.receive().await?,
            Some(LiveEvent::Popularity(89))
        ));
        assert!(matches!(receive(&mut server).await,Message::Pong(v) if v==b"ping"[..]));
        cli.clear_account();
        assert!(matches!(peer.receive().await, Err(BpiError::Auth { .. })));
        Ok(())
    })
}

#[test]
fn handles_deadline_and_clean_close() -> BpiResult<()> {
    in_memory(async {
        let cli = client()?;
        for expired in [true, false] {
            let (client, mut server) = pair().await;
            server
                .send(Message::Binary(frame(1, 8, br#"{"code":0}"#).into()))
                .await
                .unwrap();
            let token = auth(&cli.session(), RoomId::new(7)?, "fixture")?;
            let mut peer = Peer::authenticate(cli.session(), client, token).await?;
            if expired {
                peer.deadline = Instant::now();
                assert!(matches!(
                    peer.receive().await,
                    Err(BpiError::Network { .. })
                ));
            } else {
                server.close(None).await.unwrap();
                assert!(peer.receive().await?.is_none());
            }
        }
        Ok(())
    })
}
