# Android 适配计划

Android 端已实现 Keystore 凭据、SAF 用户输出、MP4/MKV 封装、MP3 转换、运行中任务前台服务、启动时队列恢复和计划任务提醒。新的原生媒体处理路径仍待设备验收。

## 当前进度（2026-09-21）

- 已生成 Tauri 2 Android 工程，并将应用启动组装迁到带 `mobile_entry_point` 的 library entry；桌面 `main.rs` 复用同一入口。
- 桌面 updater/process 插件和窗口权限已与移动端隔离；Android 界面不再展示应用内更新、桌面窗口控制、普通文件/目录打开、桌面路径选择和 FFmpeg 路径设置。
- Linux keyring 依赖已限制到 Linux。Android 已在现有 `SecureStore` 边界下接入本地 Keystore 插件：AES-GCM 密钥保存在 AndroidKeyStore，Cookie 密文与 IV 保存在应用私有 SharedPreferences。该链路已通过构建验证，尚未在真实设备上验证跨重启持久化与注销清理。
- 下载分片、轨道与 SQLite 保存在应用私有目录。单个视频成品可通过文件描述符直接写入 SAF 临时文档。多成品任务和不支持随机写入的提供方使用私有目录成品导出。跳过、覆盖、追加后缀三种重名策略共用目标规划，覆盖前备份旧文档。
- 下载弹窗和设置页已接入系统目录选择器；任务列表在 Android 显示用户可见的导出相对路径，不暴露应用私有工作路径。
- `bdl-tauri` 已增加可注入的媒体合并 backend：桌面继续复用现有 FFmpeg 子进程；Android 由独立 `bdl-mobile-media` 插件调用 APK 内置 FFmpeg 原生库，不要求用户安装或配置 FFmpeg。
- [Android 媒体模块](ANDROID_MEDIA.md) 由 Rust 管理输入轨道、封装顺序和输出生命周期，使用按需编译的 ARM64 FFmpeg。Kotlin 管理文档树授权、临时文档和发布收据。
- 下载队列本身继续由 Rust worker 持有，不依赖传输页存活；Tauri setup 启动时会主动启动队列处理，因此恢复不再依赖先打开传输页。Android 新增 `dataSync` 前台服务：有实际下载任务运行时启动，队列空闲时停止，并通过常驻下载通知提高切后台后的进程存活优先级。未来计划时间会全部同步到 WorkManager，每个时间点独立持久化提醒；应用进程已被系统终止时，Worker 只发通知引导用户打开 BDL，打开后由 Rust 队列按持久状态继续处理，不在 Kotlin Worker 中复制下载逻辑。Android 13+ 通知运行时权限已接入：首次为 `prompt` 时请求，用户拒绝后不反复触发系统权限框，并在应用内提示后台状态与定时提醒可能不可见。WorkManager 触发时间仍可能受系统省电策略延后。
- 手机壳层已增加 `platform-mobile` 布局：主导航从桌面左侧栏切为底部五项导航，并加入顶部/底部 safe-area inset；解析页增加显式“粘贴链接”按钮；传输列表保留完整列宽并支持触摸横向滚动，操作列在窄屏保持右侧可见。桌面布局不受影响。
- Tauri 2.12 生成的工程使用 `minSdk 24`、`targetSdk 37` 和 `compileSdk 37`。发布包构建 ARM64。
- 本机默认 JDK 26。`apps/desktop/scripts/tauri.mjs` 会为 Android 构建自动选择 Android Studio 自带的 JDK 21，也可通过 `BDL_ANDROID_JAVA_HOME` 显式指定。
- Android 构建只打包 ARM64 的 libbdl_media.so 与上游许可。构建入口核对原生源码、构建脚本和预编译文件的摘要。
- 新增 `scripts/package-android-release.mjs` / `pnpm --dir apps/desktop android:release` 正式发布入口：初始化生成工程后注入 release signing config，构建 ARM64 APK/AAB，并用 Android `apksigner` 校验 APK。tag release workflow 在配置 `ANDROID_KEY_BASE64`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`（可选独立 `ANDROID_KEYSTORE_PASSWORD`）后上传 Android 资产；缺少固定发布 Keystore 时会明确跳过 Android 资产，不使用临时 debug key 代替正式签名。
- MuMu 模拟器人工 smoke 已能安装启动并进入下载流程。首个运行时问题是媒体插件 `MuxArgs` 无法被 Tauri/Jackson 反序列化；现已改为 `@InvokeArg` 无参参数类，并同步修正 execution 插件的同类参数，回归测试通过。MuMu 旧 WebView 对 OKLCH/color-mix 支持不足导致主题近似黑白，现已增加 sRGB fallback；移动端未登录时右上角直接显示“登录”按钮。第二轮 smoke 还暴露了状态栏覆盖登录按钮和系统 MediaMuxer 合并失败；状态栏已由 Android root WindowInsets 注入真实 system-bar/cutout 边距，媒体路径则已切到 APK 内置 FFmpeg，等待新 APK 在同一素材上复验。
- 当前 `adb devices` 仍无连接设备，因此 MuMu 只能由用户人工 smoke，无法从本机抓取 logcat/WebView 版本；真实 ARM64 设备安装、后台与权限交互 smoke 仍待完成。

## 目标与复用范围

复用 Rust 解析、画质偏好、任务规划、限速和配置默认值机制，以及 Vue 的业务状态和表单。首次面向 ARM64 手机；其他架构、最低 Android 版本和分发渠道在原型验证后确定。

Linux 阶段沿用桌面的 FFmpeg 进程、普通文件路径和现有凭据接口，不为了尚未实现的移动端增加空适配器或一个包办所有操作的平台接口。

## 实施顺序

1. **入口与系统能力。** 启动入口、桌面 updater/process、桌面窗口权限、目录/FFmpeg 路径入口与普通文件打开动作已经完成第一轮隔离。凭据继续沿用 `SecureStore`，Android Keystore 实现已接入并构建通过；真机持久化验证仍待完成。
2. **媒体处理。** 桌面端使用 FFmpeg 进程，Android 在阻塞线程调用内置动态库。两者接受相同的媒体请求，Android 单视频直写还需要存储层持有的文件描述符。
3. **输出与恢复。** 下载分片、SQLite、临时媒体文件放在应用私有目录；最终成品通过独立输出目标保存到用户授权的 SAF 目录，普通路径与 content URI 已明确分离。持久授权、重名策略、原子式临时提交和“保存成功后才完成”已实现；授权撤销、空间不足、复制中断与重试仍需真机故障注入验收。
4. **后台执行。** 队列调度已经在 Rust 后端运行，页面销毁不会丢失 worker；应用启动时会直接启动队列处理。Android `dataSync` 前台服务与下载通知已接入运行中的任务；所有未来计划时间会同步为独立 WorkManager 请求，取消/改期时按当前 Rust 队列重建，进程死亡后仍能到点提醒用户打开应用。当前不会在 WorkManager 中重复实现 Rust 下载器，因此不承诺进程死亡后无人值守继续下载，也不承诺锁屏后无限运行；仍需真机验证系统延迟、前台服务超时和后台启动限制。
5. **手机界面与发布。** 手机主壳已切为底部导航并处理 safe area；Android 13+ 通知运行时权限流程已接入并通过构建验证。继续调整下载弹窗、长列表和目录授权流程，并在真机验证通知拒绝后提示、重新开启通知、窄屏交互与系统权限状态。确定最低系统版本，验证 ABI 打包，完成签名、升级及权限撤销测试。

## 媒体 backend 策略

应用内包含 FFmpeg 8.1.2 与 LAME 3.100。构建方式、依赖来源和设备验收范围见[媒体处理说明](ANDROID_MEDIA.md)。

- MP4 和 MKV 复制原始音视频轨道。
- 独立 MP3 输出支持 JPEG 和 PNG 封面。视频封面和字幕以独立文件保存。
- 真机验收需覆盖 AVC、HEVC、AV1 与实际音频轨道，并比较关键时间戳、色彩/HDR/杜比视界元数据是否完整保留。
- 只构建 ARM64，增加其他 ABI 前应分别验证原生库与包体。
- 发布时保留 FFmpeg 和 LAME 对应的构建材料及第三方许可说明。

## 验收门槛

- 与桌面用相同素材验证 Android 当前承诺的 MP4、MKV、纯音频、HDR 和杜比视界；嵌入字幕和嵌入封面在 Android 首轮应明确不可选。无法封装的组合明确报错，不自动转码或静默降级。
- 无需用户另装 FFmpeg 或指定其路径；设备不能播放某种编码，不应等同于不能下载或合并该轨道。
- 验证锁屏、切后台、杀进程重启、断网恢复、授权撤销、空间不足及最终文件保存失败；不损坏现有文件，也不误报完成。
- 验证运行任务启动/停止前台服务、通知权限被拒绝、系统前台服务时限、应用从最近任务划掉后的实际行为，以及进程终止后多个计划时间仍能分别触发 WorkManager 提醒；这些系统行为未真机验证前不宣称可长期后台下载或精确准点唤醒。
- 使用旧版配置缺字段时的通用默认值机制；保留用户有效设置，不引入按版本号串联的配置迁移。

## 参考

- [Tauri 项目结构与移动入口](https://v2.tauri.app/start/project-structure/)
- [Android 用户文件访问](https://developer.android.com/training/data-storage/shared/documents-files)
- [Android 前台服务类型](https://developer.android.com/develop/background-work/services/fgs/service-types)
- [FFmpeg 流复制](https://ffmpeg.org/ffmpeg.html#Streamcopy)
- [FFmpeg 编译选项](https://github.com/FFmpeg/FFmpeg/blob/master/configure)
- [FFmpegKit 停止维护公告](https://github.com/arthenica/ffmpeg-kit)
- [FFmpeg 许可说明](https://ffmpeg.org/legal.html)
