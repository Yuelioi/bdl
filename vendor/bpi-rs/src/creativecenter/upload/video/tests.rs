use super::*;
use crate::BpiClient;
use bytes::Bytes;
use reqwest::{Method, RequestBuilder, header::COOKIE};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

async fn upload_stream(
    session: &RequestSession<'_>,
    profile: Profile,
    file: impl AsyncRead + Unpin,
    name: &str,
    total: u64,
    progress: impl FnMut(UploadProgress),
    send: impl AsyncFn(RequestBuilder) -> BpiResult<Bytes>,
) -> BpiResult<UploadedMaterial> {
    UploadPlan {
        profile,
        name,
        total,
        options: VideoUploadOptions::default(),
    }
    .upload(session, file, progress, send)
    .await
}

fn preupload() -> Bytes {
    Bytes::from(
        json!({
            "chunk_size": 4, "biz_id": 7, "auth":"test-only-ticket",
            "endpoint":"//upos-test.bilivideo.com", "upos_uri":"upos://bucket/video-key.mp4"
        })
        .to_string(),
    )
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
fn uploads_only_acknowledged_ranges_then_merges_in_order() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::builder()
            .cookie("SESSDATA=fixture; bili_jct=test; DedeUserID=7; buvid3=fixture")
            .build()?;
        let file = b"abcdefghij";
        let mut progress = vec![];
        let sequence = Cell::new(0usize);
        let sender = async |builder: RequestBuilder| -> BpiResult<Bytes> {
            let request = builder.build()?;
            let query: HashMap<_, _> = request.url().query_pairs().collect();
            sequence.set(sequence.get() + 1);
            if sequence.get() == 1 {
                assert_eq!(request.method(), Method::GET);
                assert_eq!(request.url().path(), "/preupload");
                assert!(request.headers().contains_key(COOKIE));
                assert_eq!(query["name"], "测试.mp4");
                assert_eq!(query["size"], "10");
                assert_eq!(query["profile"], "ugcupos/bup");
                return Ok(preupload());
            }
            assert!(!request.headers().contains_key(COOKIE));
            assert!(request.headers()["X-Upos-Auth"].is_sensitive());
            assert_eq!(request.url().scheme(), "https");
            assert_eq!(request.url().path(), "/bucket/video-key.mp4");
            if sequence.get() == 2 {
                assert_eq!(request.method(), Method::POST);
                assert!(query.contains_key("uploads"));
                return Ok(Bytes::from_static(br#"{"upload_id":"session"}"#));
            }
            assert_eq!(query["uploadId"], "session");
            let body = request.body().unwrap().as_bytes().unwrap();
            match sequence.get() {
                3..=5 => {
                    let i = sequence.get() - 3;
                    assert_eq!(request.method(), Method::PUT);
                    assert_eq!(query["chunks"], "3");
                    assert_eq!(query["chunk"], i.to_string());
                    assert_eq!(query["partNumber"], (i + 1).to_string());
                    assert_eq!(query["start"], (i * 4).to_string());
                    assert_eq!(query["end"], ((i + 1) * 4).min(file.len()).to_string());
                    assert_eq!(query["size"], body.len().to_string());
                    assert_eq!(body, &file[i * 4..((i + 1) * 4).min(file.len())]);
                    Ok(Bytes::new())
                }
                6 => {
                    assert_eq!(request.method(), Method::POST);
                    assert_eq!(query["biz_id"], "7");
                    let parts: Value = serde_json::from_slice(body)?;
                    assert_eq!(
                        parts,
                        json!({"parts":[{"partNumber":1,"eTag":"etag"},{"partNumber":2,"eTag":"etag"},{"partNumber":3,"eTag":"etag"}]})
                    );
                    Ok(Bytes::from_static(br#"{"OK":1}"#))
                }
                _ => panic!("不应有额外请求"),
            }
        };
        let video = upload_stream(
            &client.session(),
            Profile::Video,
            &file[..],
            "测试.mp4",
            10,
            |p| progress.push((p.uploaded, p.total)),
            sender,
        )
        .await?
        .into_video()?;
        assert_eq!(video.filename(), "video-key");
        assert_eq!(video.cid().get(), 7);
        assert_eq!(sequence.get(), 6);
        assert_eq!(progress, [(4, 10), (8, 10), (10, 10)]);
        Ok(())
    })
}

#[test]
fn stops_before_merge_on_failed_part_or_changed_length() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        for (source, calls, confirmed) in [
            (&b"abcdefgh"[..], 4, 4),
            (&b"abc"[..], 2, 0),
            (&b"abcde"[..], 3, 4),
        ] {
            let n = Cell::new(0usize);
            let mut uploaded = 0;
            let sender = async |_: RequestBuilder| -> BpiResult<Bytes> {
                n.set(n.get() + 1);
                match n.get() {
                    1 => Ok(preupload()),
                    2 => Ok(Bytes::from_static(br#"{"upload_id":"session"}"#)),
                    3 => Ok(Bytes::new()),
                    4 => Err(BpiError::http(503)),
                    _ => panic!("失败后不得重发或合并"),
                }
            };
            let result = upload_stream(
                &client.session(),
                Profile::Video,
                source,
                "a.mp4",
                if source.len() == 8 { 8 } else { 4 },
                |p| uploaded = p.uploaded,
                sender,
            )
            .await;
            assert!(result.is_err());
            assert_eq!((n.get(), uploaded), (calls, confirmed));
        }
        Ok(())
    })
}

#[test]
fn rejects_untrusted_targets_before_sending_auth() -> BpiResult<()> {
    for host in [
        "//attacker.invalid",
        "//upos-b.bilivideo.com@attacker.invalid",
        "//upos-test.bilivideo.com/redirect",
        "//upos-eb.bilivideo.com.evil.test",
    ] {
        let mut bucket: Bucket = wire::decode(&preupload())?;
        bucket.endpoint = host.to_owned();
        assert!(Target::from_bucket(&bucket, Profile::Video).is_err());
    }
    for size in [0, MAX_CHUNK + 1] {
        let mut bucket: Bucket = wire::decode(&preupload())?;
        bucket.chunk_size = size;
        assert!(Target::from_bucket(&bucket, Profile::Video).is_err());
    }
    let mut bucket: Bucket = wire::decode(&preupload())?;
    bucket.biz_id = 0;
    assert!(Target::from_bucket(&bucket, Profile::Video).is_err());
    Ok(())
}

#[test]
fn merge_requires_positive_confirmation() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        let responses = RefCell::new(
            [
                preupload(),
                Bytes::from_static(br#"{"upload_id":"session"}"#),
                Bytes::new(),
                Bytes::from_static(br#"{"OK":0}"#),
            ]
            .into_iter(),
        );
        let failed = upload_stream(
            &client.session(),
            Profile::Video,
            &b"abcd"[..],
            "a.mp4",
            4,
            |_| {},
            async |_: RequestBuilder| Ok(responses.borrow_mut().next().unwrap()),
        )
        .await;
        assert!(matches!(failed, Err(BpiError::UnsupportedResponse { .. })));
        assert!(responses.borrow_mut().next().is_none());
        Ok(())
    })
}

