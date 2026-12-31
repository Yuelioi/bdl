use super::*;
use crate::{
    BpiClient,
    creativecenter::{Copyright, SubmissionPart, UploadedVideo},
};
fn part(id: u64) -> BpiResult<SubmissionPart> {
    SubmissionPart::new(
        UploadedVideo {
            filename: format!("sample{id}"),
            cid: Cid::new(id)?,
        },
        "单段",
    )
}
fn params() -> BpiResult<SubmitParams> {
    SubmitParams::new(
        part(33)?,
        "演示",
        173,
        &["工具"],
        Copyright::Original,
        Visibility::SelfOnly,
    )
}
fn sample() -> Value {
    json!({"id":42,"title":"原稿","desc":"内容","is_only_self":1,"topic_id":21,"topic_name":"话题","tag":"话题,旧","cover43":"list","keep":4,"videos":[{"cid":51,"filename":"source","title":"原稿"}]})
}
#[test]
fn draft_writes_never_use_submission_routes() -> BpiResult<()> {
    let c = BpiClient::builder()
        .cookie("DedeUserID=7; SESSDATA=mock_session; bili_jct=test_csrf; buvid3=mock_device")
        .build()?;
    let client = c.creativecenter();
    let body = draft_body(&params()?)?;
    assert_eq!(body["is_only_self"], 1);
    assert_eq!(body["videos"][0]["cid"], 33);
    assert!(body.get("interactive").is_none());
    assert!(body.get("id").is_none());
    for (url, path) in [
        (ADD, "/x/vupre/web/draft/add"),
        (UPDATE, "/x/vupre/web/draft/update"),
    ] {
        let req =
            CreativeCenterClient::draft_post(&client.client.session(), url, &body)?.build()?;
        assert_eq!(req.url().path(), path);
        assert_eq!(req.method(), reqwest::Method::POST);
        assert!(
            req.url()
                .query_pairs()
                .any(|(k, v)| k == "csrf" && v == "test_csrf")
        );
        assert!(!body.to_string().contains("test_csrf"));
    }
    assert!(draft_body(&params()?.with_part(part(66)?)).is_err());
    Ok(())
}
#[test]
fn update_preserves_material_and_private_fields() -> BpiResult<()> {
    let mut original = sample();
    original["csrf"] = json!("remove");
    original["videos"][0]["pre_command"] = json!("discard");
    original["creation_statement_id"] = json!(0);
    original["creation_statement"] = json!({"id":1});
    let item: VideoDraft = serde_json::from_value(original)?;
    assert_eq!(item.creation_statement_id(), Some(1));
    assert!(item.check_id(22).is_err());
    assert_eq!(item.visibility(), Some(Visibility::SelfOnly));
    let edit = DraftEdit::new()
        .with_title("更新")?
        .with_description("修订")
        .with_tags(&["新"])?;
    let body = apply_edit(item, edit)?;
    assert_eq!(body["id"], 42);
    assert_eq!(body["title"], "更新");
    assert_eq!(body["desc"], "修订");
    assert_eq!(body["videos"][0]["title"], "更新");
    assert_eq!(body["videos"][0]["cid"], 51);
    assert!(body["videos"][0].get("pre_command").is_none());
    assert_eq!(body["creation_statement"]["id"], 1);
    assert_eq!(body["tag"], "话题,新");
    assert_eq!(body["is_only_self"], 1);
    assert_eq!(body["cover43"], "list");
    assert_eq!(body["keep"], 4);
    assert!(body.get("csrf").is_none());
    Ok(())
}
#[test]
fn accepted_without_an_id_requires_a_list_lookup() -> BpiResult<()> {
    let body = bytes::Bytes::from_static(br#"{"code":0,"data":null}"#);
    let receipt: DraftReceipt = wire::payload(&body)?.unwrap_or_default();
    assert!(receipt.id.is_none());
    let rows: Vec<DraftSummary> = serde_json::from_value(json!([
        {"id":1,"cid":2,"title":"同名"},{"id":3,"cid":4,"title":"同名"}
    ]))?;
    let wanted = Cid::new(4)?;
    assert_eq!(rows.iter().find(|d| d.cid == Some(wanted)).unwrap().id, 3);
    Ok(())
}
#[test]
fn no_network_for_invalid_drafts() -> BpiResult<()> {
    let mut bad = sample();
    bad["videos"] = json!([]);
    assert!(
        apply_edit(
            serde_json::from_value(bad)?,
            DraftEdit::new().with_description("更新")
        )
        .is_err()
    );
    wire::offline(async {
        let client = BpiClient::new()?;
        let creator = client.creativecenter();
        assert!(creator.draft(0).await.is_err());
        assert!(creator.drafts().await.is_err());
        assert!(creator.save_draft(&params()?).await.is_err());
        assert!(creator.update_draft(1, DraftEdit::new()).await.is_err());
        Ok(())
    })
}
