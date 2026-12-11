// Browser behavior checks with mocked native APIs. Passing does not establish visual quality or native integration.
import { expect, test, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import manifest from '../../package.json' with { type: 'json' };
import type { NormalizedSourceTree } from '../../src/shared/api/dto';
import { builtinDownloadPresets } from '../../src/shared/utils/downloadWorkflow';
import type { DownloadPreset, DownloadTask } from '../../src/shared/api/dto';

async function selectVideos(page: Page, action: string) {
  await page.getByRole('button', { name: /^选择( \(\d+\))?$/ }).click();
  const dialog = page.getByRole('dialog', { name: '选择视频' });
  await dialog.getByRole('button', { name: action, exact: true }).click();
  await dialog.getByRole('button', { name: '确定', exact: true }).click();
  await expect(dialog).toBeHidden();
}

const longMediaTitle = [
  '从街机厅到家用主机回顾经典动作游戏的开发故事',
  '走访当年制作团队寻找被遗忘的角色设定和关卡草图',
  '还原从试玩演示到正式发售之间被删掉的剧情与玩法',
  '对照不同地区版本解释画面配乐操作手感和难度的差别',
  '逐场拆解隐藏挑战和最终对决怎样引导玩家学习招式',
  '查阅旧杂志与访谈理清多年流传的传闻最早从何而来',
  '也看看后来发行的移植版怎样处理老电视画面与音效',
  '结合原始录屏记录每条路线的触发条件与可重复的技巧',
  '最后重访已经消失的街机厅收集玩家记忆中的游戏故事',
  '把零散资料依照时间顺序放回完整的制作与发行年表',
  '让初次接触作品的观众也能看懂这些变化',
].join('');

const installTauriMock = async (
  page: Page,
  theme: 'light' | 'dark',
  environmentReady = true,
  accountLoggedIn = false,
  taskCreationFails = false,
  collectionLoadDelayMs = 0,
) => {
  await page.addInitScript(
    ({ selectedTheme, presets, version, environmentReady, accountLoggedIn, taskCreationFails, collectionLoadDelayMs }) => {
      let callbackId = 1;
      let savedSettings: Record<string, unknown> | undefined;
      const mergeSettings = (base: Record<string, unknown>, patch: Record<string, unknown>) => {
        const next = { ...base };
        for (const [key, value] of Object.entries(patch)) {
          const prior = next[key];
          next[key] = prior && value && typeof prior === 'object' && typeof value === 'object' && !Array.isArray(value)
            ? mergeSettings(prior as Record<string, unknown>, value as Record<string, unknown>) : value;
        }
        return next;
      };
      let pagedFixtureLoaded = 9;
      const pagedFixtureItems = () =>
        Array.from({ length: Math.min(pagedFixtureLoaded, 9) }, (_, index) => ({
          id: `item:favorite:fixture:${index + 1}`,
          title: `分页视频 ${index + 1}`,
          owner_name: '测试用户',
          owner_mid: '42',
          cover_url: null,
          duration_seconds: 60 + index,
          parts: [
            {
              id: `part:favorite:fixture:${index + 1}`,
              title: `分页视频 ${index + 1}`,
              aid: index + 1,
              bvid: `BV1xx411c8m${index}`,
              cid: null,
              duration_seconds: 60 + index,
              streams: [],
              assets: [],
            },
          ],
        }));
      const invocations: string[] = [];
      const preparationJobs: Array<Record<string, unknown>> = [];
      Object.assign(window, {
        __BDL_TEST_INVOKES__: invocations,
        __TAURI_INTERNALS__: {
          metadata: { currentWindow: { label: 'main' } },
          transformCallback: () => callbackId++,
          unregisterCallback: () => undefined,
          convertFileSrc: (path: string) => path,
          invoke: async (
            command: string,
            args?: { request?: { kind?: string; input?: string; source_id?: string; limit?: number } },
          ) => {
            invocations.push(command);
            if (command === 'plugin:app|version') return version;
            if (command === 'account_get') {
              return accountLoggedIn
                ? { logged_in: true, name: '测试用户', avatar_url: null, mid: '42', vip_label: null }
                : { logged_in: false, name: null, avatar_url: null, mid: null, vip_label: null };
            }
            if (command === 'settings_get') {
              return savedSettings ?? {
                settings_schema_version: 4,
                download_presets: presets,
                selected_download_preset: 'video',
                naming_template_version: 2,
                parse_rules: { auto_parse: false, interval_seconds: 2 },
                usage_notice_acknowledged: true,
                auto_check_updates: false,
                theme_preference: selectedTheme,
                tray_enabled: false,
                close_to_tray: false,
                download_dir: 'C:\\Downloads',
                naming_template: '{group}/{parent}/{title}',
                quality: 'best',
                archive_mode: 'fast',
                archive_assets: { cover: true, subtitles: true, danmaku: true, nfo: true },
                output_extension: 'mp4',
                duplicate_naming_strategy: 'skip_existing',
                audio_quality: 'best',
                codec: 'auto',
                missing_quality_policy: 'lower',
                ffmpeg_path: null,
                retain_raw_streams: false,
                embed_cover: false,
                embed_subtitles: false,
                proxy_mode: 'system',
                proxy_url: null,
                log_level: 'info',
                data_dir: null,
                concurrent_tasks: 1,
                retry_count: 3,
                segment_count: 4,
                global_speed_limit_bytes_per_second: null,
                startup_auto_recovery: false,
                auto_refresh_expired_urls: true,
              };
            }
            if (command === 'settings_update') {
              const native = (window as unknown as { __TAURI_INTERNALS__: { invoke: (name: string) => Promise<Record<string, unknown>> } }).__TAURI_INTERNALS__;
              savedSettings = mergeSettings(await native.invoke('settings_get'), (args as { settings: Record<string, unknown> }).settings);
              return savedSettings;
            }
            if (command === 'environment_health') {
              return {
                ready: environmentReady,
                download_directory: {
                  status: 'ready',
                  path: 'C:\\Downloads',
                  message: '保存目录可写。',
                },
                ffmpeg: environmentReady
                  ? {
                      status: 'ready',
                      source: 'system',
                      path: 'C:\\ffmpeg.exe',
                      version: 'ffmpeg version test',
                      message: 'FFmpeg 可用。',
                    }
                  : {
                      status: 'missing',
                      source: 'system',
                      path: 'ffmpeg',
                      version: null,
                      message: '未找到可用的 FFmpeg。',
                    },
              };
            }
            if (command === 'parse_create_source') {
              if (args?.request?.input === 'favorite:fixture') {
                return {
                  source: {
                    id: 'favorite:fixture',
                    kind: 'favorite',
                    input: 'favorite:fixture',
                    title: '分页收藏夹',
                    loaded_count: pagedFixtureLoaded,
                    total_count: 401,
                    has_more: true,
                  },
                  groups: [
                    {
                      id: 'group:favorite:fixture',
                      kind: 'favorite',
                      title: '分页收藏夹',
                      page: {
                        page_number: 1,
                        page_size: 20,
                        loaded_count: pagedFixtureLoaded,
                        total_count: 401,
                        has_more: true,
                      },
                      items: pagedFixtureItems(),
                    },
                  ],
                };
              }
              const isCollectedFolder = args?.request?.input?.includes('/lists/8805852') === true;
              if (isCollectedFolder) {
                if (collectionLoadDelayMs > 0) {
                  await new Promise((resolve) => window.setTimeout(resolve, collectionLoadDelayMs));
                }
                const items = Array.from({ length: 5 }, (_, index) => ({
                  id: `item:collection:fixture:${index + 1}`,
                  title: `合集视频 ${index + 1}`,
                  owner_name: null,
                  owner_mid: '42',
                  cover_url: null,
                  duration_seconds: 60,
                  parts: [
                    {
                      id: `part:collection:fixture:${index + 1}`,
                      title: `合集视频 ${index + 1}`,
                      aid: index + 1,
                      bvid: `BV1xx411c7m${index}`,
                      cid: null,
                      duration_seconds: 60,
                      streams: [],
                      assets: [],
                    },
                  ],
                }));
                return {
                  source: {
                    id: 'collection:179632001:8805852',
                    kind: 'collection',
                    input: args?.request?.input ?? '',
                    title: '双赢之路',
                    loaded_count: 5,
                    total_count: 5,
                    has_more: false,
                  },
                  groups: [
                    {
                      id: 'group:collection:179632001:8805852',
                      kind: 'collection',
                      title: '双赢之路',
                      page: { page_number: 1, page_size: 20, loaded_count: 5, total_count: 5, has_more: false },
                      items,
                    },
                  ],
                };
              }
              return {
                source: {
                  id: 'video:fixture',
                  kind: 'video',
                  input: 'BV1xx411c7mD',
                  title: '测试视频',
                  loaded_count: 1,
                  total_count: 1,
                  has_more: false,
                },
                groups: [
                  {
                    id: 'group:video:fixture',
                    kind: 'video',
                    title: '测试视频',
                    page: null,
                    items: [
                      {
                        id: 'item:video:fixture',
                        title: '测试视频',
                        owner_name: '测试用户',
                        owner_mid: '42',
                        cover_url: null,
                        duration_seconds: 60,
                        parts: [
                          {
                            id: 'part:video:fixture',
                            title: '测试视频',
                            aid: 1,
                            bvid: 'BV1xx411c7mD',
                            cid: 2,
                            duration_seconds: 60,
                            streams: [],
                            assets: [],
                          },
                        ],
                      },
                    ],
                  },
                ],
              };
            }
            if (command === 'parse_load_more' && args?.request?.source_id === 'favorite:fixture') {
              await new Promise((resolve) => setTimeout(resolve, 100));
              pagedFixtureLoaded = Math.min(pagedFixtureLoaded + 20, 401);
              const hasMore = pagedFixtureLoaded < 401;
              return {
                source: {
                  id: 'favorite:fixture',
                  kind: 'favorite',
                  input: 'favorite:fixture',
                  title: '分页收藏夹',
                  loaded_count: pagedFixtureLoaded,
                  total_count: 401,
                  has_more: hasMore,
                },
                groups: [
                  {
                    id: 'group:favorite:fixture',
                    kind: 'favorite',
                    title: '分页收藏夹',
                    page: {
                      page_number: Math.ceil(pagedFixtureLoaded / 20),
                      page_size: 20,
                      loaded_count: pagedFixtureLoaded,
                      total_count: 401,
                      has_more: hasMore,
                    },
                    items: pagedFixtureItems(),
                  },
                ],
              };
            }
            if (command === 'account_library_list') {
              if (args?.request?.kind === 'collected_favorite') {
                return {
                  items: [
                    {
                      kind: 'collected_favorite',
                      media_id: '8805852',
                      title: '双赢之路',
                      description: '测试订阅合集',
                      cover_url:
                        'data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg" width="160" height="96"%3E%3Crect width="160" height="96" fill="%23f1f1f1"/%3E%3C/svg%3E',
                      owner_name: '合集作者',
                      owner_mid: '179632001',
                      media_count: 5,
                      source_url: 'https://space.bilibili.com/179632001/lists/8805852?type=season',
                    },
                  ],
                  total: 1,
                  page: 1,
                  page_size: 20,
                  has_more: false,
                };
              }
              return {
                items: [
                  {
                    kind: 'created_favorite',
                    media_id: '69',
                    title: 'Web',
                    description: '我的收藏夹',
                    cover_url: null,
                    owner_name: '测试用户',
                    owner_mid: '42',
                    media_count: 69,
                    source_url: 'https://space.bilibili.com/42/favlist?fid=69&ftype=create',
                  },
                ],
                total: 1,
                page: 1,
                page_size: 20,
                has_more: false,
              };
            }
            if (command === 'mobile_write_clipboard_text' || command === 'desktop_write_clipboard_text') return navigator.clipboard.writeText((args as { text: string }).text);
            if (command === 'preparation_list') return preparationJobs;
            if (command === 'selection_submit_tasks') {
              const id = `preparation:${preparationJobs.length + 1}`;
              const typed = args as { request: { source_id: string; part_ids: string[] }; snapshot: NormalizedSourceTree; origin: string };
              const job = { id, title: typed.snapshot.source.title, source_id: typed.request.source_id,
                input: typed.snapshot.source.input, origin: typed.origin, status: taskCreationFails ? 'failed' : 'completed',
                total: typed.request.part_ids.length, processed: typed.request.part_ids.length,
                created: 0, skipped_existing: 0, duplicates: [], created_at: new Date().toISOString(),
                error: taskCreationFails ? { code: 'bilibili_request_rejected', message: 'Bilibili 暂时拒绝了请求（HTTP 412）', detail: 'HTTP 412; stage=prepare_selection' } : null };
              preparationJobs.unshift(job);
              return job;
            }
            if (command === 'preparation_cancel' || command === 'preparation_dismiss') {
              const index = preparationJobs.findIndex(job => job.id === (args as { jobId: string }).jobId);
              if (index >= 0) preparationJobs.splice(index, 1);
              return null;
            }
            if (command === 'selection_prepare') return (args as { snapshot: NormalizedSourceTree }).snapshot;
            if (command === 'selection_estimate_size')
              return { estimated_bytes: 0, estimated_parts: 0, unknown_streams: 1 };
            if (command === 'selection_enqueue_batch') {
              if (taskCreationFails) {
                throw {
                  code: 'bilibili_request_rejected',
                  message:
                    'Bilibili 暂时拒绝了请求（HTTP 412），可能是访问过于频繁或触发风控。请稍后重试；持续出现时请重新登录。',
                };
              }
              const ids = (args as { request: { part_ids: string[] } }).request.part_ids;
              const created = ids.map(id => ({
                id, title: id, source_id: 'fixture', status: 'waiting', resources: [], output_path: 'downloads/test.mp4',
                media_selection: null, scheduled_at: null, speed_limit_bytes_per_second: null,
              }));
              return { created, skipped: 0, processed_part_ids: ids, failures: [], blocked: null };
            }
            if (command === 'account_login_qr_start') {
              return {
                qr_url: 'https://example.test/login',
                qrcode_key: 'fixture-key',
                qr_image_svg:
                  '<svg xmlns="http://www.w3.org/2000/svg" width="180" height="180"><rect width="180" height="180" fill="white"/><rect x="20" y="20" width="140" height="140" fill="black"/></svg>',
                expires_in_seconds: 180,
              };
            }
            if (command === 'account_login_qr_poll') {
              return { status: 'waiting', message: '等待扫码', account: null };
            }
            if (command === 'queue_list') return [];
            if (command === 'queue_revision') return 0;
            if (command === 'queue_startup_recovery') {
              return { task_ids: [], auto_recovery_enabled: false };
            }
            if (command === 'plugin:event|listen') return callbackId++;
            return null;
          },
        },
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => undefined },
      });
    },
    { selectedTheme: theme, presets: builtinDownloadPresets(), version: manifest.version, environmentReady, accountLoggedIn, taskCreationFails, collectionLoadDelayMs },
  );
};

test.describe('specific failure diagnostics', () => {
  for (const device of ['desktop', 'phone'] as const) {
    test(`${device} keeps source errors and diagnostic causes distinct`, async ({ page }) => {
      await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 800 } : { width: 390, height: 844 });
      if (device === 'phone')
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      await installTauriMock(page, 'light', true, true);
      await page.addInitScript((structured: boolean) => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
          __COPIED_DIAGNOSTIC__: string;
          __EMPTY_LOGS__?: boolean;
          __DIAGNOSTIC_FOLDER_OPENS__?: number;
        };
        Object.defineProperty(navigator, 'clipboard', {
          configurable: true,
          value: {
            writeText: async (text: string) => {
              target.__COPIED_DIAGNOSTIC__ = text;
            },
          },
        });
        const task = {
          id: 'diagnostic-fixture',
          title: '403 下载测试',
          source_id: 'video:fixture',
          status: 'failed',
          resources: [],
          output_path: 'downloads/403.mp4',
          media_selection: null,
          scheduled_at: null,
          speed_limit_bytes_per_second: null,
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'diagnostics_environment')
            return {
              app_version: '0.8.4',
              os: 'android',
              arch: 'aarch64',
              device: { os_version: '16', android_sdk: 36, webview_version: '130.0' },
              device_info_available: true,
              segment_count: 4,
              concurrent_tasks: 2,
              retry_count: 5,
              proxy_mode: 'system',
            };
          if (command === 'queue_list') return [task];
          if (command === 'diagnostics_export') return { path: 'fixture-diagnostics.json', saved: true };
          if (command === 'diagnostics_open_directory') {
            target.__DIAGNOSTIC_FOLDER_OPENS__ = (target.__DIAGNOSTIC_FOLDER_OPENS__ ?? 0) + 1;
            return null;
          }
          if (command === 'queue_logs')
            return target.__EMPTY_LOGS__
              ? []
              : [
                  {
                    task_id: task.id,
                    ...(structured && { problem: { code: 'bdl.download.no_tracks', traceId: 'a'.repeat(32) } }),
                    level: 'error',
                    message: `[stage=download_video code=remote_forbidden] 请求资源长度失败: HTTP 403 Forbidden\n${'source=1 response cause; '.repeat(200)}\nsource=3 cause=last-source\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token`,
                    created_at: '2026-10-14T12:02:00Z',
                  },
                  { task_id: task.id, level: 'info', message: '重试任务', created_at: '2026-10-14T12:01:00Z' },
                  { task_id: task.id, level: 'error', message: 'Cookie 已失效', created_at: '2026-10-14T12:00:00Z' },
                ];
          return invoke(command, args);
        };
      }, device === 'desktop');
      await page.goto('/');
      await page.getByRole('button', { name: /传输/ }).click();
      const row = page
        .getByRole('list', { name: '传输任务', includeHidden: true })
        .getByRole('listitem', { includeHidden: true })
        .filter({ hasText: '403 下载测试' });
      const summary = device === 'desktop' ? '所选条目没有可下载的媒体轨道。' : 'B 站请求被拒绝';
      await expect(row).toContainText(summary);
      const openDetail = () => row.getByRole('button', { name: '进入 403 下载测试' }).click();
      await openDetail();
      const dialog = page.getByRole('region', { name: '任务详情', exact: true });
      await expect(dialog.getByRole('button', { name: /设置限速|定时开始/ })).toHaveCount(0);
      const openLogs = dialog.getByRole('button', { name: '诊断日志' });
      await expect(dialog.getByRole('heading', { name: `任务失败：${summary}` })).toBeVisible();
      await expect(dialog).toContainText(device === 'desktop' ? '请用当前账号确认该条目' : '确认当前账号能播放');
      await openLogs.click();
      await dialog.getByRole('button', { name: '复制诊断信息', exact: true }).click();
      const copied = await page.evaluate(
        () => (window as unknown as { __COPIED_DIAGNOSTIC__: string }).__COPIED_DIAGNOSTIC__,
      );
      if (device === 'desktop') {
        expect(copied).toContain('bdl.download.no_tracks');
        expect(copied).toContain('a'.repeat(32));
      }
      expect(copied).toContain('HTTP 403 Forbidden');
      expect(copied).toContain('stage=download_video');
      expect(copied).toContain('source=3 cause=last-source');
      expect(copied).toContain('系统: android 16 · aarch64');
      expect(copied).toContain('分段 4 · 并发 2 · 重试 5');
      expect(copied).not.toContain('private-cookie');
      expect(copied).not.toContain('private-token');
      await expect(dialog.getByRole('button', { name: '已复制', exact: true })).toBeVisible();
      const copiedLogs = await page.evaluate(
        () => (window as unknown as { __COPIED_DIAGNOSTIC__: string }).__COPIED_DIAGNOSTIC__,
      );
      expect(copiedLogs).toContain('任务 ID: diagnostic-fixture');
      expect(copiedLogs).toContain('系统: android 16 · aarch64');
      expect(copiedLogs).toContain('[error] 2026-10-14T12:02:00Z');
      expect(copiedLogs).toContain('HTTP 403 Forbidden');
      expect(copiedLogs).toContain('source=3 cause=last-source');
      expect(copiedLogs).not.toContain('事件:');
      expect(copiedLogs).not.toContain('private-cookie');
      expect(copiedLogs).not.toContain('private-token');
      await page.evaluate(() =>
        Object.defineProperty(navigator, 'clipboard', {
          configurable: true,
          value: {
            writeText: async () => {
              throw new Error('clipboard unavailable');
            },
          },
        }),
      );
      await dialog.getByRole('button', { name: /^(已复制|复制诊断信息)$/ }).click();
      await expect(page.getByText('复制失败，请重试', { exact: true })).toBeVisible();
      await expect(dialog.getByRole('button', { name: '复制诊断信息', exact: true })).toBeVisible();
      await dialog.getByRole('button', { name: '导出任务诊断', exact: true }).click();
      if (device === 'desktop') {
        await dialog.getByRole('button', { name: '打开诊断文件夹', exact: true }).click();
        expect(await page.evaluate(() => (window as unknown as { __DIAGNOSTIC_FOLDER_OPENS__: number }).__DIAGNOSTIC_FOLDER_OPENS__)).toBe(1);
        await expect(dialog.getByRole('button', { name: '导出任务诊断', exact: true })).toBeVisible({ timeout: 7000 });
      } else {
        await expect(dialog.getByRole('button', { name: '导出任务诊断', exact: true })).toBeVisible();
      }
      await page.addInitScript(() => {
        (window as unknown as { __EMPTY_LOGS__: boolean }).__EMPTY_LOGS__ = true;
      });
      await page.reload();
      await page.getByRole('button', { name: /传输/ }).click();
      await openDetail();
      await openLogs.click();
      await expect(dialog.getByRole('button', { name: '复制诊断信息', exact: true })).toBeDisabled();
    });
  }
});

