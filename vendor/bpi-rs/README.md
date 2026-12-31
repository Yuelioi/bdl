# bpi-rs

> [!TIP]
> **我们现在支持视频投稿了！**
>
> 上传视频、设置 16:9 和 4:3 双封面、选择分区、检查标签和话题后，可以先存云草稿，也可以直接投稿或定时发布。已投稿件支持编辑、调整分 P 顺序和追加分 P。
>
> [查看投稿示例](docs/creator-publishing.md) · 使用 `0.4` 并启用 `creativecenter` 功能。只想备稿时，调用 `save_draft` 即可。**调用 `submit` 会送审，即使选择「仅自己可见」也一样。**

**查询前先看[只读复查清单](docs/verification.md)。** 每个标记都附有检查日期、结果和使用建议。可以用 `bpi_rs::verification::find("login.daily_reward")` 查看记录。每日奖励最近一次 SDK 巡检返回 HTTP 412，不能据此判断今日任务是否完成。直播回放列表已复测通过。

从 0.3 升级时请先看[迁移说明](#升级到-04)，部分返回类型和默认网络行为有变化。

### 新增能力

- [直接拿到 Rust 结构体](docs/api-coverage.md) · 对照 bilibili-api-python 17.4.2 的 451 组请求，默认构建可直接推断返回类型。按 [Python 原名](docs/api-routes.md) 查入口、权限和所需功能。部分旧地址已经失效，请先看[可用方法与限制](docs/api-coverage.md#已知限制)。
- [读取视频弹幕](src/danmaku/proto.rs) · 可直接读取分段中的弹幕内容、发送时间与播放进度，也能保留原始 protobuf 字节。
- [实时接收直播弹幕](docs/live-socket.md) · 订阅直播间事件，处理人气、断线和压缩消息。
- [大文件投稿](docs/creator-publishing.md) · 支持选择 UPOS 线路、并发上传和加密断点续传。

## 相关项目

- [bpi-py](https://github.com/Yuelioi/bpi-py)：Python 版本。
- [bpi-go](https://github.com/Yuelioi/bpi-go)：Go 版本。

一个面向 Rust 的非官方异步 Bilibili Web API SDK，基于 `reqwest` 和 `tokio`。

`bpi-rs` 提供模块化 API、显式登录态、类型化参数、直接返回业务 payload，以及可离线验证的接口契约，用来减少重复处理 Bilibili Web 接口细节的工作。

> [!IMPORTANT]
> `bpi-rs` 是非官方第三方项目，与哔哩哔哩（Bilibili）无隶属、合作、授权或官方支持关系。
>
> 本项目涉及的 Web 接口并非官方公开稳定 API，可能随时变更、失效或受到访问限制。本项目仅用于个人学习、研究与技术交流。使用者应自行遵守适用法律法规、平台服务条款与账号权限要求，并对自己的使用行为负责。
>
> 请勿将本项目用于绕过访问控制、未经授权获取数据、侵犯隐私或其他合法权益、大规模高频请求、干扰平台正常服务等用途。

## 为什么用 bpi-rs？

从使用者角度，主要是少写很多和 Bilibili Web 接口本身有关的重复代码。

| 特性 | 说明 |
| --- | --- |
| API 覆盖广 | 覆盖视频、番剧、用户、搜索、直播、动态、评论、收藏夹、音频、创作中心、消息、大会员、钱包、稍后再看等二十多个模块。 |
| 模块化调用 | 使用 `client.video().view(...)`、`client.login().nav()`、`client.user().card(...)` 这类领域客户端，不再依赖巨大扁平方法列表。 |
| 类型化参数 | 常见 ID 和请求参数有专门类型，例如 `Bvid`、`Aid`、`Mid`、`MediaId`、`VideoViewParams`，能提前挡住一部分无效调用。 |
| 直接返回业务数据 | 迁移后的模块 API 返回 `BpiResult<T>`，`T` 是解码后的业务 payload。需要完整响应外壳时再使用 `ApiEnvelope<T>`。 |
| 登录态显式可控 | 不会在构造客户端时偷偷读取本地账号。Cookie、`Account` 和测试账号配置都需要显式传入。 |
| 有契约和探针证据 | 已迁移接口配有 `tests/contracts/**` 下的契约和脱敏响应样例，便于回归测试和后续升级。 |
| 发布前验证完整 | 默认检查覆盖格式化、clippy、全 feature 编译、库测试、文档测试和 crates.io dry run。 |

## 安装

```toml
[dependencies]
bpi-rs = "0.4"
```

或：

```bash
cargo add bpi-rs
```

## 快速开始

```rust
use bpi_rs::ids::Bvid;
use bpi_rs::video::VideoViewParams;
use bpi_rs::{BpiClient, BpiResult};

#[tokio::main]
async fn main() -> BpiResult<()> {
    let client = BpiClient::builder().build()?;
    let bvid: Bvid = "BV1xx411c7mD".parse()?;

    let view = client.video().view(VideoViewParams::from_bvid(bvid)).await?;

    println!("{} by {}", view.title, view.owner.name);
    Ok(())
}
```

## 选择网络

默认 HTTP 客户端跟随本机网络，适用于国内站、国际站公开资料、原始弹幕和上传。也可以为某个客户端指定代理或选择直连。

```rust
use bpi_rs::{BpiClient, BpiResult, client::Proxy};

fn clients() -> BpiResult<()> {
    let _system = BpiClient::new()?;
    let _direct = BpiClient::builder().no_proxy(true).build()?;
    let _custom = BpiClient::builder()
        .proxy(Proxy::all("http://127.0.0.1:7890")?)
        .build()?;
    Ok(())
}
```

- 默认使用 reqwest 支持的环境变量和系统代理。显式代理按添加顺序匹配，未匹配的请求直连。`no_proxy(true)` 关闭自动选择，已添加的显式规则仍有效。
- 仅使用可信代理。不要把含口令的地址写进源码、命令行或日志。请求失败时不会自动切换网络或账号。
- 上传存储使用独立客户端，不携带站内 Cookie。国际站只读公开资料。[直播弹幕长连接](docs/live-socket.md)使用独立的 WSS 直连。

## 登录态接口

需要登录的接口请显式传 Cookie：

```rust
use bpi_rs::{BpiClient, BpiResult};

#[tokio::main]
async fn main() -> BpiResult<()> {
    let client = BpiClient::builder()
        .cookie("DedeUserID=123; SESSDATA=...; bili_jct=...; buvid3=...")
        .build()?;

    let nav = client.login().nav().await?;
    println!("logged in: {}", nav.is_login);
    Ok(())
}
```

也可以传入 `Account`：

```rust
use bpi_rs::{Account, BpiClient};

let account = Account {
    dede_user_id: "123".into(),
    sessdata: "...".into(),
    bili_jct: "...".into(),
    buvid3: "...".into(),
};

let client = BpiClient::builder().account(account).build()?;
```

请只使用你有权使用的账号凭据，并妥善保管 Cookie、`SESSDATA`、CSRF token 等敏感信息，不要将它们提交到仓库、日志或公开环境。

### 查询今天的任务和经验

以下操作只读本人数据，都需要有效登录。不会签到、投币或领奖。

| 想了解什么 | 调用 |
| --- | --- |
| 登录、观看和分享是否完成，投币获得多少经验 | `client.login().daily_reward().await?` |
| 只查今天的投币经验 | `client.login().today_coin_exp().await?.value` |
| 今天记了几笔经验，增加、扣减和净变化各多少 | `client.user().today_experience().await?` |

`today_experience` 使用默认功能中的 `api` 和 `user`。它只读取一份 `user.EXP_LOG`，按北京时间汇总。`totals` 给出合计，`by_reason` 按来源分组。已有 `ExperienceLog` 时，可传入 UTC 时刻调用 `log.summary_at(now)?` 在本地计算。

`Complete` 表示有当天记录，列表条数与平台声明一致且时间可用。`Partial` 只汇总能确认的记录。`Unknown` 的 `totals` 为 `None`，这与已确认的净变化为零有区别。明细无法证明所有任务是否完成。任一查询遇到 HTTP 412 都会返回错误，不会改查另一个接口。

## 常用模块

```rust
use bpi_rs::bangumi::BangumiInfoParams;
use bpi_rs::ids::{Bvid, MediaId};
use bpi_rs::video::VideoViewParams;
use bpi_rs::{BpiClient, BpiResult};

#[tokio::main]
async fn main() -> BpiResult<()> {
    let client = BpiClient::new()?;

    let video = client
        .video()
        .view(VideoViewParams::from_bvid("BV1xx411c7mD".parse::<Bvid>()?))
        .await?;
    println!("video: {}", video.title);

    let bangumi = client
        .bangumi()
        .info(BangumiInfoParams::new(MediaId::new(28_220_978)?))
        .await?;
    println!("bangumi: {}", bangumi.media.title);

    Ok(())
}
```

当前模块客户端包括：

```text
activity, api, article, audio, bangumi, cheese, clientinfo, comment,
creativecenter, danmaku, dynamic, electric, fav, historytoview,
live, login, manga, message, misc, note, opus, search, user,
video, video_ranking, vip, wallet, web_widget
```

可编译示例见 [`examples/module_clients.rs`](examples/module_clients.rs)：

```bash
cargo check --all-features --examples
BPI_RUN_EXAMPLE=1 cargo run --example module_clients
```

设置 `BPI_COOKIE` 后，示例可以额外调用 `client.login().nav()` 等登录态接口。

## 升级到 0.4

| 调用位置 | 需要处理的变化 |
| --- | --- |
| 协议调用 | `client.typed(api::typed::game::INFO)` 从常量推断响应模型。需要自定义字段时可继续使用 `client.api(api::game::INFO)`。 |
| 游戏、风纪、投票、一起看和展出 | 业务方法返回具体模型，原先按 JSON 键访问的代码需要改用字段，例如 `game.info().await?.grade`。无数据的确认型操作请检查 `Result`。 |
| 直播礼物和分区新稿 | `gift_types()` 读取当前 PC 礼物目录，`region_dynamic()` 读取分区最新投稿。已失效的历史地址不会被自动重试。 |
| 动态正文 | `DynamicDetailItem.modules` 和 `DynamicItem.modules` 改用 `DynamicModules`。从 `module_dynamic`、`module_author`、`module_stat` 读取正文、作者、互动信息。图片可用 `dynamic().pics(...)` 获取。 |
| 动态与图文 | `DynamicNavItem.type_num` 从 `u8` 扩至 `u32`。`SpaceData.update_num` 改为 `Option<u32>`，可用 `if let Some(count)` 区分未返回与零次更新。 |
| 转发、合集和投稿列表 | 转发头像框的过期时间和新版 ID 可读取数字或十进制字符串。部分列表在无数据时返回 `null`，SDK 将这些明确的空列表返回为 `Vec::new()`。 |
| 创作中心统计 | `article_trend()`、`play_source()` 在暂无统计时返回 `Ok(None)`。列表项的 `ArcAudit.stat` 也可能为空。 |
| 短信登录 | `login_with_sms()` 返回 `BpiResult<()>`。手机号可传字符串。只有回执确认成功且包含完整登录信息才会替换账号。 |
| 回执解析 | 标准 JSON 响应须明确提供 `code` 或 `errno`。业务失败时 `ApiEnvelope::from_slice()` 保留业务码并忽略失败数据。写入未确认时先回读，避免重复操作。 |
| 播放进度、审核和分组 | 合集和用户投稿的 `playback_position` 为 `i64`，播完是 `-1`。稿件和合集的 `state`、关注和粉丝的分组 ID、课程挂件 `pid`、视频统计 `vt` 都保留负值。先判断特殊值，再换算百分比或转换类型。 |
| 视频详情、评论和统计 | 详情中的评论 ID、关联 ID、播放量及互动计数扩为 64 位。热搜和番剧播放流的 `code` 为 `i32`，热搜请求失败可从 `BpiError::code()` 读取业务码。 |
| 热门、每周必看、入站必刷、排行榜和分区稿件 | 列表条目统一为 `video_ranking::ranking::RankingVideoItem`。用 `item.aid`、`item.owner.mid`、`item.stat.view` 等字段读取。榜单特有字段保留在 `item.inner`，作者和统计的扩展字段在各自的 `extra` 中。 |
| 专栏卡片和用户等级 | `ArticleCard.attributes`、`dynamic` 可缺失。可识别的卡片数据异常时会返回错误。`NextExp` 按整数或满级标记 `"--"` 读写，存过旧枚举 JSON 的调用方需更新读写逻辑。 |
| AV 与 BV 互转 | `bvid_to_avid` 和 `avid_to_bvid` 返回 `BpiResult`。调用处加 `?` 或处理格式、长度和范围错误。 |
| 网络配置 | 默认从强制直连改为跟随本机网络。需要保持直连时使用 `BpiClient::builder().no_proxy(true)`。参见[网络示例](#选择网络) |
| 自定义 HTTP | 默认客户端关闭自动重定向和重试，仅对 HTTPS 下的 `bilibili.com` 及其子域附带 SDK 登录 Cookie。注入自有 reqwest 客户端时，请自行配置 Cookie、代理、重定向及重试策略。 |

手工构造响应结构体的调用方也要补齐新增字段，包括根评论、会员标签、课程合作者和音量、专栏发布信息、推荐统计以及稿件作者等。非法数字、非有限弹幕时间和未知杜比类型会返回解析错误。调用方应先检查回执和字段，避免将错误当成进度或余额为零。

普通使用者仍只需依赖 `bpi-rs`。维护者使用的探针工具已独立为 `bpi-probe`，使用方法见[开发指南](docs/development.md)。

## 返回值和错误

迁移后的模块 API 默认直接返回业务 payload：

```rust
let view = client.video().view(params).await?;
```

公共结果类型是：

```rust
pub type BpiResult<T> = Result<T, BpiError>;
```

`BpiError` 会区分网络、HTTP 状态码、JSON 解码、API 业务错误、认证、参数错误、缺失数据和不支持的响应格式。它还提供：

```text
requires_login()
requires_vip()
is_permission_error()
is_risk_control()
semantic_error()
```

需要完整 B 站响应外壳时使用 `ApiEnvelope<T>`：

```rust
use bpi_rs::ApiEnvelope;
```

漫画模块里剩余的 envelope 返回别名是兼容名，本质上也是 `ApiEnvelope<T>`。付费漫画阅读这类接口不在 0.4 的可用范围内。

## 响应字段变化导致解析失败

已封装的领域方法可能因为 Bilibili 调整响应字段类型而解码失败。例如，原本记录为 `u64` 的字段开始返回负数时，当前版本的内置模型就无法解析。

这类错误会返回 `BpiError::ResponseDecode`。可以通过 `response_body()` 取得同一次请求的原始响应，再使用临时模型恢复。领域方法已经完成的参数构造、WBI 签名、Cookie 和请求头都会保留，不需要重新发送请求：

```rust
use bpi_rs::{ApiEnvelope, BpiError, BpiResult};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct TemporaryPayload {
    last_play_time: i64,
}

fn recover_temporary_payload(error: &BpiError) -> BpiResult<Option<TemporaryPayload>> {
    let Some(body) = error.response_body() else {
        return Ok(None);
    };

    let payload = ApiEnvelope::<TemporaryPayload>::from_slice(body)?.into_payload()?;
    Ok(Some(payload))
}
```

`response_body()` 只对 HTTP 响应模型解码失败返回 `Some`。原始响应不会进入错误的 `Display`、`Debug`、序列化结果或 tracing 日志。

临时模型只用于等待 bpi-rs 发布正式修复。发现新的响应字段变化后，请提交 issue 或 PR。

## 自定义请求

如果某个接口还没有封装，可以使用共享请求 helper。普通 JSON envelope 接口优先使用 payload 返回：

```rust
use bpi_rs::{BilibiliRequest, BpiClient, BpiResult};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct SectionPayload {
    main_section: Option<serde_json::Value>,
}

async fn season_sections(client: &BpiClient, season_id: u64) -> BpiResult<SectionPayload> {
    client
        .get("https://api.bilibili.com/pgc/web/season/section")
        .query(&[("season_id", season_id.to_string())])
        .send_bpi_payload("custom.bangumi.season_sections")
        .await
}
```

如果成功响应可能没有 `data`，使用 `send_bpi_optional_payload`。

自定义写请求请从同一份会话取得 Cookie 和 CSRF。若读取原数据和写入之间有等待，发送前调用 `session.ensure_current()?`。已经构造或发送的请求不会随账号切换而撤回。多个账号长期并行时，建议每个账号各用一个客户端。

```rust
let session = client.session();
let csrf = session.csrf()?;
let request = session.post(endpoint).form(&[("csrf", csrf)]);
session.ensure_current()?;
```

## 二维码登录

SDK 提供二维码登录的基础接口，但不负责渲染二维码、轮询策略、超时控制或本地持久化：

```rust
use bpi_rs::login::LoginQrPollParams;

let generated = client.login().qr_generate().await?;
// 在本机界面把 generated.url 显示为二维码，避免将链接写入日志。

let status = client
    .login()
    .qr_poll(LoginQrPollParams::new(generated.qrcode_key)?)
    .await?;

if status.code == 0 {
    // status.cookies 仅交给本机登录处理逻辑。请勿打印或上传。
}
```

## 项目文档

| 文档 | 内容 |
| --- | --- |
| [协议入口速查](docs/api-routes.md) | 查看参数位置、返回类型、功能开关、风险、登录要求、Python 定义名和同地址契约。详见[调用与验证](docs/api-coverage.md)。 |
| [API 索引](docs/api-index.md) | 自动生成的接口清单，包含函数说明、风险分类、profiles、URL、契约路径和 Rust 模型，可作为 AI 理解本仓库 API 的接口地图。 |
| [开发和验证](docs/development.md) | 本地检查、Taskfile 入口、API 索引生成、只读 Probe、账号配置和风险门控。 |
| [视频上传、云草稿与投稿](docs/creator-publishing.md) | 查权限和创作声明，校验话题、标题与视频，获取标签、分区和双尺寸封面推荐。可分步保存云草稿、投递和编辑，修改标签时保留已有话题。 |
| [新 API 探针开发指南](docs/api-probe-development.md) | 新增或迁移接口时如何先跑 Probe、沉淀契约、脱敏响应并补测试。 |
| [API 风险分类](docs/api-risk-classification.md) | `public-read`、`authenticated-read`、`private-read`、`mutating`、`spending`、`login-session` 的定义和门控规则。 |
| [0.2 迁移指南](docs/migration-0.2.md) | 从旧扁平 API 迁移到模块客户端、显式登录态和 payload 返回风格。 |
| [发布检查清单](docs/release-checklist.md) | 发布前检查、打包和版本确认流程。 |
| [贡献指南](CONTRIBUTING.md) | 贡献流程和代码协作约定。 |
| [安全策略](SECURITY.md) | 安全问题报告方式。 |
| [变更日志](CHANGELOG.md) | 版本变更记录。 |

## 接口稳定性

Bilibili Web API 并不是官方稳定公开 API，上游接口、字段和错误码可能随时变化。

`bpi-rs` 不保证第三方接口的可用性、稳定性或持续兼容，也不代表使用这些接口已经获得平台授权。请根据自己的使用场景控制请求频率、数据范围和账号权限。

## License

[MIT](./LICENSE)

## References

- [bilibili-API-collect](https://github.com/SocialSisterYi/bilibili-API-collect)
- [reqwest](https://github.com/seanmonstar/reqwest)

私信接入与分页、发送风险说明见 [私信 API](docs/private-message-api.md)。

当前源码版本 `0.4.1` 的变更见[更新日志](CHANGELOG.md)和[只读复查清单](docs/verification.md)。
