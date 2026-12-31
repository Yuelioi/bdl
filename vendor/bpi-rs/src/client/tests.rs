use super::*;

#[test]
fn builder_creates_owned_client_without_account_side_effects() -> Result<(), BpiError> {
    let client = BpiClient::builder().build()?;

    assert!(client.get_account().is_none());
    Ok(())
}

#[test]
fn builder_keeps_cookie_state_isolated_between_clients() -> Result<(), BpiError> {
    let first = BpiClient::builder().cookie("SESSDATA=first").build()?;
    let second = BpiClient::builder().cookie("SESSDATA=second").build()?;

    assert_ne!(
        first.cookie_header_for_test(),
        second.cookie_header_for_test()
    );
    Ok(())
}

#[test]
fn client_debug_does_not_expose_cookie_credentials() -> Result<(), BpiError> {
    let client = BpiClient::builder()
        .cookie("DedeUserID=42; SESSDATA=secret-session; bili_jct=secret-csrf; buvid3=secret-buvid")
        .build()?;

    let debug = format!("{client:?}");

    assert!(debug.contains("BpiClient"));
    assert!(debug.contains("has_account: Some(true)"));
    assert!(debug.contains("has_cookie_header: Some(true)"));
    assert!(!debug.contains("secret-session"));
    assert!(!debug.contains("secret-csrf"));
    assert!(!debug.contains("secret-buvid"));
    Ok(())
}

#[test]
fn builder_debug_does_not_expose_cookie_credentials() {
    let builder = BpiClient::builder()
        .cookie("DedeUserID=42; SESSDATA=secret-session; bili_jct=secret-csrf; buvid3=secret-buvid")
        .account(Account::new(
            "42".to_string(),
            "account-session".to_string(),
            "account-csrf".to_string(),
            "account-buvid".to_string(),
        ));

    let debug = format!("{builder:?}");

    assert!(debug.contains("BpiClientBuilder"));
    assert!(debug.contains("has_cookie: true"));
    assert!(debug.contains("has_account: true"));
    assert!(!debug.contains("secret-session"));
    assert!(!debug.contains("secret-csrf"));
    assert!(!debug.contains("secret-buvid"));
    assert!(!debug.contains("account-session"));
    assert!(!debug.contains("account-csrf"));
    assert!(!debug.contains("account-buvid"));
}

#[test]
fn clear_account_removes_login_cookie_state() -> Result<(), BpiError> {
    let client = BpiClient::builder()
        .cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf; buvid3=buvid")
        .build()?;
    assert!(client.has_login_cookies());

    client.clear_account();

    assert!(!client.has_login_cookies());
    assert!(client.cookie_header_for_test().is_none());
    assert!(client.get_account().is_none());
    Ok(())
}

#[test]
fn has_login_cookies_requires_sessdata_cookie() -> Result<(), BpiError> {
    let client = BpiClient::builder().cookie("buvid3=buvid").build()?;

    assert!(!client.has_login_cookies());
    Ok(())
}

#[test]
fn cookie_string_preserves_dede_user_id_ckmd5_cookie() -> Result<(), BpiError> {
    let client = BpiClient::builder()
        .cookie(
            "DedeUserID=42; DedeUserID__ckMd5=ck; SESSDATA=session; bili_jct=csrf; buvid3=buvid",
        )
        .build()?;

    let cookie_header = client
        .cookie_header_for_test()
        .ok_or_else(|| BpiError::unsupported_response("missing cookie header"))?;

    assert!(cookie_header.contains("DedeUserID__ckMd5=ck"));
    Ok(())
}

#[test]
fn builder_rejects_cookie_strings_without_pairs() {
    let result = BpiClient::builder().cookie("not-a-cookie").build();

    assert!(matches!(
        result,
        Err(BpiError::InvalidParameter {
            field: "cookie",
            ..
        })
    ));
}

#[test]
fn builder_rejects_incomplete_structured_account() {
    let result = BpiClient::builder().account(Account::default()).build();

    assert!(matches!(
        result,
        Err(BpiError::InvalidParameter {
            field: "account",
            ..
        })
    ));
}