test.describe('safe file removal', () => {
  test.use({ deviceScaleFactor: 2.25 });
  for (const theme of ['light', 'dark'] as const) {
    for (const device of ['desktop', 'tablet', 'phone'] as const) {
      test(`${theme} ${device} previews explicit selection and confirms deletion`, async ({ page }) => {
        await page.setViewportSize(
          device === 'desktop'
            ? { width: 1280, height: 800 }
            : device === 'tablet'
              ? { width: 568, height: 356 }
              : { width: 320, height: 844 },
        );
        if (device !== 'desktop')
          await page.addInitScript(() =>
            Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
          );
        await installTauriMock(page, theme, true, true);
        await page.addInitScript(() => {
          const target = window as unknown as {
            __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
            __REMOVAL_CALLS__: Array<{ command: string; args?: Record<string, unknown> }>;
          };
          target.__REMOVAL_CALLS__ = [];
          let tasks = ['selected', 'unselected'].map((id) => ({
            id,
            title: id === 'selected' ? '待删除任务' : '需要保留的任务',
            source_id: 'video:fixture',
            status: 'completed',
            resources: [],
            output_path: `downloads/${'很长的中文下载目录/'.repeat(20)}${id}.mp4`,
            media_selection: null,
            scheduled_at: null,
            speed_limit_bytes_per_second: null,
          }));
          let selectedIds: string[] = [];
          let failedOnce = false;
          let tempRemoved = false;
          const invoke = target.__TAURI_INTERNALS__.invoke;
          target.__TAURI_INTERNALS__.invoke = async (command, args) => {
            target.__REMOVAL_CALLS__.push({ command, args });
            if (command === 'queue_list') return tasks;
            if (command === 'queue_logs') return [];
            if (command === 'queue_delete_preview') {
              selectedIds = (args?.request as { task_ids: string[] }).task_ids;
              return {
                token: 'fixture-confirmation',
                task_ids: selectedIds,
                files: tasks.filter((t) => selectedIds.includes(t.id)).map((t) => t.output_path),
                file_count: selectedIds.length,
                total_bytes: 8192,
                preserved: ['其他任务仍在使用：shared.mp4'],
                roots: [],
              };
            }
            if (command === 'queue_delete_files') {
              if (!failedOnce) {
                failedOnce = true;
                throw {
                  code: 'file_in_use',
                  message: '文件被占用，请关闭播放器后重新确认',
                  detail:
                    '[stage=file_cleanup code=file_in_use] 打开待删除文件失败：C:/downloads/selected.mp4；os_error=32\nCookie: SESSDATA=private-cookie',
                };
              }
              tasks = tasks.filter((t) => !selectedIds.includes(t.id));
              return { updated: [], removed: selectedIds, failed: [] };
            }
            if (command === 'maintenance_cleanup_cache') {
              if (tempRemoved && !args?.treeUri) return { removed_files: 0, removed_bytes: 0, unverified_exports: 0 };
              if (args?.treeUri === 'content://old/videos') return { removed_files: 1, removed_bytes: 8192, unverified_exports: 0 };
              return { removed_files: 1, removed_bytes: 1024, unverified_exports: /Android/.test(navigator.userAgent) ? 1 : 0 };
            }
            if (command === 'mobile_pick_export_directory') {
              if (args?.persist !== false) throw new Error('Cleanup folder selection must be temporary');
              return { tree_uri: 'content://old/videos', display_name: '旧视频' };
            }
            if (command === 'maintenance_temp_preview' && tempRemoved) {
              return { token: 'empty', task_ids: [], files: [], file_count: 0, total_bytes: 0, preserved: [], roots: ['downloads'] };
            }
            if (command === 'maintenance_temp_preview')
              return {
                token: 'temp-confirmation',
                task_ids: [],
                files: ['downloads/orphan.video.m4s.bdlpart.seg0'],
                file_count: 1,
                total_bytes: 4096,
                preserved: ['仍有任务使用的文件'],
                roots: ['downloads'],
              };
            if (command === 'maintenance_cleanup_temp') {
              tempRemoved = true;
              return { removed_files: 1, removed_bytes: 4096, unverified_exports: 0 };
            }
            return invoke(command, args);
          };
        });
        await page.goto('/');
        await page.getByRole('button', { name: /传输/ }).click();
        await page.getByRole('tab', { name: /已完成/ }).click();
        const row = page
          .getByRole('list', { name: '传输任务', includeHidden: true })
          .getByRole('listitem', { includeHidden: true })
          .filter({ hasText: '待删除任务' });
        await row.getByRole('button', { name: '进入 待删除任务' }).click();
        await page.getByRole('button', { name: '删除任务', exact: true }).click();
        await page
          .getByRole('menuitem', { name: '删除任务及文件', exact: true })
          .click();
        const dialog = page.getByRole('dialog', { name: '删除任务及文件', exact: true });
        await expect(dialog.getByText(/1 个成品或附件/)).toBeVisible();
        const deletionCalls = () =>
          page.evaluate(
            () =>
              (window as unknown as { __REMOVAL_CALLS__: Array<{ command: string }> }).__REMOVAL_CALLS__.filter(
                (c) => c.command === 'queue_delete_files',
              ).length,
          );
        expect(await deletionCalls()).toBe(0);
        await dialog.getByRole('button', { name: '取消', exact: true }).click();
        await expect(dialog).toBeHidden();
        expect(await deletionCalls()).toBe(0);
        await page.getByRole('button', { name: '返回传输' }).click();

        await row.getByRole('checkbox').check();
        await page.getByRole('button', { name: '批量操作', exact: true }).click();
        await page.getByRole('menuitem', { name: '删除所选任务及文件', exact: true }).click();
        await expect(dialog.getByText(/1 个成品或附件/)).toBeVisible();
        await dialog.getByText('查看将删除的文件', { exact: true }).click();
        await expect(dialog.getByText(/selected.mp4/, { exact: false })).toBeVisible();
        await dialog.getByRole('button', { name: '确认删除任务及文件', exact: true }).click();
        await expect(dialog.getByText(/文件被占用/)).toBeVisible();
        await dialog.getByText('错误详情', { exact: true }).click();
        await expect(dialog.getByText(/os_error=32/)).toBeVisible();
        await expect(dialog).not.toContainText('private-cookie');
        await expect(dialog.getByRole('button', { name: '复制错误信息', exact: true })).toBeVisible();
        await expect(dialog.getByRole('button', { name: '确认删除任务及文件', exact: true })).toBeDisabled();
        await expect(row).toBeVisible();
        await dialog.getByRole('button', { name: '重新查看文件', exact: true }).click();
        await dialog.getByRole('button', { name: '确认删除任务及文件', exact: true }).click();
        await expect(dialog).toBeHidden();
        await expect(row).toHaveCount(0);
        await expect(page.getByText('需要保留的任务', { exact: true })).toBeVisible();
        const previews = await page.evaluate(() =>
          (
            window as unknown as {
              __REMOVAL_CALLS__: Array<{ command: string; args?: { request?: { task_ids: string[] } } }>;
            }
          ).__REMOVAL_CALLS__
            .filter((c) => c.command === 'queue_delete_preview')
            .map((c) => c.args?.request?.task_ids),
        );
        expect(previews.every((ids) => JSON.stringify(ids) === '["selected"]')).toBe(true);
        if (device !== 'phone') {
          await page.getByRole('button', { name: /^设置(?: 偏好与维护)?$/ }).click();
          await selectSettingsSection(page, '高级');
          await page.getByText('存储与诊断', { exact: true }).click();
        } else {
          await page
            .getByRole('navigation', { name: '主导航' })
            .getByRole('button', { name: '我的', exact: true })
            .click();
          await page.getByRole('button', { name: '存储与诊断', exact: true }).click();
        }
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        const cleanup = page.getByRole('dialog', { name: '清理下载临时文件', exact: true });
        await expect(cleanup.getByText(/1 个临时文件/)).toBeVisible();
        await cleanup.getByRole('button', { name: '取消', exact: true }).click();
        const tempCalls = () =>
          page.evaluate(
            () =>
              (window as unknown as { __REMOVAL_CALLS__: Array<{ command: string }> }).__REMOVAL_CALLS__.filter(
                (c) => c.command === 'maintenance_cleanup_temp',
              ).length,
          );
        expect(await tempCalls()).toBe(0);
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        await cleanup.getByRole('button', { name: '确认清理', exact: true }).click();
        await expect(cleanup).toBeHidden();
        expect(await tempCalls()).toBe(1);
        await expect(page.getByText(/已释放 5.0 KB/)).toBeVisible();
        if (device !== 'desktop') {
          await page.getByRole('button', { name: '选择原保存文件夹' }).click();
          await expect(page.getByText(/已释放 13 KB/)).toBeVisible();
          await expect(page.getByRole('button', { name: '选择原保存文件夹' })).toHaveCount(0);
        }
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        await expect(page.getByText('没有需要清理的文件。')).toBeVisible();
        await expect(cleanup).toBeHidden();
        expect(await tempCalls()).toBe(1);
      });
    }
  }
});

test('mobile shell keeps navigation and downloads usable without desktop steps', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
  });
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await expect(page.getByRole('navigation', { name: '主导航' })).toBeVisible();
  await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('button')).toHaveCount(4);
  await expect(page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的' })).toBeVisible();
  await expect(page.getByRole('navigation', { name: '操作阶段' })).toHaveCount(0);
  await expect(page.locator('.mobile-header')).toBeVisible();
  await expect(page.locator('.mobile-header .account-button')).toHaveCount(0);
  await expect(page.locator('.mobile-header').getByRole('button')).toHaveCount(0);
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();

  const results = page.getByRole('list', { name: '解析结果' });
  const first = results.getByRole('listitem').first();
  await first.getByRole('checkbox').click();
  await expect(first.getByRole('checkbox')).toBeChecked();
  await expect(page.getByRole('button', { name: '下载所选 (1)', exact: true })).toBeEnabled();
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
  }
  await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
  const downloadDialog = page.getByRole('dialog');
  await expect(downloadDialog).toBeVisible();
  await expect(downloadDialog.getByRole('button', { name: '选择目录', exact: true })).toBeVisible();
  await expect(downloadDialog.getByRole('button', { name: '开始下载', exact: true })).toBeDisabled();
});

test.describe('adaptive Android workspace', () => {
  test.use({ deviceScaleFactor: 2.25 });
  for (const theme of ['light', 'dark'] as const) {
    test(`${theme} navigation preserves selection on rotation`, async ({ page }) => {
      await page.setViewportSize({ width: 568, height: 356 });
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Tablet' }),
      );
      if (theme === 'dark')
        await page.addInitScript(() => {
          const matchMedia = window.matchMedia.bind(window);
          window.matchMedia = (query) => {
            const media = matchMedia(query);
            if (query.includes('(min-width: 480px)') && query.includes('(max-height: 500px)')) {
              Object.defineProperties(media, {
                addEventListener: { value: undefined },
                removeEventListener: { value: undefined },
              });
            }
            return media;
          };
        });
      await installTauriMock(page, theme, true, true);
      await page.addInitScript(() => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          const result = await invoke(command, args);
          if (command === 'parse_create_source') {
            const tree = result as NormalizedSourceTree;
            tree.source.title = '【免费开源】Rust 开发的新一代哔哩哔哩下载器 | 4k+批量（请勿滥用）';
            tree.groups[0]!.items[0]!.title = tree.source.title;
            tree.groups[0]!.items[0]!.parts[0]!.title = tree.source.title;
            const items = tree.groups[0]!.items;
            tree.groups[0]!.items = Array.from(
              { length: 40 },
              (_, index) =>
                items[index] ?? {
                  ...items[1]!,
                  id: `density-item-${index}`,
                  title: `分页视频 ${index + 1}`,
                  parts: [{ ...items[1]!.parts[0]!, id: `density-part-${index}`, title: `分页视频 ${index + 1}` }],
                },
            );
            tree.source.loaded_count = 40;
            tree.source.total_count = 40;
            tree.source.has_more = false;
          }
          return result;
        };
      });
      await page.goto('/');
      await page.getByLabel('Bilibili 链接或 BV / AV').fill('favorite:fixture');
      await page.getByRole('button', { name: '开始解析' }).click();

      const results = page.getByRole('list', { name: '解析结果' });
      await expect(results.getByRole('checkbox')).toHaveCount(40);
      await results.getByRole('listitem').first().getByRole('checkbox').click();
      const nav = page.getByRole('navigation', { name: '主导航' });
      const download = page.getByRole('button', { name: '下载所选 (1)', exact: true });
      await expect(download).toBeEnabled();
      await results.getByRole('checkbox').nth(1).check();
      await expect(page.getByRole('button', { name: '下载所选 (2)', exact: true })).toBeEnabled();
      await selectVideos(page, '全部选择');
      await expect(page.getByRole('button', { name: '下载所选 (40)', exact: true })).toBeEnabled();
      await selectVideos(page, '清空选择');
      await expect(page.getByRole('button', { name: '下载所选 (0)', exact: true })).toBeDisabled();
      for (const viewport of [{ width: 390, height: 844 }, { width: 568, height: 356 }]) {
        await page.setViewportSize(viewport);
        await expect(page.getByText('共 40 个视频', { exact: true })).toBeVisible();
        await expect(page.getByRole('button', { name: '加载选项', exact: true })).toHaveCount(0);
      }
      await results.getByRole('listitem').first().getByRole('checkbox').click();
      for (const viewport of [
        { width: 568, height: 356, rail: true },
        { width: 768, height: 900, rail: true },
        { width: 767, height: 900, rail: false },
        { width: 600, height: 500, rail: true },
        { width: 600, height: 501, rail: false },
        { width: 480, height: 320, rail: true },
        { width: 479, height: 320, rail: false },
        { width: 1280, height: 800, rail: true },
        { width: 390, height: 844, rail: false },
        { width: 568, height: 356, rail: true },
      ]) {
        await page.setViewportSize({ width: viewport.width, height: viewport.height });
        await expect(download).toBeEnabled();
      }
      await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
      const dialog = page.getByRole('dialog', { name: '下载设置' });
      const preset = dialog.getByRole('combobox', { name: /^下载预设/ });
      await preset.click();
      const option = page.getByRole('option', { name: '快速下载', exact: true });
      await option.click();
      await expect(preset).toContainText('快速下载');
      await page.keyboard.press('Escape');
      await expect(page.getByRole('button', { name: '下载所选 (1)', exact: true })).toBeFocused();
      const libraryButton = nav.getByRole('button', { name: '收藏', exact: true });
      await libraryButton.focus();
      await page.keyboard.press('Enter');
      await expect(libraryButton).toHaveAttribute('aria-current', 'page');
      await expect(page.locator('.library-panel')).toBeVisible();
      await nav.getByRole('button', { name: '传输', exact: true }).click();
      await expect(page.locator('.transfer-main')).toBeVisible();
      await nav.getByRole('button', { name: '设置', exact: true }).click();
      await expect(page.getByRole('tab', { name: '通用', exact: true })).toBeVisible();
      await nav.getByRole('button', { name: '解析', exact: true }).click();
      await expect(download).toBeEnabled();
      const calls = await page.evaluate(
        () => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__,
      );
      expect(calls.filter((command) => command === 'parse_create_source')).toHaveLength(1);
      await expect(page.locator('.window-controls')).toHaveCount(0);
    });
  }
});

for (const theme of ['light', 'dark'] as const) {
  test(`tablet dialogs ${theme} preserve form input and restore focus after rotation`, async ({ page }) => {
    await page.setViewportSize({ width: 800, height: 1280 });
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Tablet' });
    });
    await installTauriMock(page, theme, true, true);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        const result = await invoke(command, args);
        if (command === 'parse_create_source')
          (result as NormalizedSourceTree).source.title = '这是一个特别长的收藏夹标题'.repeat(12);
        return result;
      };
    });
    await page.goto('/');
    await page.getByLabel('Bilibili 链接或 BV / AV').fill('favorite:fixture');
    await page.getByRole('button', { name: '开始解析' }).click();
    await page
      .getByRole('list', { name: '解析结果' })
      .getByRole('listitem')
      .first()
      .getByRole('checkbox')
      .click();
    await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    await expect(dialog).toBeVisible();
    await dialog.getByRole('combobox', { name: /^重名处理/ }).click();
    await page.getByRole('option', { name: '扩展文件名', exact: true }).click();
    for (const viewport of [
      { width: 800, height: 1280 },
      { width: 1280, height: 800 },
      { width: 600, height: 800 },
      { width: 640, height: 480 },
      { width: 375, height: 430 },
      { width: 320, height: 568 },
      { width: 800, height: 360 },
    ]) {
      await page.setViewportSize(viewport);
      await expect(dialog.getByRole('combobox', { name: /^重名处理/ })).toContainText('扩展文件名');
    }
    await page.setViewportSize({ width: 800, height: 1280 });
    await dialog.getByRole('combobox', { name: /^重名处理/ }).click();
    await page.getByRole('option', { name: '扩展文件名', exact: true }).click();
    await expect(dialog.getByRole('combobox', { name: /^重名处理/ })).toContainText('扩展文件名');
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();
    await expect(page.getByRole('button', { name: '下载所选 (1)', exact: true })).toBeFocused();
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`tablet dialogs ${theme} preset editor keeps controls and draft on rotation`, async ({ page }) => {
    await page.setViewportSize({ width: 800, height: 1280 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Tablet' }),
    );
    await installTauriMock(page, theme, true, true);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);
    const trigger = await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });
    await editor.getByRole('textbox', { name: '预设名称', exact: true }).fill('平板自定义下载预设');
    for (const viewport of [
      { width: 1280, height: 800 },
      { width: 500, height: 700 },
      { width: 800, height: 360 },
    ]) {
      await page.setViewportSize(viewport);
      await expect(editor.getByRole('textbox', { name: '预设名称', exact: true })).toHaveValue('平板自定义下载预设');
    }
    await editor.getByRole('button', { name: '取消', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await expect(trigger).toBeFocused();
  });
}

