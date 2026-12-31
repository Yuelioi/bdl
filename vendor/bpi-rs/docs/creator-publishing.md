# 视频上传、投稿与编辑

启用 `creativecenter` 功能后，通过 `client.creativecenter()` 操作本人稿件。示例中的 `client` 由调用方传入，必须已设置本人的有效登录态。SDK 不会读取浏览器、自动登录或持久化凭据。

**先确定你要停在哪一步。** 仅需备稿时，上传素材后调用 `save_draft` 即可。投递需要另外调用 `submit`，即使选择仅自己可见也会送审。改已投稿的内容请用 `edit_archive`，可能触发复核。请勿把未公开素材、登录凭据、签名链接或原始回执写入日志。

| 操作 | 方法 | 风险 |
| --- | --- | --- |
| 查询模板、新分区 | `upload_templates`、`submission_categories` | `private-read`，模板可能含未发布文案 |
| 查投稿资格、可选声明 | `submission_permissions`、`submission_options` | `private-read`，权限取决于当前账号 |
| 获取推荐、检查标签和标题 | `recommend_tags`、`recommend_tags_with_context`、`check_tag`、`precheck_title` | `private-read`，会发送提供的文案和素材信息 |
| 搜索、推荐和核对话题 | `search_topics`、`recommend_topics`、`topic_info`、`check_topic_partition`、`topic_mission` | `private-read`，不会报名活动 |
| 预测分区、检查视频 | `predict_partitions`、`check_video` | `private-read`，会发送素材标识或媒体探测信息 |
| 读取草稿 | `drafts`、`draft` | `private-read`，包含未发布内容 |
| 保存或更新单 P 云草稿 | `save_draft`、`update_draft` | `mutating`，写入本人草稿箱 |
| 检查封面任务 | `ai_cover_status` | `private-read`，只查一次 |
| 上传推荐素材 | `upload_ai_cover_audio`、`upload_ai_cover_frame` | `mutating`，传输音轨和帧图 |
| 创建或启动推荐 | `create_ai_cover_task`、`start_ai_cover_task` | `mutating`，两项 GET 都会改变任务，可能占用生成次数 |
| 查询 UPOS 上传线路 | `upload_lines` | 只读取可选线路，不申请素材或发送测速数据 |
| 上传视频素材 | `upload_video`、`upload_video_with_progress`、`upload_video_with_options`、`upload_video_resumable`、`upload_video_file` | `mutating`，向平台传输文件 |
| 上传封面 | `upload_cover_file`、`upload_cover` | `mutating`，向平台传输图片 |
| 投递新稿 | `submit` | `mutating`，提交审核，可能公开展示 |
| 读取本人原稿 | `editable_archive` | `private-read`，可能包含未公开信息 |
| 编辑或追加分 P | `edit_archive` | `mutating`，可能重新审核 |

## 先选分区、标签和话题

这些查询都可以在上传文件前单独调用。示例只向创作中心请求推荐和检查结果，返回候选标签供调用方选择。

```no_run
use bpi_rs::{BpiClient, BpiResult};

async fn suggest(client: &BpiClient, title: &str, tid: u32) -> BpiResult<Vec<String>> {
    let creator = client.creativecenter();
    let tags = creator.recommend_tags(title, tid).await?;
    Ok(tags.into_iter().map(|item| item.tag).collect())
}

async fn available(client: &BpiClient, tag: &str) -> BpiResult<bool> {
    Ok(client.creativecenter().check_tag(tag).await?.is_available())
}
```