#[test]
fn set_account_rejects_incomplete_account_without_replacing_existing_state() -> Result<(), BpiError>
{
    let client = BpiClient::builder()
        .cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf; buvid3=buvid")
        .build()?;

    let err = client.set_account(Account::default()).unwrap_err();

    assert!(matches!(
        err,
        BpiError::InvalidParameter {
            field: "account",
            ..
        }
    ));
    assert_eq!(client.csrf()?, "csrf");
    assert!(client.has_login_cookies());
    Ok(())
}

#[test]
fn set_account_from_cookie_str_rejects_incomplete_login_cookie_without_replacing_existing_state()
-> Result<(), BpiError> {
    let client = BpiClient::builder()
        .cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf; buvid3=buvid")
        .build()?;

    let err = client
        .set_account_from_cookie_str("buvid3=guest-buvid")
        .unwrap_err();

    assert!(matches!(
        err,
        BpiError::InvalidParameter {
            field: "account",
            ..
        }
    ));
    assert_eq!(client.csrf()?, "csrf");
    assert!(client.has_login_cookies());
    Ok(())
}

#[test]
fn builder_applies_default_headers_to_requests() -> Result<(), BpiError> {
    let client = BpiClient::builder()
        .user_agent("test-agent")
        .referer("https://example.com/referer")
        .origin("https://example.com")
        .build()?;

    let request = client.get("https://api.bilibili.com/x/test").build()?;

    assert_eq!(request.headers()[USER_AGENT], "test-agent");
    assert_eq!(request.headers()[REFERER], "https://example.com/referer");
    assert_eq!(request.headers()[ORIGIN], "https://example.com");
    Ok(())
}

#[cfg(feature = "danmaku")]
#[test]
fn raw_response_request_keeps_default_headers_and_cookie() -> Result<(), BpiError> {
    let client = BpiClient::builder()
        .user_agent("test-agent")
        .cookie("DedeUserID=42; SESSDATA=session; bili_jct=csrf; buvid3=buvid")
        .build()?;

    let request = client
        .get_without_response_decoding("https://api.bilibili.com/x/v2/dm/history")
        .build()?;

    assert_eq!(request.headers()[USER_AGENT], "test-agent");
    assert!(
        request
            .headers()
            .get(COOKIE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("SESSDATA=session"))
    );
    Ok(())
}

#[test]
fn builder_accepts_explicit_proxy_configuration() -> Result<(), BpiError> {
    let proxy = reqwest::Proxy::http("http://127.0.0.1:8080")?;

    let client = BpiClient::builder().no_proxy(false).proxy(proxy).build()?;

    assert!(client.get_account().is_none());
    Ok(())
}

#[cfg(all(feature = "danmaku", feature = "creativecenter"))]
#[test]
fn explicit_proxy_covers_http_raw_and_storage_without_leaking_business_headers() -> BpiResult<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    // 代理和目标共用一个临时环回端口，不需要平台、DNS 或真实账号。
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let proxy = format!("http://{}", listener.local_addr().unwrap());
            let url = format!("{proxy}/check");
            let builder = BpiClient::builder()
                .cookie("SESSDATA=synthetic")
                .user_agent("business-test")
                .proxy(reqwest::Proxy::all(&proxy)?);
            assert!(!format!("{builder:?}").contains(&proxy));
            let api = builder.build()?;
            let storage = api.storage_client_builder().build()?;
            for (request, business) in [
                (api.get(&url), true),
                (api.get_without_response_decoding(&url), true),
                (storage.get(&url), false),
            ] {
                let serve = async {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut reader = BufReader::new(&mut socket);
                    let mut headers = String::new();
                    while !headers.ends_with("\r\n\r\n") {
                        assert!(reader.read_line(&mut headers).await.unwrap() > 0);
                        assert!(headers.len() < 8192);
                    }
                    // 同一个监听端口也能接直连。只有通过代理才使用绝对 URI。
                    assert!(headers.starts_with(&format!("GET {url} HTTP/1.1\r\n")));
                    assert!(!headers.to_ascii_lowercase().contains("cookie:"));
                    assert_eq!(headers.contains("business-test"), business);
                    assert_eq!(headers.to_ascii_lowercase().contains("referer:"), business);
                    assert_eq!(headers.to_ascii_lowercase().contains("origin:"), business);
                    socket
                        .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                        .await
                        .unwrap();
                };
                let (_, result) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
                    tokio::join!(serve, request.send())
                })
                .await
                .unwrap();
                assert_eq!(result?.status(), 204);
            }
            Ok(())
        })
}