test('mobile library supports selection and page actions', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() =>
    Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
  );
  await installTauriMock(page, 'light', true, true);
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {

      const result = await invoke(command, args);
      if (command === 'parse_create_source') {
        const tree = result as NormalizedSourceTree;
        tree.groups?.forEach((group) =>
          group.items.forEach((item, index) => {
            item.cover_url = index === 0 ? 'http://i0.hdslb.com/test-cover.svg' : null;
          }),
        );
      }
      return result;
    };
  });
  const referers: Array<string | undefined> = [];
  await page.route('https://i0.hdslb.com/test-cover.svg', async (route) => {
    referers.push(route.request().headers().referer);
    await route.fulfill({
      contentType: 'image/svg+xml',
      body: '<svg xmlns="http://www.w3.org/2000/svg" width="160" height="100"><rect width="160" height="100" fill="#c7d8cf"/></svg>',
    });
  });
  await page.goto('/');
  const nav = page.getByRole('navigation', { name: '主导航' });
  await nav.getByRole('button', { name: '收藏' }).click();
  await page.getByRole('tab', { name: /^订阅(?:\s|$)/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  await expect(page.getByRole('heading', { name: '双赢之路', exact: true })).toBeVisible();
  const folderRow = page.getByRole('list', { name: '集合内容' }).getByRole('listitem').first();
  const cover = folderRow.locator('img').first();
  await expect(cover).toHaveAttribute('src', 'https://i0.hdslb.com/test-cover.svg');
  await expect.poll(() => cover.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(160);
  expect(referers).toEqual([undefined]);
  await folderRow.getByRole('button', { name: '进入 合集视频 1' }).click();
  await expect(page.getByRole('heading', { name: /测试视频/ })).toBeVisible();
  await page.getByRole('button', { name: '返回合集' }).click();
  await expect(folderRow.getByRole('checkbox')).toBeVisible();
  await folderRow.getByRole('checkbox').click();
  await expect(folderRow.getByRole('checkbox')).toBeChecked();
  const download = page.getByRole('button', { name: '下载所选 (1)', exact: true });
  await expect(download).toBeEnabled();
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
  }
  await download.click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '返回收藏', exact: true }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  await nav.getByRole('button', { name: '传输' }).click();
  await expect(page.getByRole('button', { name: '排序', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: '搜索当前分类' })).toHaveCount(0);
  await nav.getByRole('button', { name: '收藏' }).click();
  await expect(page.getByRole('button', { name: '搜索当前分类' })).toBeVisible();
  await nav.getByRole('button', { name: '我的' }).click();
  await expect(page.locator('.profile-card')).toBeVisible();
  await expect(page.locator('.workspace-enter-active, .workspace-leave-active')).toHaveCount(0);
  await page.getByRole('button', { name: '速度与续传', exact: true }).click();
  await page.getByRole('combobox', { name: '下载总限速', exact: true }).click();
  await page.getByRole('option', { name: '10 MB/s', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toHaveCount(0);
  await nav.getByRole('button', { name: '传输' }).click();
  await expect(page.locator('.transfer-main')).toBeVisible();
  await nav.getByRole('button', { name: '我的' }).click();
  await page.getByRole('button', { name: /关于 BDL/ }).click();
  await expect(page.getByText('GitHub 仓库')).toBeVisible();
});

test.describe('populated Android interactions', () => {
  test.use({ deviceScaleFactor: 2.25 });

  test('Android failed task can be retried from its detail page', async ({ page }) => {
    await page.setViewportSize({ width: 568, height: 356 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Tablet' }),
    );
    await installTauriMock(page, 'light', true, true);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        __RETRY_REQUESTS__: unknown[];
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      const requests: unknown[] = [];
      target.__RETRY_REQUESTS__ = requests;
      const task = {
        id: 'failed-media',
        title: '中秋家传一味',
        source_id: 'video:fixture',
        status: 'failed',
        resources: [],
        output_path: 'downloads/中秋.mp4',
        refresh_intent: null,
        media_selection: null,
        scheduled_at: null,
        speed_limit_bytes_per_second: null,
      };
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'queue_logs') return [];
        if (command === 'queue_list') return [task];
        if (command === 'queue_retry') {
          requests.push(args);
          task.status = 'waiting';
          return task;
        }
        return invoke(command, args);
      };
    });
    await page.goto('/');
    await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: /传输/ }).click();
    await page.getByRole('tab', { name: /失败/ }).click();
    const row = page.getByRole('list', { name: '传输任务' }).getByRole('listitem');
    await expect(row).toHaveCount(1);
    await row.getByRole('button', { name: /^进入 / }).click();
    const menu = page.getByRole('region', { name: '任务详情' });
    const retry = menu.getByRole('button', { name: '重试', exact: true });
    await expect(retry).toBeVisible();
    await expect(retry).toBeEnabled();
    await retry.click();
    await menu.getByRole('button', { name: '返回传输' }).click();
    await expect(menu).toHaveCount(0);
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __RETRY_REQUESTS__: unknown[] }).__RETRY_REQUESTS__))
      .toEqual([{ taskId: 'failed-media' }]);
    await expect(row).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
  });

  test('mobile menus, list virtualization and settings navigation work with populated data', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, 'light', true, true);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {

        if (command === 'queue_logs') return [];
        if (command === 'queue_list')
          return Array.from({ length: 243 }, (_, index) => ({
            id: `mobile-task-${index}`,
            title: ['测试屏幕 · 壁纸级 4K 8K HDR 画面', 'bilibili 8K 带你看亚洲 33 个国家', '异环高效锄地路线 1'][
              index % 3
            ],
            source_id: 'video:fixture',
            status: index === 0 ? 'downloading' : index === 1 ? 'paused' : index === 2 ? 'failed' : 'completed',
            resources:
              index === 0
                ? [
                    {
                      id: 'resource:video',
                      kind: 'video',
                      intent: 'video',
                      status: 'downloading',
                      target_path: 'downloads/video.m4s',
                    },
                  ]
                : [],
            output_path: 'downloads/测试视频.mp4',
            refresh_intent: {
              input: { kind: 'video_bvid', bvid: 'BV1fixture' },
              cid: index + 1,
              cover_url: 'http://i0.hdslb.com/transfer-cover.svg',
              duration_seconds: 60,
            },
            media_selection: null,
            scheduled_at: null,
            speed_limit_bytes_per_second: null,
          }));
        const result = await invoke(command, args);
        if (command === 'account_library_list') {
          const list = result as {
            items: Array<{ title: string; source_url: string; media_count: number }>;
            total: number;
          };
          list.total = 33;
          list.items[0] = { ...list.items[0], title: '默认收藏夹', source_url: 'favorite:fixture', media_count: 356 };
        }
        if (command === 'parse_create_source') {
          const tree = result as NormalizedSourceTree;
          tree.source.title = '默认收藏夹';
          tree.source.total_count = 356;
          tree.source.loaded_count = 40;
          const base = tree.groups[0].items[0];
          tree.groups[0].items = Array.from({ length: 40 }, (_, index) => ({
            ...base,
            id: `item-${index}`,
            title: ['测试屏幕 · 壁纸级 4K 8K HDR 画面', 'bilibili 8K 带你看亚洲 33 个国家', '异环高效锄地路线 1'][
              index % 3
            ],
            parts: [{ ...base.parts[0], id: `part-${index}` }],
          }));
        }
        return result;
      };
    });
    await page.route('https://i0.hdslb.com/transfer-cover.svg', (route) =>
      route.fulfill({
        contentType: 'image/svg+xml',
        body: '<svg xmlns="http://www.w3.org/2000/svg" width="160" height="90"><rect width="160" height="90" fill="#d8c9d1"/></svg>',
      }),
    );
    await page.goto('/');
    await expect(page.getByRole('button', { name: '开始解析' })).toBeVisible();
    const nav = page.getByRole('navigation', { name: '主导航' });
    await nav.getByRole('button', { name: '收藏' }).click();
    const firstCollection = page.locator('.library-card').first();
    await expect(firstCollection.locator('.library-description')).toHaveCount(0);
    await expect(firstCollection).toContainText('356 个视频');
    await expect(firstCollection).toHaveAccessibleName('进入 默认收藏夹');
    await page.setViewportSize({ width: 568, height: 356 });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: '进入 默认收藏夹' }).click();
    await holdNextParsePage(page, 40);
    await page.getByRole('button', { name: '继续解析', exact: true }).click();
    await expect(page.getByRole('list', { name: '集合内容' }).getByRole('listitem').first()).toBeVisible();
    await page.getByRole('button', { name: '停止解析', exact: true }).click();
    await expect(page.getByRole('group', { name: '解析进度与操作' })).toContainText('40 / 356');
    await expect(page.getByRole('tablist')).toHaveCount(0);
    await expect(page.getByRole('button', { name: '继续解析', exact: true })).toHaveCount(1);
    await expect(page.getByRole('combobox')).toHaveCount(0);
    const pagination = page.getByRole('navigation', { name: '集合内容分页' });
    await expect(pagination.getByRole('button', { name: '上一页' })).toBeDisabled();
    await expect(pagination.getByRole('button', { name: '下一页' })).toBeEnabled();
    await expect(pagination.getByRole('button', { name: '第 1 页', exact: true })).toHaveAttribute('aria-current', 'page');
    for (const width of [390, 320]) {
      await page.setViewportSize({ width, height: 844 });
    }
    await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: '返回收藏', exact: true }).click();
    await nav.getByRole('button', { name: /传输/ }).click();
    await expect(page.getByRole('list', { name: '传输任务' })).toBeVisible();
    await expect(page.getByRole('table', { name: '传输任务' })).toHaveCount(0);
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').filter({ hasText: '下载视频中' })).toHaveCount(1);
    await page.getByRole('tab', { name: /失败/ }).click();
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByRole('button', { name: '重试', exact: true })).toBeVisible();
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first()).toContainText('失败');
    await page.getByRole('tab', { name: /已完成/ }).click();
    await expect(page.getByRole('button', { name: '搜索已完成任务' })).toBeVisible();
    await expect(page.getByRole('searchbox', { name: '搜索已完成任务' })).toHaveCount(0);
    await page.getByRole('button', { name: '搜索已完成任务' }).click();
    await expect(page.getByRole('searchbox', { name: '搜索已完成任务' })).toBeVisible();
    await page.getByRole('button', { name: '关闭搜索' }).click();
    await expect(page.getByRole('list', { name: '传输任务' }).locator('img').first()).toHaveAttribute(
      'src',
      'https://i0.hdslb.com/transfer-cover.svg',
    );
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByText('已完成', { exact: true })).toHaveCount(0);
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByRole('button', { name: '播放' })).toBeVisible();
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByText('打开文件', { exact: true })).toHaveCount(0);
    await expect(page.locator('.mobile-header')).toBeVisible();
    const firstTask = page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first();
    await firstTask.getByRole('checkbox').click();



    await expect(firstTask.getByRole('checkbox')).toBeChecked();
    await firstTask.getByRole('checkbox').click();

    await expect(firstTask.getByRole('checkbox')).not.toBeChecked();
    await firstTask.getByRole('button', { name: /^进入 / }).click();
    await expect(page.getByRole('region', { name: '任务详情' })).toBeVisible();
    await page.getByRole('button', { name: '返回传输' }).click();
    await page.getByRole('button', { name: '排序', exact: true }).click();
    await page.getByRole('menuitemcheckbox', { name: '名称（升序）' }).click();
    await page.getByRole('button', { name: '排序', exact: true }).click();
    await expect(page.getByRole('menuitemcheckbox', { name: '名称（升序）' })).toBeChecked();
    await page.keyboard.press('Escape');
    // Exercise virtualization with both row sizes, including its final window.
    const tasks = page.getByRole('list', { name: '传输任务' });
    for (const viewport of [
      { width: 568, height: 356, row: 64 },
      { width: 390, height: 844, row: 62 },
    ]) {
      await page.setViewportSize({ width: viewport.width, height: viewport.height });
      if (viewport.width === 568) {
        await expect(tasks.getByRole('listitem').first().getByText('已完成', { exact: true })).toHaveCount(0);
        await expect(
          tasks.getByRole('listitem').first().getByRole('button', { name: '播放', exact: true }),
        ).toBeVisible();
      }
      await tasks.evaluate((list) => {
        list.scrollTop = list.scrollHeight;
      });
      expect(await tasks.getByRole('listitem').count()).toBeLessThan(40);
    }
    await nav.getByRole('button', { name: '我的' }).click();
    await expect(page.locator('.profile-card')).toBeVisible();
    await expect(page.locator('.workspace-enter-active, .workspace-leave-active')).toHaveCount(0);
    await page.getByRole('button', { name: '速度与续传', exact: true }).click();
    await expect(page.getByRole('combobox', { name: '下载总限速', exact: true })).toBeVisible();
    await page.getByRole('button', { name: '返回我的', exact: true }).click();
    await page
      .getByRole('button', { name: /外观：/ })
      .first()
      .click();
    await page.getByRole('menuitemcheckbox', { name: '深色' }).click();
    await page.keyboard.press('Escape');
    await expect(page.locator('html')).toHaveClass(/dark/);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await page.getByRole('button', { name: '下载与保存', exact: true }).click();
    await nav.getByRole('button', { name: /传输/ }).click();
    await expect(page.getByRole('list', { name: '传输任务' })).toBeVisible();
    await expect(page.locator('.workspace-enter-active, .workspace-leave-active')).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
  });
});

test('mobile batch selection and removal keep the download action reachable', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.addInitScript(() =>
    Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
  );
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '多行输入', exact: true }).click();
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD\nBV1xx411c7mE');
  await page.getByRole('button', { name: '开始解析' }).click();
  const list = page.getByRole('list', { name: '批量解析结果' });
  await expect(list.getByRole('listitem')).toHaveCount(2);
  await list.getByRole('button', { name: '更多操作' }).last().click();
  await page.getByRole('menuitem', { name: '移除这个链接' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await list.getByRole('checkbox').first().setChecked(true);
  await expect(page.getByRole('button', { name: '下载所选 (1)' })).toBeEnabled();
});

