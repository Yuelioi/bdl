# Release checklist

## Before packaging

- [ ] 版本号、变更日志和 About 页面一致。
- [ ] `Cargo.lock` 与 `pnpm-lock.yaml` 已提交且使用 `--locked` / `--frozen-lockfile` 验证。
- [ ] `./scripts/check.ps1` 在 Windows 干净工作区通过，`./scripts/check.sh` 在 macOS 干净工作区通过。
- [ ] 按 `SUPPORTED_PLATFORMS.md` 完成主要平台人工矩阵。
- [ ] 从全新数据目录验证首次启动、登录、下载目录和 FFmpeg 检测。
- [ ] 从上一版本数据目录验证设置、任务、日志和恢复状态迁移。

## Download workflow

- [ ] 验证普通视频、多分 P、收藏夹/合集、UP 空间和番剧/课程。
- [ ] 验证大来源分页与“解析更多”，下载时按需获取媒体 URL。
- [ ] 验证暂停/继续不会把已完成合并误判为失败。
- [ ] 验证全局与单任务速度显示、限速和并发下载。
- [ ] 验证 MP4/MKV、封面扩展名、字幕/弹幕/NFO，以及原始轨道保留策略。

## Packaging and publication

- [ ] 安装、覆盖安装、卸载和应用数据保留行为符合说明。
- [ ] 安装包在干净系统启动，窗口可拖动、缩放、最小化和关闭。
- [ ] 发布说明包含已知问题、平台范围、校验值和升级提示。
- [ ] 安装包与诊断输出不包含开发路径、Cookie、令牌或签名 URL。
- [ ] 自动更新仍为最后阶段能力；启用前必须单独审核签名、回滚与渠道策略。

## 本机 macOS 构建与正式发布

GitHub Actions 只运行 Windows、Linux 和 Android 作业。推送版本标签会创建 **Release 草稿**。云端上传 Windows 和 Linux 安装包、更新签名、CLI 归档与校验文件，以及 Android APK 和 AAB。只有本机补齐 macOS 产物、六份更新签名和完整的 `latest.json` 后才能公开。

1. 在 Windows 的干净工作区确认版本、发布说明和待发布提交，运行 `./scripts/check.ps1`。安装并配置 `lan-mac-build`，采用其中的 Tauri 配方，在局域网 Mac 上运行 `./scripts/check.sh` 并构建两个架构。设置 `$MacPython`、`$MacTool` 为技能的 Python 与 `mac_build.py` 绝对路径，`$MacDir` 为仓库外本次任务的全新目录。以下步骤按任务状态分别执行。

   ```powershell
   $Commit = git rev-parse HEAD
   & $MacPython -B $MacTool probe
   & $MacPython -B $MacTool start --repo $PWD.Path --ref $Commit --output $MacDir --tauri --rust 1.90.0 --cli bdl-cli bdl
   & $MacPython -B $MacTool status --output $MacDir
   & $MacPython -B $MacTool collect --output $MacDir
   ```

2. 对照控制文件和构建回执核对提交、任务 ID、架构、签名与文件摘要。确认两份 DMG、应用归档、CLI 和校验文件都通过验证。断线时使用原目录查询，不重复启动。正式包及回执留在 Windows。取回并验收后用 `clean --output $MacDir` 回收 Mac 临时任务。
3. 经授权将同一提交推送为稳定版标签，等待 `Release` 工作流成功。确认主分支检查通过。`$Tag` 是 `vX.Y.Z`，`$RunId` 是该标签的工作流运行编号，`$VerificationDir` 是仓库外本版本专用目录。使用 Python 3.11+、已登录的 `gh`、本项目的 Rust 工具链和已安装依赖的 Tauri CLI。更新私钥只在 Windows 上使用，`$KeyPath` 指向既有密钥文件。

   ```powershell
   $ReleaseArgs = @('--tag', $Tag, '--run', $RunId, '--mac-dir', $MacDir, '--output', $VerificationDir)
   python -B scripts/finalize_release.py @ReleaseArgs --key $KeyPath --stage
   ```