- `upload_templates()` 读取本人模板。模板的 `id` 是模板编号，`partition_id` 才是可供参考的子分区 `tid`。请单独确认标题、标签、来源和可见范围。
- `submission_categories()` 返回网页端新分区。需要时调用 `params.with_category(&category)?`，它会设置 `human_type2`，并保留构造参数中的 `tid`。
- `check_tag` 每次检查一个标签。外层请求失败会返回 `Err`，成功后再用 `is_available()` 检查内层结果。
- `search_topics("软件", 0, 10)` 从偏移量 0 开始。仅在 `page_info.has_more` 为真时使用返回的 `page_info.offset` 继续查询。选择前请核对话题说明、参与提示和活动规则。新稿调用 `params.with_topic(&topic)?` 会带上话题和关联任务。
- 普通标签与投稿话题分别校验。有些话题名不能直接当普通标签提交。选中的话题会排在标签首位，同名标签只保留一次。超过十个标签时会返回错误，调用方可自行决定保留哪些标签。
- `recommend_topics(TopicRecommendationParams::new(title, tid))` 按标题和子分区推荐，页码 `pn` 从 0 起。部分候选带有活动，推荐结果不会自动应用。
- 选定候选后，依次查 `topic_info(id)` 的 `is_valid`、发起方及 `organizer_notice()`，查 `check_topic_partition(id, tid)` 的 `is_allowed()`，再用 `topic_mission(id)` 核对活动编号、状态和说明。仅添加普通话题时，请确认没有关联活动。
- 主标题、分 P 标题分别用 `precheck_title(title, TitleKind::Archive)` 和 `TitleKind::Part`。用 `is_accepted()` 判断，`TitleCheck::Rejected` 含拒绝码和提示。登录失效等请求错误返回 `Err`。预检通过仍需正式审核。

## 上传后检查素材

单靠标题可能拿不到推荐标签。以下示例使用 `upload_video` 的返回值和可选简介，获取更符合内容的建议。只传平台分配的素材名，避免发送本机路径。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use bpi_rs::creativecenter::{TagContext, UploadedVideo};

async fn suggest_for_video(
    client: &BpiClient, video: &UploadedVideo, title: &str, tid: u32, desc: &str,
) -> BpiResult<Vec<String>> {
    let ctx = TagContext {
        filename: Some(video.filename()),
        description: Some(desc),
        ..Default::default()
    };
    let tags = client.creativecenter().recommend_tags_with_context(title, tid, ctx).await?;
    Ok(tags.into_iter().map(|r| r.tag).collect())
}
```

- 用 `predict_partitions(title, video.filename(), None)` 取得按推荐顺序排列的候选。候选的 `id` 对应子分区 `tid`。只有已经有网页投稿任务编号时才传 `upload_id`，不要传分片上传的会话编号。
- 视频预检需要同一文件的真实探测信息。将投稿页媒体探测器 `bvcGetMediaInfo(file, 0)` 返回的 `meta` 对象交给 `video_check_metadata(video.filename(), 文件字节数, &meta)`，然后调用 `check_video(video.cid(), video.filename(), &metadata)`。SDK 不包含该探测器。直接套用 ffprobe 字段实测未通过，请勿手填成功码。
- `VideoCheck::is_passed()` 仅在 `result_type == 0` 时成立。1 需要确认，2 表示阻止投稿。请先检查 `error_msg`，其他状态也应停下来核实。

## 取得智能封面候选

1. 先从 `submission_options()` 确认 `ai_cover_auth` 和 `aicover_chain`，核对账号可用次数。用 `ai_cover_status(cid, filename, source)` 查看已有任务，`source` 取该账号的通道值。只有状态 0 且确认要生成时才调用 `create_ai_cover_task(cid, filename)` 一次。
2. 状态 1 表示待启动。自行从同一个视频导出音轨和按时间排列的 JPEG 帧。将音轨文件路径交给 `upload_ai_cover_audio`，将每一帧的字节交给 `upload_ai_cover_frame`。保留返回的 `upos://` 和 `bfs://` 素材标识。
3. 用 `AiCoverInput::new(cid, filename, 时长秒数, 网页分区编号, 音轨标识, 帧标识列表)` 组装参数。网页分区编号取 `human_type2`。当通道大于零或任务的 `is_game == Some(1)` 时，通过 `with_source(source, title)` 指定来源与标题。显式调用 `start_ai_cover_task(&input)` 启动。
4. 依照 `next_poll_ms` 的建议间隔查询状态，并由调用方限制等待时间。状态 2 处理中，3 已结束，4 失败。检查 `covers` 中每一项的 `state` 和两种图片地址 `pic`、`pic43`。超时先查询，避免重复消耗次数。SDK 不会自动替换稿件封面。

## 准备素材和投递

`upload_video` 返回已合并的素材。`submit` 会把稿件送审。提交前请核对账号、来源、标签、可见范围和平台要求的内容声明。仅自己可见仍会把文件发给 B 站。

- `Visibility::SelfOnly` 请求仅自己可见。调用前请确认 `submission_permissions().await?.can_only_self == Some(true)`。缺失权限表示未知，无法确认时请停止投稿。
- 从 `submission_options()` 的 `statements()` 查看创作声明，按作品实际内容将对应编号传给 `with_creation_statement`。同时检查 `cover_4_3_allowed` 再选择双封面。SDK 不代选声明。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use bpi_rs::creativecenter::{ArchiveReceipt, Copyright, SubmissionPart, SubmitParams, Visibility};