test('renders navigation icon bodies before the first painted frame', async ({ page }) => {
  await page.addInitScript(() => {
    const samples: Array<{ navItems: number; icons: number }> = [];
    Object.assign(window, { __BDL_ICON_SAMPLES__: samples });
    const sample = () => {
      const navItems = document.querySelectorAll('.nav-item').length;
      if (navItems > 0) {
        const icons = Array.from(document.querySelectorAll('.nav-item svg')).filter(
          (svg) => svg.childElementCount > 0,
        ).length;
        samples.push({ navItems, icons });
      }
      if (samples.length < 10) requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  await installTauriMock(page, 'light');
  await page.goto('/');

  await expect(page.locator('.nav-item')).toHaveCount(5);
  await expect(page.locator('.nav-item svg')).toHaveCount(5);
  const samples = await page.evaluate(
    () =>
      (window as Window & { __BDL_ICON_SAMPLES__?: Array<{ navItems: number; icons: number }> }).__BDL_ICON_SAMPLES__ ??
      [],
  );
  expect(samples.length).toBeGreaterThan(0);
  expect(samples.some(({ navItems, icons }) => icons < navItems)).toBe(false);
});

test('renders dynamic icon buttons before paint without Iconify network access', async ({ page }) => {
  await page.addInitScript(() => {
    const samples: Array<{ buttons: number; icons: number }> = [];
    Object.assign(window, { __BDL_ICON_BUTTON_SAMPLES__: samples });
    const sample = () => {
      const buttons = document.querySelectorAll('.ui-icon-button').length;
      if (buttons > 0) {
        const icons = Array.from(document.querySelectorAll('.ui-icon-button svg')).filter(
          (svg) => svg.childElementCount > 0,
        ).length;
        samples.push({ buttons, icons });
      }
      if (samples.length < 10) requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  await page.route(/https:\/\/(?:api\.iconify\.design|api\.simplesvg\.com|api\.unisvg\.com)\/.*/, (route) =>
    route.abort(),
  );
  await installTauriMock(page, 'light');
  await page.goto('/');

  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '预设');
  const editButton = page.getByRole('button', { name: /^编辑预设 / }).first();
  await expect(editButton).toBeVisible();
  await expect(editButton.locator('svg')).toHaveCount(1);
  await expect(editButton.locator('svg > *')).not.toHaveCount(0);
  const samples = await page.evaluate(
    () =>
      (window as Window & { __BDL_ICON_BUTTON_SAMPLES__?: Array<{ buttons: number; icons: number }> })
        .__BDL_ICON_BUTTON_SAMPLES__ ?? [],
  );
  expect(samples.length).toBeGreaterThan(0);
  expect(samples.some(({ buttons, icons }) => icons < buttons)).toBe(false);
});

for (const width of [375, 900, 1280]) {
  test(`appearance labels follow theme selection at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    if (width === 375) {
      await page.addInitScript(() => {
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
      });
    }
    await installTauriMock(page, 'dark');
    await page.goto('/');
    if (width === 375) {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的' }).click();
    } else {
      await expect(page.getByRole('button', { name: /^外观：/ })).toHaveCount(0);
      await page.getByRole('button', { name: '设置 偏好与维护' }).click();
      await page.getByRole('region', { name: '设置', exact: true }).getByRole('tab', { name: '通用' }).click();
      await expect(page.getByRole('radio', { name: '深色' })).toBeChecked();
      for (const label of ['跟随系统', '浅色', '深色']) {
        const radio = page.getByRole('radio', { name: label });
        await radio.press('Space');
        await expect(radio).toBeChecked();
        await expect(page.locator('html')).toHaveAttribute('data-theme', label === '深色' ? 'dark' : 'light');
      }
      const tray = page.getByRole('switch', { name: '启用系统托盘' });
      const closeToTray = page.getByRole('switch', { name: '关闭窗口时收起到托盘' });
      await expect(closeToTray).toBeDisabled();
      await tray.click();
      await closeToTray.click();
      await expect(closeToTray).toBeChecked();
      await tray.click();
      await expect(closeToTray).toBeDisabled();
      await expect(closeToTray).not.toBeChecked();
      return;
    }
    const appearance = page.getByRole('button', { name: /^外观：/ });
    await expect(appearance).toHaveAccessibleName('外观：深色');
    for (const label of ['跟随系统', '浅色', '深色']) {
      await appearance.focus();
      await appearance.press('Enter');
      const item = page.getByRole('menuitemcheckbox', { name: label, exact: true });
      await expect(item).toBeVisible();
      await item.focus();
      await item.press('Enter');
      await page.keyboard.press('Escape');
      await expect(page.getByRole('menu')).not.toBeVisible();
      await expect(appearance).toBeFocused();
      await expect(appearance.getByText(label, { exact: true })).toBeVisible();
      await expect(appearance).toHaveAccessibleName(`外观：${label}`);
      await expect(page.locator('html')).toHaveAttribute('data-theme', label === '深色' ? 'dark' : 'light');
    }
  });
}

test('native browser context menu is suppressed', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await expect(page.getByRole('heading', { name: /^(解析链接|从一个链接开始)$/ })).toBeVisible();

  const contextMenuAllowed = await page.evaluate(() =>
    document.body.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })),
  );

  expect(contextMenuAllowed).toBe(false);
});

test('parse source can be submitted with Ctrl+Enter', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');

  const input = page.getByLabel('Bilibili 链接或 BV / AV');
  await input.fill('BV1xx411c7mD');
  await page.evaluate(() => {
    const runtime = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let first = true;
    let cancel: (() => void) | undefined;
    runtime.invoke = async (cmd, args) => {
      if (cmd === 'parse_create_source' && first) {
        first = false;
        return new Promise((_resolve, reject) => { cancel = () => reject({ code: 'parse_cancelled', message: '解析已停止' }); });
      }
      if (cmd === 'parse_cancel') { cancel?.(); return; }
      return invoke(cmd, args);
    };
  });
  await input.press('Control+Enter');
  await page.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(input).toHaveValue('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析', exact: true }).click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
});

test('one input accepts multiline paste and opens a video before its collection', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  const input = page.getByLabel('Bilibili 链接或 BV / AV', { exact: true });
  await input.evaluate((element) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', 'BV1xx411c7mD\nBV1xx411c7mE');
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
  });
  await expect(input).toHaveValue('BV1xx411c7mD\nBV1xx411c7mE');
  await input.fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '收起输入' }).click();
  await expect(input).toHaveValue('BV1xx411c7mD');
  await page.setViewportSize({ width: 540, height: 720 });
  await expect(input).toBeVisible();
  await page.evaluate(() => {
    const runtime = (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> } }
    ).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    runtime.invoke = async (command, args) => {
      if (command === 'parse_create_source') Object.assign(window, { __SINGLE_REQUEST__: args });
      return invoke(command, args);
    };
  });
  await input.press('Enter');
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __SINGLE_REQUEST__: unknown }).__SINGLE_REQUEST__)).toEqual({
    request: { input: 'BV1xx411c7mD', fetch_streams: false, expand_video_collection: false },
    operationId: expect.any(String),
  });
});

test('the QR placeholder starts a session without a duplicate footer action', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await expect(page.getByRole('heading', { name: /^(解析链接|从一个链接开始)$/ })).toBeVisible();

  await page.getByRole('button', { name: '登录' }).click();
  await page.getByRole('menuitem', { name: '登录' }).click();

  const dialog = page.getByRole('dialog', { name: '登录' });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('button', { name: '获取登录二维码' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: '开始扫码' })).toHaveCount(0);

  await dialog.getByRole('button', { name: '获取登录二维码' }).click();

  await expect(dialog.locator('.qr-box img')).toBeVisible();
  await expect(dialog.getByText('等待扫码')).toBeVisible();
  await expect(dialog.getByRole('button', { name: '刷新二维码' })).toBeVisible();
  await expect(dialog.locator('.qr-box-action')).toHaveCount(0);

  await dialog.getByRole('button', { name: '刷新二维码' }).click();
  await expect(dialog.locator('.qr-box img')).toBeVisible();
  await expect(dialog.locator('.qr-box-action')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '刷新二维码' })).toHaveCount(1);
});

test('startup environment warnings do not block parsing', async ({ page }) => {
  await installTauriMock(page, 'light', false);
  await page.goto('/');

  const dialog = page.getByRole('dialog', { name: '下载环境未就绪' });
  await expect(dialog).not.toBeVisible();
  await expect(page.getByRole('button', { name: '开始解析' })).toBeEnabled();
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();

  const environmentChecks = await page.evaluate(
    () =>
      ((window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__ ?? []).filter(
        (command) => command === 'environment_health',
      ).length,
  );
  expect(environmentChecks).toBe(1);
});

test('settings tabs support keyboard navigation and existing outputs are skipped by default', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();

  const general = page.getByRole('tab', { name: '通用', exact: true });
  await expect(general).toHaveAttribute('aria-selected', 'true');
  await general.press('ArrowRight');
  const download = page.getByRole('tabpanel', { name: '下载', exact: true });
  await expect(download.getByRole('combobox', { name: '重名处理', exact: true })).toContainText('已有文件则跳过');
});

test('confirmed defaults download and reuse startup environment health', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __PREPARATION_PHASE__: string;
      __PREPARATION_PHASES_SEEN__: string[];
      __PREPARED_COUNT__: number;
    };
    target.__PREPARATION_PHASE__ = 'preparing';
    target.__PREPARATION_PHASES_SEEN__ = [];
    target.__PREPARED_COUNT__ = 0;
    const invoke = target.__TAURI_INTERNALS__.invoke;
    let submitted: Record<string, unknown> | undefined;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'selection_submit_tasks') {
        submitted = await invoke(command, args) as Record<string, unknown>;
        return { ...submitted, status: 'queued' };
      }
      if (command === 'preparation_set_paused' && submitted && args?.jobId === submitted.id) {
        target.__PREPARATION_PHASE__ = args.paused ? 'paused' : 'preparing';
        return null;
      }
      if (command === 'preparation_list' && submitted) {
        target.__PREPARATION_PHASES_SEEN__.push(target.__PREPARATION_PHASE__);
        return [{ ...submitted, status: target.__PREPARATION_PHASE__, processed: target.__PREPARED_COUNT__, created: target.__PREPARATION_PHASE__ === 'completed' ? 1 : 0 }];
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await expect(page.getByRole('button', { name: '开始解析' })).toBeEnabled();

  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await expect(page.getByRole('dialog', { name: '下载设置' })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__BDL_TEST_INVOKES__.includes('selection_create_tasks'))).toBe(false);
  await confirmDownload(page);

  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
            (name) => name === 'selection_submit_tasks',
          ).length,
      ),
    )
    .toBe(1);
  await expect(page.getByRole('dialog', { name: '下载设置' })).not.toBeVisible();
  const environmentChecks = await page.evaluate(
    () =>
      ((window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__ ?? []).filter(
        (command) => command === 'environment_health',
      ).length,
  );
  expect(environmentChecks).toBe(1);
  await expect.poll(() => page.evaluate(() => (window as unknown as { __PREPARATION_PHASES_SEEN__: string[] }).__PREPARATION_PHASES_SEEN__)).toContain('preparing');
  const status = page.getByRole('region', { name: '下载任务准备' });
  const progress = status.getByRole('progressbar');
  await expect(progress).toHaveJSProperty('value', 0);
  await page.evaluate(() => { (window as unknown as { __PREPARED_COUNT__: number }).__PREPARED_COUNT__ = 1 });
  await expect(progress).toHaveJSProperty('value', 1);
  await page.getByRole('button', { name: '传输 队列与恢复' }).click();
  await expect(page.getByRole('region', { name: '传输', exact: true })).toBeVisible();
  await status.getByRole('button', { name: '暂停添加' }).click();
  await expect(status).toContainText('已暂停添加');
  await expect(progress).toBeVisible();
  await status.getByRole('button', { name: '继续添加' }).click();
  await expect(status.getByRole('button', { name: '暂停添加' })).toBeEnabled();
  await expect(status.getByRole('button', { name: '停止添加' })).toBeEnabled();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  const queueReadsBeforeCompletion = await page.evaluate(() => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(command => command === 'queue_list').length);
  await page.evaluate(() => { (window as unknown as { __PREPARATION_PHASE__: string }).__PREPARATION_PHASE__ = 'completed'; });
  await expect.poll(() => page.evaluate(() => (window as unknown as { __PREPARATION_PHASES_SEEN__: string[] }).__PREPARATION_PHASES_SEEN__)).toContain('completed');
  await expect.poll(() => page.evaluate(() => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(command => command === 'queue_list').length)).toBeGreaterThan(queueReadsBeforeCompletion);
  await expect(status).toBeHidden();
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await expect(status).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: '已加入队列 1 项' })).toBeVisible();
  await page.getByRole('button', { name: '查看队列' }).click();
  await expect(page.getByRole('region', { name: '传输', exact: true })).toBeVisible();
});

test('single video opens its Bilibili link and offers direct download', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();

  const title = page.getByRole('heading', { name: '测试视频', exact: true }).getByRole('link');
  await expect(title).toHaveAttribute('href', /bilibili\.com\/video\/BV1xx411c7mD/);
  await title.click();
  await expect(page.getByRole('checkbox')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '下载视频', exact: true })).toBeEnabled();
  expect(
    await page.evaluate(
      () =>
        (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
          (command) => command === 'open_external_url',
        ).length,
    ),
  ).toBe(1);
});

test('desktop parse separates the input from results and keeps the draft and selection when going back', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  const input = page.getByLabel('Bilibili 链接或 BV / AV');
  const collectionUrl = 'https://space.bilibili.com/179632001/lists/8805852';
  await input.fill(collectionUrl);
  await page.getByRole('button', { name: '开始解析' }).click();

  await expect(input).toHaveCount(0);
  await expect(page.getByRole('button', { name: '清除结果' })).toBeVisible();
  await expect(page.getByRole('button', { name: '刷新当前来源' })).toBeEnabled();
  await expect(page.getByRole('button', { name: '关闭解析结果' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '下载所选 (0)' })).toBeVisible();

  await page.getByRole('checkbox', { name: '选择 合集视频 1', exact: true }).check();
  await page.getByRole('button', { name: '返回解析', exact: true }).click();
  await expect(input).toHaveValue(collectionUrl);
  await page.getByRole('button', { name: '查看上次结果', exact: true }).click();
  await expect(page.getByRole('button', { name: '下载所选 (1)' })).toBeEnabled();
  await page.getByRole('button', { name: '刷新当前来源' }).click();
  await expect(page.getByRole('checkbox', { name: '选择 合集视频 1', exact: true })).toBeChecked();

  await page.getByRole('button', { name: '清除结果' }).click();
  await expect(input).toHaveValue('');
  await expect(page.getByRole('button', { name: '查看上次结果', exact: true })).toHaveCount(0);
  await expect(page.getByText('双赢之路', { exact: true })).toHaveCount(0);
});

test('mobile parsing can stop during cooldown and keep the first page', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }));
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.evaluate(() => {
    const runtime = (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> } }
    ).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let cancel: (() => void) | undefined;
    runtime.invoke = async (command, args) => {
      if (command === 'parse_load_more')
        return new Promise((_resolve, reject) => {
          cancel = () => reject({ code: 'parse_cancelled', message: '解析已停止' });
        });
      if (command === 'parse_progress') return { active: true, waiting_seconds: 3, queued: false };
      if (command === 'parse_cancel') {
        cancel?.();
        return;
      }
      return invoke(command, args);
    };
  });
  const toolbar = page.getByRole('group', { name: '解析进度与操作' });
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(toolbar).toContainText('9 / 401');
  await toolbar.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect(toolbar.getByRole('button', { name: '停止解析' })).toHaveText('休息中');
  await toolbar.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(toolbar.getByRole('button', { name: '继续解析', exact: true })).toBeVisible({ timeout: 1000 });
  await expect(toolbar).toContainText('9 / 401');
  await expect(page.getByText('解析已停止', { exact: true })).toHaveCount(0);
});

const holdNextParsePage = async (page: Page, loaded: number) => {
  await page.evaluate((loaded) => {
    type PageRequest = { request?: { snapshot?: NormalizedSourceTree } };
    const runtime = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: PageRequest) => Promise<unknown> } }).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let held = false;
    let cancel: (() => void) | undefined;
    runtime.invoke = async (cmd, args) => {
      if (cmd === 'parse_load_more' && args?.request?.snapshot?.source.loaded_count === loaded && !held) {
        held = true;
        return new Promise((_resolve, reject) => { cancel = () => reject({ code: 'parse_cancelled', message: '解析已停止' }); });
      }
      if (cmd === 'parse_cancel' && cancel) { cancel(); cancel = undefined; return; }
      return invoke(cmd, args);
    };
  }, loaded);
};

test('parse reads to the final page and can stop and continue at a page boundary', async ({ page }) => {
  const toolbar = page.getByRole('group', { name: '解析进度与操作' });
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '通用');
  await page.getByRole('switch', { name: '自动解析', exact: true }).check();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await page.keyboard.press('Control+1');
  await holdNextParsePage(page, 149);
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(toolbar).toContainText('149 / 401');
  await toolbar.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(toolbar).toContainText('149 / 401');
  await toolbar.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect(page.getByText('共 401 个视频', { exact: true })).toBeVisible();
  await expect(toolbar.getByRole('button')).toHaveCount(0);
});

async function confirmDownload(page: Page) {
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog).toBeVisible();
  const choose = dialog.getByRole('button', { name: '选择目录' });
  if (await choose.isVisible()) await choose.click();
  await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
}

async function downloadAll(page: Page) {
  await page.getByRole('button', { name: '全部下载', exact: true }).click();
  await confirmDownload(page);
}

for (const theme of ['light', 'dark'] as const) {
  for (const platform of ['desktop', 'mobile'] as const) {
    test(`background parsing failure recovery ${platform} ${theme}`, async ({ page }) => {
      if (platform === 'mobile') {
        await page.setViewportSize({ width: 375, height: 844 });
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      }
      await installTauriMock(page, theme);
      await page.addInitScript(() => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
          __FAILED_PART__?: string;
          __RETRY_ALLOWED__?: boolean;
          __TASK_ATTEMPTS__: string[];
        };
        target.__TASK_ATTEMPTS__ = [];
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'mobile_pick_export_directory')
            return { tree_uri: 'content://fixture/downloads', display_name: '测试下载目录' };
          if (command === 'selection_enqueue_batch') {
            const ids = (args?.request as { part_ids: string[] }).part_ids;
            target.__TASK_ATTEMPTS__.push(...ids);
            target.__FAILED_PART__ ??= ids[0];
            const failures = ids.filter(id => id === target.__FAILED_PART__ && !target.__RETRY_ALLOWED__).map(part_id => ({
              part_id,
              error: { code: 'core_error', message: 'planning error: `长标题' + '测试'.repeat(70) + '` 缺少视频流，请重新解析后再试。' },
            }));
            const accepted = ids.filter(id => !failures.some(failure => failure.part_id === id));
            const result = await invoke(command, { ...args, request: { part_ids: accepted } }) as Record<string, unknown>;
            return { ...result, processed_part_ids: ids, failures };
          }
          return invoke(command, args);
        };
      });
      await page.goto('/');
      await holdNextParsePage(page, 29);
      await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
      await page.getByRole('button', { name: '开始解析' }).click();
      await page.getByRole('button', { name: '继续解析', exact: true }).click();
      await expect(page.getByText(/29 \/ 401/)).toBeVisible();
      await page.getByRole('button', { name: '停止解析', exact: true }).click();
      await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
      await downloadAll(page);
      await expect(page.getByRole('dialog', { name: '下载设置' })).toHaveCount(0);
      const status = page.getByRole('region', { name: '后台添加下载' });
      await expect(status).toContainText('添加完成', { timeout: 15000 });
      await expect(status).toContainText('1 项失败');
      const before = await page.evaluate(
        () => (window as unknown as { __TASK_ATTEMPTS__: string[] }).__TASK_ATTEMPTS__.length,
      );
      expect(before).toBeGreaterThan(1);
      await status.getByText('1 项失败，展开查看', { exact: true }).focus();
      await page.keyboard.press('Enter');
      for (const width of [1280, 375, 568]) {
        await page.setViewportSize({ width, height: width === 568 ? 356 : 844 });
      }
      await page.evaluate(() => {
        (window as unknown as { __RETRY_ALLOWED__: boolean }).__RETRY_ALLOWED__ = true;
      });
      await status.getByRole('button', { name: '重试失败项' }).focus();
      await page.keyboard.press('Enter');
      await expect(page.getByRole('status').filter({ hasText: /已加入队列 [1-9]/ })).toBeVisible();
      await expect(status).toBeHidden();
      expect(
        await page.evaluate(() => (window as unknown as { __TASK_ATTEMPTS__: string[] }).__TASK_ATTEMPTS__.length),
      ).toBe(before + 1);
    });
  }
}

test('background parsing downloads progressively and reports completion on another page', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await holdNextParsePage(page, 29);
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect(page.getByRole('group', { name: '解析进度与操作' })).toContainText('29 / 401');
  await page.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeVisible();
  const beforeDownload = await page.evaluate(() => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.length);
  await downloadAll(page);
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  const status = page.getByRole('region', { name: '后台添加下载' });
  await expect(page.getByRole('status').filter({ hasText: /已加入队列 [1-9]/ })).toBeVisible({ timeout: 15000 });
  await expect(status).toBeHidden();
  await expect(page.getByRole('dialog', { name: '下载设置' })).not.toBeVisible();
  const commands = await page.evaluate(
    () => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__,
  );
  const firstEnqueue = commands.indexOf('selection_enqueue_batch', beforeDownload);
  expect(firstEnqueue).toBeGreaterThanOrEqual(beforeDownload);
  expect(commands.indexOf('parse_load_more', beforeDownload)).toBeGreaterThan(firstEnqueue);
});

test('batch result selection uses the shared list checkbox', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '多行输入', exact: true }).click();
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD\nBV1xx411c7mE');
  await page.getByRole('button', { name: '开始解析' }).click();

  await expect(page.getByRole('checkbox', { name: '全选全部', exact: true })).toBeChecked();
  await expect(page.getByRole('button', { name: '下载所选 (2)' })).toBeVisible();
  await expect(page.locator('.batch-result-header').getByRole('button', { name: /全选/ })).toHaveCount(0);
});

test('library omits redundant category headings and makes the whole folder card the enter action', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();

  const categoryLink = page.getByRole('button', { name: '在 Bilibili 打开我的收藏夹' });
  await expect(categoryLink).toHaveCount(0);
  await expect(page.locator('.library-header')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '在 Bilibili 打开 Web' })).toHaveCount(0);
  const enterFolder = page.getByRole('button', { name: '进入 Web' });
  await expect(enterFolder.locator('.ui-icon-button')).toHaveCount(0);
  await expect(enterFolder.locator('.library-description')).toHaveCount(0);
  await expect(enterFolder.locator('.library-card-meta')).toContainText('个视频');

  await enterFolder.click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__);
  expect(calls.filter(command => command === 'parse_create_source')).toHaveLength(1);
  expect(calls).not.toContain('parse_load_more');
  await page.getByRole('button', { name: '返回收藏', exact: true }).click();
  await expect(enterFolder).toBeVisible();
  await enterFolder.click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await expect(enterFolder).toBeVisible();
});

test('preparation errors remain globally accessible after leaving the parse page', async ({ page }) => {
  await installTauriMock(page, 'light', true, false, true);
  await page.goto('/');
  await expect(page.getByRole('button', { name: '开始解析' })).toBeEnabled();

  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await confirmDownload(page);

  await expect(page.getByRole('dialog', { name: '下载设置' })).toHaveCount(0);
  await page.getByRole('button', { name: '传输 队列与恢复' }).click();
  await page.getByRole('region', { name: '下载任务准备' }).getByRole('button', { name: '查看详情' }).click();
  const dialog = page.getByRole('dialog', { name: '添加下载任务', exact: true });
  await expect(dialog.getByText('Bilibili 暂时拒绝了请求（HTTP 412）', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('.error-details pre')).toContainText('bilibili_request_rejected');

  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await page.getByRole('region', { name: '下载任务准备' }).getByRole('button', { name: '查看详情' }).click();
  await expect(dialog.getByText('Bilibili 暂时拒绝了请求（HTTP 412）', { exact: true })).toBeVisible();
  await dialog.getByRole('button', { name: '关闭记录', exact: true }).click();
  await expect(dialog.getByText('没有需要处理的下载', { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: '下载任务准备' })).toHaveCount(0);
});

test('collected favorite folders open through the collection resolver with matching totals', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();

  const enterFolder = page.getByRole('button', { name: '进入 双赢之路' });
  await expect(enterFolder).toBeVisible();
  await enterFolder.click();

  await expect(page.getByText('5 个视频', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: '选择', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: /^下载所选/ })).toBeDisabled();
  await expect(page.getByRole('button', { name: '全部下载', exact: true })).toBeVisible();
});

test('subscription collection cards fall back to the collection owner when archive authors are missing', async ({
  page,
}) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();

  const firstCard = page.locator('.source-media-row').first();
  await expect(firstCard.getByText('合集作者', { exact: true })).toBeVisible();
  await expect(firstCard.getByText('未知 UP 主', { exact: true })).toHaveCount(0);
});

test('leaving a library folder does not leak its parse session into the parse workspace', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  await expect(page.getByText('5 个视频', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: '解析 添加与选择' }).click();

  await expect(page.getByRole('heading', { name: /^(解析链接|从一个链接开始)$/ })).toBeVisible();
  await expect(page.getByRole('heading', { name: /双赢之路/ })).toHaveCount(0);
  await expect(page.getByRole('list', { name: '解析结果' })).toHaveCount(0);
});

test('library detail supports pagination, parsing and selection', async ({ page }) => {
  await page.setViewportSize({ width: 1080, height: 720 });
  await installTauriMock(page, 'light', true, true);
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __LIBRARY_ENQUEUE_ORDER__: string[][];
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__LIBRARY_ENQUEUE_ORDER__ = [];
    let tree: NormalizedSourceTree;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'parse_load_more') {
        target.__LIBRARY_ENQUEUE_ORDER__.push(['load-next-page']);
        const next = structuredClone(tree);
        const item = structuredClone(next.groups[0].items[0]);
        item.id = 'item:last';
        item.parts[0].id = 'part:last';
        next.groups[0].items.push(item);
        next.source.loaded_count = 6;
        next.source.has_more = false;
        return next;
      }
      if (command === 'selection_enqueue_batch') {
        target.__LIBRARY_ENQUEUE_ORDER__.push((args?.request as { part_ids: string[] }).part_ids);
      }
      const result = await invoke(command, args);
      if (command === 'parse_create_source') {
        tree = result as NormalizedSourceTree;
        tree.source.total_count = 6;
        tree.source.has_more = true;
      }
      return result;
    };
  });
  await page.goto('/');
  await page.keyboard.press('Control+2');
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  await expect(page.locator('.source-media-row').first()).toBeVisible();
  await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => (window as any).__BDL_TEST_INVOKES__)).not.toContain('parse_load_more');

  await expect(page.getByRole('navigation', { name: '集合内容分页', exact: true })).toHaveCount(0);
  await expect(page.getByRole('group', { name: '解析进度与操作' }).getByRole('status')).toContainText('5 / 6');
  await expect(page.getByRole('status', { name: '已选视频数' })).toContainText('0 / 6');
  await expect(page.getByRole('button', { name: /^下载所选/ })).toBeDisabled();
  await page.getByRole('button', { name: '全部下载', exact: true }).click();
  await confirmDownload(page);
  await expect(page.getByRole('status').filter({ hasText: /已加入队列 [1-9]/ })).toBeVisible();
  await expect(page.getByRole('region', { name: '后台添加下载' })).toBeHidden();
  expect(await page.evaluate(() =>
    (window as unknown as { __LIBRARY_ENQUEUE_ORDER__: string[][] }).__LIBRARY_ENQUEUE_ORDER__,
  )).toEqual([
    ['part:collection:fixture:1'],
    ['part:collection:fixture:2'],
    ['part:collection:fixture:3'],
    ['part:collection:fixture:4'],
    ['part:collection:fixture:5'],
    ['load-next-page'],
    ['part:last'],
  ]);
});

test('library page jump loads only the requested page and reuses visited pages', async ({ page }) => {
  await page.setViewportSize({ width: 1080, height: 720 });
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.evaluate(() => {
    const runtime = (
      window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (command: string, args?: { request?: { page_number?: number } }) => Promise<unknown>;
        };
      }
    ).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let tree: NormalizedSourceTree;
    const requests: number[] = [];
    Object.assign(window, { __PAGE_REQUESTS__: requests });
    runtime.invoke = async (command, args) => {
      if (command === 'parse_load_more') throw new Error('Page navigation must not load intervening pages');
      if (command === 'parse_load_page') {
        const number = args?.request?.page_number ?? 1;
        requests.push(number);
        const item = structuredClone(tree.groups[0].items[0]);
        item.id = `item:page:${number}`;
        item.title = `第 ${number} 页视频`;
        item.parts[0].id = `part:page:${number}`;
        tree.groups[0].items.push(item);
        tree.source.loaded_count += 1;
        return { tree: structuredClone(tree), item_ids: [item.id] };
      }
      const result = await invoke(command, args);
      if (command === 'parse_create_source') {
        tree = result as NormalizedSourceTree;
        tree.source.total_count = 200;
        tree.source.has_more = true;
      }
      return result;
    };
  });
  await page.keyboard.press('Control+2');
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  const pagination = page.getByRole('navigation', { name: '集合内容分页' });
  await selectVideos(page, '本页全选');
  await pagination.getByRole('textbox').fill('8');
  await pagination.getByRole('textbox').press('Enter');
  await expect(page.getByText('第 8 页视频', { exact: true })).toBeVisible();
  await expect(page.locator('.library-selection-count')).toContainText('已选 5');
  await pagination.getByRole('textbox').fill('1');
  await pagination.getByRole('button', { name: '跳转', exact: true }).click();
  await expect(page.getByText('合集视频 1', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __PAGE_REQUESTS__: number[] }).__PAGE_REQUESTS__)).toEqual([
    8,
  ]);
  await page.setViewportSize({ width: 540, height: 720 });
  await expect(pagination.getByRole('textbox')).toBeVisible();
});

test('folder detail opens immediately and shows a skeleton while collection data loads', async ({ page }) => {
  await installTauriMock(page, 'light', true, true, false, 1_000);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();

  await page.getByRole('button', { name: '进入 双赢之路' }).click();

  await expect(page.getByLabel('正在加载合集内容')).toBeVisible({ timeout: 250 });
  await expect(page.getByText('5 个视频', { exact: true })).toBeVisible();
});

test('library detail headings link to the corresponding Bilibili sources', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();

  const folderTitleLink = page.getByRole('heading', { name: '双赢之路' }).getByRole('link');
  await expect(folderTitleLink).toHaveAttribute('href', /space\.bilibili\.com\/179632001\/lists\/8805852/);
  await page.getByRole('button', { name: '进入 合集视频 1' }).click();
  await expect(page.getByRole('heading', { name: '测试视频' }).getByRole('link')).toHaveAttribute('href', /bilibili\.com\/video\/BV1xx411c7mD/);
});

test('library video rows preserve selection across detail navigation and support select-all', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();

  const firstCard = page.locator('.source-media-row').first();
  await expect(firstCard).toHaveAttribute('data-selected', 'false');
  await expect(firstCard.getByRole('checkbox', { name: '选择 合集视频 1' })).not.toBeChecked();

  await firstCard.getByRole('checkbox').click();
  await firstCard.getByRole('button', { name: '进入 合集视频 1' }).click();
  await page.getByRole('button', { name: '返回合集' }).click();
  await expect(firstCard).toHaveAttribute('data-selected', 'true');
  await expect(firstCard.getByRole('checkbox', { name: '选择 合集视频 1' })).toBeChecked();

  await firstCard.getByRole('checkbox', { name: '选择 合集视频 1' }).click();
  await expect(firstCard).toHaveAttribute('data-selected', 'false');
  await firstCard.getByRole('checkbox', { name: '选择 合集视频 1' }).click();
  await expect(firstCard).toHaveAttribute('data-selected', 'true');
  await firstCard.getByRole('checkbox').click();
  await selectVideos(page, '全部选择');
  await expect(page.getByRole('button', { name: '下载所选 (5)' })).toBeEnabled();
  await expect(page.locator('.source-media-row [role=checkbox][aria-checked=true]')).toHaveCount(5);
});

test('media preferences reorder combinations while download keeps optimal quality', async ({ page }) => {
  test.setTimeout(60_000);
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __BDL_MEDIA_REQUEST__?: unknown;
      __BDL_MEDIA_SETTINGS__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'settings_get' && localStorage.getItem('fixture-media-priorities')) return JSON.parse(localStorage.getItem('fixture-media-priorities')!);
      if (command === 'settings_update') {
        const updated = await invoke(command, args);
        localStorage.setItem('fixture-media-priorities', JSON.stringify(updated));
        target.__BDL_MEDIA_SETTINGS__ = updated;
        return updated;
      }
      if (command === 'selection_submit_tasks') target.__BDL_MEDIA_REQUEST__ = args?.request;
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '清晰度优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 3 条视频偏好', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频偏好', exact: true }).click();
  await page.getByRole('button', { name: '视频编码优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频编码', exact: true }).click();
  await expect(page.getByRole('list', { name: '视频编码优先级', exact: true }).getByRole('listitem').nth(1)).toContainText('AVC');
  await page.getByRole('combobox', { name: '视频编码', exact: true }).click();
  await page.getByRole('option', { name: 'AVC / H.264', exact: true }).click();
  await page.getByRole('combobox', { name: '视频编码', exact: true }).click();
  await page.getByRole('option', { name: 'HEVC / H.265', exact: true }).click();
  await page.getByRole('button', { name: '下移第 1 条视频编码', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频编码', exact: true }).click();
  await page.getByRole('button', { name: '音频编码优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条音频编码', exact: true }).click();
  await page.getByRole('button', { name: '下移第 1 条视频偏好', exact: true }).click();
  await expect(page.getByRole('list', { name: '画质优先顺序', exact: true }).getByRole('listitem').first()).toContainText('8K');
  await page.getByRole('button', { name: '上移第 2 条视频偏好', exact: true }).click();
  await expect(page.getByRole('list', { name: '画质优先顺序', exact: true }).getByRole('listitem').first()).toContainText('HDR');
  await page.getByRole('combobox', { name: '视频清晰度', exact: true }).click();
  await expect(page.getByRole('option')).toHaveText(['最佳可用', '仅 SDR', 'HDR', '8K', '杜比视界', '4K', '1080P60', '1080P+', '1080P', '720P60', '720P', '480P', '360P']);
  await page.getByRole('option', { name: '4K', exact: true }).click();
  await expect(page.getByRole('combobox', { name: '指定档位不可用时', exact: true })).toContainText('允许自动换档');
  await page.getByRole('combobox', { name: '视频清晰度', exact: true }).click();
  await page.getByRole('option', { name: '最佳可用', exact: true }).click();
  await page.getByRole('button', { name: '音质优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 4 条音频偏好', exact: true }).click();
  await page.getByRole('button', { name: '上移第 3 条音频偏好', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  await page.reload();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '视频编码优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '音频编码优先顺序', exact: true }).click();
  await expect(page.getByRole('list', { name: '视频编码优先级', exact: true }).getByRole('listitem').first()).toContainText('HEVC');
  await expect(page.getByRole('list', { name: '音频编码优先级', exact: true }).getByRole('listitem').nth(1)).toContainText('AAC');
  await page.setViewportSize({ width: 800, height: 900 });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('combobox', { name: /^下载预设/ })).toContainText('快速下载');
  await expect(dialog.getByRole('combobox', { name: /视频清晰度/ })).toHaveCount(0);
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_MEDIA_REQUEST__: { download_preset_id: string };
      __BDL_MEDIA_SETTINGS__: { download_presets: { id: string; workflow: { media_preferences: unknown } }[] };
    };
    return {
      request: target.__BDL_MEDIA_REQUEST__,
      preferences: (JSON.parse(localStorage.getItem('fixture-media-priorities')!) as { media_preferences: unknown }).media_preferences,
    };
  });
  expect(result.request.download_preset_id).toBe('video');
  expect(result.preferences).toEqual({
    video: ['125', '127', '126', '120', '116', '112', '80', '74', '64', '32', '16'].map((quality) => ({ quality, codec: 'auto' })),
    audio: ['30251', '30280', '30250', '30255', '30232', '30216'],
    video_codecs: ['hevc', 'avc', 'av1'],
    audio_codecs: ['flac', 'aac', 'eac3'],
  });
  await page.evaluate(() => {
    const saved = JSON.parse(localStorage.getItem('fixture-media-priorities')!);
    saved.media_preferences.video = [{ quality: '80', codec: 'avc' }, { quality: '120', codec: 'hevc' }];
    localStorage.setItem('fixture-media-priorities', JSON.stringify(saved));
  });
  await page.reload();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '清晰度优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '撤销', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '清晰度优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  const completed = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-media-priorities')!).media_preferences.video);
  expect(completed).toEqual([
    { quality: '80', codec: 'avc' },
    { quality: '120', codec: 'hevc' },
    ...['127', '126', '125', '116', '112', '74', '64', '32', '16'].map((quality) => ({ quality, codec: 'auto' })),
  ]);
});

test('missing directory allows parsing and explicit SDR task creation', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __BDL_SDR_REQUEST__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await invoke(command, args);
      if (command === 'environment_health') {
        return {
          ...(result as object),
          ready: false,
          download_directory: { status: 'missing', path: 'C:\\Downloads\\new-folder', message: '开始下载时自动创建' },
        };
      }
      if (command === 'settings_get') {
        return {
          ...(result as object),
          quality: 'sdr',
          media_preferences: { video: [], audio: ['30280'] },
        };
      }
      if (command === 'selection_submit_tasks') target.__BDL_SDR_REQUEST__ = args?.request;
      return result;
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('combobox', { name: /^下载预设/ })).toContainText('快速下载');
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_SDR_REQUEST__: { download_preset_id: string; quality?: string };
      __BDL_TEST_INVOKES__: string[];
    };
    return {
      request: target.__BDL_SDR_REQUEST__,
      creates: target.__BDL_TEST_INVOKES__.filter((name) => name === 'environment_create_download_directory').length,
    };
  });
  expect(result.request.download_preset_id).toBe('video');
  expect(result.request.quality).toBeUndefined();
  expect(result.creates).toBe(0);
});

test('download options apply naming and duplicate overrides only to the submitted batch', async ({ page }) => {
  await page.setViewportSize({ width: 1100, height: 900 });
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __BDL_PRESET_REQUEST__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await invoke(command, args);
      if (command === 'settings_get')
        return {
          ...(result as object),
          naming_template: '{title}/{part_title}.{ext}',
          naming_template_version: 1,
          naming_presets: [{ id: 'favorites', name: '我的收藏', template: '{title}.{ext}', template_version: 1 }],
        };
      if (command === 'selection_submit_tasks') target.__BDL_PRESET_REQUEST__ = args?.request;
      return result;
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  const initialFilename = await dialog.getByText('文件名预览：').innerText();
  await dialog.getByRole('combobox', { name: '命名预设', exact: true }).click();
  await page.getByRole('option', { name: '我的收藏', exact: true }).click();
  await dialog.getByRole('combobox', { name: /重名处理/ }).click();
  await page.getByRole('option', { name: '扩展文件名', exact: true }).click();
  await dialog.getByRole('button', { name: '取消', exact: true }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await expect(dialog.getByRole('combobox', { name: /重名处理/ })).toContainText('已有文件则跳过');
  await expect(dialog.getByText('文件名预览：')).toHaveText(initialFilename, { useInnerText: true });
  await dialog.getByRole('combobox', { name: '命名预设', exact: true }).click();
  await page.getByRole('option', { name: '我的收藏', exact: true }).click();
  await dialog.getByRole('combobox', { name: /重名处理/ }).click();
  await page.getByRole('option', { name: '扩展文件名', exact: true }).click();
  await expect(dialog.getByRole('combobox', { name: '命名预设', exact: true })).toContainText('我的收藏');
  await expect(page.getByRole('listbox')).toHaveCount(0);
  await page.setViewportSize({ width: 900, height: 600 });
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_PRESET_REQUEST__: { naming_template: string; duplicate_naming_strategy: string };
      __BDL_TEST_INVOKES__: string[];
    };
    return {
      request: target.__BDL_PRESET_REQUEST__,
      saves: target.__BDL_TEST_INVOKES__.filter((name) => name === 'settings_update').length,
    };
  });
  expect(result.request.naming_template).toBe('{title}.{ext}');
  expect(result.request.duplicate_naming_strategy).toBe('append_suffix');
  expect(result.saves).toBe(0);
});

test('saved naming presets are reusable while unsaved defaults stay in settings', async ({ page }) => {
  await page.setViewportSize({ width: 1100, height: 900 });
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '预设');
  await page.getByRole('tab', { name: '命名预设', exact: true }).click();
  await page.getByRole('button', { name: '新增预设', exact: true }).click();
  const namingEditor = page.getByRole('dialog', { name: '新增命名预设', exact: true });
  await namingEditor.getByRole('textbox', { name: '命名模板', exact: true }).fill('{owner_name}/{title}');
  await expect(namingEditor.getByText('文件名预览：')).toContainText('示例UP/幕后花絮.mp4');
  await page.getByRole('button', { name: '插入魔法变量', exact: true }).click();
  await expect(page.locator('[data-variable="ext"]')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.getByRole('textbox', { name: '预设名称', exact: true }).fill('按 UP 收藏');
  await namingEditor.getByRole('button', { name: '保存预设', exact: true }).click();
  await page.getByRole('button', { name: '设为默认 按 UP 收藏', exact: true }).click();
  await selectSettingsSection(page, '下载');
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  await page.getByRole('textbox', { name: '保存目录', exact: true }).fill('D:/draft');
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await page.getByRole('dialog', { name: '设置尚未保存' }).getByRole('button', { name: '放弃更改' }).click();
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('combobox', { name: '命名预设', exact: true })).toContainText('按 UP 收藏');
  await expect(dialog.getByText('文件名预览：')).toContainText('示例UP/幕后花絮.mp4');
});

test('download archive settings inherit defaults and override processing per task', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __BDL_ARCHIVE_REQUEST__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await invoke(command, args);
      if (command === 'settings_get') {
        const presets = (result as { download_presets: DownloadPreset[] }).download_presets;
        const workflow = structuredClone(presets.find((preset) => preset.id === 'mkv')!.workflow);
        workflow.cover.enabled = workflow.cover.embed = true;
        workflow.video.retain_original = workflow.audio.retain_original = true;
        return {
          ...(result as object),
          download_presets: [...presets, { id: 'migrated', name: '历史配置', workflow }],
          selected_download_preset: 'migrated',
          output_extension: 'mkv',
          archive_mode: 'custom',
          retain_raw_streams: true,
          embed_cover: true,
          embed_subtitles: true,
        };
      }
      if (command === 'selection_submit_tasks') target.__BDL_ARCHIVE_REQUEST__ = args?.request;
      return result;
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('combobox', { name: /^下载预设/ })).toContainText('历史配置');
  await expect(dialog.getByLabel('本次输出预览')).toContainText('内含封面、字幕');
  await expect(dialog.getByRole('checkbox', { name: '嵌入字幕', exact: true })).toHaveCount(0);
  await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
  await page.getByRole('option', { name: '快速下载', exact: true }).click();
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_ARCHIVE_REQUEST__: Record<string, unknown>;
      __BDL_TEST_INVOKES__: string[];
    };
    return {
      request: target.__BDL_ARCHIVE_REQUEST__,
      saves: target.__BDL_TEST_INVOKES__.filter((name) => name === 'settings_update').length,
    };
  });
  expect(result.request).toMatchObject({ download_preset_id: 'video' });
  expect(result.request.embed_subtitles).toBeUndefined();
  expect(result.saves).toBe(0);
});

const selectSettingsSection = async (page: Page, label: string) => {
  await page.getByRole('region', { name: '设置', exact: true }).getByRole('tab', { name: label, exact: true }).click();
};
const openPresetSettings = async (page: Page) => {
  const settings = page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: /^设置(?: 偏好与维护)?$/ });
  if (await settings.isVisible()) {
    await settings.click();
    await selectSettingsSection(page, '预设');
  } else {
    await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: /^(我的|设置)$/ }).click();
    await page.getByRole('button', { name: '预设管理', exact: true }).click();
  }
  await page.getByRole('region', { name: '预设管理', exact: true }).getByRole('tab', { name: '下载预设', exact: true }).click();
};
const openCurrentPresetEditor = async (page: Page) => {
  await expect(page.getByRole('dialog', { name: '编辑预设', exact: true })).not.toBeVisible();
  const manager = page.getByRole('region', { name: '预设管理', exact: true });
  await expect(manager).toBeVisible();
  const trigger = manager.getByRole('listitem').filter({ has: page.getByText('默认', { exact: true }) }).getByRole('button', { name: /^编辑预设 / });
  await trigger.click();
  return trigger;
};
const installPresetPersistence = async (page: Page) => {
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __FORMAT_REQUEST__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'settings_get') {
        const defaults = await invoke(command, args);
        const saved = localStorage.getItem('fixture-download-settings');
        return saved ? JSON.parse(saved) : defaults;
      }
      if (command === 'settings_update') {
        const updated = await invoke(command, args);
        localStorage.setItem('fixture-download-settings', JSON.stringify(updated));
        return updated;
      }
      if (command === 'selection_submit_tasks') target.__FORMAT_REQUEST__ = args?.request;
      return invoke(command, args);
    };
  });
};

for (const theme of ['light', 'dark'] as const) {
  test(`settings cleanup ${theme} desktop media and direct attachments`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);
    await expect(page.getByRole('checkbox')).toHaveCount(0);
    await expect(page.getByRole('listitem', { name: '快速下载', exact: true })).toContainText('MP4 音频+视频');
    await selectSettingsSection(page, '下载');
    await page.getByRole('combobox', { name: '视频清晰度', exact: true }).click();
    await page.getByRole('option', { name: '1080P', exact: true }).click();
    await page.getByRole('button', { name: '保存', exact: true }).click();
    await selectSettingsSection(page, '预设');
    await page.getByRole('button', { name: '设为默认 下载全部资源', exact: true }).click();
    await selectSettingsSection(page, '下载');
    await expect(page.getByRole('combobox', { name: '视频清晰度', exact: true })).toContainText('1080P');
    await selectSettingsSection(page, '预设');
    await page.getByRole('button', { name: '设为默认 快速下载', exact: true }).click();
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });
    await expect(editor.getByRole('combobox', { name: /视频清晰度/ })).toHaveCount(0);
    const cover = editor.getByRole('checkbox', { name: '下载封面', exact: true });
    await cover.focus();
    await page.keyboard.press('Space');
    await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();

    await editor.getByRole('tab', { name: '封装', exact: true }).click();
    const embed = editor.getByRole('checkbox', { name: '嵌入字幕', exact: true });
    await embed.focus();
    await page.keyboard.press('Space');
    const format = editor.getByRole('combobox', { name: '封装格式', exact: true });
    await expect(format).toContainText('MKV');
    await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
    await format.click();
    await page.getByRole('option', { name: 'MP4', exact: true }).click();
    await expect(embed).not.toBeChecked();
    await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).not.toBeChecked();
    await embed.check();
    await page.setViewportSize({ width: 900, height: 700 });
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await expect(page.getByRole('listitem', { name: '快速下载', exact: true })).toContainText('MKV 音频+视频（内含字幕）');
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
    expect(saved.download_presets.find((p: { id: string }) => p.id === 'video').workflow).toMatchObject({
      container: 'mkv',
      cover: { enabled: true, save: true, embed: false },
      subtitles: { enabled: true, save: true, embed: true },
    });
  });

  test(`settings cleanup ${theme} one-time download options`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
        __CLEAN_REQUEST__?: unknown;
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'selection_submit_tasks') target.__CLEAN_REQUEST__ = args?.request;
        return invoke(command, args);
      };
    });
    await page.goto('/');
    await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
    await page.getByRole('button', { name: '开始解析' }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    for (const name of ['下载内容', '封装格式', '视频清晰度', '字幕格式', '弹幕格式'])
      await expect(dialog.getByRole('combobox', { name: new RegExp('^' + name) })).toHaveCount(0);
    await expect(dialog.getByRole('checkbox', { name: '记住本次选择' })).not.toBeChecked();
    await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
    await page.getByRole('option', { name: '封装 MKV（视频+字幕）', exact: true }).click();
    await expect(dialog.getByLabel('本次输出预览')).toContainText('内含字幕');
    await page.setViewportSize({ width: 900, height: 700 });
    await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __CLEAN_REQUEST__?: unknown }).__CLEAN_REQUEST__))
      .toMatchObject({ download_preset_id: 'mkv' });
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`settings cleanup ${theme} mobile attachments and MKV`, async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);
    await expect(page.getByRole('checkbox')).toHaveCount(0);
    await page.getByRole('button', { name: '设为默认 封装 MKV（视频+字幕）', exact: true }).click();
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });

    await editor.getByRole('tab', { name: '封装', exact: true }).click();
    const embed = editor.getByRole('checkbox', { name: '嵌入字幕', exact: true });
    await expect(embed).toBeChecked();
    await embed.uncheck();
    await expect(embed).toBeDisabled();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByRole('checkbox', { name: '保存独立字幕', exact: true }).check();
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await page.getByRole('button', { name: '返回我的', exact: true }).click();
    await page.getByRole('button', { name: '速度与续传', exact: true }).click();
    await expect(page.getByRole('combobox', { name: '单任务分段数', exact: true })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'FFmpeg 路径', exact: true })).toHaveCount(0);
  });
}

test('pagination settings save automatic parsing and the selected interval', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __RULES__?: unknown;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'settings_update') {
        const updated = await invoke(command, args);
        target.__RULES__ = (updated as { parse_rules: unknown }).parse_rules;
        return updated;
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '通用');
  const autoParse = page.getByRole('switch', { name: '自动解析', exact: true });
  await expect(autoParse).not.toBeChecked();
  await autoParse.check();
  const interval = page.getByRole('combobox', { name: '翻页间隔', exact: true });
  await expect(interval).toContainText('2 秒');
  await interval.click();
  await page.getByRole('option', { name: '120 秒', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  expect(await page.evaluate(() => (window as unknown as { __RULES__: unknown }).__RULES__)).toEqual({
    interval_seconds: 120,
    auto_parse: true,
  });
});

for (const scenario of ['confirmed', 'first-run', 'save-failure'] as const) {
  test(`native preferences startup without browser preference storage: ${scenario}`, async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await installTauriMock(page, 'dark');
    await page.addInitScript(
      ({ scenario }) => {
        // Vite's Vue devtools use their own storage at import time. Deny all BDL
        // preferences while leaving development-only tooling outside this test.
        const getItem = Storage.prototype.getItem;
        const setItem = Storage.prototype.setItem;
        Storage.prototype.getItem = function (key) {
          if (key.startsWith('bdl.')) throw new DOMException('Storage denied', 'SecurityError');
          return getItem.call(this, key);
        };
        Storage.prototype.setItem = function (key, value) {
          if (key.startsWith('bdl.')) throw new DOMException('Storage denied', 'SecurityError');
          return setItem.call(this, key, value);
        };
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: { settings?: unknown }) => Promise<unknown> };
          __SAVED_PREFERENCES__?: unknown;
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'settings_get') {
            return { ...((await invoke(command)) as object), usage_notice_acknowledged: scenario === 'confirmed' };
          }
          if (command === 'settings_update') {
            if (scenario === 'save-failure') throw new Error('Settings are read only');
            const updated = await invoke(command, args);
            target.__SAVED_PREFERENCES__ = updated;
            return updated;
          }
          return invoke(command, args);
        };
      },
      { scenario },
    );
    await page.goto('/');
    await expect(page.locator('.nav-item')).toHaveCount(5);
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    if (scenario !== 'confirmed') {
      await page.getByRole('button', { name: '我已阅读并了解，继续使用' }).click();
      await expect(page.getByRole('dialog', { name: '使用前请阅读' })).toBeHidden();
      if (scenario === 'first-run') {
        await expect
          .poll(() =>
            page.evaluate(
              () =>
                (window as unknown as { __SAVED_PREFERENCES__?: { usage_notice_acknowledged: boolean } })
                  .__SAVED_PREFERENCES__?.usage_notice_acknowledged,
            ),
          )
          .toBe(true);
      } else {
        await expect(page.getByText('设置保存失败：Settings are read only')).toBeVisible();
      }
    } else {
      await expect(page.getByRole('dialog', { name: '使用前请阅读' })).toHaveCount(0);
    }
    await expect(page.locator('.main-region')).toHaveAttribute('data-page', 'parse');
    expect(errors).toEqual([]);
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`unified desktop media lists preserve metadata and contextual playback in ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await installTauriMock(page, theme, true, true);
    const longTitle = longMediaTitle;
    await page.addInitScript(
      ({ title }) => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        };
        const original = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          const result = await original(command, args);
          if (command === 'queue_list')
            return Array.from({ length: 6 }, (_, index): DownloadTask => ({
              id: `design-task-${index}`,
              title: index === 0 ? title : `城市与远方 · 第 ${index + 1} 集`,
              source_id: 'video:fixture',
              status: index === 1 ? 'downloading' : 'completed',
              resources: [],
              output_path: `C:/Downloads/城市与远方/${index + 1}.mp4`,
              refresh_intent: {
                input: { kind: 'video_bvid', bvid: index === 0 ? 'BV1xx411c7mD' : `BVfixture${index}` },
                cid: index === 0 ? 2 : index + 10,
                cover_url: 'https://i0.hdslb.com/design-cover.svg',
                duration_seconds: 1132 + index * 80,
              },
              media_selection: { video_quality: '80', audio_quality: 'best', video_codec: 'avc', container: 'mp4' },
              scheduled_at: null,
              speed_limit_bytes_per_second: null,
            }));
          if (command === 'queue_logs') return [];
          if (command === 'queue_output_sizes')
            return Object.fromEntries((args as { taskIds: string[] }).taskIds.map((id) => [id, 128 * 1024 * 1024]));
          if (command === 'parse_create_source') {
            const tree = result as NormalizedSourceTree;
            if (tree.source.kind === 'video') tree.source.title = title;
            tree.groups.forEach((group) =>
              group.items.forEach((item, index) => {
                item.title = index === 0 ? title : `城市与远方 · 第 ${index + 1} 集`;
                item.owner_name = '城市观察工作室';
                item.publish_date = '2026-09-27';
                item.cover_url = 'https://i0.hdslb.com/design-cover.svg';
                item.duration_seconds = 1132;
                item.parts.forEach((part) => {
                  part.title = item.title;
                  part.duration_seconds = 1132;
                });
              }),
            );
            return tree;
          }
          return result;
        };
      },
      { title: longTitle },
    );
    await page.route('https://i0.hdslb.com/design-cover.svg', (route) =>
      route.fulfill({
        contentType: 'image/svg+xml',
        body: '<svg xmlns="http://www.w3.org/2000/svg" width="480" height="270"><rect width="480" height="270" fill="#9bb7bb"/><path d="M0 200L110 90L220 170L345 45L480 170V270H0Z" fill="#466a75"/><path d="M0 225L180 155L360 230L480 140V270H0Z" fill="#233f4b"/><circle cx="390" cy="55" r="24" fill="#f2d9b2"/></svg>',
      }),
    );
    await page.goto('/');
    await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD');
    await page.getByRole('button', { name: '开始解析' }).click();
    const parsed = page.getByRole('main');
    await expect(parsed.getByRole('heading', { name: longTitle, exact: true })).toBeVisible();
    await expect(parsed.getByText('城市观察工作室', { exact: true })).toBeVisible();
    await expect(parsed.getByText('2026-09-27', { exact: true })).toBeVisible();
    await expect(parsed.locator('img[src="https://i0.hdslb.com/design-cover.svg"]')).toBeVisible();
    await expect(page.getByText('选择内容', { exact: true })).toHaveCount(0);
    await parsed.getByRole('button', { name: '播放本地文件', exact: true }).click();
    await expect(parsed.getByRole('checkbox')).toHaveCount(0);
    expect(
      await page.evaluate(
        () =>
          (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
            (command) => command === 'queue_open_file',
          ).length,
      ),
    ).toBe(1);
    await page.getByRole('button', { name: '收藏 视频与合集' }).click();
    await page.getByRole('tab', { name: /订阅合集/ }).click();
    await page.getByRole('button', { name: '进入 双赢之路' }).click();
    await expect(page.locator('.library-panel').getByRole('tablist')).toHaveCount(0);
    const libraryRow = page.locator('.source-media-row').first();
    await expect(libraryRow.locator('.media-title')).toHaveText(longTitle);
    await libraryRow.locator('.media-title').hover();
    const tooltip = page.locator('[data-slot="text"]').filter({ hasText: longTitle });
    await expect(tooltip).toBeVisible();
    await libraryRow.getByRole('button', { name: `进入 ${longTitle}`, exact: true }).click();
    await page.getByRole('button', { name: '返回合集', exact: true }).click();
    await expect(libraryRow.getByRole('checkbox')).not.toBeChecked();
    await page.keyboard.press('Control+3');
    await page.getByRole('tab', { name: /活动/ }).click();
    await expect(page.locator('.task-table-row')).toHaveCount(1);
    await page.getByRole('tab', { name: /已完成/ }).click();
    await expect(page.locator('.task-table-row')).toHaveCount(5);
    await expect(page.locator('.task-table-row').first()).toContainText('128 MB');
    await page.locator('.task-table-row').first().getByRole('button', { name: '播放', exact: true }).click();
    expect(await page.evaluate(() => (
      window as unknown as { __BDL_TEST_INVOKES__: string[] }
    ).__BDL_TEST_INVOKES__.filter(command => command === 'queue_open_file').length)).toBe(2);
    await page.locator('.task-table-row').first().click({ button: 'right' });
    await expect(page.getByRole('menuitem', { name: '打开文件夹' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menuitem', { name: '打开文件夹' })).toBeHidden();
    await page.getByRole('tab', { name: /已完成/ }).click();
    await page.getByRole('button', { name: '批量操作', exact: true }).click();
    await expect(page.getByRole('menuitem', { name: '暂停全部任务', exact: true })).toBeVisible();
    await expect(page.getByRole('menuitem', { name: '删除已完成任务（保留文件）', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await page.setViewportSize({ width: 900, height: 700 });
  });
}

test('ten thousand parsed rows stay virtual while selection covers the whole source', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await installTauriMock(page, 'light');
  await page.addInitScript((title) => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
    };
    const original = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await original(command, args);
      if (command !== 'parse_create_source') return result;
      const tree = result as NormalizedSourceTree;
      const template = tree.groups[0].items[0];
      tree.source.kind = 'collection';
      tree.source.loaded_count = 10000;
      tree.source.total_count = 10000;
      tree.source.has_more = false;
      tree.groups[0].items = Array.from({ length: 10000 }, (_, index) => {
        const itemTitle = index === 0 ? title : `万条视频 ${index + 1}`;
        return {
          ...template,
          id: `item:large:${index}`,
          title: itemTitle,
          parts: [{ ...template.parts[0], id: `part:large:${index}`, title: itemTitle }],
        };
      });
      return tree;
    };
  }, longMediaTitle);
  await page.goto('/');
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  const rows = page.locator('.source-media-row');
  await expect(rows.first()).toHaveAttribute('aria-setsize', '10000');
  const title = rows.first().locator('.media-title');
  await expect(title).toHaveText(longMediaTitle);
  await rows.first().getByRole('checkbox').focus();
  const tooltip = page.locator('[data-slot="text"]').filter({ hasText: longMediaTitle });
  await expect(tooltip).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(tooltip).toBeHidden();
  expect(await rows.count()).toBeLessThan(30);
  await selectVideos(page, '全部选择');
  await expect(page.getByRole('button', { name: '下载所选 (10000)' })).toBeEnabled();
  const body = page.locator('.source-list-body');
  await body.evaluate((el) => {
    el.scrollTop = el.scrollHeight;
    el.dispatchEvent(new Event('scroll'));
  });
  await expect(rows.last()).toHaveAttribute('aria-posinset', '10000');
  await expect(rows.last().getByRole('checkbox')).toBeChecked();
  expect(await rows.count()).toBeLessThan(30);
  await rows.last().getByRole('checkbox').uncheck();
  await expect(page.getByRole('button', { name: '下载所选 (9999)' })).toBeEnabled();
  await body.evaluate((el) => {
    el.scrollTop = 0;
    el.dispatchEvent(new Event('scroll'));
  });
  await expect(rows.first()).toHaveAttribute('aria-posinset', '1');
  await expect(rows.first().getByRole('checkbox')).toBeChecked();
  await page.setViewportSize({ width: 1280, height: 1800 });
  const rendered = await rows.count();
  expect(rendered).toBeLessThan(80);
});

for (const [format, width, theme, danmakuFormat] of [
  ['m4s', 1280, 'light', 'HTML（离线播放）'],
  ['mp3', 900, 'dark', 'SRT（字幕显示）'],
  ['mp3', 375, 'light', 'ASS（滚动弹幕）'],
] as const) {
  test(`download recipe remembers ${format} at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    if (width === 375) await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    if (width === 375) await page.addInitScript(() => {
      const target = window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> } };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        const result = await invoke(command, args);
        return command === 'settings_get'
          ? { ...(result as object), document_tree_output: { tree_uri: 'content://fixture/downloads', display_name: '下载' } }
          : result;
      };
    });
    await page.goto('/');
    await openPresetSettings(page);
    await page.getByRole('button', { name: '新增预设', exact: true }).click();
    const editor = page.getByRole('dialog', { name: '新增预设', exact: true });
    await editor.getByRole('textbox', { name: '预设名称', exact: true }).fill('我的音频与字幕');
    await editor.getByRole('checkbox', { name: '下载视频', exact: true }).uncheck();
    await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();
    await editor.getByRole('checkbox', { name: '下载弹幕', exact: true }).check();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
    await page.getByRole('option', { name: format === 'm4s' ? '不转换（m4s）' : '转为 MP3', exact: true }).click();
    if (format === 'mp3') {
      await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
      await expect(editor.getByRole('checkbox', { name: '下载封面', exact: true })).toBeChecked();
      await editor.getByRole('checkbox', { name: '保存独立封面', exact: true }).uncheck();
      await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
      await page.getByRole('option', { name: '不转换（m4s）', exact: true }).click();
      await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).toBeHidden();
      await expect(editor.getByRole('checkbox', { name: '保存独立封面', exact: true })).toBeChecked();
      await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
      await page.getByRole('option', { name: '转为 MP3', exact: true }).click();
      await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).not.toBeChecked();
      await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
      await editor.getByRole('checkbox', { name: '保存独立封面', exact: true }).uncheck();
    }
    await editor.getByRole('combobox', { name: '字幕格式', exact: true }).click();
    await page.getByRole('option', { name: 'ASS', exact: true }).click();
    await editor.getByRole('combobox', { name: '弹幕格式', exact: true }).click();
    await page.getByRole('option', { name: danmakuFormat, exact: true }).click();
    await editor.getByRole('checkbox', { name: '额外保留原始弹幕（XML）', exact: true }).check();
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await expect(page.getByRole('listitem', { name: '我的音频与字幕', exact: true })).toContainText('字幕 ASS');
    await page.getByRole('button', { name: '设为默认 我的音频与字幕', exact: true }).click();
    const desktopParse = page.getByRole('button', { name: /^解析(?: 添加与选择| · Ctrl\+1)$/ });
    if (await desktopParse.isVisible()) await desktopParse.click();
    else
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '解析', exact: true }).click();
    const openDownload = async () => {
      await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
      await page.getByRole('button', { name: '开始解析' }).click();
      const downloadSettings = page.getByRole('button', { name: '下载视频', exact: true });
      await expect(downloadSettings).toBeEnabled();
      await downloadSettings.click();
    };
    await openDownload();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    const preset = dialog.getByRole('combobox', { name: /^下载预设/ });
    await expect(preset).toContainText('我的音频与字幕');
    await expect(dialog.getByLabel('本次输出预览')).toContainText(`独立音频 ${format.toUpperCase()}`);
    if (format === 'mp3') await expect(dialog.getByLabel('本次输出预览')).toContainText('内含封面');
    await expect(dialog.getByLabel('本次输出预览')).toContainText(`弹幕 ${danmakuFormat.split('（')[0]}`);
    await expect(dialog.getByLabel('本次输出预览')).toContainText('原始弹幕');
    await dialog.getByRole('button', { name: '取消', exact: true }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    await expect(preset).toContainText('我的音频与字幕');
    await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __FORMAT_REQUEST__: unknown }).__FORMAT_REQUEST__))
      .toMatchObject({ download_preset_id: saved.selected_download_preset });
    await page.reload();
    await openDownload();
    await expect(preset).toContainText('我的音频与字幕');
    await preset.click();
    await page.getByRole('option', { name: '快速下载', exact: true }).click();
    await dialog.getByRole('button', { name: '取消', exact: true }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    await expect(preset).toContainText('我的音频与字幕');
      await preset.click();
      await page.getByRole('option', { name: '快速下载', exact: true }).click();
      await dialog.getByRole('checkbox', { name: '记住本次选择' }).check();
      await confirmDownload(page);
      await expect(dialog).toBeHidden();
      await page.reload();
      await openDownload();
      await expect(preset).toContainText('快速下载');
  });
}

test('custom preset creation validates names and deleting the default selects a saved fallback', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await installTauriMock(page, 'light');
  await installPresetPersistence(page);
  await page.goto('/');
  await openPresetSettings(page);
  await page.getByRole('button', { name: '新增预设', exact: true }).click();
  const editor = page.getByRole('dialog', { name: '新增预设', exact: true });
  const name = editor.getByRole('textbox', { name: '预设名称', exact: true });
  const save = editor.getByRole('button', { name: '保存预设', exact: true });
  await name.fill('快速下载');
  await expect(save).toBeDisabled();
  await name.fill('');
  await expect(save).toBeDisabled();
  await name.fill('学习字幕');
  await editor.getByRole('checkbox', { name: '下载视频', exact: true }).uncheck();
  await editor.getByRole('checkbox', { name: '下载音频', exact: true }).uncheck();
  await expect(save).toBeDisabled();
  await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();
  await save.click();
  await expect(editor).not.toBeVisible();
  await expect(page.getByRole('listitem', { name: '学习字幕', exact: true })).toContainText('字幕 SRT');
  await page.getByRole('button', { name: '设为默认 学习字幕', exact: true }).click();
  await openCurrentPresetEditor(page);
  const editing = page.getByRole('dialog', { name: '编辑预设', exact: true });
  await editing.getByRole('textbox', { name: '预设名称', exact: true }).fill('取消不改');
  await page.keyboard.press('Escape');
  await expect(editing).not.toBeVisible();
  await expect(page.getByRole('listitem', { name: '学习字幕', exact: true })).toContainText('默认');
  await page
    .getByRole('region', { name: '预设管理', exact: true })
    .getByRole('button', { name: '删除预设 学习字幕', exact: true })
    .click();
  const after = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
  expect(after.selected_download_preset).toBe('video');
  expect(after.download_presets.some((p: { name: string }) => p.name === '学习字幕')).toBe(false);
});

test('offline HTML danmaku renders safe text and synchronizes seeking', async ({ page }) => {
  const template = await readFile(
    new URL('../../../../crates/bdl-core/src/danmaku-viewer.html', import.meta.url),
    'utf8',
  );
  const xml = '<i><d p="1,1,25,16777215">中文弹幕</d><d p="2,5,25,0">&lt;img src=x onerror=alert(1)&gt;</d></i>';
  await page.setContent(template.replace('__BDL_XML__', JSON.stringify(xml).replaceAll('<', '\\u003c')));
  await expect(page.locator('#status')).toHaveText('共 2 条弹幕');
  await expect(page.locator('#rows')).toContainText('<img src=x onerror=alert(1)>');
  await expect(page.locator('img')).toHaveCount(0);
  await page.locator('#seek').evaluate((input: HTMLInputElement) => {
    input.value = '2';
    input.dispatchEvent(new Event('input'));
  });
  await expect(page.locator('#overlay')).toContainText('中文弹幕');
  await expect(page.locator('#overlay')).toContainText('<img src=x onerror=alert(1)>');
});

for (const theme of ['light', 'dark'] as const) {
  test(`missing FFmpeg download link ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 700 });
    await installTauriMock(page, theme, false);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
        __FFMPEG_DOWNLOAD_URL__?: unknown;
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'open_external_url') target.__FFMPEG_DOWNLOAD_URL__ = args?.url;
        return invoke(command, args);
      };
    });
    await page.goto('/');
    await page.keyboard.press('Control+4');
    await selectSettingsSection(page, '高级');
    await page.getByText('FFmpeg', { exact: true }).click();
    const download = page.getByRole('button', { name: '下载 FFmpeg', exact: true });
    await download.scrollIntoViewIfNeeded();
    await expect(download).toBeVisible();
    await download.click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { __FFMPEG_DOWNLOAD_URL__?: unknown }).__FFMPEG_DOWNLOAD_URL__),
      )
      .toBe('https://apps.yuelili.com/software/ffmpeg');
  });

  test(`settings leave guard and draft FFmpeg ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
        __FAIL_SAVE__?: boolean;
        __FFMPEG_HELP_URL__?: string;
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'settings_update' && target.__FAIL_SAVE__) throw new Error('测试保存失败');
        if (command === 'open_external_url') {
          target.__FFMPEG_HELP_URL__ = args?.url as string;
          return;
        }
        if (command === 'environment_health') {
          const result = (await invoke(command, args)) as { ffmpeg: Record<string, unknown> };
          const path = (args?.request as { ffmpeg_path?: string })?.ffmpeg_path;
          if (path)
            result.ffmpeg = {
              status: 'ready',
              source: 'configured',
              path,
              version: 'ffmpeg version custom',
              message: 'FFmpeg 可用。',
            };
          return result;
        }
        return invoke(command, args);
      };
    });
    await page.goto('/');
    await page.keyboard.press('Control+4');
    await selectSettingsSection(page, '高级');
    await page.getByText('FFmpeg', { exact: true }).click();
    const help = page.getByText('如何配置 FFmpeg', { exact: true });
    await help.focus();
    await page.keyboard.press('Enter');
    const helpPanel = help.locator('..');
    await expect(helpPanel).toContainText('系统 PATH');
    await helpPanel.getByRole('button', { name: '下载 FFmpeg', exact: true }).click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __FFMPEG_HELP_URL__: string }).__FFMPEG_HELP_URL__))
      .toBe('https://apps.yuelili.com/software/ffmpeg');
    for (const width of [1280, 375]) {
      await page.setViewportSize({ width, height: 900 });
      await helpPanel.scrollIntoViewIfNeeded();
    }
    await page.setViewportSize({ width: 1280, height: 900 });
    await help.click();
    const path = page.getByRole('textbox', { name: 'FFmpeg 路径', exact: true, includeHidden: true });
    const custom = 'D:\\自定义工具\\' + 'long-directory-'.repeat(12) + 'ffmpeg.exe';
    await path.fill(custom);
    const summary = page.getByRole('region', { name: '运行环境' });
    await expect(summary).toContainText('未检查');
    await summary.getByRole('button', { name: '重新检查' }).click();
    await expect(summary).toContainText('指定路径：' + custom);
    await summary.scrollIntoViewIfNeeded();
    await page.keyboard.press('Control+1');
    const dialog = page.getByRole('dialog', { name: '设置尚未保存' });
    await expect(dialog).toBeVisible();
    await page.setViewportSize({ width: 900, height: 700 });
    await dialog.getByRole('button', { name: '继续编辑' }).focus();
    await page.keyboard.press('Enter');
    await expect(dialog).not.toBeVisible();
    await expect(path).toHaveValue(custom);
    await page.keyboard.press('Control+1');
    await page.evaluate(() => {
      (window as unknown as { __FAIL_SAVE__: boolean }).__FAIL_SAVE__ = true;
    });
    await dialog.getByRole('button', { name: '保存并离开' }).click();
    await expect(dialog).toContainText('测试保存失败');
    await expect(path).toHaveValue(custom);
    await page.evaluate(() => {
      (window as unknown as { __FAIL_SAVE__: boolean }).__FAIL_SAVE__ = false;
    });
    await dialog.getByRole('button', { name: '保存并离开' }).click();
    await expect(dialog).not.toBeVisible();
    await expect(page.getByLabel('链接或 BV / AV')).toBeVisible();
    await page.keyboard.press('Control+4');
    await expect(path).toHaveValue(custom);
    await path.fill('D:\\discard.exe');
    await page.keyboard.press('Control+1');
    await dialog.getByRole('button', { name: '放弃更改' }).click();
    await page.keyboard.press('Control+4');
    await expect(path).toHaveValue(custom);
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`settings leave guard mobile ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await page.goto('/');
    const nav = page.getByRole('navigation', { name: '主导航' });
    await nav.getByRole('button', { name: '我的', exact: true }).click();
    await page.getByRole('button', { name: '速度与续传', exact: true }).click();
    await page.getByRole('combobox', { name: '下载总限速', exact: true }).click();
    await page.getByRole('option', { name: '自定义', exact: true }).click();
    await page.getByRole('textbox', { name: '全局下载限速（MB/s）', exact: true }).fill('-1');
    const back = () => page.evaluate(() => window.dispatchEvent(new Event('bdl:android-back', { cancelable: true })));
    expect(await back()).toBe(false);
    const dialog = page.getByRole('dialog', { name: '设置尚未保存' });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { name: '保存并离开' })).toBeDisabled();
    expect(await back()).toBe(false);
    await expect(dialog).not.toBeVisible();
    await nav.getByRole('button', { name: '解析', exact: true }).click();
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: '放弃更改' }).click();
    await expect(page.getByLabel('链接或 BV / AV')).toBeVisible();
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`Android update and transfer speed ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
          transformCallback: (callback: (event: unknown) => void) => number;
        };
        __EMIT_MOBILE__: (event: string, payload: unknown) => void;
        __APK_URL__?: string;
      };
      const callbacks = new Map<number, (event: unknown) => void>();
      const listeners = new Map<string, number>();
      let id = 1000;
      target.__TAURI_INTERNALS__.transformCallback = (callback) => {
        callbacks.set(++id, callback);
        return id;
      };
      target.__EMIT_MOBILE__ = (event, payload) =>
        callbacks.get(listeners.get(event) ?? -1)?.({ event, id: listeners.get(event), payload });
      const invoke = target.__TAURI_INTERNALS__.invoke;
      const task = {
        id: 'mobile-speed',
        title: '一个很长的下载任务标题，手机和平板都应显示速度与进度',
        source_id: 'video:fixture',
        status: 'downloading',
        output_path: 'downloads/test.mp4',
        refresh_intent: null,
        media_selection: null,
        scheduled_at: null,
        speed_limit_bytes_per_second: null,
        resources: [
          { id: 'video', intent: 'video', status: 'downloading', target_path: 'downloads/test.m4s' },
        ],
      };
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'update_distribution') return {
          release: { version: '0.8.3', fileName: 'BDL-v0.8.3-android-arm64.apk' },
          releaseNotes: '手机端更新与速度显示\n[安装指引](https://github.com/Yuelioi/bdl/' + 'a'.repeat(128) + ')',
          sources: [{kind: 'github', delivery: {url: 'https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL-v0.8.3-android-arm64.apk'}}],
        };
        if (command === 'plugin:app|version') return '0.8.2';
        if (command === 'plugin:event|listen') {
          listeners.set(args?.event as string, args?.handler as number);
          return id++;
        }
        if (command === 'queue_list') return [task];
        if (command === 'queue_logs') return [];
        if (command === 'update_open_download') {
          target.__APK_URL__ = args?.url as string;
          return null;
        }
        return invoke(command, args);
      };
    });
    await page.goto('/');
    const nav = page.getByRole('navigation', { name: '主导航' });
    await nav.getByRole('button', { name: '我的', exact: true }).click();
    await page
      .getByRole('button', { name: /应用更新/ })
      .or(page.getByRole('tab', { name: '更新', exact: true }))
      .click();
    await expect(page.getByRole('switch', { name: '启动时检测更新' })).not.toBeChecked();
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    await expect(page.getByText('发现新版本 v0.8.3')).toBeVisible();
    const download = page.getByRole('button', { name: '下载 APK' });
    await expect(download).toBeInViewport({ ratio: 1 });
    await download.click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __APK_URL__?: string }).__APK_URL__))
      .toBe('https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL-v0.8.3-android-arm64.apk');
    await nav.getByRole('button', { name: /传输/ }).click();
    await page.evaluate(() => {
      const emit = (window as unknown as { __EMIT_MOBILE__: (event: string, payload: unknown) => void })
        .__EMIT_MOBILE__;
      const time = Date.now();
      for (const [downloaded, offset] of [
        [512 * 1024 * 1024, -1000],
        [1024 * 1024 * 1024, 0],
      ])
        emit('queue://progress-updated', {
          task_id: 'mobile-speed',
          resource_id: 'video',
          downloaded_bytes: downloaded,
          total_bytes: 4 * 1024 * 1024 * 1024,
          created_at: new Date(time + offset).toISOString(),
        });
    });
    const meta = page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first();
    await expect(meta).toContainText('MB/s');
    await expect(page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByRole('progressbar', { name: '25%' })).toBeVisible();
    for (const size of [
      { width: 320, height: 844 },
      { width: 568, height: 356 },
      { width: 1280, height: 800 },
    ]) {
      await page.setViewportSize(size);
      await expect(meta).toBeVisible();
    }
    await page.evaluate(() => {
      (window as unknown as { __EMIT_MOBILE__: (event: string, payload: unknown) => void }).__EMIT_MOBILE__(
        'queue://task-updated',
        {
          id: 'mobile-speed',
          title: '已暂停',
          source_id: 'video:fixture',
          status: 'paused',
          resources: [],
          output_path: 'downloads/test.mp4',
          refresh_intent: null,
          media_selection: null,
          scheduled_at: null,
          speed_limit_bytes_per_second: null,
        },
      );
    });
    await expect(meta).not.toContainText('MB/s');
  });
}

test('desktop update notice remains separate from Android APK guidance', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) =>
      command === 'update_distribution'
        ? { release: { version: '0.8.3', fileName: 'BDL.exe' }, releaseNotes: '桌面更新', sources: [{ kind: 'github', delivery: { url: 'https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL.exe' }}] }
        : command === 'plugin:app|version' ? '0.8.2' : invoke(command, args);
  });
  await page.goto('/');
  await page.getByRole('button', { name: '关于 版本与链接' }).click();
  await page.getByRole('button', { name: '检测更新', exact: true }).click();
  await expect(page.getByText('发现新版本 v0.8.3')).toBeVisible();
  await expect(page.getByRole('button', { name: '下载并安装' })).toBeVisible();
  await expect(page.getByRole('button', { name: '下载 APK' })).toHaveCount(0);
  await expect(page.getByText('当前已是最新版本。')).toHaveCount(0);
});

for (const [width, theme] of [
  [390, 'light'],
  [1280, 'dark'],
  [390, 'dark'],
  [1280, 'light'],
] as const) {
  test(`update source selection ${width} ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 });
    if (width === 390)
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
      );
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const file = navigator.userAgent.includes('Android') ? 'BDL-v99.0.0-android-arm64.apk' : 'BDL.exe';
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        __UPDATE_TEMPLATE__?: string;
        __UPDATE_URL__?: string;
      };
      const original = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'plugin:app|version') return '0.8.5';
        if (command === 'desktop_read_clipboard_text' || command === 'mobile_read_clipboard_text') return '';
        if (command === 'update_distribution')
          return {
            release: { version: '99.0.0', fileName: file },
            releaseNotes: '多来源更新测试',
            sources: [
              {
                id: 'github',
                kind: 'github',
                label: 'GitHub',
                delivery: {
                  mode: 'file',
                  authenticationRequired: false,
                  url: 'https://github.com/Yuelioi/bdl/releases/download/v99.0.0/' + file,
                },
              },
              {
                id: 'proxy', kind: 'external_link', label: 'GitHub 加速 · GH-Proxy',
                delivery: { mode: 'file', authenticationRequired: false, url: 'https://gh-proxy.com/https://github.com/Yuelioi/bdl/releases/download/v99.0.0/' + file },
              },
              {
                id: 'fast', kind: 'external_link', label: 'GitHub 加速 · GHFast',
                delivery: { mode: 'file', authenticationRequired: false, url: 'https://ghfast.top/github.com/Yuelioi/bdl/releases/download/v99.0.0/' + file },
              },
              {
                id: 'quark',
                kind: 'cloud_drive',
                label: '夸克',
                delivery: { mode: 'browser', authenticationRequired: false, url: 'https://pan.quark.cn/s/test' },
              },
            ],
          };
        if (command === 'update_check') {
          target.__UPDATE_TEMPLATE__ = (args as { template: string }).template;
          return { rid: 99, currentVersion: '0.8.5', version: '99.0.0', body: '镜像更新', rawJson: {} };
        }
        if (command === 'update_open_download') {
          target.__UPDATE_URL__ = (args as { url: string }).url;
          return;
        }
        return original(command, args);
      };
    });
    await page.goto('/');
    if (width === 390) {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的', exact: true }).click();
      await page.getByRole('button', { name: '请求间隔与剪贴板', exact: true }).click();
    } else await page.getByRole('button', { name: /^设置/ }).click();
    const clipboard = page.getByRole('switch', { name: '返回应用时识别剪贴板链接' });
    await expect(clipboard).not.toBeChecked();
    await clipboard.focus();
    await page.keyboard.press('Space');
    await expect(clipboard).toBeChecked();
    await clipboard.uncheck();
    await expect(clipboard).not.toBeChecked();
    if (width === 390) {
      await page.getByRole('button', { name: '返回我的', exact: true }).click();
      await page.getByRole('button', { name: /应用更新/ }).click();
    } else await page.getByRole('button', { name: '关于 版本与链接' }).click();
    await page.getByRole('combobox', { name: '下载来源' }).click();
    await page.getByRole('option', { name: 'GitHub 加速 · GHFast' }).click();
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    await expect(page.getByText('发现新版本 v99.0.0')).toBeVisible();
    if (width === 390) {
      await page.getByRole('button', { name: '下载 APK' }).click();
      await expect.poll(() => page.evaluate(() => (window as unknown as { __UPDATE_URL__: string }).__UPDATE_URL__))
        .toBe('https://ghfast.top/github.com/Yuelioi/bdl/releases/download/v99.0.0/BDL-v99.0.0-android-arm64.apk');
    } else {
      await page.getByRole('button', {name: '下载并安装'}).click();
      await expect.poll(() => page.evaluate(() => (window as unknown as { __UPDATE_TEMPLATE__: string }).__UPDATE_TEMPLATE__))
        .toBe('https://ghfast.top/{path}');
    }
    await page.getByRole('combobox', { name: '下载来源' }).click();
    await page.getByRole('option', { name: '自定义加速', exact: true }).click();
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    await expect(page.getByText(/请填写自定义加速地址/)).toBeVisible();
    await page.getByLabel('自定义加速地址').fill('https://mirror.example/{url}');
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    await expect(page.getByText('发现新版本 v99.0.0')).toBeVisible();
    await expect(page.getByRole('button', { name: width === 390 ? '下载 APK' : '下载并安装' })).toBeVisible();
    if (width !== 390) {
      await page.getByRole('button', {name: '下载并安装'}).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_TEMPLATE__: string }).__UPDATE_TEMPLATE__))
        .toBe('https://mirror.example/{url}');
    }
    await page.getByRole('combobox', { name: '下载来源' }).focus();
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: '夸克手动下载' }).click();
    await expect(page.getByText('发现新版本 v99.0.0')).toHaveCount(0);
    await page.getByRole('button', { name: '打开夸克网盘' }).focus();
    await page.keyboard.press('Enter');
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_URL__: string }).__UPDATE_URL__))
      .toBe('https://pan.quark.cn/s/test');
  });
}

