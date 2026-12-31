//! 以平台返回的原稿为基础，只应用调用方明确提出的改动。
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

use super::{SubmissionPart, Visibility, check_description, require_text, tag_list};
use crate::creativecenter::SubmissionTopic;
use crate::ids::{Aid, Bvid, Cid};
use crate::{BpiError, BpiResult};

/// 仅修改明确给出的字段。传入空简介表示清空，省略简介则保留原来的提及。
#[derive(Default)]
pub struct ArchiveEdit {
    expected: Option<Box<EditableArchive>>,
    title: Option<String>,
    desc: Option<String>,
    tag: Option<String>,
    topic: Option<(u64, String)>,
    cover: Option<String>,
    cover_4_3: Option<String>,
    tid: Option<u32>,
    visibility: Option<Visibility>,
    schedule: Option<ScheduleChange>,
    parts: HashMap<Cid, PartEdit>,
    order: Option<Vec<Cid>>,
    append: Vec<SubmissionPart>,
}

#[derive(Clone, Copy)]
enum ScheduleChange {
    Move(i64),
    Cancel,
}

#[derive(Default)]
struct PartEdit {
    title: Option<String>,
    desc: Option<String>,
}

impl ArchiveEdit {
    /// 开始构造一次编辑。
    pub fn new() -> Self {
        Self::default()
    }

    /// 要求编辑时读到的内容和状态与审核过的原稿一致，避免覆盖其他地方的修改。
    /// 平台读写是两个请求，此检查不会锁定远端稿件。
    pub fn if_unchanged(mut self, original: &EditableArchive) -> Self {
        self.expected = Some(Box::new(original.clone()));
        self
    }

    /// 修改标题。
    pub fn with_title(mut self, title: impl Into<String>) -> BpiResult<Self> {
        let title = title.into();
        require_text("title", &title)?;
        self.title = Some(title);
        Ok(self)
    }

