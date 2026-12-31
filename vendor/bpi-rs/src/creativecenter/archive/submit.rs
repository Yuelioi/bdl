//! 构造新稿和分 P 的提交参数。
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

use super::{check_description, require_text, tag_list};
use crate::creativecenter::{SubmissionCategory, SubmissionTopic, UploadedVideo};
use crate::ids::Cid;
use crate::{BpiError, BpiResult};

/// 投稿时需要明确声明视频来源。
pub enum Copyright {
    /// 自制。
    Original,
    /// 转载，必须填写实际来源。
    Repost(String),
}

/// 新稿件的可见范围。调用方必须明确选择。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// 公开发布。
    Public,
    /// 请求平台设为仅自己可见。
    SelfOnly,
}

impl Visibility {
    pub(super) fn code(self) -> u8 {
        u8::from(self == Self::SelfOnly)
    }
}

/// 一个已上传的分 P。顺序由添加到稿件的顺序决定。
#[derive(Serialize)]
pub struct SubmissionPart {
    pub(super) cid: Cid,
    pub(super) filename: String,
    title: String,
    desc: String,
}

impl SubmissionPart {
    /// 使用上传返回的素材创建分 P。
    pub fn new(video: UploadedVideo, title: impl Into<String>) -> BpiResult<Self> {
        let title = title.into();
        require_text("part.title", &title)?;
        Ok(Self {
            cid: video.cid,
            filename: video.filename,
            title,
            desc: String::new(),
        })
    }

    /// 设置本分 P 的说明。
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.desc = description.into();
        self
    }
}

/// 新稿件。必填字段在构造时检查，不会根据文件名猜测版权或分区。
#[derive(Serialize)]
pub struct SubmitParams {
    copyright: u8,
    is_only_self: u8,
    #[serde(flatten)]
    pub(super) options: Map<String, Value>,
    source: String,
    tid: u32,
    title: String,
    cover: String,
    desc: String,
    tag: String,
    videos: Vec<SubmissionPart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dtime: Option<i64>,
}

impl SubmitParams {
    /// 指定首个分 P、标题、分区 ID、标签、版权和可见范围。
    pub fn new(
        first: SubmissionPart,
        title: impl Into<String>,
        tid: u32,
        tags: &[&str],
        copyright: Copyright,
        visibility: Visibility,
    ) -> BpiResult<Self> {
        let title = title.into();
        require_text("title", &title)?;
        if tid == 0 {
            return Err(BpiError::invalid_parameter("tid", "分区 ID 必须为正数"));
        }
        let (copyright, source) = match copyright {
            Copyright::Original => (1, String::new()),
            Copyright::Repost(source) => {
                require_text("source", &source)?;
                (2, source)
            }
        };
        // 普通视频的 Web 投稿参数。无需创建动态或预约活动。
        let options = Map::from_iter([
            ("desc_format_id".into(), json!(9999)),
            ("dynamic".into(), json!("")),
            ("interactive".into(), json!(0)),
            ("act_reserve_create".into(), json!(0)),
            ("no_disturbance".into(), json!(0)),
            ("subtitle".into(), json!({"open": 0, "lan": ""})),
            ("dolby".into(), json!(0)),
            ("lossless_music".into(), json!(0)),
            ("up_selection_reply".into(), json!(false)),
            ("up_close_reply".into(), json!(false)),
            ("up_close_danmu".into(), json!(false)),
            ("web_os".into(), json!(3)),
        ]);
        Ok(Self {
            copyright,
            is_only_self: visibility.code(),
            options,
            source,
            tid,
            title,
            tag: tag_list(tags)?,
            cover: String::new(),
            desc: String::new(),
            videos: vec![first],
            dtime: None,
        })
    }

    /// 设置播放页的 16:9 封面，使用已上传的图片地址。
    pub fn with_cover(mut self, url: impl Into<String>) -> Self {
        self.cover = url.into();
        self
    }

    /// 设置列表页的 4:3 封面，使用单独上传的图片地址。
    pub fn with_cover_4_3(mut self, url: impl Into<String>) -> BpiResult<Self> {
        let url = url.into();
        require_text("cover43", &url)?;
        self.options.insert("cover43".into(), Value::String(url));
        Ok(self)
    }

    /// 设置稿件简介。
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.desc = description.into();
        self
    }

    /// 使用创作中心当前提供的创作声明编号。部分选项为负数，0 表示未选择。
    pub fn with_creation_statement(mut self, id: i32) -> BpiResult<Self> {
        if id == 0 {
            return Err(BpiError::invalid_parameter(
                "creation_statement",
                "请选择有效的创作声明",
            ));
        }
        self.options
            .insert("creation_statement".into(), json!({ "id": id }));
        Ok(self)
    }

    /// 在末尾增加分 P。
    pub fn with_part(mut self, part: SubmissionPart) -> Self {
        self.videos.push(part);
        self
    }

    /// 指定定时发布的 UTC 时刻。允许的预约范围由平台判定。
    pub fn scheduled_at(mut self, time: DateTime<Utc>) -> Self {
        self.dtime = Some(time.timestamp());
        self
    }

    /// 选择网页端新分区，保留投稿所需的子分区 tid。
    pub fn with_category(mut self, category: &SubmissionCategory) -> BpiResult<Self> {
        if category.id == 0 {
            return Err(BpiError::invalid_parameter("human_type2", "请选择有效分区"));
        }
        self.options
            .insert("human_type2".into(), json!(category.id));
        Ok(self)
    }

    /// 选择搜索到的投稿话题及其关联活动。话题占用一个标签名额。
    pub fn with_topic(mut self, topic: &SubmissionTopic) -> BpiResult<Self> {
        super::add_search_topic(&mut self.options, &mut self.tag, topic.id, &topic.name)?;
        self.options
            .insert("mission_id".into(), json!(topic.mission_id));
        Ok(self)
    }

    /// 提交前在本地检查稿件简介、发布时间和素材标识，不发请求。
    pub fn validate(&self) -> BpiResult<()> {
        check_description(&self.desc)?;
        if self
            .dtime
            .is_some_and(|time| time <= Utc::now().timestamp())
        {
            return Err(BpiError::invalid_parameter(
                "dtime",
                "定时发布必须选择未来的时间",
            ));
        }
        let mut names = HashSet::new();
        let mut cids = HashSet::new();
        for part in &self.videos {
            if part.filename.trim().is_empty()
                || !names.insert(&part.filename)
                || !cids.insert(part.cid)
            {
                return Err(BpiError::invalid_parameter("videos", "分 P 素材缺失或重复"));
            }
        }
        Ok(())
    }
}