#[test]
fn rejected_chunk_never_advances_progress_or_merges() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        for rejected in [
            r#"{"code":-101}"#,
            r#"{"OK":0}"#,
            r#"{"code":0}"#,
            "<html>blocked</html>",
            "MULTIPART_PUT_FAILED",
        ] {
            let n = Cell::new(0usize);
            let failed = upload_stream(
                &client.session(),
                Profile::Video,
                &b"abcd"[..],
                "a.mp4",
                4,
                |_| panic!("失败分片不能报告进度"),
                async |req: RequestBuilder| {
                    n.set(n.get() + 1);
                    match n.get() {
                        1 => Ok(preupload()),
                        2 => Ok(Bytes::from_static(br#"{"upload_id":"session"}"#)),
                        3 => {
                            assert_eq!(
                                req.build()?.headers()[reqwest::header::CONTENT_TYPE],
                                "application/octet-stream"
                            );
                            Ok(Bytes::from(rejected))
                        }
                        _ => panic!("分片失败后不应合并或重试"),
                    }
                },
            )
            .await;
            assert!(failed.is_err());
            assert_eq!(n.get(), 3);
            if rejected.contains("-101") {
                assert_eq!(failed.err().unwrap().code(), Some(-101));
            }
        }
        check_part(&Bytes::from_static(b"MULTIPART_PUT_SUCCESS\r\n"))?;
        assert!(
            wire::check_upload(&Bytes::from_static(br#"{"OK":0,"upload_id":"ignored"}"#)).is_err()
        );
        Ok(())
    })
}

#[test]
fn cover_audio_uses_dedicated_profile_and_returns_uri_only_after_merge() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::builder()
            .cookie("SESSDATA=fixture; bili_jct=test; DedeUserID=7; buvid3=fixture")
            .build()?;
        for (name, length) in [("movie.mp4", 4), ("big.m4a", 50 * 1024 * 1024 + 1)] {
            let result = upload_stream(
                &client.session(),
                Profile::CoverAudio,
                &b"abcd"[..],
                name,
                length,
                |_| {},
                async |_: RequestBuilder| -> BpiResult<Bytes> {
                    panic!("音频无效时不应申请预上传")
                },
            )
            .await;
            assert!(result.is_err());
        }
        let count = Cell::new(0usize);
        let sender = async |builder: RequestBuilder| -> BpiResult<Bytes> {
            let req = builder.build()?;
            let q: HashMap<_, _> = req.url().query_pairs().collect();
            count.set(count.get() + 1);
            if count.get() == 1 {
                assert!(req.headers().contains_key(COOKIE));
                assert_eq!(q["profile"], "aicovers/bup");
                assert_eq!(q["name"], "voice.m4a");
                assert_eq!(q["webVersion"], "2.14.0");
                let mut bucket: Value = serde_json::from_slice(&preupload())?;
                bucket["upos_uri"] = json!("upos://bucket/clip.m4a");
                bucket["biz_id"] = json!(0);
                return Ok(Bytes::from(bucket.to_string()));
            }
            assert!(!req.headers().contains_key(COOKIE));
            assert_eq!(req.url().path(), "/bucket/clip.m4a");
            match count.get() {
                2 => Ok(Bytes::from_static(br#"{"upload_id":"voice-session"}"#)),
                3 => Ok(Bytes::new()),
                4 => {
                    assert_eq!(q["profile"], "aicovers/bup");
                    assert_eq!(q["biz_id"], "0");
                    assert_eq!(q["uploadId"], "voice-session");
                    Ok(Bytes::from_static(br#"{"OK":1}"#))
                }
                _ => panic!("不应继续创建任务或上传"),
            }
        };
        let result = upload_stream(
            &client.session(),
            Profile::CoverAudio,
            &b"abcd"[..],
            "voice.m4a",
            4,
            |_| {},
            sender,
        )
        .await?;
        assert_eq!(result.upos_uri, "upos://bucket/clip.m4a");
        assert_eq!(count.get(), 4);
        Ok(())
    })
}

fn signed_in() -> BpiResult<BpiClient> {
    BpiClient::builder()
        .cookie("SESSDATA=fixture; bili_jct=test; DedeUserID=7; buvid3=fixture")
        .build()
}

fn plan() -> UploadPlan<'static> {
    UploadPlan {
        profile: Profile::Video,
        name: "demo.mp4",
        total: 10,
        options: VideoUploadOptions::default(),
    }
}

#[test]
fn validates_cdn_selection_and_parallelism_before_upload() -> BpiResult<()> {
    for invalid in [0, 9, u8::MAX] {
        assert!(
            VideoUploadOptions::default()
                .with_parallelism(invalid)
                .is_err()
        );
    }
    let probes = |query: &str| {
        Bytes::from(
            json!({"OK":1,"lines":[
                {"os":"other","query":"irrelevant"},
                {"os":"upos","query":query,"probe_url":"//untrusted.invalid/OK"}
            ]})
            .to_string(),
        )
    };
    for invalid in [
        "upcdn=ws&zone=cs",
        "upcdn=ws&zone=cs&probe_version=1&profile=untrusted",
        "upcdn=ws&zone=cs&probe_version=1&upcdn=other",
        "upcdn=bad%26key&zone=cs&probe_version=1",
    ] {
        assert!(line::parse_lines(&probes(invalid)).is_err());
    }
    let lines = line::parse_lines(&probes("zone=cs&probe_version=20250923&upcdn=bda2"))?;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].cdn(), "bda2");
    assert_eq!(lines[0].zone(), "cs");
    let mut upload = plan();
    upload.options = VideoUploadOptions::default()
        .with_line(lines[0].clone())
        .with_parallelism(8)?;
    let req = upload.preupload(&signed_in()?.session())?.build()?;
    assert_eq!(req.url().host_str(), Some("member.bilibili.com"));
    let query: HashMap<_, _> = req.url().query_pairs().collect();
    assert_eq!(query["upcdn"], "bda2");
    assert_eq!(query["zone"], "cs");
    assert_eq!(query["probe_version"], "20250923");
    assert_eq!(query["profile"], "ugcupos/bup");
    Ok(())
}