async fn prepare(client: &BpiClient, tid: u32, statement_id: i32) -> BpiResult<SubmitParams> {
    let creator = client.creativecenter();
    let video = creator.upload_video_with_progress("demo.mp4", |p| {
        println!("已传输 {} / {} 字节", p.uploaded, p.total);
    }).await?;
    let player = creator.upload_cover_file("image/jpeg", "player-16x9.jpg").await?;
    let list = creator.upload_cover_file("image/jpeg", "list-4x3.jpg").await?;
    let part = SubmissionPart::new(video, "演示")?;
    let params = SubmitParams::new(
        part, "工具功能演示", tid, &["软件", "演示"],
        Copyright::Original, Visibility::SelfOnly,
    )?;
    let params = params.with_creation_statement(statement_id)?
        .with_cover(player.url)
        .with_cover_4_3(list.url)?
        .with_description("本期演示软件的基本用法。");
    params.validate()?;
    Ok(params)
}

async fn submit_after_review(client: &BpiClient, params: SubmitParams) -> BpiResult<ArchiveReceipt> {
    client.creativecenter().submit(params).await
}
```

- `upload_cover_file` 明确读取本机文件。`upload_cover` 也可接收纯 Base64 和完整 data URI，图片大小按解码后不超过 20 MiB 检查。不要把不受信任的字符串直接当作文件路径传入。
- [B 站的两种封面](https://www.bilibili.com/opus/1106096748969852979)需要分开设置。播放页用 `with_cover` 指定 16:9 图片，列表页用 `with_cover_4_3` 指定 4:3 图片。SDK 不自动裁剪。
- `validate()` 只在本地检查参数，包括简介长度、重复素材和发布时间。`submit` 会再次检查。标签不能为空或重复，最多十个。
- 多 P 稿件使用 `with_part` 按顺序加入素材。转载须使用 `Copyright::Repost` 指明来源。公开稿选择 `Visibility::Public`。
- 定时稿使用 `scheduled_at` 传入未来的 UTC 时间。平台会继续校验预约范围。
- 上传按服务端指定的分片大小顺序读取。进度达到文件大小后仍需等待合并完成。任一环节失败都不会自动投稿。存储节点使用独立连接池，遵循 SDK 构建器选择的系统、直连或指定代理规则。它不共享业务 Cookie、站内来源头或外部注入的 reqwest 客户端。
- 投稿超时、断线、回执解码失败或没有返回稿件编号时，请先用 `archives_list` 或创作中心核实状态。重复调用可能产生重复稿件。稿件列表的 `ArcAudit.stat` 为 `Option<ArchiveStat>`。统计信息为空时，仍可按稿件编号和分 P 核对，不能据此判定投稿失败。
- 受理后用返回的 BV 号调用 `editable_archive`。私密稿应确认 `visibility() == Some(Visibility::SelfOnly)`，编辑后再核对一次。审核期间匿名查询失败不能单独证明稿件是私密的。

若应用已经核对并打开了视频，可以将同一个 `tokio::fs::File` 交给 `upload_video_file(file, name, options, progress)`。这个方法从头读取文件，不会按路径重新打开。上传期间请勿改写素材。完成后仍需单独确认并调用投稿方法。

## 选择上传线路、并发数和断点续传

默认由平台选择线路，逐片上传。需要并发时可以给 `upload_video_with_options` 传入 `VideoUploadOptions`。并发数允许 1 到 8，内存占用随分片大小和并发数增长。每个分片最多 64 MiB。中断后想保留已传进度，请从第一次上传起使用 `upload_video_resumable`。

```no_run
use bpi_rs::{BpiClient, BpiError, BpiResult};
use bpi_rs::creativecenter::{UploadCheckpoint, UploadedVideo, VideoUploadOptions};