4. 核对草稿中 25 个附件的来源、大小和 SHA-256。确认 Android 签名与旧版一致，确认更新清单的 10 个目标均指向对应包型。`--stage` 只补齐缺失的附件。中断后沿用相同目录、运行编号和原件，先回读草稿。遇到内容冲突、提交不符或已公开的版本，停止写入并核查。
5. 取得正式发布授权后执行下列命令。发布机会再次核对工作流、草稿、更新签名与附件，成功后将草稿公开为最新稳定版。GitHub 出现网络中断时先核对正式版本和附件，避免重复发布。

   ```powershell
   python -B scripts/finalize_release.py @ReleaseArgs --publish
   ```

## Windows 部署与软件站同步

收到 BDL 部署请求时，等本次 GitHub 正式 Release 公开，在 Windows 发布机运行 `python scripts/sync-software-site.py --tag vX.Y.Z --apply`。将 `vX.Y.Z` 换成本次部署标签。脚本核对标签与 GitHub 最新正式版一致，完成后报告五个平台的托管和公开下载来源。

- [ ] Windows 同步脚本按 `scripts/release_channels.py` 从 GitHub 和 GH-Proxy 读取本次标签的 `latest.json` 和五个主安装包，逐个核对大小和 SHA-256。可运行 `python scripts/verify-release-channels.py vX.Y.Z` 单独复查。
- [ ] 只读预检省略 `--apply`。正式部署使用本机专用发布器的 `publish_packages` 上传安装包并保留站点人工资料。每个平台只提供本站托管、GitHub 和 GH-Proxy。核对五个公开下载配置的版本、文件名、大小、摘要、来源和更新说明。已同步的版本会直接结束。

## macOS distribution

- [ ] Apple Silicon 和 Intel DMG 都已从干净系统安装并启动。
- [ ] `codesign --verify --deep --strict BDL.app` 通过，且 `codesign -dv --verbose=4 BDL.app` 显示 `Signature=adhoc`。
- [ ] 在干净 Mac 上确认 Gatekeeper 会提示该应用未经 Apple 验证，并确认 README 中的 Control-点击“打开”或“隐私与安全性 → 仍要打开”流程有效。
- [ ] 首次启动使用 `~/Library/Application Support/com.yueli.bdl`，默认输出使用 `~/Downloads/BDL`。
- [ ] macOS QR/Cookie 登录写入本地加密凭据，重启后可读取，注销后密文与密钥被删除，整个流程不出现钥匙串授权弹窗。
- [ ] Finder 启动可发现 Homebrew/MacPorts FFmpeg；显式选择路径同样可用。
- [ ] 原生窗口控制、拖动、缩放、全屏、打开成品和打开目录行为正确。
- [ ] Release 正文明确标记 macOS 包为 ad-hoc 签名且未经 Apple 公证；README 安装指引仍与当前 macOS 界面一致。
- [ ] GitHub Actions 已配置 `TAURI_SIGNING_PRIVATE_KEY`（以及密钥有密码时的 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`）用于应用更新包；当前流程不需要任何 `APPLE_*` Secret。

## Linux distribution

- [ ] Ubuntu 22.04 runner 构建 AppImage/deb 成功，产物检查通过；在 Ubuntu 22.04 和 24.04 的真实桌面安装运行。
- [ ] 检查 Secret Service 登录保存、重启读取、注销清除以及服务不可用时的提示。
- [ ] X11/Wayland 下验证窗口控制、目录对话框、中文字体、打开文件与目录。
- [ ] 验证系统 FFmpeg 检测、MP4/MKV 合并、断点续传、暂停/停止及来源解析。
- [ ] `latest.json` 对 AppImage/deb 提供匹配包类型的地址和签名；两类安装包分别验证从上一候选版更新，不能仅检查通用 `linux-x86_64` 键存在。
- [ ] deb 安装会处理 FFmpeg/WebKitGTK/xdg-utils 依赖；AppImage 文档说明外部 FFmpeg、FUSE 和 Secret Service 要求。
- [ ] Linux 首次发布版本说明与 README 统一更新，移除“0.3.2 不含 Linux”的预览阶段说明。
