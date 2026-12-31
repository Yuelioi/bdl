use super::*;
use crate::ids::Bvid;
use crate::probe::contract::HttpMethod;
use crate::probe::endpoint_contract::{ApiRisk, ContractStatus, EndpointContract};
use crate::{BpiClient, BpiResult};
use bytes::Bytes;
use std::collections::BTreeMap;

#[test]
fn publishing_requests_match_probed_private_read_contracts() -> BpiResult<()> {
    use PublishingQuery::*;
    let client = BpiClient::builder().cookie("SESSDATA=test_only").build()?;
    let creator = client.creativecenter();
    let id = Bvid::new("BV0000000001")?;
    for (kind, query) in [
        ("upload-templates", Templates),
        ("submission-categories", Categories),
        ("check-tag", Check("  SDK  ")),
        (
            "recommend-tags",
            Recommend {
                title: "Rust SDK",
                tid: 122,
            },
        ),
        (
            "search-topics",
            Topics {
                keywords: "Python",
                offset: 0,
                page_size: 2,
            },
        ),
        ("editable-archive", View(&id)),
    ] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/contracts/creativecenter/publishing-read")
            .join(kind);
        let bytes = std::fs::read(dir.join("contract.json")).unwrap();
        let contract = EndpointContract::from_slice(&bytes)?;
        assert_eq!(contract.risk, Some(ApiRisk::PrivateRead));
        assert_eq!(contract.status, Some(ContractStatus::Probed));
        assert_eq!(contract.request.method, HttpMethod::Get);
        let request = creator.publishing_request(query)?.build()?;
        assert_eq!(request.method(), reqwest::Method::GET);
        assert!(request.headers().contains_key(reqwest::header::COOKIE));
        let mut url = request.url().clone();
        let mut pairs: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
        if kind == "editable-archive" {
            assert!(pairs.remove("t").unwrap().parse::<i64>().unwrap() > 0);
        }
        url.set_query(None);
        assert_eq!(url.as_str(), contract.request.url.as_str());
        assert_eq!(pairs, contract.request.query);
        let case = contract
            .cases
            .iter()
            .find(|c| c.name == "anonymous")
            .unwrap();
        let body =
            Bytes::from(std::fs::read(dir.join(case.response.fixture.as_ref().unwrap())).unwrap());
        assert!(
            wire::payload::<serde_json::Value>(&body)
                .unwrap_err()
                .requires_login()
        );
    }
    Ok(())
}

#[test]
fn invalid_inputs_or_missing_cookie_stop_before_get() -> BpiResult<()> {
    wire::offline(async {
        let client = BpiClient::new()?;
        let c = client.creativecenter();
        assert!(matches!(
            c.upload_templates().await,
            Err(BpiError::Auth { .. })
        ));
        assert!(matches!(
            c.submission_categories().await,
            Err(BpiError::Auth { .. })
        ));
        assert!(matches!(
            c.check_tag("a,b").await,
            Err(BpiError::InvalidParameter { field: "tag", .. })
        ));
        assert!(matches!(
            c.recommend_tags("配置演示", 0).await,
            Err(BpiError::InvalidParameter {
                field: "subtype_id",
                ..
            })
        ));
        assert!(matches!(
            c.search_topics("Rust", 0, 0).await,
            Err(BpiError::InvalidParameter {
                field: "page_size",
                ..
            })
        ));
        assert!(matches!(
            c.search_topics(" ", 0, 10).await,
            Err(BpiError::InvalidParameter {
                field: "keywords",
                ..
            })
        ));
        Ok(())
    })
}

fn parse<T: serde::de::DeserializeOwned>(body: &str) -> BpiResult<T> {
    wire::payload(&Bytes::copy_from_slice(body.as_bytes()))?.ok_or(BpiError::MissingData)
}

