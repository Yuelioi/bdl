use super::*;
use crate::BpiClient;
use crate::creativecenter::UploadedVideo;
use crate::ids::Cid;
use bytes::Bytes;
use serde_json::{Value, json};

fn part(key: &str) -> BpiResult<SubmissionPart> {
    SubmissionPart::new(
        UploadedVideo {
            filename: key.into(),
            cid: Cid::new(if key == "second" { 9 } else { 8 })?,
        },
        "演示",
    )
}

fn original_json() -> Value {
    json!({
        "archive":{
            "aid":42,"bvid":"BV0000000001","title":"原稿","tid":3,"tag":"测试","desc":"@示例",
            "desc_v2":[{"type_id":2,"raw_text":"@示例","biz_id":12}],"cover":"cover.jpg",
            "limited_free":1, "custom_option":{"preserve":true},
            "creation_statement":{"id":1}, "is_only_self":1
        },
        "videos":[{"cid":3,"filename":"first","title":"分段一"},{"cid":4,"filename":"second","title":"分段二"}]
    })
}

fn original() -> BpiResult<EditableArchive> {
    Ok(serde_json::from_value(original_json())?)
}

#[test]
fn edit_keeps_parts_settings_and_mentions() -> BpiResult<()> {
    let mut raw = original_json();
    raw["archive"]["human_type2"] = json!({"id":31,"name":"示例分区"});
    raw["archive"]["recreate"] = json!({"switch":-1,"editable":true});
    let item: EditableArchive = serde_json::from_value(raw)?;
    item.validate(&Bvid::new("BV0000000001")?)?;
    let body = item.into_edit(
        ArchiveEdit::new()
            .with_title("新标题")?
            .append_part(part("third")?),
    )?;
    assert_eq!(body["title"], "新标题");
    assert_eq!(body["aid"], 42);
    assert_eq!(
        body["videos"][0],
        json!({"cid":3,"filename":"first","title":"分段一"})
    );
    assert_eq!(body["videos"][1]["cid"], 4);
    assert_eq!(body["videos"][2]["filename"], "third");
    assert_eq!(body["videos"][2]["cid"], 8);
    assert_eq!(body["custom_option"]["preserve"], true);
    assert_eq!(body["human_type2"], 31);
    assert_eq!(body["recreate"], -1);
    assert_eq!(body["creation_statement"], json!({"id":1}));
    assert_eq!(body["is_only_self"], 1);
    assert_eq!(
        body["desc_v2"],
        json!([{"type":2,"raw_text":"@示例","biz_id":12}])
    );
    assert_eq!(body["desc"], "@示例");
    assert!(body.get("limited_free").is_none());
    Ok(())
}

#[test]
fn covers_can_be_updated_independently_on_private_archives() -> BpiResult<()> {
    let mut raw = original_json();
    raw["archive"]["cover43"] = json!("");
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    assert_eq!(item.cover_4_3(), None);
    let body = item.into_edit(ArchiveEdit::new().with_cover_4_3("list.jpg")?)?;
    assert_eq!(body["cover"], "cover.jpg");
    assert_eq!(body["cover43"], "list.jpg");
    assert_eq!(body["is_only_self"], 1);

    raw["archive"]["cover43"] = json!("list.jpg");
    let item: EditableArchive = serde_json::from_value(raw)?;
    assert_eq!(item.cover_4_3(), Some("list.jpg"));
    let body = item.into_edit(ArchiveEdit::new().with_cover("player.jpg")?)?;
    assert_eq!(body["cover"], "player.jpg");
    assert_eq!(body["cover43"], "list.jpg");
    assert!(ArchiveEdit::new().with_cover_4_3(" ").is_err());
    Ok(())
}

#[test]
fn replacing_and_clearing_description_are_explicit() -> BpiResult<()> {
    for desc in ["", "纯文本"] {
        let body = original()?.into_edit(ArchiveEdit::new().with_description(desc))?;
        assert_eq!(body["desc"], desc);
        assert_eq!(
            body["desc_v2"],
            if desc.is_empty() {
                json!([])
            } else {
                json!([{"type":1,"raw_text":desc,"biz_id":""}])
            }
        );
    }
    Ok(())
}