async fn upload(
    client: &BpiClient,
    path: &str,
    cdn: Option<&str>,
    previous: Option<&[u8]>,
    mut save: impl FnMut(&[u8]) -> BpiResult<()>,
) -> BpiResult<UploadedVideo> {
    let creator = client.creativecenter();
    let mut options = VideoUploadOptions::default().with_parallelism(3)?;
    let checkpoint = previous.map(UploadCheckpoint::from_bytes).transpose()?;
    if let Some(name) = cdn {
        let line = creator.upload_lines().await?.into_iter()
            .find(|line| line.cdn() == name)
            .ok_or_else(|| BpiError::invalid_parameter("cdn", "请选择当前可用的线路"))?;
        options = options.with_line(line);
    }
    creator.upload_video_resumable(path, options, checkpoint.as_ref(), |progress, state| {
        save(state.as_bytes())?;
        println!("已确认 {} / {} 字节", progress.uploaded, progress.total);
        Ok(())
    }).await
}
```

- 首次上传将 `previous` 设为 `None`。可先调用 `upload_lines()` 查看 `cdn()` 和 `zone()`，再选择对应线路。只有明确指定线路才会附加选线参数。
- 为每份素材单独保存最新断点。`save` 在建立会话和确认分片时同步调用，应把密文原子替换到自己的私有存储中，失败时返回错误停止上传。SDK 不自动写入本地文件。不要让多个进程使用同一断点。
- 中断后用原登录态读取最新密文并通过 `previous` 传回，`cdn` 传 `None` 沿用原节点。并发数可以调整。续传需要完整账号配置。SDK 会预读文件计算指纹，再按分片读取并复核内容，跳过已确认分片。即使分片乱序完成也只补缺口。
- 账号、登录态、文件名或内容改变时不会使用旧断点。若平台短期授权已过期，请先核实素材状态，再决定是否新建上传。
- 进度达到总长度时保存的断点用于阻止重复合并，实际成功以方法返回的 `UploadedVideo` 为准。合并回执不明时先检查创作中心，不要恢复更早的断点。成功后删除该断点。

## 核对多 P 和定时时间

网页投稿对「整稿分 P 总数」和「一次可新增的数量」分别设限。先用 `submission_permissions()` 查看当前账号的权限和上限，再用 `submission_options()` 读取本次的可选时间范围。下例只查询账号配置，不上传、不投稿。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use chrono::{DateTime, Utc};

async fn can_prepare_two_parts(
    client: &BpiClient, target: DateTime<Utc>,
) -> BpiResult<bool> {
    let creator = client.creativecenter();
    let permissions = creator.submission_permissions().await?;
    if permissions.can_only_self != Some(true)
        || permissions.can_submit_multiple_parts != Some(true)
        || permissions.part_limits.as_ref().and_then(|l| l.allows(0, 2)) != Some(true)
    {
        return Ok(false);
    }
    let options = creator.submission_options().await?;
    Ok(target > Utc::now() && options.schedule_window().is_some_and(|w| w.contains(&target)))
}
```