#[test]
fn tag_rejections_are_not_confused_with_http_success() -> BpiResult<()> {
    let ok: TagCheck = parse(r#"{"code":0,"data":{"code":0,"content":""}}"#)?;
    assert!(ok.is_available());
    let no: TagCheck = parse(r#"{"code":0,"data":{"code":1,"content":"不可用"}}"#)?;
    assert!(!no.is_available());
    let err = parse::<TagCheck>(r#"{"code":16025,"data":{"code":0,"content":""}}"#)
        .err()
        .unwrap();
    assert_eq!(err.code(), Some(16025));
    Ok(())
}

#[test]
fn publishing_models_keep_ids_and_search_cursor_distinct() -> BpiResult<()> {
    let templates: Vec<UploadTemplate> = parse(
        r#"{"code":0,"data":[{"tid":3,"name":"测试","typeid":14,"title":"","tags":"演示","description":"","copyright":1,"is_default":0}]}"#,
    )?;
    assert_eq!((templates[0].id, templates[0].partition_id), (3, 14));
    let cats: CategoryResponse =
        parse(r#"{"code":0,"data":{"type_list":[{"id":8,"name":"分类"}]}}"#)?;
    assert_eq!(cats.type_list[0].id, 8);
    let tags: Vec<RecommendedTag> = parse(r#"{"code":0,"data":[{"tag":"演示","checked":0}]}"#)?;
    assert_eq!(tags[0].tag, "演示");
    let result: TopicResponse = parse(
        r#"{"code":0,"data":{"result":{"topics":[{"id":8,"name":"演示","description":"测试","mission_id":17}],"page_info":{"offset":7,"has_more":true},"tips":"活动说明"}}}"#,
    )?;
    let page = result.result;
    assert_eq!((page.topics[0].id, page.topics[0].mission_id), (8, 17));
    assert!(page.page_info.has_more);
    assert_eq!(page.tips, "活动说明");
    let client = BpiClient::builder().cookie("SESSDATA=test_only").build()?;
    let request = client
        .creativecenter()
        .publishing_request(PublishingQuery::Topics {
            keywords: "A+B & C",
            offset: page.page_info.offset,
            page_size: 10,
        })?
        .build()?;
    let params: BTreeMap<_, _> = request.url().query_pairs().collect();
    assert_eq!(params["offset"], "7");
    assert_eq!(params["keywords"], "A+B & C");
    Ok(())
}

/// 仅执行只读查询。任何步骤失败即停止，禁止把错误正文或用户内容交给测试日志。
#[ignore = "需明确允许读取普通账号本人的指定稿件和投稿设置"]
#[tokio::test]
async fn live_creator_reads() -> Result<(), String> {
    use crate::{Account, AccountProfile};
    if std::env::var("BPI_LIVE_TEST").as_deref() != Ok("1") {
        return Err("需要显式设置 BPI_LIVE_TEST=1".into());
    }
    let bvid = Bvid::new(std::env::var("BPI_VIDEO_BVID").map_err(|_| "请指定 BPI_VIDEO_BVID")?)
        .map_err(|_| "BV 号无效")?;
    let path = std::env::var_os("BPI_ACCOUNT_PATH").ok_or("请指定 BPI_ACCOUNT_PATH")?;
    let account = Account::load_profile_from_path(path, AccountProfile::Normal)
        .map_err(|_| "无法读取普通账号配置")?;
    let client = BpiClient::builder()
        .account(account)
        .build()
        .map_err(|_| "无法配置普通账号")?;
    let creator = client.creativecenter();
    let status = |step: &'static str| {
        move |e: BpiError| {
            format!(
                "{step} 失败，HTTP {:?}，业务码 {:?}，解码失败 {}",
                e.http_status(),
                e.code(),
                e.response_body().is_some()
            )
        }
    };
    creator
        .editable_archive(&bvid)
        .await
        .map_err(status("editable_archive"))?;
    creator
        .upload_templates()
        .await
        .map_err(status("upload_templates"))?;
    creator
        .submission_categories()
        .await
        .map_err(status("submission_categories"))?;
    creator
        .check_tag("SDK")
        .await
        .map_err(status("check_tag"))?;
    creator
        .recommend_tags("Rust SDK", 122)
        .await
        .map_err(status("recommend_tags"))?;
    creator
        .search_topics("Python", 0, 2)
        .await
        .map_err(status("search_topics"))?;
    Ok(())
}
