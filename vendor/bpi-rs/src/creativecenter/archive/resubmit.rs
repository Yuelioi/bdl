//! 只把普通稿件的创作内容带到新稿。旧稿件编号、旧上传素材、审核状态、
//! 时间、活动和账号字段不进入新请求。
use super::{Copyright, EditableArchive, SubmissionPart, SubmitParams, Visibility};
use crate::creativecenter::{SubmissionCategory, SubmissionTopic, UploadedVideo};
use crate::{BpiError, BpiResult};
use serde_json::Value;

fn unsupported() -> BpiError {
    BpiError::invalid_parameter(
        "archive",
        "原稿含无法原样复制的内容或设置，请逐项核对后新建投稿",
    )
}

impl EditableArchive {
    /// 网页分类编号，与子分区编号分开。
    pub fn category_id(&self) -> Option<u32> {
        u32::try_from(
            self.original_fields()
                .get("human_type2")?
                .get("id")?
                .as_u64()?,
        )
        .ok()
        .filter(|&id| id != 0)
    }

    /// 1 为自制、2 为转载。缺失时不推断。
    pub fn copyright_code(&self) -> Option<u64> {
        self.original_fields().get("copyright")?.as_u64()
    }

    /// 作者填写的转载来源。
    pub fn source(&self) -> Option<&str> {
        self.original_fields().get("source")?.as_str()
    }

    /// 检查能否将本人普通视频用作重投模板。拒绝活动、互动、合集及富文本提及等特殊稿件。
    pub fn check_resubmission(&self) -> BpiResult<()> {
        self.validate(self.bvid())?;
        let fields = self.original_fields();
        let plain = |key: &str| {
            fields
                .get(key)
                .is_none_or(|v| v.is_null() || v == 0 || v == false)
        };
        if self.mission_id() != Some(0)
            || !["interactive", "season_id", "act_reserve_create"]
                .iter()
                .all(|k| plain(k))
            || fields
                .get("dynamic")
                .is_some_and(|v| !v.is_null() && v != "")
            || self.cover().trim().is_empty()
            || self.tags().split(',').any(|tag| tag.trim() != tag)
            || fields
                .get("human_type2")
                .is_some_and(|v| !v.is_null() && self.category_id().is_none())
            || fields
                .get("recreate")
                .is_some_and(|v| !v.is_null() && v.get("switch").and_then(Value::as_i64).is_none())
            || fields.get("creation_statement").is_some_and(|v| {
                !v.is_null()
                    && self
                        .creation_statement_id()
                        .and_then(|v| i32::try_from(v).ok())
                        .is_none()
            })
        {
            return Err(unsupported());
        }
        match (
            self.copyright_code(),
            self.source().is_some_and(|s| !s.trim().is_empty()),
        ) {
            (Some(1), false) | (Some(2), true) => {}
            _ => return Err(unsupported()),
        }
        match (
            fields.get("topic_id").and_then(Value::as_u64),
            self.topic_name(),
        ) {
            (Some(0), None) => {}
            (Some(id), Some(name)) if id != 0 && self.tags().split(',').next() == Some(name) => {}
            _ => return Err(unsupported()),
        }
        if let Some(desc) = fields.get("desc_v2").filter(|v| !v.is_null()) {
            let parts = desc.as_array().ok_or_else(unsupported)?;
            let mut plain_text = String::new();
            for part in parts {
                if part.get("type_id").and_then(Value::as_u64) != Some(1) {
                    return Err(unsupported());
                }
                plain_text.push_str(
                    part.get("raw_text")
                        .and_then(Value::as_str)
                        .ok_or_else(unsupported)?,
                );
            }
            if !parts.is_empty() && plain_text != self.description() {
                return Err(unsupported());
            }
        }
        super::tag_list(&self.tags().split(',').collect::<Vec<_>>())?;
        super::require_text("title", self.title())?;
        super::check_description(self.description())
    }

    /// 按原顺序为每个分 P 传入新上传的素材，并重新选择可见范围。
    /// 原排期不会沿用，如需定时请再调用 [SubmitParams::scheduled_at]。
    pub fn resubmission(
        &self,
        videos: Vec<UploadedVideo>,
        visibility: Visibility,
    ) -> BpiResult<SubmitParams> {
        self.check_resubmission()?;
        if videos.len() != self.part_count()
            || videos.iter().any(|video| {
                self.parts()
                    .iter()
                    .any(|p| p.cid() == video.cid() || p.filename() == video.filename())
            })
        {
            return Err(BpiError::invalid_parameter(
                "videos",
                "请按原分 P 顺序提供相同数量的全新素材",
            ));
        }
        let mut parts = videos.into_iter().zip(self.parts()).map(|(video, old)| {
            Ok::<_, BpiError>(
                SubmissionPart::new(video, old.title())?
                    .with_description(old.description().unwrap_or_default()),
            )
        });
        let copyright = match self.copyright_code() {
            Some(1) => Copyright::Original,
            Some(2) => Copyright::Repost(self.source().ok_or_else(unsupported)?.to_owned()),
            _ => return Err(unsupported()),
        };
        let mut params = SubmitParams::new(
            parts.next().ok_or_else(unsupported)??,
            self.title(),
            self.partition_id(),
            &self.tags().split(',').collect::<Vec<_>>(),
            copyright,
            visibility,
        )?
        .with_cover(self.cover())
        .with_description(self.description());
        for part in parts {
            params = params.with_part(part?);
        }
        if let Some(cover) = self.cover_4_3() {
            params = params.with_cover_4_3(cover)?;
        }
        if let Some(id) = self.creation_statement_id().filter(|v| *v != 0) {
            params =
                params.with_creation_statement(i32::try_from(id).map_err(|_| unsupported())?)?;
        }
        if let Some(id) = self.category_id() {
            params = params.with_category(&SubmissionCategory {
                id,
                name: String::new(),
            })?;
        }
        if let (Some(id), Some(name)) = (self.topic_id(), self.topic_name()) {
            params = params.with_topic(&SubmissionTopic {
                id,
                name: name.to_owned(),
                description: String::new(),
                mission_id: 0,
            })?;
        }
        let fields = self.original_fields();
        if let Some(switch) = fields
            .get("recreate")
            .and_then(|v| v.get("switch"))
            .and_then(Value::as_i64)
        {
            params.options.insert("recreate".into(), switch.into());
        }
        for key in [
            "no_reprint",
            "desc_format_id",
            "no_disturbance",
            "dolby",
            "lossless_music",
            "up_selection_reply",
            "up_close_reply",
            "up_close_danmu",
        ] {
            if let Some(value) = fields.get(key).filter(|v| !v.is_null()) {
                if !value.is_boolean() && !value.is_i64() {
                    return Err(unsupported());
                }
                params.options.insert(key.into(), value.clone());
            }
        }
        params.validate()?;
        Ok(params)
    }
}