#[test]
fn conflicts_and_incomplete_edits_are_rejected() -> BpiResult<()> {
    let item = original()?;
    assert!(item.validate(&Bvid::new("BV0000000002")?).is_err());
    let mut raw = original_json();
    raw["videos"][1]["filename"] = json!("");
    let item: EditableArchive = serde_json::from_value(raw)?;
    assert!(item.validate(&Bvid::new("BV0000000001")?).is_err());
    assert!(original()?.into_edit(ArchiveEdit::default()).is_err());
    assert!(ArchiveEdit::new().with_title(" ").is_err());
    assert!(ArchiveEdit::new().with_tags(&["a,b"]).is_err());
    for key in ["human_type2", "recreate"] {
        let mut raw = original_json();
        raw["archive"][key] = json!({});
        let item: EditableArchive = serde_json::from_value(raw)?;
        assert!(
            item.into_edit(ArchiveEdit::new().with_description("简介"))
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn schedule_and_new_parts_are_sent_without_local_credentials_in_body() -> BpiResult<()> {
    let client = BpiClient::builder()
        .cookie("DedeUserID=7; SESSDATA=mock_session; bili_jct=test_csrf; buvid3=mock_device")
        .build()?;
    let time = Utc::now() + chrono::Duration::days(1);
    let params = SubmitParams::new(
        part("first")?,
        "标题",
        17,
        &["甲", " 乙 "],
        Copyright::Original,
        Visibility::SelfOnly,
    )?
    .with_part(part("second")?)
    .with_creation_statement(1)?
    .with_cover("cover.jpg")
    .with_cover_4_3("list.jpg")?
    .with_description("示例")
    .scheduled_at(time);
    params.validate()?;
    let request =
        CreativeCenterClient::archive_request(&client.session(), SUBMIT, &params)?.build()?;
    assert_eq!(request.method(), reqwest::Method::POST);
    assert_eq!(request.url().path(), "/x/vu/web/add/v3");
    assert!(
        request
            .url()
            .query_pairs()
            .any(|(k, v)| k == "csrf" && v == "test_csrf")
    );
    let value: Value = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap())?;
    assert_eq!(value["dtime"], time.timestamp());
    assert_eq!(value["cover"], "cover.jpg");
    assert_eq!(value["cover43"], "list.jpg");
    assert_eq!(value["tag"], "甲,乙");
    assert_eq!(value["videos"][1]["filename"], "second");
    assert_eq!(value["copyright"], 1);
    assert_eq!(value["is_only_self"], 1);
    assert_eq!(value["creation_statement"], json!({"id":1}));
    assert_eq!(value["videos"][0]["cid"], 8);
    assert!(value.get("csrf").is_none());
    assert!(!value.to_string().contains("mock_session"));
    Ok(())
}

#[test]
fn checks_parameters_and_login_before_network() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        let creator = client.creativecenter();
        let params = || {
            SubmitParams::new(
                part("a")?,
                "标题",
                1,
                &["标签"],
                Copyright::Original,
                Visibility::Public,
            )
        };
        assert!(matches!(
            creator
                .submit(params()?.scheduled_at(Utc::now() - chrono::Duration::days(1)))
                .await,
            Err(BpiError::InvalidParameter { field: "dtime", .. })
        ));
        assert!(matches!(
            creator.submit(params()?).await,
            Err(BpiError::Auth { .. })
        ));
        assert!(matches!(
            creator.upload_video("missing.mp4").await,
            Err(BpiError::Auth { .. })
        ));
        assert!(matches!(
            creator
                .edit_archive(
                    &Bvid::new("BV0000000001")?,
                    ArchiveEdit::new().with_title("新标题")?
                )
                .await,
            Err(BpiError::Auth { .. })
        ));
        assert!(
            SubmitParams::new(
                part("a")?,
                "标题",
                1,
                &["标签"],
                Copyright::Repost("".into()),
                Visibility::SelfOnly
            )
            .is_err()
        );
        Ok(())
    })
}