for (const [width, theme] of [
  [390, 'light'],
  [1280, 'dark'],
] as const) {
  test(`NFO preset configuration ${width} ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 });
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });
    await editor.getByRole('checkbox', { name: '生成 NFO', exact: true }).check();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByLabel('NFO 标题模板', { exact: true }).fill('{video_title} - {part_title}');
    await editor.getByRole('textbox', { name: /^自定义标签/ }).fill('教程, 收藏');
    await editor.getByRole('checkbox', { name: '将 UP 主加入人物列表' }).check();
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByRole('textbox', { name: '排序标题', exact: true }).fill('排序：');
    await editor.getByRole('button', { name: '排序标题：插入变量', exact: true }).focus();
    await page.keyboard.press('Enter');
    await page.locator('[data-variable="part_index:03"]').click();
    await page.keyboard.press('Escape');
    await expect(page.locator('.naming-variable-menu')).toHaveCount(0);
    await expect(editor.getByRole('textbox', { name: '排序标题', exact: true })).toHaveValue('排序：{part_index:03}');
    await editor.getByRole('textbox', { name: '作品集名称', exact: true }).fill('{video_title}');
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByText('模板变量与示例', { exact: true }).click();
    await expect(editor.getByText('标题示例：示例视频 - 开场', { exact: false }).first()).toBeVisible();
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await openCurrentPresetEditor(page);

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await expect(editor.getByRole('textbox', { name: /^自定义标签/ })).toHaveValue('教程, 收藏');
    await expect(editor.getByRole('checkbox', { name: '将 UP 主加入人物列表' })).toBeChecked();
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await expect(editor.getByRole('textbox', { name: '排序标题', exact: true })).toHaveValue('排序：{part_index:03}');
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByText('套用展示方案', { exact: true }).click();
    await editor.getByRole('combobox', { name: 'NFO 展示方案', exact: true }).click();
    await page.getByRole('option', { name: '多 P 视频归组', exact: true }).click();
    await editor.getByRole('button', { name: '套用方案', exact: true }).click();
    await expect(editor.getByLabel('NFO 标题模板', { exact: true })).toHaveValue(
      '{video_title} - P{part_index} - {part_title}',
    );

    await editor.getByLabel('NFO 标题模板', { exact: true }).fill('{unknown}');
    await expect(editor.getByRole('button', { name: '保存预设', exact: true })).toBeDisabled();
  });
}

for (const device of ['desktop', 'android'] as const) {
  test(`issue10 watch later, card selection and clipboard on ${device}`, async ({ page }) => {
    await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 850 } : { width: 390, height: 844 });
    if (device === 'android')
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
      );
    await installTauriMock(page, 'light', true, true);
    await page.addInitScript(() => {
      Object.assign(window, { isTauri: true, __ISSUE10_CLIP__: 'https://www.bilibili.com/video/BV1xx411c7mD' });
      Object.assign(window, { __WATCH_DOWNLOADS__: [] });
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      };
      const original = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command.endsWith('read_clipboard_text'))
          return (window as unknown as { __ISSUE10_CLIP__: string }).__ISSUE10_CLIP__;
        if (command === 'settings_get')
          return {
            ...((await original(command, args)) as object),
            document_tree_output: { tree_uri: 'content://fixture/downloads', display_name: '下载' },
          };
        if (command === 'selection_estimate_size')
          return { estimated_bytes: 1000, estimated_parts: 20, unknown_streams: 0 };
        if (command === 'selection_submit_tasks') {
          (window as unknown as { __WATCH_DOWNLOADS__: unknown[] }).__WATCH_DOWNLOADS__.push(args);
        }
        if (
          command === 'parse_create_source' &&
          (args as { request: { input: string } }).request.input.includes('watchlater')
        )
          return {
            source: {
              id: 'watch_later:test',
              kind: 'watch_later',
              input: 'https://www.bilibili.com/list/watchlater',
              title: '稍后再看',
              loaded_count: 25,
              total_count: 25,
              has_more: false,
            },
            groups: [
              {
                id: 'group:watch',
                kind: 'watch_later',
                title: '稍后再看',
                page: null,
                items: Array.from({ length: 25 }, (_, i) => ({
                  id: `item:watch:${i}`,
                  title: `待看视频 ${i + 1}`,
                  owner_name: '测试用户',
                  cover_url: null,
                  duration_seconds: 60,
                  parts: [
                    {
                      id: `part:watch:${i}`,
                      title: `待看视频 ${i + 1}`,
                      aid: i + 1,
                      bvid: 'BV1xx411c7mD',
                      cid: null,
                      duration_seconds: 60,
                      streams: [],
                      assets: [],
                    },
                  ],
                })),
              },
            ],
          };
        return original(command, args);
      };
    });
    await page.goto('/');
    const input = page.getByRole('textbox', { name: /^Bilibili 链接或 BV \/ AV/ });
    await input.fill('BV17x411w7KC');
    await expect(page.getByRole('switch', { name: '返回应用时识别剪贴板链接' })).toHaveCount(0);
    if (device === 'android') {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的', exact: true }).click();
      await page.getByRole('button', { name: '请求间隔与剪贴板', exact: true }).click();
    } else await page.getByRole('button', { name: /^设置/ }).click();
    await page.getByRole('switch', { name: '返回应用时识别剪贴板链接' }).check();
    const prompt = page.getByRole('dialog', { name: '发现剪贴板中的 Bilibili 链接' });
    await expect(prompt).toBeVisible();
    await prompt.getByRole('button', { name: '添加到解析', exact: true }).click();
    await expect(input).toHaveValue('BV17x411w7KC\nhttps://www.bilibili.com/video/BV1xx411c7mD');
    await page.getByRole('button', { name: /^收藏/ }).click();
    await page.getByRole('tab', { name: device === 'android' ? /^待看(?:\s|$)/ : /^稍后再看/ }).click();
    const cards = page.getByRole('button', { name: /^进入 待看视频 / });
    await expect(cards).toHaveCount(20);
    await page.getByRole('button', { name: /下一页|Next Page/ }).click();
    await expect(cards).toHaveCount(5);
    await expect(page.getByText('待看视频 21', { exact: true })).toBeVisible();
    await expect(cards.first()).toHaveAccessibleName('进入 待看视频 21');
    await page.getByRole('tab', { name: device === 'android' ? /^收藏(?:\s|$)/ : /^我的收藏/ }).click();
    await expect(page.locator('.library-card').first()).toBeVisible();
    await expect(page.getByRole('button', { name: '刷新', exact: true })).toBeEnabled();
    const listCalls = await page.evaluate(
      () =>
        (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
          (command) => command === 'account_library_list',
        ).length,
    );
    await page.getByRole('tab', { name: device === 'android' ? /^订阅(?:\s|$)/ : /^订阅合集/ }).click();
    await page.getByRole('tab', { name: device === 'android' ? /^收藏(?:\s|$)/ : /^我的收藏/ }).click();
    await expect
      .poll(() =>
        page.evaluate(
          () =>
            (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
              (command) => command === 'account_library_list',
            ).length,
        ),
      )
      .toBe(listCalls + 1);
    await page.evaluate(() => {
      Object.assign(window, { __ISSUE10_CLIP__: 'https://www.bilibili.com/video/BV17x411w7KC' });
      window.dispatchEvent(new Event('focus'));
    });
    await prompt.getByRole('button', { name: '添加到解析', exact: true }).click();
    await expect(input).toHaveValue(
      'BV17x411w7KC\nhttps://www.bilibili.com/video/BV1xx411c7mD\nhttps://www.bilibili.com/video/BV17x411w7KC',
    );
    await page.getByRole('button', { name: /^收藏/ }).click();
    await page.getByRole('tab', { name: device === 'android' ? /^待看(?:\s|$)/ : /^稍后再看/ }).click();
    await expect(cards).toHaveCount(5);
    await expect(cards.first()).toHaveAccessibleName('进入 待看视频 21');
    await expect(page.getByRole('region', { name: '视频解析', exact: true })).toHaveCount(0);
  });
}

for (const device of ['desktop', 'android'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`collection section cards on ${device} ${theme}`, async ({ page }) => {
      await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 850 } : { width: 390, height: 844 });
      if (device === 'android')
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      await installTauriMock(page, theme, true, true);
      await page.addInitScript(() => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        };
        const original = target.__TAURI_INTERNALS__.invoke;
        let input = '';
        const sectionLoads: string[] = [];
        Object.assign(window, { sectionLoads });
        let complete = false;
        const tree = () => ({
          source: {
            id: 'collection:tree',
            kind: 'collection',
            input,
            title: '分组测试合集',
            loaded_count: complete ? 45 : 20,
            total_count: 45,
            has_more: !complete,
          },
          groups: ['丧尸类', '惊悚恐怖类', '鬼片，鬼故事'].map((title, g) => ({
            id: `group:${g}`,
            kind: 'collection_section',
            title,
            section_count: g === 2 ? 25 : 10,
            page: { page_number: 1, page_size: 20, total_count: 45, loaded_count: complete ? 45 : 20, has_more: !complete },
            items: Array.from({ length: g === 2 ? (complete ? 25 : 0) : 10 }, (_, offset) => {
              const i = g * 10 + offset;
              return {
                id: `item:tree:${i}`,
                title: i === 1 ? '长标题视频：用于验证多端截断与键盘焦点仍然可以正常操作的内容' : `分组视频 ${i + 1}`,
                owner_name: '测试用户',
                cover_url: null,
                duration_seconds: 60,
                parts: Array.from({ length: i === 0 ? 2 : 1 }, (_, part) => ({
                  id: `part:tree:${i}:${part}`,
                  title: `分 P ${part + 1}`,
                  aid: i + 1,
                  bvid: 'BV1xx411c7mD',
                  cid: i * 10 + part + 1,
                  duration_seconds: 60,
                  streams: [],
                  assets: [],
                })),
              };
            }),
          })),
        });
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'parse_create_source') {
            complete = false;
            input = (args as { request: { input: string } }).request.input;
            return tree();
          }
          if (command === 'mobile_pick_export_directory')
            return { tree_uri: 'content://fixture/downloads', display_name: '下载' };
          if (command === 'parse_load_section') {
            sectionLoads.push((args as { groupId: string }).groupId);
            if ((args as { groupId: string }).groupId !== 'group:2') throw Error('unexpected group');
            complete = true;
            return tree();
          }
          if (command === 'selection_submit_tasks') {
            Object.assign(window, { sectionDownload: (args as {request: {part_ids: string[]}}).request.part_ids });
          }
          return original(command, args);
        };
      });
      await page.goto('/');
      await page.getByRole('textbox', { name: /^Bilibili 链接或 BV \/ AV/ }).fill('BV1kRXLBLEWR');
      await page.getByRole('button', { name: '开始解析', exact: true }).click();
      const directory = page.getByRole('region', { name: '合集分组', exact: true });
      const detail = page.getByRole('region', { name: '分组视频', exact: true });
      const download = page.getByRole('button', { name: '全部下载', exact: true });
      await expect(directory).toBeVisible();
      const requestedGroups = () => page.evaluate(() => (window as unknown as {sectionLoads: string[]}).sectionLoads);
      expect(await requestedGroups()).toEqual([]);
      await directory.getByRole('checkbox', { name: '选择 丧尸类' }).check();
      await directory.getByRole('button', { name: '进入 鬼片，鬼故事' }).click();
      await expect(page.getByRole('heading', { name: '鬼片，鬼故事' })).toBeVisible();
      expect(await requestedGroups()).toEqual(['group:2']);
      const pager = detail.getByRole('navigation', { name: '分组视频分页' });
      await pager.getByRole('button', { name: /下一页|Next Page/i }).click();
      await detail.getByRole('checkbox', { name: '选择 分组视频 45', exact: true }).check();
      await expect(page.getByRole('button', { name: '下载所选 (11)' })).toBeEnabled();
      await download.click();
      await confirmDownload(page);
      await expect.poll(() => page.evaluate(() => (window as unknown as {sectionDownload?: string[]}).sectionDownload)).toEqual(
        Array.from({length:25}, (_, i) => `part:tree:${i + 20}:0`),
      );
      await page.getByRole('button', { name: '返回系列', exact: true }).click();
      await expect(directory.getByRole('checkbox', { name: '选择 丧尸类' })).toBeChecked();
      await expect(directory.getByRole('checkbox', { name: '选择 鬼片，鬼故事' })).toHaveAttribute('aria-checked', 'mixed');
      if (device === 'android') await page.getByRole('button', { name: '返回解析首页', exact: true }).click();
      await page.getByRole('button', { name: /^收藏/ }).click();
      await page.getByRole('tab', { name: device === 'android' ? /^订阅(?:\s|$)/ : /^订阅合集/ }).click();
      await page.locator('.library-card').first().click();
      await directory.getByRole('checkbox', { name: '选择 鬼片，鬼故事' }).check();
      await expect(page.getByRole('button', { name: '下载所选 (25)' })).toBeEnabled();
      await directory.getByRole('button', { name: '进入 丧尸类' }).click();
      await expect(page.getByRole('heading', { name: '丧尸类' })).toBeVisible();
      await page.getByRole('button', { name: '返回系列', exact: true }).click();
      await expect(directory.getByRole('checkbox', { name: '选择 鬼片，鬼故事' })).toBeChecked();
    });
  }
}

for (const device of ['desktop', 'android'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`watch later browse details ${device} ${theme}`, async ({ page }) => {
      await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 850 } : { width: 390, height: 844 });
      if (device === 'android')
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      await installTauriMock(page, theme, true, true);
      await page.addInitScript(() => {
        const target = window as any;
        const original = target.__TAURI_INTERNALS__.invoke;
        target.__DETAIL_REQUESTS__ = [];
        const part = (i: number) => ({
          id: `part:${i}`,
          title: `分 P ${i + 1}`,
          aid: i + 1,
          bvid: 'BV1xx411c7mD',
          cid: i + 100,
          duration_seconds: 60,
          streams: [],
          assets: [],
        });
        const item = (i: number) => ({
          id: `item:${i}`,
          title: `待看视频 ${i + 1}`,
          list_structure: i === 0 ? { kind: 'collection' } : i === 1 ? { kind: 'multi_part', count: 25 } : null,
          owner_name: '测试用户',
          cover_url: null,
          duration_seconds: 60,
          parts: [
            { ...part(i), bvid: i === 0 ? 'BV1xx411c7mD' : i === 1 ? 'BV17x411w7KC' : 'BV1kRXLBLEWR', cid: null },
          ],
        });
        target.__TAURI_INTERNALS__.invoke = async (command: string, args: any) => {
          if (command === 'mobile_pick_export_directory') return { tree_uri: 'content://test/downloads', display_name: '下载' };
          if (command === 'selection_submit_tasks') target.__LIBRARY_SUBMISSION__ = args.request;
          if (command === 'parse_create_source') {
            target.__DETAIL_REQUESTS__.push(args.request);
            if (args.request.input.includes('watchlater'))
              return {
                source: {
                  id: 'watch_later:browse',
                  kind: 'watch_later',
                  input: args.request.input,
                  title: '稍后再看',
                  loaded_count: 25,
                  total_count: 25,
                  has_more: false,
                },
                groups: [
                  {
                    id: 'group:watch',
                    kind: 'watch_later',
                    title: '稍后再看',
                    page: null,
                    items: Array.from({ length: 25 }, (_, i) => item(i)),
                  },
                ],
              };
            if (args.request.input.includes('BV1xx411c7mD') && args.request.expand_video_collection)
              return {
                source: {
                  id: 'collection:detail',
                  kind: 'collection',
                  input: 'https://space.bilibili.com/1/lists/2?type=season',
                  title:
                    '视频所属合集：20分钟精选互联网十年最爆笑猫咪合集，笑到停不下来 | Daily Dose of Internet 超长标题测试',
                  loaded_count: 20,
                  total_count: 61,
                  has_more: true,
                },
                groups: [
                  {
                    id: 'group:collection',
                    kind: 'collection',
                    title:
                      '视频所属合集：20分钟精选互联网十年最爆笑猫咪合集，笑到停不下来 | Daily Dose of Internet 超长标题测试',
                    page: { page: 1, page_size: 20, total_count: 61, has_more: true },
                    items: Array.from({ length: 20 }, (_, i) => ({
                      ...item(i), list_structure: null, parts: [{ ...part(i), bvid: 'BV1member' + i }],
                    })),
                  },
                ],
              };
            const count = args.request.input.includes('BV17x411w7KC') ? 25 : 1;
            return {
              source: {
                id: 'video:detail',
                kind: 'video',
                input: args.request.input,
                title:
                  (count === 25 ? '多分 P 视频' : '普通视频') +
                  '：20分钟精选互联网十年最爆笑猫咪合集，笑到停不下来 | Daily Dose of Internet 超长标题测试',
                loaded_count: 1,
                total_count: 1,
                has_more: false,
              },
              groups: [
                {
                  id: 'group:video',
                  kind: 'video',
                  title: '视频',
                  page: null,
                  items: [{ ...item(1), collection: args.request.input.includes('BV1xx411c7mD')
                    ? { season_id: 2, title: '猫咪精选', section: null, index: 1, section_count: 1, episode_count: 61 }
                    : count === 25 ? { season_id: 3, title: '仅此稿件', section: null, index: 1, section_count: 1, episode_count: 1 } : null,
                    parts: Array.from({ length: count }, (_, i) => part(i)) }],
                },
              ],
            };
          }
          return original(command, args);
        };
      });
      await page.goto('/');
      await page.getByRole('button', { name: /^收藏/ }).click();
      await page.getByRole('tab', { name: device === 'android' ? /^待看(?:\s|$)/ : /^稍后再看/ }).click();
      const cards = page.getByRole('button', { name: /^(进入|选择|取消选择) 待看视频 / });
      await expect(cards).toHaveCount(20);
      expect(await page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length)).toBe(1);
      await expect(page.getByRole('region', { name: '视频解析', exact: true })).toHaveCount(0);
      await expect(cards.first().getByText('合集', { exact: true })).toHaveCount(0);
      await cards.first().focus();
      await page.keyboard.press('Enter');
      await expect.poll(() => page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length)).toBe(2);
      await expect(page.getByRole('heading', { name: /普通视频/ })).toBeVisible();
      await expect(page.getByText('单集', { exact: true })).toBeVisible();
      await expect(page.getByRole('button', { name: '下载视频', exact: true })).toBeEnabled();
      await expect(page.getByRole('checkbox')).toHaveCount(0);
      await page.getByRole('button', { name: /所属合集.*猫咪精选/ }).click();
      await holdNextParsePage(page, 20);
      await page.getByRole('button', { name: '继续解析', exact: true }).click();
      const rows = page.locator('.media-list-row');
      await expect(rows.first()).toBeVisible();
      await expect(page.locator('h2').filter({ hasText: '视频所属合集' })).toBeVisible();
      await page.getByRole('button', { name: '停止解析', exact: true }).click();
      await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
      await expect(rows.first().getByText('合集', { exact: true })).toHaveCount(0);
      await expect(rows.first().getByRole('button', { name: '进入 待看视频 1', exact: true })).toBeVisible();
      await rows.first().getByRole('checkbox').check();
      await expect(rows.first().getByRole('checkbox')).toBeChecked();
      await page.getByRole('button', { name: '返回视频', exact: true }).click();
      await page.getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true }).click();
      await expect(cards).toHaveCount(20);
      await expect(cards.first()).toHaveAccessibleName('进入 待看视频 1');
      await expect(cards.first().getByText('合集', { exact: true })).toHaveCount(0);
      await cards.nth(1).click();
      await expect(rows.first()).toContainText('分 P 1');
      await expect(page.getByRole('heading', { name: /多分 P 视频/ })).toBeVisible();
      await expect(page.getByText('合集', { exact: true })).toBeVisible();
      await page.getByRole('button', { name: /下一页|Next Page/ }).click();
      await expect(rows).toHaveCount(5);
      await expect(rows.first()).toContainText('分 P 21');
      await rows.first().getByRole('checkbox').check();
      await expect(page.getByRole('button', { name: '下载所选 (1)', exact: true })).toBeEnabled();
      await expect(page.getByRole('button', { name: /所属(?:合集|系列)/ })).toHaveCount(0);
      await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
      await expect(page.getByRole('dialog', { name: '下载设置', exact: true })).toBeVisible();
      await page.keyboard.press('Escape');
      if (device === 'android') {

        await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
        const setup = page.getByRole('dialog', { name: '下载设置', exact: true });
        await expect(setup.getByRole('button', { name: '开始下载' })).toBeDisabled();
        await setup.getByRole('button', { name: '选择目录' }).click();
        await setup.getByRole('button', { name: '开始下载' }).click();
        await expect.poll(() => page.evaluate(() => (window as any).__LIBRARY_SUBMISSION__?.part_ids)).toEqual(['part:20']);
      }
      await page.getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true }).click();
      await cards.nth(2).click();
      await expect(page.getByRole('heading', { name: /普通视频/ })).toBeVisible();
      await expect(page.getByRole('button', { name: /所属(?:合集|系列)/ })).toHaveCount(0);
      await page.getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true }).click();
      const requests = await page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length);

      const multipart = page.getByRole('checkbox', { name: '选择 待看视频 2', exact: true });
      await multipart.check();
      expect(await page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length)).toBe(requests);
      await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
      await confirmDownload(page);
      await expect.poll(() => page.evaluate(() => (window as any).__LIBRARY_SUBMISSION__?.part_ids)).toEqual(['part:0']);
      await expect(multipart).not.toBeChecked();
      for (const width of device === 'desktop' ? [1280, 800, 375] : [390, 1024]) {
        await page.setViewportSize({ width, height: 850 });
        await expect(cards.nth(2)).toBeVisible();
      }
    });
  }
}

for (const device of ['desktop', 'android'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`library reuses recent pages and keeps rows visible during manual refresh ${device} ${theme}`, async ({ page }) => {
      await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 850 } : { width: 390, height: 844 });
      if (device === 'android')
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      await installTauriMock(page, theme, true, true);
      await page.addInitScript(() => {
        const target = window as any;
        const original = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command: string, args: any) => {
          if (command === 'account_library_list' && target.__HOLD_LIBRARY__) {
            await new Promise<void>((resolve) => {
              target.__RELEASE_LIBRARY__ = resolve;
            });
          }
          return original(command, args);
        };
      });
      await page.goto('/');
      await page.getByRole('button', { name: /^收藏/ }).click();
      await expect(page.getByRole('button', { name: /^进入 / }).first()).toBeVisible();
      await page.getByRole('tab', { name: device === 'android' ? /^订阅(?:\s|$)/ : /^订阅合集/ }).click();
      await expect(page.getByRole('button', { name: /^进入 / }).first()).toBeVisible();
      for (const category of (device === 'android' ? ['收藏', '订阅'] : ['我的收藏', '订阅'])) {
        await page.evaluate(() => {
          (window as any).__HOLD_LIBRARY__ = true;
          (window as any).__RELEASE_LIBRARY__ = null;
        });
        await page.getByRole('tab', { name: new RegExp(`^${category}`) }).focus();
        await page.keyboard.press('Enter');
        const entry = page.getByRole('button', { name: /^进入 / }).first();
        await expect(entry).toBeVisible();
        expect(await page.evaluate(() => (window as any).__RELEASE_LIBRARY__)).toBeNull();
        const refresh = page.getByRole('button', { name: '刷新', exact: true });
        await refresh.click();
        await expect(refresh).toBeDisabled();
        await expect(entry).toBeVisible();
        await expect.poll(() => page.evaluate(() => typeof (window as any).__RELEASE_LIBRARY__)).toBe('function');
        await page.evaluate(() => {
          (window as any).__HOLD_LIBRARY__ = false;
          (window as any).__RELEASE_LIBRARY__();
        });
        await expect(page.getByRole('button', { name: /^进入 / }).first()).toBeVisible();
        await expect(refresh).toBeEnabled();
      }
    });
  }
}

for (const device of ['desktop', 'phone'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`parse failure diagnostics ${device} ${theme}`, async ({ page }) => {
      await page.setViewportSize({ width: device === 'phone' ? 375 : 1280, height: 800 });
      await installTauriMock(page, theme);
      await page.addInitScript(
        ({ phone }) => {
          if (phone) Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
          const target = window as unknown as {
            __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
            copiedDiagnostic?: string;
            failCopy?: boolean;
            feedbackUrl?: string;
          };
          Object.defineProperty(navigator, 'clipboard', {
            value: {
              writeText: async (text: string) => {
                if (target.failCopy) throw new Error('clipboard denied');
                target.copiedDiagnostic = text;
              },
            },
          });
          const invoke = target.__TAURI_INTERNALS__.invoke;
          target.__TAURI_INTERNALS__.invoke = async (command, args) => {
            if (command === 'parse_create_source')
              throw {
                code: 'bilibili_api_error',
                message: 'bpi error: failed to decode response',
                detail: 'HTTP 412; response field missing; SESSDATA=secret-cookie; ' + 'long_reason_'.repeat(100),
              };
            if (command === 'open_external_url') {
              target.feedbackUrl = (args as { url: string }).url;
              return;
            }
            return invoke(command, args);
          };
        },
        { phone: device === 'phone' },
      );
      await page.goto('/');
      await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD');
      await page.getByRole('button', { name: '开始解析' }).click();
      const error = page.locator('.error-details');
      await expect(error).toBeVisible();
      const summary = error.locator('summary');
      await summary.focus();
      await page.keyboard.press('Enter');
      await expect(error.locator('pre')).toBeVisible();
      await expect(error.locator('pre')).toContainText('HTTP 412');
      await expect(error.locator('pre')).not.toContainText('secret-cookie');
      await error.getByRole('button', { name: '复制诊断信息' }).click();
      await expect(error.getByRole('button', { name: '已复制' })).toBeVisible();
      const copied = await page.evaluate(() => (window as unknown as { copiedDiagnostic: string }).copiedDiagnostic);
      expect(copied).toContain('bilibili_api_error');
      expect(copied).toContain('BV1xx411c7mD');
      expect(copied).toContain('当前环境');
      expect(copied).not.toContain('secret-cookie');
      await error.getByRole('button', { name: '反馈问题' }).click();
      expect(await page.evaluate(() => (window as unknown as { feedbackUrl: string }).feedbackUrl)).toBe(
        'https://github.com/Yuelioi/bdl/issues/new/choose',
      );
      await page.evaluate(() => {
        (window as unknown as { failCopy: boolean }).failCopy = true;
      });
      await error.getByRole('button', { name: '已复制' }).click();
      await expect(error.getByText('复制失败，请展开错误详情后手动复制。')).toBeVisible();
      await summary.click();
      await expect(error.locator('pre')).not.toBeVisible();
      await error.getByRole('button', { name: '调整解析节奏' }).click();
      await expect(page.getByRole('combobox', { name: '翻页间隔', exact: true })).toBeVisible();
    });
  }
}

for (const device of ['desktop', 'phone'] as const) {
  test(`library failure chain ${device}`, async ({ page }) => {
    await page.setViewportSize({ width: device === 'phone' ? 375 : 1280, height: 800 });
    await installTauriMock(page, 'light', true, true);
    await page.addInitScript(
      ({ phone }) => {
        if (phone) Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
          if (cmd === 'account_library_list' || cmd === 'parse_create_source')
            throw { code: 'bilibili_api_error', message: '加载失败', detail: 'HTTP 429; token=secret-value' };
          return invoke(cmd, args);
        };
      },
      { phone: device === 'phone' },
    );
    await page.goto('/');
    await page.getByRole('button', { name: device === 'phone' ? '收藏' : '收藏 视频与合集', exact: true }).click();
    for (const category of (device === 'phone' ? ['收藏', '订阅', '待看'] : ['我的收藏', '订阅合集', '稍后再看'])) {
      await page.getByRole('tab', { name: new RegExp(category) }).click();
      const details = page.locator('.error-details');
      await expect(details.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
      await details.locator('summary').click();
      await expect(details.locator('pre')).toBeVisible();
      await expect(details.locator('pre')).toContainText('HTTP 429');
      await expect(details.locator('pre')).not.toContainText('secret-value');
    }
  });
}

test('pagination and background keep real causes from transport to controls', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
      attempts?: number;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.attempts = 0;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'selection_enqueue_batch') target.attempts!++;
      if (cmd === 'parse_load_more' || cmd === 'selection_enqueue_batch')
        throw {
          code: 'bilibili_api_error',
          message: '操作失败',
          detail: 'HTTP 429: retry later; SESSDATA=hidden-cookie',
        };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect(page.locator('.error-details')).toBeVisible();
  await page.locator('.error-details summary').click();
  await expect(page.locator('.error-details pre')).toContainText('HTTP 429');
  await downloadAll(page);
  const status = page.getByRole('region', { name: '后台添加下载' });
  await expect(status).toContainText('添加失败');
  await status.locator('summary').click();
  await expect(status.locator('pre')).toContainText('HTTP 429');
  await expect(status.locator('pre')).not.toContainText('hidden-cookie');
  expect(await page.evaluate(() => (window as unknown as { attempts: number }).attempts)).toBe(1);
});

test('recent failure report survives page changes and can be cleared', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      exportedErrors?: string;
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
    };
    const records: Array<Record<string, unknown>> = [];
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'diagnostics_record_operation_error') {
        const value = args as { command: string; error: Record<string, unknown> };
        records.unshift({ id: records.length + 1, command: value.command, ...value.error, environment: {}, created_at: new Date().toISOString() });
        return records.length;
      }
      if (cmd === 'diagnostics_operation_errors') return records;
      if (cmd === 'maintenance_log_usage') return { log_count: records.length, log_bytes: 100, cleanable_log_count: records.length, diagnostic_files: 0, diagnostic_bytes: 0 };
      if (cmd === 'maintenance_cleanup_logs') { records.length = 0; return { removed_logs: 1, task_ids: [] }; }
      if (cmd === 'diagnostics_export') {
        target.exportedErrors = JSON.stringify(records);
        return { path: 'fixture-diagnostics.json', saved: true };
      }
      if (cmd === 'parse_create_source')
        throw { code: 'bilibili_api_error', message: '失败', detail: 'API diagnostic sentinel; token=do-not-copy' };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(page.locator('.error-details')).toBeVisible();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '高级');
  await page.getByText('存储与诊断', { exact: true }).click();
  await page.getByText('最近的操作错误', { exact: true }).click();
  await page.locator('.error-details summary').click();
  await expect(page.locator('.error-details pre')).toContainText('API diagnostic sentinel');
  await expect(page.locator('.error-details pre')).not.toContainText('do-not-copy');
  await page.getByRole('button', { name: '导出全部诊断', exact: true }).click();
  const exported = await page.evaluate(() => (window as unknown as { exportedErrors: string }).exportedErrors);
  expect(exported).toContain('API diagnostic sentinel');
  expect(exported).not.toContain('do-not-copy');
  await page.getByRole('button', { name: '清理日志', exact: true }).click();
  await page.getByRole('dialog', { name: '清理日志', exact: true }).getByRole('button', { name: '确认清理', exact: true }).click();
  await expect(page.getByText('最近的操作错误', { exact: true })).toHaveCount(0);
});

test('size estimation failure is inspectable without disabling download', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'selection_estimate_size')
        throw { code: 'bilibili_api_error', message: '解析失败', detail: 'estimate-cause-sentinel' };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
  await dialog.locator('.error-details summary').click();
  await expect(dialog.locator('pre')).toContainText('estimate-cause-sentinel');
  await expect(dialog.getByRole('button', { name: '开始下载' })).toBeEnabled();
});