    /// 替换为纯文本简介，会移除原有的提及。
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.desc = Some(description.into());
        self
    }

    /// 替换普通标签，原稿已有话题时会自动保留为首个标签，合计最多十项。
    pub fn with_tags(mut self, tags: &[&str]) -> BpiResult<Self> {
        self.tag = Some(tag_list(tags)?);
        Ok(self)
    }

    /// 给没有话题或活动的原稿添加一个从搜索结果选出的普通话题。
    /// 请先核对话题说明，话题将占用一个标签名额。
    pub fn with_topic(mut self, topic: &SubmissionTopic) -> BpiResult<Self> {
        if topic.id == 0 || topic.mission_id != 0 || self.topic.is_some() {
            return Err(BpiError::invalid_parameter(
                "topic_id",
                "编辑时请选择一个未关联活动的有效话题",
            ));
        }
        let name = tag_list(&[&topic.name])?;
        self.topic = Some((topic.id, name));
        Ok(self)
    }

    /// 更换播放页的 16:9 封面，保留原有的 4:3 封面。
    pub fn with_cover(mut self, url: impl Into<String>) -> BpiResult<Self> {
        let url = url.into();
        require_text("cover", &url)?;
        self.cover = Some(url);
        Ok(self)
    }

    /// 更换列表页的 4:3 封面，保留原有的 16:9 封面。
    pub fn with_cover_4_3(mut self, url: impl Into<String>) -> BpiResult<Self> {
        let url = url.into();
        require_text("cover43", &url)?;
        self.cover_4_3 = Some(url);
        Ok(self)
    }

    /// 修改投稿子分区 tid。
    pub fn with_partition(mut self, tid: u32) -> BpiResult<Self> {
        if tid == 0 {
            return Err(BpiError::invalid_parameter("tid", "分区 ID 必须为正数"));
        }
        self.tid = Some(tid);
        Ok(self)
    }

    /// 显式改变可见范围。设为公开可能使原来的私密稿件对外可见。
    pub fn with_visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = Some(visibility);
        self
    }

    /// 修改尚未发布的定时稿件。不能把普通稿件转为定时稿。
    pub fn reschedule(mut self, time: DateTime<Utc>) -> Self {
        self.schedule = Some(ScheduleChange::Move(time.timestamp()));
        self
    }

    /// 关闭尚未发布且允许调整的定时。公开稿可能在审核通过后立即公开。
    /// 此操作不改变可见范围，也不会撤回投稿。
    pub fn cancel_schedule(mut self) -> Self {
        self.schedule = Some(ScheduleChange::Cancel);
        self
    }

    /// 只修改指定 CID 对应的分 P 标题。
    pub fn rename_part(mut self, cid: Cid, title: impl Into<String>) -> BpiResult<Self> {
        let title = title.into();
        require_text("part.title", &title)?;
        self.parts.entry(cid).or_default().title = Some(title);
        Ok(self)
    }

    /// 只修改指定分 P 的说明，空字符串表示清空。
    pub fn with_part_description(mut self, cid: Cid, desc: impl Into<String>) -> Self {
        self.parts.entry(cid).or_default().desc = Some(desc.into());
        self
    }

    /// 按 CID 重排全部已有分 P。必须列出每个原分 P 一次，新增分 P 仍追加到末尾。
    pub fn reorder_parts(mut self, order: &[Cid]) -> BpiResult<Self> {
        if order.is_empty() || order.iter().collect::<HashSet<_>>().len() != order.len() {
            return Err(BpiError::invalid_parameter(
                "order",
                "分 P 顺序不能为空或含重复项",
            ));
        }
        self.order = Some(order.to_vec());
        Ok(self)
    }

    /// 向原稿末尾追加分 P。
    pub fn append_part(mut self, part: SubmissionPart) -> Self {
        self.append.push(part);
        self
    }

    pub(super) fn validate(&self) -> BpiResult<()> {
        if let Some(desc) = &self.desc {
            check_description(desc)?;
        }
        if matches!(self.schedule, Some(ScheduleChange::Move(time)) if time <= Utc::now().timestamp())
        {
            return Err(BpiError::invalid_parameter("dtime", "发布时间必须在未来"));
        }
        if self.title.is_none()
            && self.desc.is_none()
            && self.tag.is_none()
            && self.topic.is_none()
            && self.cover.is_none()
            && self.cover_4_3.is_none()
            && self.tid.is_none()
            && self.visibility.is_none()
            && self.schedule.is_none()
            && self.parts.is_empty()
            && self.order.is_none()
            && self.append.is_empty()
        {
            return Err(BpiError::invalid_parameter("edit", "至少指定一项修改"));
        }
        Ok(())
    }
}