#[test]
fn builder_keeps_wbi_key_cache_isolated_between_clients() -> Result<(), BpiError> {
    let first = BpiClient::new()?;
    let second = BpiClient::new()?;

    first.insert_wbi_keys_for_test(
        "2026-07-02T10",
        crate::sign::wbi::WbiKeys::new("abcdefghijklmnopqrstuvwxyz123456", "sub-key-a")?,
    )?;
    second.insert_wbi_keys_for_test(
        "2026-07-02T10",
        crate::sign::wbi::WbiKeys::new("ABCDEFGHIJKLMNOPQRSTUVWXYZ654321", "sub-key-b")?,
    )?;

    assert_ne!(
        first.wbi_keys_for_test("2026-07-02T10")?,
        second.wbi_keys_for_test("2026-07-02T10")?
    );
    Ok(())
}

#[cfg(feature = "web_widget")]
#[test]
fn web_widget_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _web_widget = client.web_widget();

    Ok(())
}

#[cfg(feature = "activity")]
#[test]
fn activity_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _activity = client.activity();

    Ok(())
}

#[cfg(feature = "audio")]
#[test]
fn audio_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _audio = client.audio();

    Ok(())
}

#[cfg(feature = "article")]
#[test]
fn article_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _article = client.article();

    Ok(())
}

#[cfg(feature = "bangumi")]
#[test]
fn bangumi_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _bangumi = client.bangumi();

    Ok(())
}

#[cfg(feature = "cheese")]
#[test]
fn cheese_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _cheese = client.cheese();

    Ok(())
}

#[cfg(feature = "wallet")]
#[test]
fn wallet_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _wallet = client.wallet();

    Ok(())
}

#[cfg(feature = "opus")]
#[test]
fn opus_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _opus = client.opus();

    Ok(())
}

#[cfg(feature = "misc")]
#[test]
fn misc_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _misc = client.misc();

    Ok(())
}

#[cfg(feature = "message")]
#[test]
fn message_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _message = client.message();

    Ok(())
}

#[cfg(feature = "vip")]
#[test]
fn vip_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _vip = client.vip();

    Ok(())
}

#[cfg(feature = "comment")]
#[test]
fn comment_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _comment = client.comment();

    Ok(())
}

#[cfg(feature = "creativecenter")]
#[test]
fn creativecenter_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _creativecenter = client.creativecenter();

    Ok(())
}

#[cfg(feature = "electric")]
#[test]
fn electric_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _electric = client.electric();

    Ok(())
}

#[cfg(feature = "fav")]
#[test]
fn fav_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _fav = client.fav();

    Ok(())
}

#[cfg(feature = "historytoview")]
#[test]
fn historytoview_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _historytoview = client.historytoview();

    Ok(())
}

#[cfg(feature = "manga")]
#[test]
fn manga_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _manga = client.manga();

    Ok(())
}

#[cfg(feature = "note")]
#[test]
fn note_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _note = client.note();

    Ok(())
}

#[cfg(feature = "dynamic")]
#[test]
fn dynamic_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _dynamic = client.dynamic();

    Ok(())
}

#[cfg(feature = "danmaku")]
#[test]
fn danmaku_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _danmaku = client.danmaku();

    Ok(())
}

#[cfg(feature = "search")]
#[test]
fn search_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _search = client.search();

    Ok(())
}

#[cfg(feature = "user")]
#[test]
fn user_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _user = client.user();

    Ok(())
}

#[cfg(feature = "video_ranking")]
#[test]
fn video_ranking_domain_client_can_be_created() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    let _video_ranking = client.video_ranking();

    Ok(())
}

#[cfg(all(feature = "article", feature = "video", feature = "fav"))]
#[test]
fn module_clients_expose_write_capability_futures() -> Result<(), BpiError> {
    let client = BpiClient::new()?;

    std::mem::drop(
        client
            .article()
            .like(crate::article::ArticleLikeParams::new(1, true)?),
    );
    std::mem::drop(
        client
            .video()
            .like(crate::video::VideoLikeParams::from_aid(1, 1)?),
    );
    std::mem::drop(
        client
            .fav()
            .add_folder(crate::fav::FavFolderAddParams::new("title")?.privacy(1)?),
    );

    Ok(())
}
