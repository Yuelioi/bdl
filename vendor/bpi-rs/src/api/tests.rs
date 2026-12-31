use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn client() -> BpiClient {
    BpiClient::builder()
        .cookie("SESSDATA=mock; bili_jct=fake-csrf; DedeUserID=42; buvid3=fake")
        .build()
        .unwrap()
}

#[test]
fn all_routes_have_independent_wire_encodings() -> BpiResult<()> {
    let client = client();
    let mut names = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut origins = BTreeSet::new();
    for &e in ALL {
        assert!(names.insert(e.name()), "{}", e.name());
        assert!(
            keys.insert(format!("{} {}", e.method(), e.url())),
            "{}",
            e.name()
        );
        assert_eq!(Endpoint::find(&e.name().to_lowercase()), Some(e));
        for &origin in e.reference_names() {
            assert!(origins.insert(origin));
            assert_eq!(Endpoint::from_reference(origin), Some(e));
        }
        let (qs, ds) = e.fields();
        let mut fields = Map::new();
        for key in qs.split(',').chain(ds.split(',')).filter(|k| !k.is_empty()) {
            if e.encoding == Encoding::Multipart && Some(key) == ds.rsplit(',').next() {
                continue;
            }
            assert!(
                fields.insert(key.to_string(), json!(1)).is_none(),
                "重复字段 {} {}",
                e.name(),
                key
            );
        }
        let mut call = client.api(e).params(&fields)?;
        for k in fields.keys() {
            assert_eq!(call.query.contains_key(k), qs.split(',').any(|v| v == k));
            assert_eq!(call.body.contains_key(k), ds.split(',').any(|v| v == k));
        }
        call.guard(e.risk())?;
        if e.signing == Signing::App {
            call = call.query(&json!({"appkey":"fixture","sign":"mock"}))?;
        }
        if e.encoding == Encoding::Path {
            call = call.query(&json!({"correspondPath":"feed"}))?;
        }
        if e.encoding == Encoding::Multipart {
            call = call.file(Part::bytes(vec![1u8, 2, 3]))?;
        }
        if !matches!(e.encoding, Encoding::Query | Encoding::Path) {
            call = call.body(&json!({"probe_key":123}))?;
        }
        let url = call.prepare()?;
        // 签名由 sign::wbi 的确定性测试覆盖。此处不访问导航接口。
        let request = call.encode(url)?.build()?;
        let url = request.url();
        assert_eq!(url.scheme(), "https");
        assert_eq!(request.method().as_str(), e.method());
        assert_eq!(url.host_str(), Url::parse(e.url()).unwrap().host_str());
        assert!(!url.path().contains("correspondPath"));
        let external = !url.host_str().unwrap().ends_with(".bilibili.com");
        if external {
            assert!(!request.headers().contains_key("cookie"));
            assert!(!url.as_str().contains("fake-csrf"));
        }
        if e == video::CID_INFO {
            assert!(!request.headers().contains_key("origin"));
            assert!(!request.headers().contains_key("referer"));
            assert_eq!(url.query(), Some("cid=1"));
        }
        if e.csrf == Csrf::Query {
            assert!(
                url.query_pairs()
                    .any(|(k, v)| k == "csrf" && v == "fake-csrf"),
                "{}",
                e.name()
            )
        }
        match e.encoding {
            Encoding::Json => {
                let body: Value =
                    serde_json::from_slice(request.body().unwrap().as_bytes().unwrap())?;
                assert_eq!(body["probe_key"], 123);
                if e.csrf == Csrf::Body {
                    assert_eq!(body["csrf"], "fake-csrf");
                }
            }
            Encoding::Multipart => assert!(
                request.headers()["content-type"]
                    .to_str()
                    .unwrap()
                    .starts_with("multipart/form-data; boundary=")
            ),
            Encoding::Form => {
                let body =
                    std::str::from_utf8(request.body().unwrap().as_bytes().unwrap()).unwrap();
                assert!(body.contains("probe_key=123"));
                if e.csrf == Csrf::Body {
                    assert!(body.contains("csrf=fake-csrf"));
                }
            }
            Encoding::Query | Encoding::Path => assert!(request.body().is_none()),
        }
    }
    // 从 17.4.2 发布包的 43 份定义独立提取，按 HTTP 方法、空格、完整 URL 排序后用 LF 连接。
    assert_eq!(origins.len(), 468);
    let joined = keys.into_iter().collect::<Vec<_>>().join("\n");
    assert_eq!(
        hex::encode(Sha256::digest(joined)),
        "8b056ff336b79767f91573fe6fa809cfaaa4444bbbbb3a811e64c130936c73ef"
    );
    Ok(())
}
#[test]
fn explicit_risk_and_identity_are_required_before_transport() -> BpiResult<()> {
    let c = client();
    let anon = BpiClient::new()?;
    for &ep in ALL {
        if ep.requires_login() {
            assert!(anon.api(ep).guard(ep.risk()).is_err());
        }
        if !ep.is_read() {
            assert!(c.api(ep).guard(Risk::Public).is_err());
            assert!(c.api(ep).guard(Risk::Private).is_err());
        }
    }
    assert_eq!(video::DANMAKU_RECALL.risk(), Risk::Action);
    assert_eq!(live::HEARTBEAT_WEB.risk(), Risk::Action);
    assert_eq!(show::ORDER.risk(), Risk::Spending);
    assert!(!black_room::JURY_NEXT_CASE.is_read());
    let old = c.api(vote::CREATE);
    c.clear_account();
    assert!(old.guard(Risk::Action).is_err());
    Ok(())
}
#[test]
fn query_overrides_seed_without_duplicating_and_files_are_explicit() -> BpiResult<()> {
    let c = client();
    let mut call = c
        .api(search::APP_HOT_SEARCH_KEYWORDS)
        .query(&[("limit", 5)])?;
    let url = call.prepare()?;
    let r = call.encode(url)?.build()?;
    assert_eq!(r.url().query(), Some("limit=5"));
    assert!(
        c.api(game::INFO)
            .params(&json!({"game_bsae_id":1}))
            .is_err()
    );
    assert!(
        c.api(note::UPLOAD_IMG)
            .params(&json!({"file":"text"}))
            .is_err()
    );
    let anon = BpiClient::new()?;
    let mut public = anon
        .api(garb::COMMON_LIST)
        .query(&json!({"csrf":"not-the-session"}))?;
    public.prepare()?;
    assert!(!public.query.contains_key("csrf"));
    assert!(c.api(game::INFO).body(&json!({"id":1})).is_err());
    assert!(c.api(game::INFO).query(&json!({"id":[1]})).is_err());
    assert!(c.api(app::SPLASH_BRAND).prepare().is_err());
    let mut upload = c.api(note::UPLOAD_IMG);
    let url = upload.prepare()?;
    assert!(upload.encode(url).is_err());
    Ok(())
}

