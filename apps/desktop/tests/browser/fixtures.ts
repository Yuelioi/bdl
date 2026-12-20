import { expect, type Page } from '@playwright/test';
import manifest from '../../package.json' with { type: 'json' };
import { builtinDownloadPresets } from '../../src/shared/utils/downloadWorkflow';
import type { NormalizedSourceTree } from '../../src/shared/api/dto';

export async function selectVideos(page: Page, action: string) {
  await page.getByRole('button', { name: /^选择( \(\d+\))?$/ }).click();
  const dialog = page.getByRole('dialog', { name: '选择视频' });
  await dialog.getByRole('button', { name: action, exact: true }).click();
  await dialog.getByRole('button', { name: '确定', exact: true }).click();
  await expect(dialog).toBeHidden();
}

export const longMediaTitle = [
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

export const installTauriMock = async (
  page: Page,
  theme: 'light' | 'dark',
  environmentReady = true,
  accountLoggedIn = false,
  taskCreationFails = false,
  collectionLoadDelayMs = 0,
) => {
  await page.addInitScript(
    ({
      selectedTheme,
      presets,
      version,
      environmentReady,
      accountLoggedIn,
      taskCreationFails,
      collectionLoadDelayMs,
    }) => {
      let callbackId = 1;
      let savedSettings: Record<string, unknown> | undefined;
      const mergeSettings = (base: Record<string, unknown>, patch: Record<string, unknown>) => {
        const next = { ...base };
        for (const [key, value] of Object.entries(patch)) {
          const prior = next[key];
          next[key] =
            prior && value && typeof prior === 'object' && typeof value === 'object' && !Array.isArray(value)
              ? mergeSettings(prior as Record<string, unknown>, value as Record<string, unknown>)
              : value;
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
              return (
                savedSettings ?? {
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
                }
              );
            }
            if (command === 'settings_update') {
              const native = (
                window as unknown as {
                  __TAURI_INTERNALS__: { invoke: (name: string) => Promise<Record<string, unknown>> };
                }
              ).__TAURI_INTERNALS__;
              savedSettings = mergeSettings(
                await native.invoke('settings_get'),
                (args as { settings: Record<string, unknown> }).settings,
              );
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
            if (command === 'mobile_write_clipboard_text' || command === 'desktop_write_clipboard_text')
              return navigator.clipboard.writeText((args as { text: string }).text);
            if (command === 'preparation_list') return preparationJobs;
            if (command === 'selection_submit_tasks') {
              const id = `preparation:${preparationJobs.length + 1}`;
              const typed = args as {
                request: { source_id: string; part_ids: string[] };
                snapshot: NormalizedSourceTree;
                origin: string;
              };
              const job = {
                id,
                title: typed.snapshot.source.title,
                source_id: typed.request.source_id,
                input: typed.snapshot.source.input,
                origin: typed.origin,
                status: taskCreationFails ? 'failed' : 'completed',
                total: typed.request.part_ids.length,
                processed: typed.request.part_ids.length,
                created: 0,
                skipped_existing: 0,
                duplicates: [],
                created_at: new Date().toISOString(),
                error: taskCreationFails
                  ? {
                      code: 'bilibili_request_rejected',
                      message: 'Bilibili 暂时拒绝了请求（HTTP 412）',
                      detail: 'HTTP 412; stage=prepare_selection',
                    }
                  : null,
              };
              preparationJobs.unshift(job);
              return job;
            }
            if (command === 'preparation_cancel' || command === 'preparation_dismiss') {
              const index = preparationJobs.findIndex((job) => job.id === (args as { jobId: string }).jobId);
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
              const created = ids.map((id) => ({
                id,
                title: id,
                source_id: 'fixture',
                status: 'waiting',
                resources: [],
                output_path: 'downloads/test.mp4',
                media_selection: null,
                scheduled_at: null,
                speed_limit_bytes_per_second: null,
              }));
              return { created, skipped: 0, processed_part_ids: ids, failures: [], blocked: null };
            }
            if (command === 'account_login_qr_start') {
              return {
                qr_url: 'https://example.test/login',
                qrcode_key: `fixture-${invocations.filter((name) => name === command).length}`,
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
    {
      selectedTheme: theme,
      presets: builtinDownloadPresets(),
      version: manifest.version,
      environmentReady,
      accountLoggedIn,
      taskCreationFails,
      collectionLoadDelayMs,
    },
  );
};

export const holdNextParsePage = async (page: Page, loaded: number) => {
  await page.evaluate((loaded) => {
    type PageRequest = { request?: { snapshot?: NormalizedSourceTree } };
    const runtime = (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: PageRequest) => Promise<unknown> } }
    ).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let held = false;
    let cancel: (() => void) | undefined;
    runtime.invoke = async (cmd, args) => {
      if (cmd === 'parse_load_more' && args?.request?.snapshot?.source.loaded_count === loaded && !held) {
        held = true;
        return new Promise((_resolve, reject) => {
          cancel = () => reject({ code: 'parse_cancelled', message: '解析已停止' });
        });
      }
      if (cmd === 'parse_cancel' && cancel) {
        cancel();
        cancel = undefined;
        return;
      }
      return invoke(cmd, args);
    };
  }, loaded);
};

export async function confirmDownload(page: Page) {
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog).toBeVisible();
  const choose = dialog.getByRole('button', { name: '选择目录', exact: true });
  if (await choose.isVisible()) await choose.click();
  await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
}

export async function downloadAll(page: Page) {
  await page.getByRole('button', { name: '全部下载', exact: true }).click();
  await confirmDownload(page);
}

export const selectSettingsSection = async (page: Page, label: string) => {
  await page.getByRole('region', { name: '设置', exact: true }).getByRole('tab', { name: label, exact: true }).click();
};

export const openPresetSettings = async (page: Page) => {
  const settings = page
    .getByRole('navigation', { name: '主导航' })
    .getByRole('button', { name: /^设置(?: 偏好与维护)?$/ });
  if (await settings.isVisible()) {
    await settings.click();
    await selectSettingsSection(page, '预设');
  } else {
    await page
      .getByRole('navigation', { name: '主导航' })
      .getByRole('button', { name: /^(我的|设置)$/ })
      .click();
    await page.getByRole('button', { name: '预设管理', exact: true }).click();
  }
  await page
    .getByRole('region', { name: '预设管理', exact: true })
    .getByRole('tab', { name: '下载预设', exact: true })
    .click();
};

export const openCurrentPresetEditor = async (page: Page) => {
  await expect(page.getByRole('dialog', { name: '编辑预设', exact: true })).not.toBeVisible();
  const manager = page.getByRole('region', { name: '预设管理', exact: true });
  await expect(manager).toBeVisible();
  const trigger = manager
    .getByRole('listitem')
    .filter({ has: page.getByText('默认', { exact: true }) })
    .getByRole('button', { name: /^编辑预设 / });
  await trigger.click();
  return trigger;
};

export const installPresetPersistence = async (page: Page) => {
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

// Record only the command arguments that each scenario needs, at the IPC boundary.
type Invocation = Record<string, unknown>;
type CommandArgs = {
  queue_delete_preview: { request: { task_ids: string[] } };
  account_login_qr_start: { requestId: string };
  parse_load_more: { request: { operation_id: string; snapshot: NormalizedSourceTree } };
};
type Runtime = {
  __TAURI_INTERNALS__: { invoke: (name: string, args: Invocation) => Promise<unknown> };
  observedCalls: Record<string, Invocation[]>;
};

export async function observeCommands<const Name extends string>(page: Page, names: Name[]) {
  await page.evaluate((names) => {
    const target = window as unknown as Runtime;
    const api = target.__TAURI_INTERNALS__;
    const invoke = api.invoke;
    target.observedCalls = Object.fromEntries(names.map((name) => [name, []]));
    api.invoke = (name, args) => {
      if (Object.hasOwn(target.observedCalls, name)) target.observedCalls[name].push(structuredClone(args));
      return invoke(name, args);
    };
  }, names);
  return <K extends Name>(name: K) =>
    page.evaluate((name) => (window as unknown as Runtime).observedCalls[name], name) as Promise<
      Array<K extends keyof CommandArgs ? CommandArgs[K] : Invocation>
    >;
}
