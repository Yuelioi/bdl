# Android 媒体处理

Android ARM64 的下载、任务状态和媒体处理由 Rust 管理。Kotlin 负责文档树授权和文件提交。桌面端和 CLI 仍调用外部 FFmpeg。

## 构建

Linux x86_64 使用 Android NDK r27c、Bash、curl、GNU make、tar、xz 和常规编译工具。在仓库根目录设置 `NDK_HOME` 指向 NDK。运行 `pnpm --dir apps/desktop tauri android build --target aarch64 --apk --ci` 时，入口先调用 [原生构建脚本](../scripts/build-android-media.sh)。工作目录默认为项目 Cargo 输出目录下的 `android-media`。原生编译默认并发 2，可用 `BDL_MEDIA_JOBS` 调整。依赖首次下载时和复用时都校验 SHA-256。

Windows 可以在 WSL 的 Linux 文件系统中用同一脚本编译，再将整个 `jniLibs`、`assets` 及 `media.sha256` 复制到 Windows 构建目录。以下命令中的路径应指向各自机器上已准备的目录。

```bash
# Linux / WSL
export NDK_HOME=/path/to/android-ndk-r27c
bash scripts/build-android-media.sh /path/to/bdl/android-media
```

```powershell
# Windows，NDK_HOME 仍指向 Windows NDK
$env:BDL_ANDROID_MEDIA_DIR = 'D:\coding\bdl\android\media'
pnpm --dir apps/desktop tauri android build --target aarch64 --apk --ci
```

指定 `BDL_ANDROID_MEDIA_DIR` 表示使用已构建的媒体库。入口检查构建脚本、原生源码、库和许可文件的摘要，再将动态库和许可复制到媒体模块默认的 `src/main/jniLibs` 和 `src/main/assets/licenses` 目录。三个生成文件由 Git 忽略。修改原生源码后需要重新生成，单改 Rust 代码可复用原生库。只在同一项目、同一工具链下复用构建目录。APK 与 AAB 使用同一份 ARM64 动态库。

## 输出规则

- Rust 按输入时间基准比较 DTS，缺失时读取 PTS。MP4 和 MKV 直接写入压缩包，保留原始轨道参数和附加数据。视频轨道不需要解码器。MP4 允许保留 Dolby Vision 配置。
- 仅单独输出 MP3 时解码音轨，重采样并使用 libmp3lame 编码。可选 JPEG 或 PNG 封面写入同一成品。原始 M4S 文件沿用现有复制路径。
- 单一视频成品可直接写入支持随机读写的 Android 文档树。Kotlin 持有原始文件描述符，Rust 和 FFmpeg 分别管理自己的副本。写完尾部并关闭后再提交。发布前复核重名策略，覆盖时保留原文件备份，队列保存收据后确认事务。
- 多成品、附属文件及不支持随机写的提供方沿用私有目录合并和导出流程。写入失败保留输入，禁止对未确认归属的文档进行清理。

## 依赖与交付

动态库 `libbdl_media.so` 集成 FFmpeg 8.1.2 与 LAME 3.100。上游原始压缩包、摘要和构建参数见构建脚本。包内 `assets/licenses` 包含两份上游许可。发布时应保留与该构建一致的源码、构建脚本、许可说明和可重建的依赖记录。

发布前应在 Android 设备上覆盖 AVC、HEVC、AV1、HDR、Dolby Vision、AAC、FLAC、E-AC-3、单独 MP3 带封面、原始 M4S、重名策略、存储权限失效、空间不足与进程中断恢复。比较同一设备、同一输入和相同目标目录下的封装与提交耗时，区分排队、封装、导出及完成事件。
