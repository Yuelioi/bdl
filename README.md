# BDL · Bilibili Download Lab

[![Release](https://img.shields.io/github/v/release/Yuelioi/bdl?display_name=tag&sort=semver)](https://github.com/Yuelioi/bdl/releases/latest) [![License](https://img.shields.io/github/license/Yuelioi/bdl)](LICENSE)

BDL 帮你把哔哩哔哩的视频、音频、字幕和弹幕保存到本机。可以粘贴链接下载单集，也可以直接从收藏夹、订阅合集、稍后再看和播放历史里选视频。常用的下载内容和目录结构都能存成预设。

[下载最新版](https://github.com/Yuelioi/bdl/releases/latest) · [安装说明](#下载安装) · [手机和平板](#手机和平板) · [命令行](docs/CLI.md) · [桌面 AI 接入](docs/MCP.md)

![BDL 1.0 在订阅合集中选集下载](preview/library.png)

## 从选集到下载

1. **找视频。** 在「解析」粘贴链接或输入 BV、AV 号，多条链接可以分行粘贴。支持单个视频、分 P、合集、收藏夹、UP 主投稿、番剧和已购且未加密的课程。登录后也可以从「收藏」进入自己的列表。同一次运行中，手动解析和收藏、订阅共用已解析的内容。「清除结果」收起当前结果，重新解析同一链接仍会使用缓存。点「刷新」从 B 站重新获取。
2. **选范围。** 点视频列表上方的「选择」，输入 `1-10, 15, 17` 就能跨页选集。也可以按标题、发布日期、时长排序，逐个勾选后点「下载所选」。长合集会在后台继续添加，已入队的视频可以先下载。
3. **选择下载内容。** 点击下载后，直接勾选视频、音频、字幕等内容，按需调整画质、编码和封装。点「开始下载」只使用本次选择。想复用这套选项，可以点「另存为预设」。
4. **查看进度。** 在「传输」查看每个任务的进度、速度和状态，按需暂停、继续或重试。进入任务详情可以查看输出文件、媒体轨道和诊断日志。

| 解析链接 | 确认下载内容和目录 |
| --- | --- |
| ![解析页](preview/home.png) | ![下载设置](preview/download-option.png) |

| 查看传输进度 | 管理下载和命名预设 |
| --- | --- |
| ![传输列表](preview/downloading.png) | ![预设管理](preview/settings.png) |

## 按自己的习惯保存

- **看视频或听音频**　音视频可合并为 MP4 或 MKV，也可以单独保存音轨、转成 MP3，或按需嵌入字幕和封面。
- **保留字幕和弹幕**　封面、字幕、弹幕可以单独保存。弹幕支持原始 XML、离线 HTML、SRT 字幕和 ASS 滚动弹幕。
- **整理媒体库**　用命名预设按分组、合集和标题生成目录及文件名。也可以生成带简介、标签和排序信息的 [NFO 文件](docs/NFO.md)。

在下载窗口点「管理」可以编辑、复制、删除预设或设为默认。临时修改只影响本次下载，点「更新预设」并确认才会覆盖原预设。目录、命名和重名处理在「保存与命名」里单独设置。

桌面和平板也可以在「设置 → 预设」管理常用组合，在「下载」调整全局画质、编码、并发、限速和续传。翻页间隔和任务启动间隔都在「通用 → 请求间隔」中调整。还可以切换到[深色模式](preview/dark-mode.png)。

## 手机和平板

Android 与桌面共用解析、收藏和传输页面。平板宽屏使用左侧导航，手机窄屏使用底部导航，设置从「我的」进入。首次下载时，在系统目录选择器中授权保存位置。

| 解析 | 选集 | 传输 |
| --- | --- | --- |
| ![手机解析](preview/phone-home.png) | ![手机选集](preview/phone-library.png) | ![手机传输](preview/phone-transfer.png) |

以上截图使用演示账号和示例视频。

## 下载安装

从 [GitHub Releases](https://github.com/Yuelioi/bdl/releases/latest) 或 [月离软件站](https://apps.yuelili.com/software/bdl) 选择对应系统的安装包。

| 系统 | 安装包 |
| --- | --- |
| Windows 10 / 11 x64 | `*-setup.exe` |
| macOS 13 及以上 | Apple Silicon 选 `aarch64.dmg`，Intel 选 `x64.dmg` |
| Linux x86_64（预览） | `.AppImage` 或 `.deb` |
| Android ARM64（开发预览） | `.apk` |

桌面端合并音视频、转码需要 FFmpeg。若未自动识别，可在「设置 → 高级 → FFmpeg」指定可执行文件。Android 已内置 FFmpeg。

**macOS 首次打开**　安装包使用 ad-hoc 签名，未经 Apple Developer ID 签名和公证。确认来源可信后，将 BDL 拖入「应用程序」，按住 Control 点击 BDL 并选择「打开」。若系统仍拦截，前往「系统设置 → 隐私与安全性」，为 BDL 选择「仍要打开」。

## 命令行与桌面 AI 接入

- [命令行指南](docs/CLI.md)　`bdl-cli` 压缩包供终端和脚本使用。需要图形界面时请选择上表的安装包。
- [AI 接入指南](docs/MCP.md)　在桌面版「设置 → 高级 → AI 接入」开启 MCP，将配置复制到支持 Streamable HTTP 的客户端。保持 BDL 运行即可解析、选集、管理传输队列和调整部分设置。服务仅监听本机，连接配置含访问令牌，请勿公开。

## 反馈与贡献

没有报错时也可以运行「应用自检」。手机打开「我的 → 存储与诊断」，电脑和平板打开「设置 → 高级 → 存储与诊断」。点「开始自检」，核对系统、WebView、本地登录状态和下载环境后，可点「复制自检报告」随问题一起反馈。

遇到问题可以到 [Issues](https://github.com/Yuelioi/bdl/issues) 提供系统版本、安装包文件名、复现步骤和错误画面。提交前请移除 Cookie、令牌和私人下载地址。安全问题请按[安全报告说明](SECURITY.md)私下提交。

[开发指南](docs/DEVELOPMENT.md) · [贡献指南](CONTRIBUTING.md) · [MIT License](LICENSE)

BDL 与哔哩哔哩无隶属或合作关系。请仅下载你有权保存的内容。
