use super::*;
use crate::BpiClient;
use bytes::Bytes;
use reqwest::Method;

fn client() -> BpiResult<BpiClient> {
    BpiClient::builder()
        .cookie("SESSDATA=fixture; bili_jct=fixture_csrf; DedeUserID=7; buvid3=fixture")
        .build()
}

#[test]
fn video_metadata_wrapped_once_and_does_not_invent_probe_results() -> BpiResult<()> {
    let cid = Cid::new(11)?;
    let mut meta = json!({
        "container_meta": {"duration":6.75},
        "video_meta":{"width":1280,"height":720},
        "audio_meta":{"codec_name":"aac"}
    });
    assert!(video_check_metadata("sample", 1234, &meta).is_err());
    meta["version"] = json!("probe-test");
    meta["probe_code"] = json!(0);
    meta["meta_status"] = json!(0);
    assert!(video_check_metadata("sample", 1234, &meta).is_err());
    meta["defender_code"] = json!(0);
    let data = video_check_metadata("sample", 1234, &meta)?;
    assert_eq!(data["defender_code"], 0);
    assert_eq!(data["code"], 0);
    assert_eq!(data["meta"], meta);
    assert_eq!(data["filesize"], 1234);
    let client = client()?;
    let creator = client.creativecenter();
    let req = creator.video_check_request(cid, "sample", &data)?.build()?;
    assert_eq!(req.method(), Method::POST);
    assert_eq!(req.url().path(), "/x/vupre/web/archive/videocheck");
    let body: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap())?;
    assert_eq!(body["cid"], 11);
    assert_eq!(body["filename"], "sample");
    assert_eq!(body["csrf"], "fixture_csrf");
    assert_eq!(
        serde_json::from_str::<Value>(body["video_meta_json"].as_str().unwrap())?,
        data
    );
    assert!(creator.video_check_request(cid, "other", &data).is_err());
    assert!(
        creator
            .video_check_request(cid, "sample", &json!("{}"))
            .is_err()
    );
    assert!(video_check_metadata("/private/sample", 1234, &meta).is_err());
    assert!(video_check_metadata("sample", 1234, &json!({})).is_err());
    let mut probed = meta;
    probed["defender_code"] = json!(3);
    probed["probe_code"] = json!(-42);
    let data = video_check_metadata("sample", 1234, &probed)?;
    assert_eq!(data["code"], 3);
    assert_eq!(data["defender_code"], 3);
    assert_eq!(data["probe_code"], -42);
    let mut inconsistent = data;
    inconsistent["code"] = json!(0);
    assert!(
        creator
            .video_check_request(cid, "sample", &inconsistent)
            .is_err()
    );
    Ok(())
}

#[test]
fn inner_checks_and_cover_states_remain_distinct_from_http_success() -> BpiResult<()> {
    for code in [0, 1, 2, 17, -1] {
        let data = json!({"code":0,"data":{"result_type":code,"error_msg":"fixture"}});
        let check: VideoCheck = wire::payload(&Bytes::from(data.to_string()))?.unwrap();
        assert_eq!(check.is_passed(), code == 0);
        assert_eq!(check.error_msg.as_deref(), Some("fixture"));
    }
    assert!(wire::payload::<VideoCheck>(&Bytes::from_static(br#"{"code":0,"data":{}}"#)).is_err());
    let pending: AiCoverStatus = wire::payload(&Bytes::from_static(
        br#"{"code":0,"data":{"state":2,"is_game":0,"task_id":4,"next_poll_ms":3000}}"#,
    ))?
    .unwrap();
    assert_eq!(pending.state, 2);
    assert_eq!(pending.next_poll_ms, Some(3000));
    assert!(pending.covers.is_none());
    let finished:AiCoverStatus = wire::payload(&Bytes::from_static(br#"{"code":0,"data":{"state":3,"covers":[{"state":1,"pic":"player","pic43":"list"},{"state":-1}]}}"#))?.unwrap();
    let candidates = finished.covers.unwrap();
    assert_eq!(candidates[0].pic43.as_deref(), Some("list"));
    assert_eq!(candidates[0].pic.as_deref(), Some("player"));
    assert_eq!(candidates[1].state, Some(-1));
    Ok(())
}

#[test]
fn partition_prediction_uses_form_and_preserves_server_order() -> BpiResult<()> {
    let client = client()?;
    let creator = client.creativecenter();
    let req = creator
        .predict_request("示例", "material", Some("web_task"))?
        .build()?;
    assert_eq!(req.method(), Method::POST);
    assert_eq!(req.url().path(), "/x/vupre/web/archive/types/predict");
    assert!(
        req.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("multipart/form-data;")
    );
    assert!(
        req.url()
            .query_pairs()
            .any(|(k, v)| k == "csrf" && v == "fixture_csrf")
    );
    assert!(
        creator
            .predict_request("示例", "material", Some(" "))
            .is_err()
    );
    assert!(
        creator
            .predict_request("示例", r"C:\secret\video.mp4", None)
            .is_err()
    );
    let list: Vec<PartitionPrediction> = wire::payload(&Bytes::from_static(
        br#"{"code":0,"data":[{"id":9,"human_type":{"id":21,"name":"test"}},{"id":4}]}"#,
    ))?
    .unwrap();
    assert_eq!(list[0].id, 9);
    assert_eq!(list[0].human_type.as_ref().unwrap().id, 21);
    assert_eq!(list[1].id, 4);
    Ok(())
}

#[test]
fn unauthenticated_calls_stop_before_io() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        let creator = client.creativecenter();
        let cid = Cid::new(7)?;
        assert!(
            creator
                .predict_partitions("title", "material", None)
                .await
                .is_err()
        );
        assert!(creator.ai_cover_status(cid, "material", 0).await.is_err());
        assert!(creator.create_ai_cover_task(cid, "material").await.is_err());
        assert!(creator.upload_ai_cover_frame(vec![1, 2, 3]).await.is_err());
        assert!(
            creator
                .upload_ai_cover_audio("unavailable.m4a")
                .await
                .is_err()
        );
        Ok(())
    })
}