/// 创作中心返回的原稿。保留未建模字段用于完整回传，避免修改标题时覆盖其他设置。
#[derive(Clone, Deserialize)]
pub struct EditableArchive {
    archive: Original,
    videos: Vec<ArchivePart>,
    can_edit_delay: Option<bool>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Original {
    aid: Aid,
    bvid: Bvid,
    title: String,
    tid: u32,
    tag: String,
    desc: String,
    cover: String,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

/// 原稿中的一个分 P。用 CID 作为编辑目标，列表下标会随排序变化。
#[derive(Clone, Deserialize, Serialize)]
pub struct ArchivePart {
    cid: Cid,
    filename: String,
    title: String,
    #[serde(flatten)]
    fields: Map<String, Value>,
}

impl ArchivePart {
    /// 平台返回的素材标识。供视频检测和封面推荐使用，不要记录到日志。
    pub fn filename(&self) -> &str {
        &self.filename
    }

    pub fn cid(&self) -> Cid {
        self.cid
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn description(&self) -> Option<&str> {
        self.fields.get("desc").and_then(Value::as_str)
    }
}

impl EditableArchive {
    /// 是否为互动稿件。缺少标记或未识别的数值均不推断。
    pub fn interactive(&self) -> Option<bool> {
        match self.archive.fields.get("interactive")?.as_i64()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// 创作中心审核状态码，未返回时不推断。
    pub fn state(&self) -> Option<i64> {
        self.archive.fields.get("state")?.as_i64()
    }

    /// 创作中心的状态说明。
    pub fn state_description(&self) -> Option<&str> {
        self.archive.fields.get("state_desc")?.as_str()
    }

    /// 退回原因，可能包含未公开的正文信息。
    pub fn rejection_reason(&self) -> Option<&str> {
        self.archive
            .fields
            .get("reject_reason")?
            .as_str()
            .filter(|s| !s.is_empty())
    }

    /// 原稿是否曾经通过审核。后续修改仍可能在复核中。
    pub fn had_passed(&self) -> Option<bool> {
        self.archive.fields.get("had_passed")?.as_bool()
    }

    /// 原稿的创作声明编号，部分选项为负数。
    pub fn creation_statement_id(&self) -> Option<i64> {
        self.archive
            .fields
            .get("creation_statement")?
            .get("id")?
            .as_i64()
    }

    /// 所属活动编号，0 表示没有活动，None 表示平台没有明确提供。
    pub fn mission_id(&self) -> Option<u64> {
        self.archive.fields.get("mission_id")?.as_u64()
    }

    /// 平台是否允许调整发布时间。未知权限也不尝试改期。
    pub fn can_edit_delay(&self) -> Option<bool> {
        self.can_edit_delay
    }

    /// 当前稿件的 AV 号。
    pub fn aid(&self) -> Aid {
        self.archive.aid
    }
    /// 当前稿件的 BV 号。
    pub fn bvid(&self) -> &Bvid {
        &self.archive.bvid
    }
    /// 当前标题。
    pub fn title(&self) -> &str {
        &self.archive.title
    }
    /// 当前简介。
    pub fn description(&self) -> &str {
        &self.archive.desc
    }
    /// 播放页的 16:9 封面地址。
    pub fn cover(&self) -> &str {
        &self.archive.cover
    }
    /// 列表页的 4:3 封面地址，未设置或未返回时为 None。
    pub fn cover_4_3(&self) -> Option<&str> {
        self.archive
            .fields
            .get("cover43")
            .and_then(Value::as_str)
            .filter(|url| !url.trim().is_empty())
    }
    /// 当前标签。
    pub fn tags(&self) -> &str {
        &self.archive.tag
    }

    /// 作者端回读的话题编号，未设置或未返回时为 None。
    pub fn topic_id(&self) -> Option<u64> {
        self.archive
            .fields
            .get("topic_id")?
            .as_u64()
            .filter(|&id| id != 0)
    }

    /// 作者端回读的话题名称，不根据普通标签推断。
    pub fn topic_name(&self) -> Option<&str> {
        self.archive
            .fields
            .get("topic_name")?
            .as_str()
            .filter(|name| !name.is_empty())
    }
    /// 现有分 P 数量。
    pub fn part_count(&self) -> usize {
        self.videos.len()
    }

    /// 平台返回的分 P 顺序。
    pub fn parts(&self) -> &[ArchivePart] {
        &self.videos
    }

    /// 现有子分区 ID。
    pub fn partition_id(&self) -> u32 {
        self.archive.tid
    }

    /// 平台未明确返回可见范围时不推断为公开。
    pub fn visibility(&self) -> Option<Visibility> {
        match self.archive.fields.get("is_only_self")?.as_u64()? {
            0 => Some(Visibility::Public),
            1 => Some(Visibility::SelfOnly),
            _ => None,
        }
    }

    /// 原稿设置的定时时刻，不代表平台已受理新的发布时间。
    pub fn scheduled_time(&self) -> Option<DateTime<Utc>> {
        let ts = self.archive.fields.get("dtime")?.as_i64()?;
        if ts <= 0 {
            return None;
        }
        DateTime::from_timestamp(ts, 0)
    }

    /// 核对投稿内容、审核状态、发布时间及分 P 身份。浏览量等实时统计不参与比较。
    pub fn same_revision(&self, other: &Self) -> bool {
        let a = &self.archive;
        let b = &other.archive;
        a.aid == b.aid
            && a.bvid == b.bvid
            && a.title == b.title
            && a.tid == b.tid
            && a.tag == b.tag
            && a.desc == b.desc
            && a.cover == b.cover
            && self.can_edit_delay == other.can_edit_delay
            && [
                "mid",
                "state",
                "state_desc",
                "had_passed",
                "reject_reason",
                "is_only_self",
                "dtime",
                "cover43",
                "topic_id",
                "topic_name",
                "topic_detail",
                "mission_id",
                "creation_statement",
                "human_type2",
                "recreate",
                "copyright",
                "source",
                "no_reprint",
                "desc_v2",
                "desc_format_id",
                "up_close_reply",
                "up_close_danmu",
                "up_selection_reply",
                "subtitle",
                "dynamic",
                "interactive",
                "season_id",
            ]
            .iter()
            .all(|key| a.fields.get(*key) == b.fields.get(*key))
            && self.videos.len() == other.videos.len()
            && self.videos.iter().zip(&other.videos).all(|(left, right)| {
                left.cid == right.cid
                    && left.filename == right.filename
                    && left.title == right.title
                    && left.description() == right.description()
            })
    }

    /// 检查本次修改能否应用到已读取的原稿，不联网或返回内部投稿字段。
    pub fn check_edit(&self, edit: ArchiveEdit) -> BpiResult<()> {
        self.clone().into_edit(edit).map(|_| ())
    }

    pub(super) fn original_fields(&self) -> &Map<String, Value> {
        &self.archive.fields
    }

    pub(super) fn author_id(&self) -> Option<u64> {
        self.archive
            .fields
            .get("mid")
            .and_then(Value::as_u64)
            .filter(|&id| id != 0)
    }

    pub(super) fn validate(&self, expected: &Bvid) -> BpiResult<()> {
        let mut cids = HashSet::new();
        let mut names = HashSet::new();
        if self.bvid() != expected
            || self.videos.is_empty()
            || self.videos.iter().any(|part| {
                part.filename.trim().is_empty()
                    || !cids.insert(part.cid)
                    || !names.insert(&part.filename)
            })
        {
            return Err(BpiError::unsupported_response(
                "原稿身份不符或分 P 不完整，已停止编辑",
            ));
        }
        Ok(())
    }

    fn apply_parts(&mut self, edit: &ArchiveEdit) -> BpiResult<()> {
        let mut existing: HashSet<_> = self.videos.iter().map(ArchivePart::cid).collect();
        if existing.len() != self.videos.len()
            || edit.parts.keys().any(|cid| !existing.contains(cid))
        {
            return Err(BpiError::invalid_parameter(
                "cid",
                "分 P 已变化，请重新读取原稿",
            ));
        }
        if let Some(order) = &edit.order {
            if order.len() != existing.len() || order.iter().any(|cid| !existing.contains(cid)) {
                return Err(BpiError::invalid_parameter(
                    "order",
                    "排序与原稿不符，请重新读取全部分 P",
                ));
            }
            let positions: HashMap<_, _> = order
                .iter()
                .copied()
                .enumerate()
                .map(|(i, cid)| (cid, i))
                .collect();
            self.videos.sort_by_key(|part| positions[&part.cid]);
        }
        for part in &mut self.videos {
            if let Some(changes) = edit.parts.get(&part.cid) {
                if let Some(title) = &changes.title {
                    part.title.clone_from(title);
                }
                if let Some(desc) = &changes.desc {
                    part.fields.insert("desc".into(), json!(desc));
                }
            }
        }
        let mut names: HashSet<_> = self.videos.iter().map(|p| &p.filename).collect();
        if edit.append.iter().any(|p| {
            p.filename.trim().is_empty() || !names.insert(&p.filename) || !existing.insert(p.cid)
        }) {
            return Err(BpiError::invalid_parameter(
                "videos",
                "追加的分 P 素材缺失或重复",
            ));
        }
        Ok(())
    }

    pub(super) fn into_edit(mut self, edit: ArchiveEdit) -> BpiResult<Value> {
        edit.validate()?;
        if edit
            .expected
            .as_deref()
            .is_some_and(|reviewed| !self.same_revision(reviewed))
        {
            return Err(BpiError::invalid_parameter(
                "archive",
                "原稿已变化，请重新核对",
            ));
        }
        if edit.schedule.is_some()
            && (self.can_edit_delay() != Some(true)
                || self.scheduled_time().is_none_or(|time| time <= Utc::now()))
        {
            return Err(BpiError::invalid_parameter(
                "dtime",
                "只能调整平台允许改期且尚未发布的定时稿件",
            ));
        }
        self.apply_parts(&edit)?;
        let mut original = self.archive;
        let fields = &mut original.fields;
        for field in ["limited_free", "csrf", "csrf_token"] {
            fields.remove(field);
        }
        // 原稿包含分区名称及二创权限等展示信息，编辑接口只接收编号和开关。
        for (key, member) in [("human_type2", "id"), ("recreate", "switch")] {
            if let Some(value) = fields.get_mut(key).filter(|v| !v.is_null()) {
                let number = value.get(member).and_then(Value::as_i64).ok_or_else(|| {
                    BpiError::unsupported_response("无法确认原稿的分区或二创设置")
                })?;
                *value = json!(number);
            }
        }
        fields.insert("new_web_edit".into(), json!(1));
        fields.insert("web_os".into(), json!(1));
        // 网页编辑即使只改标题也显式保留话题关联。原稿未记录来源时不虚构搜索来源。
        fields.insert("topic_grey".into(), json!(1));
        if let Some(id) = fields
            .get("topic_id")
            .and_then(Value::as_u64)
            .filter(|&id| id > 0)
        {
            let detail = fields.entry("topic_detail").or_insert_with(|| json!({}));
            let detail = detail
                .as_object_mut()
                .ok_or_else(|| BpiError::unsupported_response("原稿话题详情异常"))?;
            detail.insert("from_topic_id".into(), json!(id));
        }
        if let Some(tid) = edit.tid {
            original.tid = tid;
        }
        if let Some(visibility) = edit.visibility {
            fields.insert("is_only_self".into(), json!(visibility.code()));
        }
        match edit.schedule {
            Some(ScheduleChange::Move(ts)) => {
                fields.insert("dtime".into(), json!(ts));
            }
            Some(ScheduleChange::Cancel) => {
                // 与投稿页关闭定时开关一致，编辑请求中省略原时间。
                fields.remove("dtime");
            }
            None => {}
        }
        if let Some(title) = edit.title {
            original.title = title;
        }
        if let Some(tag) = edit.tag {
            original.tag = super::replace_tags(fields, tag)?;
        }
        if let Some((id, name)) = edit.topic {
            if fields.get("mission_id").and_then(Value::as_u64) != Some(0)
                || fields.get("topic_id").and_then(Value::as_u64) != Some(0)
            {
                return Err(BpiError::unsupported_response(
                    "未能确认原稿没有关联话题或活动，已停止编辑",
                ));
            }
            super::add_search_topic(fields, &mut original.tag, id, &name)?;
            fields.insert("topic_name".into(), Value::String(name));
        }
        if let Some(cover) = edit.cover {
            original.cover = cover;
        }
        if let Some(cover) = edit.cover_4_3 {
            fields.insert("cover43".into(), Value::String(cover));
        }
        if let Some(desc) = edit.desc {
            if fields.get("desc_v2").is_some_and(|v| !v.is_null()) {
                fields.insert(
                    "desc_v2".into(),
                    if desc.is_empty() {
                        json!([])
                    } else {
                        json!([{"raw_text":desc,"type":1,"biz_id":""}])
                    },
                );
            }
            original.desc = desc;
        } else if let Some(items) = fields.get_mut("desc_v2").and_then(Value::as_array_mut) {
            for item in items {
                if let Some(obj) = item.as_object_mut()
                    && let Some(kind) = obj.remove("type_id")
                {
                    obj.entry("type").or_insert(kind);
                }
            }
        }
        let mut parts = self
            .videos
            .into_iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<_>, _>>()?;
        for part in edit.append {
            // 网页编辑对新旧分 P 都提交上传时分配的 CID。
            parts.push(serde_json::to_value(part)?);
        }
        fields.insert("videos".into(), Value::Array(parts));
        Ok(serde_json::to_value(original)?)
    }
}