#[test]
fn server_refusals_and_unknown_receipts_do_not_look_like_success() -> BpiResult<()> {
    let refused = Bytes::from_static(br#"{"code":-101,"data":"invalid"}"#);
    assert_eq!(
        wire::payload::<ArchiveReceipt>(&refused)
            .unwrap_err()
            .code(),
        Some(-101)
    );
    assert_eq!(wire::check_upload(&refused).unwrap_err().code(), Some(-101));
    for response in [
        r#"{"data":{"aid":1}}"#,
        r#"{"code":0,"data":{"aid":"private-test"}}"#,
    ] {
        let body = Bytes::from(response);
        let error = wire::payload::<ArchiveReceipt>(&body).unwrap_err();
        assert_eq!(error.response_body(), Some(body.as_ref()));
        assert!(!format!("{error:?} {error}").contains("private-test"));
    }
    assert!(
        wire::payload::<ArchiveReceipt>(&Bytes::from_static(br#"{"code":0,"data":null}"#))?
            .is_none()
    );
    Ok(())
}

#[test]
fn submit_keeps_topics_and_categories_opt_in_and_rejects_duplicates() -> BpiResult<()> {
    use crate::creativecenter::{SubmissionCategory, SubmissionTopic};
    let new = || {
        SubmitParams::new(
            part("first")?,
            "介绍",
            17,
            &["演示"],
            Copyright::Original,
            Visibility::SelfOnly,
        )
    };
    let initial = serde_json::to_value(new()?)?;
    for key in [
        "mission_id",
        "topic_id",
        "human_type2",
        "creation_statement",
    ] {
        assert!(initial.get(key).is_none());
    }
    let params = new()?
        .with_category(&SubmissionCategory {
            id: 31,
            name: "分类".into(),
        })?
        .with_topic(&SubmissionTopic {
            id: 7,
            name: "演示".into(),
            description: "".into(),
            mission_id: 9,
        })?;
    params.validate()?;
    let payload = serde_json::to_value(params)?;
    assert_eq!(payload["tid"], 17);
    assert_eq!(payload["human_type2"], 31);
    assert_eq!(payload["topic_id"], 7);
    assert_eq!(payload["topic_grey"], 1);
    assert_eq!(payload["mission_id"], 9);
    assert_eq!(payload["tag"], "演示");
    assert_eq!(payload["topic_detail"]["from_topic_id"], 7);
    assert!(new()?.with_creation_statement(0).is_err());
    assert!(new()?.with_cover_4_3("").is_err());
    assert!(initial.get("cover43").is_none());
    assert_eq!(
        serde_json::to_value(new()?.with_creation_statement(-1)?)?["creation_statement"]["id"],
        -1
    );
    assert!(new()?.with_part(part("first")?).validate().is_err());
    assert!(new()?.with_part(part("same_cid")?).validate().is_err());
    assert!(
        new()?
            .with_description("甲".repeat(2001))
            .validate()
            .is_err()
    );
    assert!(tag_list(&["一", " 一 "]).is_err());
    Ok(())
}

#[test]
fn adding_a_topic_keeps_private_settings_and_never_evicts_tags() -> BpiResult<()> {
    let mut topic = crate::creativecenter::SubmissionTopic {
        id: 71,
        name: "示例话题".into(),
        description: String::new(),
        mission_id: 0,
    };
    let mut raw = original_json();
    raw["archive"]["topic_id"] = json!(0);
    raw["archive"]["topic_name"] = json!("");
    raw["archive"]["mission_id"] = json!(0);
    raw["archive"]["cover43"] = json!("list.jpg");
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    assert_eq!(item.topic_id(), None);
    let body = item.into_edit(ArchiveEdit::new().with_topic(&topic)?)?;
    assert_eq!(body["topic_id"], 71);
    assert_eq!(body["topic_grey"], 1);
    assert_eq!(body["topic_detail"]["from_source"], "arc.web.search");
    assert_eq!(body["tag"], "示例话题,测试");
    assert_eq!(body["mission_id"], 0);
    assert_eq!(body["is_only_self"], 1);
    assert_eq!(body["cover43"], "list.jpg");
    let existing = ArchiveEdit::new()
        .with_tags(&["测试", "示例话题"])?
        .with_topic(&topic)?;
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    let body = item.into_edit(existing)?;
    assert_eq!(body["tag"], "示例话题,测试");
    assert_eq!(body["topic_id"], 71);
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    let full = ArchiveEdit::new()
        .with_topic(&topic)?
        .with_tags(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"])?;
    assert!(item.into_edit(full).is_err());
    for key in ["topic_id", "mission_id"] {
        for previous in [json!(22), Value::Null] {
            let mut changed = raw.clone();
            changed["archive"][key] = previous;
            let item: EditableArchive = serde_json::from_value(changed)?;
            assert!(
                item.into_edit(ArchiveEdit::new().with_topic(&topic)?)
                    .is_err()
            );
        }
    }
    topic.mission_id = 35;
    assert!(ArchiveEdit::new().with_topic(&topic).is_err());
    Ok(())
}

#[test]
fn part_changes_follow_cid_and_preserve_unrelated_fields() -> BpiResult<()> {
    let mut raw = original_json();
    raw["videos"][1]["extra"] = json!({"keep":true});
    raw["videos"][1]["desc"] = json!("旧说明");
    raw["archive"]["is_only_self"] = json!(1);
    let item: EditableArchive = serde_json::from_value(raw)?;
    assert_eq!(item.visibility(), Some(Visibility::SelfOnly));
    assert_eq!(item.partition_id(), 3);
    let [a, b] = item.parts() else {
        panic!("应有两个分 P")
    };
    assert_eq!(b.title(), "分段二");
    assert_eq!(b.description(), Some("旧说明"));
    let edit = ArchiveEdit::new()
        .rename_part(b.cid(), "现在排第一")?
        .with_part_description(b.cid(), "")
        .reorder_parts(&[b.cid(), a.cid()])?
        .append_part(part("last")?);
    let body = item.into_edit(edit)?;
    assert_eq!(
        body["videos"][0],
        json!({"cid":4,"title":"现在排第一","filename":"second","desc":"","extra":{"keep":true}})
    );
    assert_eq!(body["videos"][1], original_json()["videos"][0]);
    assert_eq!(body["videos"][2]["filename"], "last");
    assert_eq!(body["videos"][2]["cid"], 8);
    assert_eq!(body["is_only_self"], 1);
    assert_eq!(body["desc"], "@示例");
    Ok(())
}

#[test]
fn changing_tags_keeps_topic_first_and_does_not_change_activity() -> BpiResult<()> {
    let mut raw = original_json();
    raw["archive"]["topic_id"] = json!(71);
    raw["archive"]["topic_name"] = json!("现有话题");
    raw["archive"]["mission_id"] = json!(35);
    raw["archive"]["tag"] = json!("现有话题,原标签");
    raw["archive"]["state"] = json!(-6);
    raw["archive"]["state_desc"] = json!("待复核");
    raw["archive"]["had_passed"] = json!(true);
    raw["archive"]["reject_reason"] = json!("");
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    let renamed = item.into_edit(ArchiveEdit::new().with_title("只修改标题")?)?;
    assert_eq!(renamed["tag"], "现有话题,原标签");
    assert_eq!(renamed["topic_grey"], 1);
    assert_eq!(renamed["topic_detail"]["from_topic_id"], 71);
    assert!(renamed["topic_detail"].get("from_source").is_none());
    raw["archive"]["topic_detail"] = json!({"from_topic_id":71,"from_source":"arc.web.detail"});
    for tags in [&["新的"][..], &["新的", "现有话题"][..]] {
        let item: EditableArchive = serde_json::from_value(raw.clone())?;
        assert_eq!(item.state(), Some(-6));
        assert_eq!(item.state_description(), Some("待复核"));
        assert_eq!(item.mission_id(), Some(35));
        assert_eq!(item.creation_statement_id(), Some(1));
        assert_eq!(item.had_passed(), Some(true));
        assert_eq!(item.rejection_reason(), None);
        let body = item.into_edit(ArchiveEdit::new().with_tags(tags)?)?;
        assert_eq!(body["tag"], "现有话题,新的");
        assert_eq!(body["topic_id"], 71);
        assert_eq!(body["topic_grey"], 1);
        assert_eq!(body["topic_detail"], raw["archive"]["topic_detail"]);
        assert_eq!(body["mission_id"], 35);
        assert_eq!(body["is_only_self"], 1);
    }
    let item: EditableArchive = serde_json::from_value(raw.clone())?;
    assert!(
        item.into_edit(
            ArchiveEdit::new().with_tags(&["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"])?
        )
        .is_err()
    );
    raw["archive"]["topic_name"] = Value::Null;
    raw["archive"]["reject_reason"] = json!("测试退回");
    let item: EditableArchive = serde_json::from_value(raw)?;
    assert_eq!(item.rejection_reason(), Some("测试退回"));
    assert!(
        item.into_edit(ArchiveEdit::new().with_tags(&["新标签"])?)
            .is_err()
    );
    Ok(())
}

#[test]
fn scheduled_edit_requires_a_pending_release_and_future_time() -> BpiResult<()> {
    let later = Utc::now() + chrono::Duration::days(2);
    let change = || ArchiveEdit::new().reschedule(later);
    assert!(original()?.into_edit(change()).is_err());
    assert!(
        original()?
            .into_edit(ArchiveEdit::new().cancel_schedule())
            .is_err()
    );
    let mut raw = original_json();
    raw["can_edit_delay"] = json!(true);
    raw["archive"]["dtime"] = json!((Utc::now() - chrono::Duration::days(1)).timestamp());
    assert!(
        serde_json::from_value::<EditableArchive>(raw.clone())?
            .into_edit(change())
            .is_err()
    );
    raw["archive"]["dtime"] = json!((Utc::now() + chrono::Duration::days(1)).timestamp());
    for denied in [json!(false), Value::Null] {
        let mut other = raw.clone();
        other["can_edit_delay"] = denied;
        let item: EditableArchive = serde_json::from_value(other)?;
        assert!(item.into_edit(change()).is_err());
    }
    let item: EditableArchive = serde_json::from_value(raw)?;
    assert!(item.scheduled_time().is_some());
    let edited = item.into_edit(
        change()
            .with_visibility(Visibility::SelfOnly)
            .with_partition(12)?,
    )?;
    assert_eq!(edited["is_only_self"], 1);
    assert_eq!(edited["tid"], 12);
    assert_eq!(edited["dtime"], later.timestamp());
    assert!(
        ArchiveEdit::new()
            .reschedule(Utc::now())
            .validate()
            .is_err()
    );
    Ok(())
}

fn editor() -> BpiResult<BpiClient> {
    BpiClient::builder()
        .cookie("DedeUserID=7; SESSDATA=mock_session; bili_jct=test_csrf; buvid3=mock_device")
        .build()
}

#[test]
fn multi_part_schedule_checks_latest_permissions_and_never_replays() -> BpiResult<()> {
    wire::offline(async {
        let client = editor()?;
        let bvid = Bvid::new("BV0000000001")?;
        let first = Cid::new(3)?;
        let second = Cid::new(4)?;
        let old = (Utc::now() + chrono::Duration::days(1)).timestamp();
        let new = Utc::now() + chrono::Duration::days(2);
        for case in [
            "denied", "missing", "expired", "rejected", "move", "cancel", "keep",
        ] {
            let mut view = original_json();
            view["archive"]["dtime"] = json!(if case == "expired" { 1 } else { old });
            if case != "missing" {
                view["can_edit_delay"] = json!(case != "denied");
            }
            let edit = ArchiveEdit::new()
                .rename_part(first, "第一段修订")?
                .reorder_parts(&[second, first])?
                .append_part(part("third")?);
            let edit = match case {
                "keep" => edit,
                "cancel" | "expired" | "missing" => edit.cancel_schedule(),
                _ => edit.reschedule(new),
            };
            let mut n = 0;
            let result = client
                .creativecenter()
                .edit_with(&bvid, edit, async |req: reqwest::RequestBuilder| {
                    n += 1;
                    let req = req.build()?;
                    if n == 1 {
                        assert_eq!(req.method(), reqwest::Method::GET);
                        return Ok(Bytes::from(serde_json::to_vec(
                            &json!({"code":0,"data":view}),
                        )?));
                    }
                    assert_eq!(n, 2);
                    assert_eq!(req.method(), reqwest::Method::POST);
                    let body: Value =
                        serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
                    assert_eq!(body["is_only_self"], 1);
                    assert_eq!(body["videos"][0]["cid"], 4);
                    assert_eq!(body["videos"][1]["cid"], 3);
                    assert_eq!(body["videos"][1]["title"], "第一段修订");
                    assert_eq!(body["videos"][2]["cid"], 8);
                    match case {
                        "keep" => assert_eq!(body["dtime"], old),
                        "cancel" => assert!(body.get("dtime").is_none()),
                        _ => assert_eq!(body["dtime"], new.timestamp()),
                    }
                    if case == "rejected" {
                        return Ok(Bytes::from_static(br#"{"code":21001}"#));
                    }
                    Ok(Bytes::from_static(br#"{"code":0,"data":{"aid":42}}"#))
                })
                .await;
            match case {
                "denied" | "expired" | "missing" => {
                    assert_eq!(n, 1);
                    assert!(matches!(
                        result,
                        Err(BpiError::InvalidParameter { field: "dtime", .. })
                    ));
                }
                "rejected" => {
                    assert_eq!(n, 2);
                    assert_eq!(result.unwrap_err().code(), Some(21001));
                }
                _ => {
                    assert_eq!(n, 2);
                    result?;
                }
            }
        }
        Ok(())
    })
}

#[test]
fn mismatched_author_session_or_parts_stop_after_read() -> BpiResult<()> {
    wire::offline(async {
        let bvid = Bvid::new("BV0000000001")?;
        let cid = Cid::new(3)?;
        assert!(ArchiveEdit::new().reorder_parts(&[cid, cid]).is_err());
        assert!(ArchiveEdit::new().rename_part(cid, " ").is_err());
        for scenario in [
            "owner",
            "bvid",
            "duplicate_cid",
            "duplicate_filename",
            "session",
            "relogin",
            "unknown",
            "missing",
            "replaced",
            "append_existing",
        ] {
            let client = editor()?;
            let mut raw = original_json();
            let edit = match scenario {
                "unknown" => ArchiveEdit::new().rename_part(Cid::new(199)?, "分段")?,
                "missing" => ArchiveEdit::new().reorder_parts(&[cid])?,
                "replaced" => ArchiveEdit::new().reorder_parts(&[cid, Cid::new(98)?])?,
                "append_existing" => ArchiveEdit::new().append_part(part("first")?),
                _ => ArchiveEdit::new().with_description("改动"),
            };
            let mut n = 0;
            let result = client
                .creativecenter()
                .edit_with(&bvid, edit, async |req: reqwest::RequestBuilder| {
                    n += 1;
                    assert_eq!(req.build()?.method(), reqwest::Method::GET);
                    match scenario {
                        "owner" => raw["archive"]["mid"] = json!(22),
                        "bvid" => raw["archive"]["bvid"] = json!("BV0000000002"),
                        "duplicate_cid" => raw["videos"][1]["cid"] = json!(3),
                        "duplicate_filename" => raw["videos"][1]["filename"] = json!("first"),
                        "relogin" => client.set_account_from_cookie_str(
                            "DedeUserID=7; SESSDATA=changed; bili_jct=test_csrf; buvid3=mock_device",
                        )?,
                        "session" => client.set_account_from_cookie_str(
                            "DedeUserID=8; SESSDATA=changed; bili_jct=changed; buvid3=mock_device",
                        )?,
                        _ => {}
                    }
                    Ok(Bytes::from(serde_json::to_vec(
                        &json!({"code":0,"data":raw}),
                    )?))
                })
                .await;
            assert!(result.is_err(), "{scenario}");
            assert_eq!(n, 1, "{scenario}");
        }
        Ok(())
    })
}

#[test]
fn edit_checks_receipt_and_does_not_repeat_ambiguous_writes() -> BpiResult<()> {
    wire::offline(async {
        let client = editor()?;
        let id = Bvid::new("BV0000000001")?;
        for (response, accepted) in [
            (
                r#"{"code":0,"data":{"aid":42,"bvid":"BV0000000001"}}"#,
                true,
            ),
            (r#"{"code":0,"data":{"aid":43}}"#, false),
            (r#"{"code":0,"data":{"bvid":"BV0000000002"}}"#, false),
            (r#"{"code":0,"data":null}"#, true),
            (r#"{"code":-101}"#, false),
            ("", false),
        ] {
            let mut n = 0;
            let result = client
                .creativecenter()
                .edit_with(
                    &id,
                    ArchiveEdit::new().rename_part(Cid::new(3)?, "改名")?,
                    async |req: reqwest::RequestBuilder| {
                        n += 1;
                        let req = req.build()?;
                        if n == 1 {
                            assert_eq!(req.method(), reqwest::Method::GET);
                            assert_eq!(req.url().path(), "/x/vupre/web/archive/view");
                            return Ok(Bytes::from(serde_json::to_vec(
                                &json!({"code":0,"data":original_json()}),
                            )?));
                        }
                        assert_eq!(n, 2);
                        assert_eq!(req.method(), reqwest::Method::POST);
                        assert_eq!(req.url().path(), "/x/vu/web/edit");
                        let body: Value =
                            serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
                        assert_eq!(body["aid"], 42);
                        assert_eq!(body["videos"][0]["title"], "改名");
                        if response.is_empty() {
                            return Err(BpiError::http(504));
                        }
                        Ok(Bytes::from(response))
                    },
                )
                .await;
            assert_eq!(n, 2);
            assert_eq!(result.is_ok(), accepted);
        }
        Ok(())
    })
}

fn reusable() -> Value {
    json!({
        "archive":{
            "aid":42, "bvid":"BV0000000001", "copyright":1,"source":"",
            "title":"原稿","desc":"正文","tid":122,"human_type2":{"id":7},
            "desc_v2":[{"type_id":1,"raw_text":"正文","biz_id":""}],
            "cover":"wide.jpg","cover43":"classic.jpg","tag":"普通话题,编程,示范",
            "topic_id":333,"topic_name":"普通话题","mission_id":0,
            "creation_statement":{"id":-1},"recreate":{"switch":-1},
            "no_reprint":1, "up_close_reply":false,"is_only_self":1,"state":-50,
            "mid":7, "dtime":123, "custom":"不复制的状态"
        },
        "videos":[{"cid":31,"filename":"old-key","title":"开头","desc":"例子"}],
        "can_edit_delay":false
    })
}

#[test]
fn resubmission_copies_only_content_and_never_reuses_material_or_schedule() -> BpiResult<()> {
    let old: EditableArchive = serde_json::from_value(reusable())?;
    let fresh = || UploadedVideo {
        cid: Cid::new(32).unwrap(),
        filename: "new-key".to_owned(),
    };
    let body = serde_json::to_value(old.resubmission(vec![fresh()], Visibility::Public)?)?;
    for field in ["aid", "bvid", "mid", "custom", "state", "dtime", "csrf"] {
        assert!(body.get(field).is_none(), "{field}");
    }
    assert_eq!(body["is_only_self"], 0);
    assert_eq!(
        body["videos"],
        json!([{"cid":32,"filename":"new-key","title":"开头","desc":"例子"}])
    );
    assert_eq!(body["topic_detail"]["from_topic_id"], 333);
    assert_eq!(body["tag"], "普通话题,编程,示范");
    assert_eq!(body["creation_statement"]["id"], -1);
    assert_eq!(body["recreate"], -1);
    assert_eq!(body["human_type2"], 7);
    assert_eq!(body["no_reprint"], 1);
    assert_eq!(body["cover"], "wide.jpg");
    assert_eq!(body["cover43"], "classic.jpg");
    assert_eq!(body["desc"], "正文");
    assert!(old.resubmission(vec![], Visibility::Public).is_err());
    for (cid, filename) in [(31, "new-key"), (32, "old-key")] {
        let video = UploadedVideo {
            cid: Cid::new(cid)?,
            filename: filename.to_owned(),
        };
        assert!(old.resubmission(vec![video], Visibility::SelfOnly).is_err());
    }
    for (key, value) in [
        ("copyright", json!(2)),
        ("mission_id", json!(45)),
        ("topic_id", json!(0)),
        ("desc_v2", json!([{"type_id":2,"raw_text":"@人"}])),
        ("recreate", json!({})),
        ("interactive", json!(1)),
        ("season_id", json!(23)),
        ("tag", json!("编程,普通话题")),
    ] {
        let mut raw = reusable();
        raw["archive"][key] = value;
        let other: EditableArchive = serde_json::from_value(raw)?;
        assert!(
            other
                .resubmission(vec![fresh()], Visibility::Public)
                .is_err(),
            "{key}"
        );
    }
    Ok(())
}

#[test]
fn guarded_edit_checks_the_second_read_before_writing() -> BpiResult<()> {
    let old: EditableArchive = serde_json::from_value(reusable())?;
    let change = || {
        ArchiveEdit::new()
            .with_visibility(Visibility::Public)
            .if_unchanged(&old)
    };
    old.check_edit(change())?;
    for (path, value) in [
        ("/archive/cover43", json!("other.jpg")),
        ("/archive/topic_id", json!(5)),
        ("/archive/is_only_self", json!(0)),
        ("/archive/desc", json!("changed")),
        ("/archive/dtime", json!(456)),
        ("/videos/0/cid", json!(99)),
        ("/videos/0/filename", json!("changed")),
        ("/archive/creation_statement/id", json!(5)),
        ("/can_edit_delay", json!(true)),
    ] {
        let mut raw = reusable();
        *raw.pointer_mut(path).unwrap() = value;
        let current: EditableArchive = serde_json::from_value(raw)?;
        assert!(current.into_edit(change()).is_err(), "{path}");
    }
    let mut raw = reusable();
    raw["archive"]["view"] = json!(876);
    let updated: EditableArchive = serde_json::from_value(raw)?;
    assert_eq!(updated.into_edit(change())?["is_only_self"], 0);
    Ok(())
}