#[test]
fn typed_models_preserve_numeric_and_optional_semantics() -> BpiResult<()> {
    use typed::{game, rank, user};
    let game = game::INFO.decode(
        br#"{"code":0,"data":{
        "game_base_id":18446744073709551615,"game_name_v2":"demo","grade":8.5,"icon":"a"
    }}"#,
    )?;
    assert_eq!((game.game_base_id, game.grade), (u64::MAX, 8.5));
    assert_eq!(game.game_name, "demo");
    assert!(game::INFO.decode(br#"{"code":0,"data":{"game_base_id":-1,"game_name_v2":"demo","grade":8.5,"icon":"a"}}"#).is_err());
    let profile = user::HISTORY.decode(
        br#"{"code":0,"data":[{
        "aid":1,"cid":2,"bvid":"demo","title":"demo","pic":"","business":"archive",
        "duration":52,"view_at":12345,"progress":-1,"owner":{"mid":19,"name":"name"}
    }]}"#,
    )?;
    assert_eq!(profile[0].progress, -1);
    let medal = rank::LIVE_MEDAL_LEVEL_RANK.decode(
        br#"{"code":0,"data":{
        "own":{"uid":1,"uname":"n","uface":"","rank":"unranked","score":0},
        "list":[{"uid":2,"rank":1,"score":42}]
    }}"#,
    )?;
    assert_eq!(medal.list[0].rank, Some(1));
    assert_eq!(medal.own.unwrap().rank, "unranked");
    assert!(
        user::RESERVATION
            .decode(br#"{"code":0,"data":null}"#)?
            .is_none()
    );
    assert!(matches!(
        game::INFO.decode(br#"{"code":0,"data":null}"#),
        Err(BpiError::MissingData)
    ));
    assert_eq!(
        user::RESERVATION
            .decode(br#"{"code":-403,"data":false}"#)
            .unwrap_err()
            .code(),
        Some(-403)
    );
    Ok(())
}

#[test]
fn typed_responses_preserve_business_failures_and_explicit_acknowledgement() -> BpiResult<()> {
    let check = typed::common::NICKNAME_CHECK_NICKNAME;
    assert_eq!(check.decode(br#"{"code":0}"#)?, typed::Acknowledged);
    assert_eq!(
        check.decode(br#"{"code":-400}"#).unwrap_err().code(),
        Some(-400)
    );
    assert!(typed::vote::UPDATE.decode(br#"{"data":{}}"#).is_err());
    assert!(
        typed::vote::UPDATE
            .decode(br#"{"code":0,"errno":-1}"#)
            .is_err()
    );
    // 分享成功的回执包含当前分享次数。禁止用纯确认吞掉缺失值和负数。
    let share = typed::video::SHARE;
    assert_eq!(
        share.decode(br#"{"code":0,"data":4294967296}"#)?,
        1u64 << 32
    );
    assert!(share.decode(br#"{"code":0,"data":-1}"#).is_err());
    assert!(matches!(
        share.decode(br#"{"code":0}"#),
        Err(BpiError::MissingData)
    ));
    let refusal = br#"{"code":-403,"data":false}"#;
    assert_eq!(
        typed::video::PBP.decode(refusal).unwrap_err().code(),
        Some(-403)
    );
    let highlights = typed::video::PBP.decode(br#"{"step_sec":2,"events":{"default":[1,2.5]}}"#)?;
    assert_eq!(highlights.events.default, vec![1.0, 2.5]);
    let ticket = typed::show::GET
        .decode(br#"{"errno":81100001,"data":false}"#)
        .unwrap_err();
    assert_eq!(ticket.code(), Some(81100001));
    Ok(())
}

#[test]
fn typed_queries_use_the_same_request_and_risk_checks() -> BpiResult<()> {
    let client = client();
    let lookup = client.typed(typed::audio::AUDIO_INFO_AUDIO_LIST);
    let mut query = lookup.request;
    query.prepare()?;
    assert_eq!(query.query.get("keyword").map(String::as_str), Some(""));
    let mut query = client
        .typed(typed::audio::AUDIO_INFO_AUDIO_LIST)
        .params(&json!({"keyword":"rust","pn":2}))?
        .request;
    query.prepare()?;
    assert_eq!(query.query.get("keyword").map(String::as_str), Some("rust"));
    let action = client.typed(typed::show::ORDER);
    assert!(action.request.guard(Risk::Action).is_err());
    assert!(action.request.guard(Risk::Spending).is_ok());
    assert!(
        BpiClient::new()?
            .typed(typed::user::TOP_FOLLOWERS)
            .request
            .guard(Risk::Private)
            .is_err()
    );
    Ok(())
}

#[test]
fn rank_variants_preserve_the_result_kind() -> BpiResult<()> {
    let entries = [
        "hot_list",
        "good_commend_list",
        "order_list",
        "new_game_list",
        "bindex_list",
        "client_game_list",
    ];
    for key in entries {
        let envelope = json!({"code":0,"data":{(key):[{"game_base_id":19,"game_name":"sample","icon":"","grade":7.5}]}});
        let ranking = typed::game::RANK.decode(&serde_json::to_vec(&envelope)?)?;
        assert_eq!(ranking.games()[0].game_base_id, 19);
    }
    assert!(
        typed::game::RANK
            .decode(br#"{"code":0,"data":{"unknown":[]}}"#)
            .is_err()
    );
    Ok(())
}

#[cfg(feature = "full")]
#[test]
fn every_protocol_binding_rejects_invalid_input() {
    for &ep in ALL {
        let model = ep
            .response_model()
            .unwrap_or_else(|| panic!("{} 缺少协议模型", ep.name()));
        assert!(model.validate(b"{}").is_err(), "{}", ep.name());
        assert!(model.validate(b"not a reply").is_err(), "{}", ep.name());
        if matches!(ep.reply(), Reply::Envelope | Reply::Ticket) {
            assert!(
                model.validate(br#"{"code":-101,"data":{}}"#).is_err(),
                "{}",
                ep.name()
            );
        }
    }
}

#[cfg(feature = "creativecenter")]
#[test]
fn typed_publishing_accepts_only_an_unambiguous_code() -> BpiResult<()> {
    let submit = typed::video_uploader::SUBMIT;
    for body in [r#"{"errno":0}"#, r#"{"code":0,"errno":-1}"#] {
        assert!(submit.decode(body.as_bytes()).is_err());
    }
    assert!(submit.decode(br#"{"code":0}"#)?.is_none());
    let Err(error) = submit.decode(br#"{"code":-101,"message":"private-title","data":"x"}"#) else {
        panic!("拒绝的投稿不能判作成功");
    };
    assert_eq!(error.code(), Some(-101));
    assert!(!format!("{error:?}").contains("private-title"));
    Ok(())
}

#[test]
fn web_video_manager_distinguishes_unsigned_ids_from_negative_states() -> BpiResult<()> {
    let mut page = json!({"code":0,"data":{
        "page":{"pn":1,"ps":5,"count":1},"play_type":0,
        "arc_audits":[{"Archive":{
            "mid":1,"aid":u64::MAX,"bvid":"sample","tid":2,"title":"","cover":"",
            "duration":4,"desc":"","copyright":1,"state":-40,"ctime":10,"dtime":0
        },"state_panel":1,"open_appeal":0, "cid_list":[1, 2],
        "stat":{"aid":u64::MAX,"view":0,"danmaku":0,"reply":0,"favorite":0,"coin":0,
            "share":0,"now_rank":0,"his_rank":0,"like":0,"dislike":0,"vt":-1,"vv":u64::MAX}}]
    }});
    let route = typed::creative_center::UPLOAD_MANAGER_VIDEO;
    let videos = route
        .decode(&serde_json::to_vec(&page)?)?
        .arc_audits
        .unwrap();
    assert_eq!(videos[0].archive.state, -40);
    assert_eq!(videos[0].archive.aid, u64::MAX);
    let stat = videos[0].stat.as_ref().unwrap();
    assert_eq!((stat.vt, stat.vv), (-1, u64::MAX));
    page["data"]["arc_audits"][0]["Archive"]["aid"] = json!(-1);
    assert!(route.decode(&serde_json::to_vec(&page)?).is_err());
    Ok(())
}

#[test]
fn read_cards_use_nested_prizes_and_dynamic_topic_types() -> BpiResult<()> {
    let response = json!({"code":0, "data":{
        "lottery_id":1,"name":"example","total_book_cnt":0,"is_booked":0,
        "item_list":[{"item_type":1,"card_info":{
            "card_type_id":u64::MAX,"card_name":"sample","card_img":"","card_type":1
        }}]
    }});
    let lottery = typed::garb::DLC_DETAIL.decode(&serde_json::to_vec(&response)?)?;
    let prize = lottery.item_list.unwrap().pop().unwrap();
    assert_eq!(prize.card_info.unwrap().card_type_id, u64::MAX);
    let response = json!({"code":0,"data":{"topic_card_list":{
        "has_more":true,"offset":"2_20",
        "items":[{"topic_type":"DYNAMIC","dynamic_card_item":{
            "id_str":"18446744073709551616","type":"DYNAMIC_TYPE_DRAW","visible":true
        }}]
    }}});
    let cards = typed::topic::CARDS.decode(&serde_json::to_vec(&response)?)?;
    let card = cards.topic_card_list.items.unwrap().pop().unwrap();
    assert_eq!(
        card.dynamic_card_item.unwrap().id_str,
        "18446744073709551616"
    );
    Ok(())
}

#[test]
fn external_lookup_only_accepts_a_public_cid() -> BpiResult<()> {
    let c = client();
    for inputs in [
        json!({"cid":-1}),
        json!({"cid":0}),
        json!({"cid":1,"csrf":"private"}),
    ] {
        let mut call = c.api(video::CID_INFO).query(&inputs)?;
        let url = call.prepare()?;
        assert!(call.encode(url).is_err());
    }
    Ok(())
}

#[test]
fn opus_article_and_explicit_redirect_remain_distinct() -> BpiResult<()> {
    use models::opus::OpusResponse;
    let response = json!({"code":0,"data":{"item":{
        "id_str":"42","type":1,"basic":{"comment_id_str":"8","comment_type":12,"rid_str":"9"},
        "modules":[{"module_type":"MODULE_TYPE_CONTENT","module_content":{"paragraphs":[
            {"para_type":1,"text":{"nodes":[{"type":"TEXT_NODE_TYPE_WORD","word":{"words":"sample"}}]}},
            {"para_type":2,"pic":{"pics":[{"url":"https://example.org/img","size":3.5}]}}
        ]}}]
    }}});
    let route = typed::opus::DETAIL;
    let OpusResponse::Article(article) = route.decode(&serde_json::to_vec(&response)?)? else {
        panic!("需要图文正文")
    };
    assert_eq!(article.id_str, "42");
    assert_eq!(article.pictures().next().unwrap().size, Some(3.5));
    let link = route.decode(br#"{"code":0,"data":{"fallback":{"id":"7","type":1}}}"#)?;
    assert!(matches!(link,OpusResponse::Redirect(t) if t.id == "7"));
    assert!(route.decode(br#"{"code":0,"data":{"item":null}}"#).is_err());
    Ok(())
}

#[cfg(feature = "dynamic")]
#[test]
fn pictures_are_read_from_the_visible_dynamic_itself() -> BpiResult<()> {
    let mut detail = json!({"code":0,"data":{"item":{
        "type":"DYNAMIC_TYPE_DRAW","id_str":"1","visible":true,
        "basic":{"comment_id_str":"1","comment_type":11,"rid_str":"1","like_icon":{}},
        "modules":{"module_dynamic":{"major":{"type":"MAJOR_TYPE_OPUS",
            "opus":{"jump_url":"","pics":[{"width":2,"height":4,"size":1.5,"url":"sample"}]}
        }}}
    }}});
    let read = |value: &Value| {
        typed::dynamic::DETAIL
            .decode(&serde_json::to_vec(value)?)?
            .pictures()
    };
    let pictures = read(&detail)?;
    assert_eq!(
        (pictures[0].width, pictures[0].height, pictures[0].size),
        (2, 4, 1.5)
    );
    assert_eq!(pictures[0].src, "sample");
    detail["data"]["item"]["modules"]["module_dynamic"]["major"]["opus"]["pics"] = json!([]);
    assert!(read(&detail)?.is_empty());
    detail["data"]["item"]["modules"] = json!({});
    assert!(matches!(read(&detail), Err(BpiError::MissingData)));
    Ok(())
}