fn source() -> std::io::Cursor<&'static [u8]> {
    std::io::Cursor::new(b"abcdefghij")
}

#[test]
fn parallel_upload_resumes_holes_and_orders_final_parts() -> BpiResult<()> {
    in_memory(async {
        let client = signed_in()?;
        let mut upload = plan();
        upload.options = VideoUploadOptions::default().with_parallelism(2)?;
        let mut previous = None;
        let mut progress = Vec::new();
        let first = tokio::sync::Notify::new();
        let sent = RefCell::new(Vec::new());
        // 让第二片先确认，再让第一片失败。并发未生效时会触发超时。
        let interrupted = tokio::time::timeout(
            Duration::from_secs(3),
            upload.resume(
                &client.session(),
                source(),
                None,
                |p, state| {
                    previous = Some(state.clone());
                    progress.push(p.uploaded);
                    Ok(())
                },
                async |b: RequestBuilder| -> BpiResult<Bytes> {
                    let req = b.build()?;
                    let q: HashMap<_, _> = req.url().query_pairs().collect();
                    if req.method() == Method::GET {
                        return Ok(preupload());
                    }
                    if q.contains_key("uploads") {
                        return Ok(Bytes::from_static(br#"{"upload_id":"from-first-call"}"#));
                    }
                    assert_eq!(req.method(), Method::PUT);
                    let n = &q["chunk"];
                    sent.borrow_mut().push(n.to_string());
                    match n.as_ref() {
                        "0" => {
                            first.notified().await;
                            Err(BpiError::http(503))
                        }
                        "1" => {
                            first.notify_one();
                            Ok(Bytes::from_static(b"MULTIPART_PUT_SUCCESS"))
                        }
                        _ => panic!("等待首片确认期间超出并发窗口"),
                    }
                },
            ),
        )
        .await
        .expect("并发窗口未生效");
        assert_eq!(interrupted.err().unwrap().http_status(), Some(503));
        assert_eq!(sent.into_inner(), ["0", "1"]);
        assert_eq!(progress, [0, 4]);
        let previous = previous.unwrap();
        for secret in [
            "from-first-call",
            "test-only-ticket",
            "fixture",
            "video-key",
        ] {
            assert!(
                !previous
                    .as_bytes()
                    .windows(secret.len())
                    .any(|w| w == secret.as_bytes())
            );
        }

        let saved = UploadCheckpoint::from_bytes(previous.as_bytes())?;
        let resent = RefCell::new(Vec::new());
        upload.options = VideoUploadOptions::default();
        let mut checkpoints = Vec::new();
        let done = upload
            .resume(
                &client.session(),
                source(),
                Some(&saved),
                |p, state| {
                    checkpoints.push((p.uploaded, state.clone()));
                    Ok(())
                },
                async |b: RequestBuilder| -> BpiResult<Bytes> {
                    let req = b.build()?;
                    assert!(!req.headers().contains_key(COOKIE));
                    assert!(req.headers()["X-Upos-Auth"].is_sensitive());
                    let q: HashMap<_, _> = req.url().query_pairs().collect();
                    assert_eq!(q["uploadId"], "from-first-call");
                    let bytes = req.body().unwrap().as_bytes().unwrap();
                    if req.method() == Method::PUT {
                        resent.borrow_mut().push(q["chunk"].to_string());
                        assert_eq!(
                            bytes,
                            if q["chunk"] == "0" {
                                &b"abcd"[..]
                            } else {
                                &b"ij"[..]
                            }
                        );
                        Ok(Bytes::new())
                    } else {
                        assert_eq!(req.method(), Method::POST);
                        let payload: Value = serde_json::from_slice(bytes)?;
                        let parts = payload["parts"].as_array().unwrap();
                        assert_eq!(
                            parts
                                .iter()
                                .map(|p| p["partNumber"].as_u64().unwrap())
                                .collect::<Vec<_>>(),
                            [1, 2, 3]
                        );
                        Ok(Bytes::from_static(br#"{"OK":1}"#))
                    }
                },
            )
            .await?;
        assert_eq!(done.cid().get(), 7);
        assert_eq!(resent.into_inner(), ["0", "2"]);
        assert_eq!(
            checkpoints.iter().map(|e| e.0).collect::<Vec<_>>(),
            [4, 8, 10]
        );
        // 即便调用方没能读取合并回执，最终保存的断点也不能再次发送合并。
        assert_rejected(&client, &upload, source(), &checkpoints.last().unwrap().1).await;
        Ok(())
    })
}

async fn assert_rejected(
    client: &BpiClient,
    upload: &UploadPlan<'_>,
    file: std::io::Cursor<&[u8]>,
    previous: &UploadCheckpoint,
) {
    let failed = upload
        .resume(
            &client.session(),
            file,
            Some(previous),
            |_, _| panic!("拒绝时不要覆盖已有断点"),
            async |_: RequestBuilder| -> BpiResult<Bytes> {
                panic!("断点无效时不得发送请求")
            },
        )
        .await;
    assert!(failed.is_err());
}

#[test]
fn resume_is_bound_to_the_account_session_file_and_line() -> BpiResult<()> {
    in_memory(async {
        let client = signed_in()?;
        let mut upload = plan();
        let mut saved = None;
        let err = upload
            .resume(
                &client.session(),
                source(),
                None,
                |_, state| {
                    saved = Some(state.clone());
                    Err(BpiError::parse("模拟断点写入失败"))
                },
                async |b: RequestBuilder| -> BpiResult<Bytes> {
                    let req = b.build()?;
                    match *req.method() {
                        Method::GET => Ok(preupload()),
                        Method::POST => Ok(Bytes::from_static(br#"{"upload_id":"test-upload"}"#)),
                        _ => panic!("断点保存失败后不得继续上传"),
                    }
                },
            )
            .await;
        assert!(err.is_err());
        let saved = saved.unwrap();
        assert_rejected(
            &client,
            &upload,
            std::io::Cursor::new(b"abcdefghik"),
            &saved,
        )
        .await;
        let mut tampered = saved.as_bytes().to_vec();
        tampered[0] ^= 1;
        assert_rejected(
            &client,
            &upload,
            source(),
            &UploadCheckpoint::from_bytes(&tampered)?,
        )
        .await;
        assert!(UploadCheckpoint::from_bytes(&[0; 5]).is_err());
        upload.name = "changed.mp4";
        assert_rejected(&client, &upload, source(), &saved).await;
        upload.name = "demo.mp4";
        let lines = line::parse_lines(&Bytes::from_static(
            br#"{"OK":1,"lines":[{"os":"upos","query":"upcdn=bda2&zone=cs&probe_version=1"}]}"#,
        ))?;
        upload.options = VideoUploadOptions::default().with_line(lines[0].clone());
        assert_rejected(&client, &upload, source(), &saved).await;
        upload.options = VideoUploadOptions::default();
        for cookie in [
            "SESSDATA=fixture; bili_jct=test; DedeUserID=8; buvid3=fixture",
            "SESSDATA=new; bili_jct=test; DedeUserID=7; buvid3=fixture",
        ] {
            client.set_account_from_cookie_str(cookie)?;
            assert_rejected(&client, &upload, source(), &saved).await;
        }
        Ok(())
    })
}

#[test]
fn account_switch_cancels_remaining_requests() -> BpiResult<()> {
    in_memory(async {
        let client = signed_in()?;
        let seen = Cell::new(0);
        let result = plan()
            .upload(
                &client.session(),
                source(),
                |_| client.clear_account(),
                async |b: RequestBuilder| -> BpiResult<Bytes> {
                    let req = b.build()?;
                    seen.set(seen.get() + 1);
                    match seen.get() {
                        1 => Ok(preupload()),
                        2 => Ok(Bytes::from_static(br#"{"upload_id":"test-upload"}"#)),
                        3 => {
                            assert_eq!(*req.method(), Method::PUT);
                            Ok(Bytes::new())
                        }
                        _ => panic!("切换账号后不能继续发送分片"),
                    }
                },
            )
            .await;
        assert!(result.is_err());
        assert_eq!(seen.get(), 3);
        Ok(())
    })
}

#[test]
fn song_upload_uses_music_profile_and_only_returns_a_nonzero_business_id() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::builder()
            .cookie("SESSDATA=fixture; bili_jct=test; DedeUserID=7; buvid3=fixture")
            .build()?;
        let step = Cell::new(0);
        let send = async |builder: RequestBuilder| -> BpiResult<Bytes> {
            let req = builder.build()?;
            let query: HashMap<_, _> = req.url().query_pairs().collect();
            step.set(step.get() + 1);
            if step.get() == 1 {
                assert_eq!(req.url().path(), "/preupload");
                assert_eq!(query["profile"], "uga/bup");
                assert_eq!(query["name"], "audio.flac");
                assert!(req.headers().contains_key(COOKIE));
                return Ok(preupload());
            }
            assert!(!req.headers().contains_key(COOKIE));
            assert!(req.headers()["X-Upos-Auth"].is_sensitive());
            match step.get() {
                2 => {
                    assert_eq!(query["profile"], "uga/bup");
                    assert_eq!(query["filesize"], "4");
                    assert_eq!(query["partsize"], "4");
                    assert_eq!(query["biz_id"], "7");
                    Ok(Bytes::from_static(br#"{"OK":1,"upload_id":"fixture"}"#))
                }
                3 => {
                    assert_eq!(req.method(), Method::PUT);
                    assert_eq!(req.body().unwrap().as_bytes().unwrap(), b"fLaC");
                    Ok(Bytes::new())
                }
                4 => {
                    assert_eq!(req.method(), Method::POST);
                    assert_eq!(query["profile"], "uga/bup");
                    assert_eq!(query["biz_id"], "7");
                    Ok(Bytes::from_static(br#"{"OK":1}"#))
                }
                _ => panic!("unexpected request"),
            }
        };
        let result = upload_stream(
            &client.session(),
            Profile::Song,
            b"fLaC".as_slice(),
            "audio.flac",
            4,
            |_| {},
            send,
        )
        .await?;
        assert_eq!(step.get(), 4);
        assert_eq!(result.biz_id, 7);
        let mut invalid: Bucket = serde_json::from_slice(&preupload())?;
        invalid.biz_id = 0;
        assert!(Target::from_bucket(&invalid, Profile::Song).is_err());
        Ok(())
    })
}