- 新稿按顺序用 `with_part` 追加。已有稿件要追加时，将 `allows(0, 2)` 中的 0 换成现有分 P 数，2 换成本次新增数。数量检查不代替账号权限检查。
- `schedule_window()` 返回查询时的 UTC 时间范围，精确到秒。请把当地时间按正确时区转换后再传给 `scheduled_at`，临近边界时重新查询。没有范围时不要自行设定统一的最短或最长间隔。
- 这些信息只能分别判断条件。投稿后用 `editable_archive` 回读 `scheduled_time()`、`visibility()` 和 `parts()`，逐个核对 CID、顺序和标题。请求被受理不保证每项设置都生效。平台拒绝时不要自动改成公开或立即发布。
- [网页投稿页](https://member.bilibili.com/platform/upload/video/frame)不允许把多 P 视频保存为云草稿。定时投稿、发起预约和首映是不同的操作。

## 保存和找回单 P 云草稿

先检查 `submission_permissions().await?.can_save_draft() == Some(true)`。将上文准备好的 `SubmitParams` 传给 `save_draft(&params)`。此操作只保存到[视频草稿箱](https://member.bilibili.com/platform/upload-manager/article?group=draft)。目前仅支持单 P，`visibility()` 表示草稿保存的投稿意向。

平台受理保存时可能不返回草稿编号。请在准备分 P 前记下 `video.cid()` 和 `video.filename()`，从 `drafts()` 按素材和标题定位唯一候选，再用 `draft(id)` 核对。超时或没有编号时直接重发可能产生多份草稿。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use bpi_rs::creativecenter::DraftEdit;
use bpi_rs::ids::Cid;

async fn update_intro(
    client: &BpiClient, id: u64, cid: Cid, filename: &str, text: &str,
) -> BpiResult<bool> {
    let creator = client.creativecenter();
    let before = creator.draft(id).await?;
    if before.cid() != Some(cid) || before.filename() != Some(filename) {
        return Ok(false);
    }
    creator.update_draft(id, DraftEdit::new().with_description(text)).await?;
    let after = creator.draft(id).await?;
    Ok(after.cid() == Some(cid) && after.filename() == Some(filename)
        && after.description() == Some(text) && after.visibility() == before.visibility()
        && after.creation_statement_id() == before.creation_statement_id())
}
```

`DraftEdit` 可修改标题、简介、普通标签和两种封面。替换简介会清除旧的提及。更新前 SDK 会重新读取草稿并核对编号。读写不具备原子性，请避免同时在其他窗口编辑。

## 按 BV 号编辑

`edit_archive` 在变更前重新读取原稿，核对 BV 号和分 P。不要同时在多个窗口编辑同一份稿件。仅修改标题时，原有分 P、标签和简介中的提及都会保留。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use bpi_rs::creativecenter::{ArchiveEdit, ArchiveReceipt};
use bpi_rs::ids::Bvid;

async fn rename(client: &BpiClient, bvid: &Bvid) -> BpiResult<ArchiveReceipt> {
    let changes = ArchiveEdit::new().with_title("新的演示标题")?;
    client.creativecenter().edit_archive(bvid, changes).await
}
```

`with_description` 会替换为纯文本，传空字符串可以清空简介。`append_part` 只在末尾追加。原稿缺少有效的分 P 信息、身份不符或没有指定修改项时，SDK 会停止编辑。

只补列表封面时，用 `ArchiveEdit::new().with_cover_4_3(list.url)?` 即可保留原来的播放页封面。提交后重新读取原稿，分别用 `cover()` 和 `cover_4_3()` 核对地址。平台可能需要重新审核图片。

给没有话题及活动的稿件补充普通话题时，先从搜索结果选定话题，再用 `ArchiveEdit::new().with_topic(&topic)?` 构造修改。若原稿已有关联、无法确认关联状态或所选话题带有活动任务，SDK 会停止。编辑后再次调用 `editable_archive`，将 `topic_id()` 和 `topic_name()` 与预期结果核对。标签里有同名文字不能证明话题关联成功。

只替换普通标签时使用 `ArchiveEdit::new().with_tags(&["软件", "演示"])?`。已有话题始终排在第一位，包括它在内最多十项。传入同名标签会与话题合并。无法确认原话题或标签超限时会停止写入，草稿更新沿用相同规则。

审核情况可从 `state()`、`state_description()`、`rejection_reason()` 和 `had_passed()` 查看。曾经过审的稿件也可能处于复核中。用 `creation_statement_id()`、`mission_id()` 核对声明和活动。缺失字段表示未知。

### 先预览再编辑

用 `editable_archive` 读取本人稿件。用 `original.check_edit(edit)` 可以在本地验证一次编辑，不会发请求。需要比较两次读取时用 `original.same_revision(&latest)`。实际执行时，按已核对的内容重新构造编辑并加上 `edit.if_unchanged(&original)`，再传给 `edit_archive`。如果重新读取的原稿或状态发生变化，本次编辑会停止。平台读取和写入是分开的请求，这个检查无法锁定远端稿件。

### 按本人原稿重投

先用 `original.check_resubmission()` 检查普通稿件能否完整复制。再按原顺序重新上传每个分 P，用 `original.resubmission(videos, visibility)` 生成新稿参数，核对内容后单独调用 `submit`。新稿使用新的素材和编号，原排期和互动记录不会转移。如需预约，请另行设置时间并核对当前窗口。下架可能解除话题关联，请在下架前核对并保留原始信息，不要从标签猜测话题编号。

## 按 CID 修改分 P

先通过 `editable_archive(bvid).await?.parts()` 取到原稿中每一 P 的 CID。按序号选择的界面应在用户确认时记下对应的 CID，避免列表重排后改错分 P。

```no_run
use bpi_rs::{BpiClient, BpiResult};
use bpi_rs::creativecenter::{ArchiveEdit, ArchiveReceipt};
use bpi_rs::ids::{Bvid, Cid};

async fn change_part(
    client: &BpiClient, bvid: &Bvid, cid: Cid, order: &[Cid],
) -> BpiResult<ArchiveReceipt> {
    let changes = ArchiveEdit::new()
        .rename_part(cid, "安装与设置")?
        .with_part_description(cid, "演示初次配置流程")
        .reorder_parts(order)?;
    client.creativecenter().edit_archive(bvid, changes).await
}
```

- 只改一个分 P 时可以省略 `reorder_parts`。传入顺序时必须包含所有现有 CID 各一次。新增素材一律排在原有分 P 之后。
- `with_partition` 调整子分区。`reschedule` 需要原定时时刻尚未到达且 `can_edit_delay() == Some(true)`，使用未来的 UTC 时间。最终能否调整由平台决定。
- `cancel_schedule()` 关闭定时，使用与改期相同的权限检查。**公开稿可能在过审后立即公开**。关闭定时不会撤回稿件。先核对可见范围，操作后确认发布时间已清除。请按[创作中心的改期说明](https://www.bilibili.com/opus/1106096748969852979)提前操作，避免临近原定时时间时失去修改权限。
- `with_visibility(Visibility::Public)` 可能让私密稿件公开。没有显式设置时保留原稿值。读取原稿的 `visibility()` 返回 `None` 表示平台没有提供可识别的值。
- 编辑在写入前重新读取原稿。目标 CID 消失、排序与现有分 P 不符或作者标识不匹配时会停止。检查和写入之间仍可能发生并发修改。写入后若返回的稿件编号不匹配，请先到创作中心核对，不要直接重发。

## 验证接口

手动选线、并发乱序确认、断点续传和中断保护使用模拟回执验证，未进行线上断点上传。

已用作者账号实测投稿权限、声明选项、普通话题准入及活动查询、话题与标签推荐、主标题及分 P 标题预检、分区预测、视频预检、智能封面生成，以及单 P 云草稿新建、更新与回读。另已实测分片上传与合并、单 P 私密投稿、修改简介、补充 4:3 封面和给已有稿件添加普通话题。

另已用一条新的仅自己可见稿件实测双比例封面、两段定时投稿、改期、交换两个分 P、追加第三段和取消定时。每步分别回读确认。结束时作者端明确返回 `is_only_self = 1` 和 `dtime = 0`，`editable_archive` 与 `archive_videos` 的三个 CID 和标题顺序一致。该测试没有等待到点发布。

替换普通标签时保留话题的检查使用本人原稿在内存中生成请求，未写回。公开发布、新稿直接带话题、分 P 改名或修改说明、含提及的富文本编辑和审核退回分支只做了离线验证。平台 Web 接口可能随时调整。

常规测试使用虚构数据。已取得账号及目标稿件的只读授权后，可在本机指定 `BPI_ACCOUNT_PATH`（含 `[normal]` 的配置文件路径）和 `BPI_VIDEO_BVID`（本人稿件）。显式运行下列命令会先读取该稿件，再依次检查模板、分区、标签和话题接口，最多六次查询。遇到错误立即停止，只报告步骤和状态，不保存响应。

```sh
BPI_LIVE_TEST=1 cargo test --locked --no-default-features --features creativecenter --lib creativecenter::publishing::tests::live_creator_reads -- --ignored --exact
```

## 协议参考

- [B 站创作中心投稿页](https://member.bilibili.com/platform/upload/video/frame)及[该版网页的请求格式](https://s1.hdslb.com/bfs/static/creator-monorepo/videoup/static/js/index.41265807.js)
- [biliup 的 UPOS 线路参数](https://github.com/biliup/biliup/blob/212b5c2e4a2fb5a04e1e7bcffd0f39d86b80a37a/crates/biliup/src/uploader/line.rs)
- [ATP 的分片恢复流程](https://github.com/WindustH/atp/blob/adfb90b477a79b677414eb2c1fcae4792cebc325/crates/atp-bilibili/src/uploads.rs)
- [biliup 的 UPOS 分片流程](https://github.com/biliup/biliup/blob/212b5c2e4a2fb5a04e1e7bcffd0f39d86b80a37a/crates/biliup/src/uploader/line/upos.rs)
- [biliup 的稿件编辑处理](https://github.com/biliup/biliup/blob/212b5c2e4a2fb5a04e1e7bcffd0f39d86b80a37a/crates/biliup/src/uploader/archive_edit.rs)
- [社区整理的创作中心投稿协议](https://incredibleworld.github.io/bilibili-API-collect/docs/creativecenter/upload.html)
