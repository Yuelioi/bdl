use super::*;
use crate::BpiClient;
use bytes::Bytes;
use serde_json::json;

#[test]
fn option_fields_are_not_permissions() -> BpiResult<()> {
    let white: SubmissionPermissions =
        serde_json::from_value(json!({"have_permission_of_p":false}))?;
    assert_eq!(white.can_only_self, None);
    assert_eq!(white.can_submit_multiple_parts, Some(false));
    assert!(white.part_limits.is_none());
    let authorized: SubmissionPermissions = serde_json::from_value(json!({
        "have_permission_of_p":true,"new_web_edit":{"max_count":8,"single_max_count":3}
    }))?;
    let limits = authorized.part_limits.unwrap();
    assert_eq!(limits.allows(0, 3), Some(true));
    assert_eq!(limits.allows(0, 4), Some(false));
    assert_eq!(limits.allows(6, 2), Some(true));
    assert_eq!(limits.allows(6, 3), Some(false));
    assert_eq!(limits.allows(usize::MAX, 1), Some(false));
    assert_eq!(
        PartLimits {
            total: None,
            per_request: Some(2)
        }
        .allows(0, 2),
        None
    );
    assert_eq!(white.can_save_draft(), None);
    for (valid, enabled, expected) in [
        (true, true, Some(true)),
        (true, false, Some(false)),
        (false, true, None),
    ] {
        let permissions: SubmissionPermissions = serde_json::from_value(json!({
            "grayscale":{"draft_white":{"auth":{"Bool":enabled,"Valid":valid}}}
        }))?;
        assert_eq!(permissions.can_save_draft(), expected);
    }
    let pre: SubmissionOptions = serde_json::from_value(json!({
        "cover43Auth":true,"ai_cover_auth":1,"aicover_chain":0,
        "neutral_mark":{"mark_list":[{"id":-1,"content":"声明"}]},
        "typelist":[{"id":1,"name":"分区","children":[{"id":2,"name":"子类","show":true}]}]
    }))?;
    assert_eq!(pre.statements().unwrap()[0].id, -1);
    assert_eq!(pre.cover_4_3_allowed, Some(true));
    assert_eq!(
        pre.partitions.unwrap()[0].children.as_ref().unwrap()[0].id,
        2
    );
    let empty: SubmissionOptions = serde_json::from_str("{}")?;
    assert!(empty.statements().is_none());
    assert_eq!(empty.ai_cover_auth, None);
    Ok(())
}

#[test]
fn schedule_window_uses_account_bounds_in_unix_seconds() -> BpiResult<()> {
    let time = |seconds| DateTime::<Utc>::from_timestamp(seconds, 0).unwrap();
    let options = |info: serde_json::Value| -> BpiResult<SubmissionOptions> {
        Ok(serde_json::from_value(json!({"myinfo":info}))?)
    };
    let range = options(json!({"deftime":123,"deftime_end":678}))?
        .schedule_window()
        .unwrap();
    assert!(range.contains(&time(123)));
    assert!(range.contains(&time(678)));
    assert!(!range.contains(&time(122)));
    assert!(!range.contains(&time(679)));
    for invalid in [
        json!(null),
        json!({"deftime":123}),
        json!({"deftime":0,"deftime_end":678}),
        json!({"deftime":123,"deftime_end":122}),
        json!({"deftime":123,"deftime_end":i64::MAX}),
    ] {
        assert!(options(invalid)?.schedule_window().is_none());
    }
    Ok(())
}

#[test]
fn title_precheck_discriminates_business_rejections_and_session_errors() -> BpiResult<()> {
    let run = |body: &'static [u8]| title_result(&Bytes::from_static(body));
    assert!(run(br#"{"code":0,"data":null}"#)?.is_accepted());
    assert!(
        matches!(run(br#"{"code":20001,"message":"invalid"}"#)?,TitleCheck::Rejected{code:20001,message} if message=="invalid")
    );
    assert!(matches!(run(br#"{"code":-101}"#), Err(e) if e.requires_login()));
    assert!(run(br#"{"data":{}}"#).is_err());
    assert!(run(br#"{"code":21001}"#).is_err());
    Ok(())
}

#[test]
fn topic_checks_keep_author_notices_independent_of_mission() -> BpiResult<()> {
    let mut info: TopicInfo = serde_json::from_value(json!({"id":1,"name":"话题","is_valid":true,
        "topic_description":"","mission_id":0,"mission_state":0,"activity_text":"",
        "activity_description":"","uname":"","tips":"须确认授权"}))?;
    assert!(info.organizer_notice().is_none());
    info.organizer = "示例".to_owned();
    assert!(info.organizer_notice().is_some());
    let no: TopicPartitionCheck = serde_json::from_str(r#"{"code":-1,"content":"no"}"#)?;
    assert!(!no.is_allowed());
    let mut mission: TopicMission =
        serde_json::from_str(r#"{"mission_id":3,"state":0,"content":""}"#)?;
    assert!(!mission.is_active());
    mission.state = 1;
    assert!(mission.is_active());
    let page: TopicRecommendations = serde_json::from_value(
        json!({"topics":[{"topic_id":1,"topic_name":"演示","mission_id":3}],"maxpage":3,"tags":null}),
    )?;
    assert_eq!(page.topics[0].mission_id, 3);
    Ok(())
}

#[test]
fn author_checks_validate_targets_and_preserve_paging() -> BpiResult<()> {
    let client = BpiClient::builder().cookie("SESSDATA=offline").build()?;
    let c = client.creativecenter();
    for (kind, code) in [(TitleKind::Archive, "1"), (TitleKind::Part, "2")] {
        let req = c.title_request("演示", kind)?.build()?;
        assert_eq!(req.url().path(), "/x/vupre/web/archive/precheck");
        assert!(
            req.url()
                .query_pairs()
                .any(|(k, v)| k == "check_item" && v == code)
        );
    }
    let mut params = TopicRecommendationParams::new("演示", 2);
    params.pn = 3;
    let req = c.topic_recommendation_request(&params)?.build()?;
    assert!(req.url().query_pairs().any(|(k, v)| k == "pn" && v == "3"));
    assert!(
        !req.url()
            .query_pairs()
            .any(|(k, _)| k == "upload_id" || k == "type_pid")
    );
    assert!(c.topic_check(TOPIC, 0).is_err());
    params.ps = 0;
    assert!(c.topic_recommendation_request(&params).is_err());
    let anonymous = BpiClient::new()?;
    assert!(anonymous.creativecenter().private_check(PRE).is_err());
    Ok(())
}
