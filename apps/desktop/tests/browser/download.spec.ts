import { expect, test } from '@playwright/test';
import type { DownloadPreset } from '../../src/shared/api/dto';
import { installTauriMock, confirmDownload, selectSettingsSection, selectVideos, observeCommands } from './fixtures';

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
        submitted = (await invoke(command, args)) as Record<string, unknown>;
        return { ...submitted, status: 'queued' };
      }
      if (command === 'preparation_set_paused' && submitted && args && args.jobId === submitted.id) {
        target.__PREPARATION_PHASE__ = args.paused ? 'paused' : 'preparing';
        return null;
      }
      if (command === 'preparation_list' && submitted) {
        target.__PREPARATION_PHASES_SEEN__.push(target.__PREPARATION_PHASE__);
        return [
          {
            ...submitted,
            status: target.__PREPARATION_PHASE__,
            processed: target.__PREPARED_COUNT__,
            created: target.__PREPARATION_PHASE__ === 'completed' ? 1 : 0,
          },
        ];
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await expect(page.getByRole('dialog', { name: '下载设置' })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__BDL_TEST_INVOKES__.includes('selection_create_tasks'))).toBe(
    false,
  );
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
  await expect
    .poll(() =>
      page.evaluate(() => (window as unknown as { __PREPARATION_PHASES_SEEN__: string[] }).__PREPARATION_PHASES_SEEN__),
    )
    .toContain('preparing');
  const status = page.getByRole('region', { name: '下载任务准备' });
  const progress = status.getByRole('progressbar');
  await expect(progress).toHaveJSProperty('value', 0);
  await page.evaluate(() => {
    (window as unknown as { __PREPARED_COUNT__: number }).__PREPARED_COUNT__ = 1;
  });
  await expect(progress).toHaveJSProperty('value', 1);
  await page.getByRole('button', { name: '传输 队列与恢复' }).click();
  await expect(page.getByRole('region', { name: '传输', exact: true })).toBeVisible();
  await status.getByRole('button', { name: '暂停添加' }).click();
  const phase = () =>
    page.evaluate(() => (window as unknown as { __PREPARATION_PHASE__: string }).__PREPARATION_PHASE__);
  await expect.poll(phase).toBe('paused');
  await expect(progress).toBeVisible();
  await status.getByRole('button', { name: '继续添加' }).click();
  await expect.poll(phase).toBe('preparing');
  await expect(status.getByRole('button', { name: '暂停添加' })).toBeEnabled();
  await expect(status.getByRole('button', { name: '停止添加' })).toBeEnabled();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  const queueReadsBeforeCompletion = await page.evaluate(
    () =>
      (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
        (command) => command === 'queue_list',
      ).length,
  );
  await page.evaluate(() => {
    (window as unknown as { __PREPARATION_PHASE__: string }).__PREPARATION_PHASE__ = 'completed';
  });
  await expect
    .poll(() =>
      page.evaluate(() => (window as unknown as { __PREPARATION_PHASES_SEEN__: string[] }).__PREPARATION_PHASES_SEEN__),
    )
    .toContain('completed');
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
            (command) => command === 'queue_list',
          ).length,
      ),
    )
    .toBeGreaterThan(queueReadsBeforeCompletion);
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
      if (command === 'settings_get' && localStorage.getItem('fixture-media-priorities'))
        return JSON.parse(localStorage.getItem('fixture-media-priorities')!);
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
  await page.getByRole('button', { name: '画质优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 3 条视频偏好', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频偏好', exact: true }).click();
  await page.getByRole('button', { name: '视频编码优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频编码', exact: true }).click();
  await page.getByRole('combobox', { name: '视频编码', exact: true }).click();
  await page.getByRole('option', { name: 'AVC / H.264', exact: true }).click();
  await page.getByRole('combobox', { name: '视频编码', exact: true }).click();
  await page.getByRole('option', { name: 'HEVC / H.265', exact: true }).click();
  await page.getByRole('button', { name: '下移第 1 条视频编码', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频编码', exact: true }).click();
  await page.getByRole('button', { name: '音频编码优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条音频编码', exact: true }).click();
  await page.getByRole('button', { name: '下移第 1 条视频偏好', exact: true }).click();
  await page.getByRole('button', { name: '上移第 2 条视频偏好', exact: true }).click();
  await page.getByRole('combobox', { name: '视频画质', exact: true }).click();
  await expect(page.getByRole('option', { name: /SDR/ })).toHaveCount(0);
  await expect(page.getByRole('option', { name: 'HDR', exact: true })).toBeVisible();
  await expect(page.getByRole('option', { name: '杜比视界', exact: true })).toBeVisible();
  await page.getByRole('option', { name: '4K', exact: true }).click();
  await expect(page.getByRole('combobox', { name: '指定档位不可用时', exact: true })).toBeEnabled();
  await page.getByRole('combobox', { name: '视频画质', exact: true }).click();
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
  await expect(
    page.getByRole('list', { name: '视频编码优先级', exact: true }).getByRole('listitem').first(),
  ).toContainText('HEVC');
  await expect(
    page.getByRole('list', { name: '音频编码优先级', exact: true }).getByRole('listitem').nth(1),
  ).toContainText('AAC');
  await page.setViewportSize({ width: 800, height: 900 });
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toContainText('最佳可用');
  await expect(dialog.getByRole('combobox', { name: '视频编码', exact: true })).toContainText('HEVC / H.265');
  await expect(dialog.getByRole('combobox', { name: '音频质量', exact: true })).toContainText('最佳可用');
  await expect(dialog.getByRole('combobox', { name: '音频编码', exact: true })).toContainText('FLAC');
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_MEDIA_REQUEST__: {
        download_preset_id: string;
        quality?: string;
        audio_quality?: string;
        missing_quality_policy?: string;
        media_preferences?: unknown;
      };
      __BDL_MEDIA_SETTINGS__: { download_presets: { id: string; workflow: { media_preferences: unknown } }[] };
    };
    return {
      request: target.__BDL_MEDIA_REQUEST__,
      preferences: (JSON.parse(localStorage.getItem('fixture-media-priorities')!) as { media_preferences: unknown })
        .media_preferences,
    };
  });
  expect(result.request).toMatchObject({
    download_preset_id: 'video',
    quality: 'best',
    audio_quality: 'best',
    missing_quality_policy: 'lower',
    media_preferences: result.preferences,
  });
  expect(result.preferences).toEqual({
    video: ['125', '127', '126', '120', '116', '112', '80', '74', '64', '32', '16'].map((quality) => ({
      quality,
      codec: 'auto',
    })),
    audio: ['30251', '30280', '30250', '30255', '30232', '30216'],
    video_codecs: ['hevc', 'avc', 'av1'],
    audio_codecs: ['flac', 'aac', 'eac3'],
  });
  await page.evaluate(() => {
    const saved = JSON.parse(localStorage.getItem('fixture-media-priorities')!);
    saved.media_preferences.video = [
      { quality: '80', codec: 'avc' },
      { quality: '120', codec: 'hevc' },
    ];
    localStorage.setItem('fixture-media-priorities', JSON.stringify(saved));
  });
  await page.reload();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '画质优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '撤销', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: '解析 添加与选择' }).click();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '下载');
  await page.getByRole('button', { name: '画质优先顺序', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  const completed = await page.evaluate(
    () => JSON.parse(localStorage.getItem('fixture-media-priorities')!).media_preferences.video,
  );
  expect(completed).toEqual([
    { quality: '80', codec: 'avc' },
    { quality: '120', codec: 'hevc' },
    ...['127', '126', '125', '116', '112', '74', '64', '32', '16'].map((quality) => ({ quality, codec: 'auto' })),
  ]);
});

test('missing directory allows parsing and explicit HDR task creation', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      __BDL_HDR_REQUEST__?: unknown;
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
          quality: '125',
          media_preferences: { video: [], audio: ['30280'] },
        };
      }
      if (command === 'selection_submit_tasks') target.__BDL_HDR_REQUEST__ = args?.request;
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
      __BDL_HDR_REQUEST__: { download_preset_id: string; quality?: string; missing_quality_policy?: string };
      __BDL_TEST_INVOKES__: string[];
    };
    return {
      request: target.__BDL_HDR_REQUEST__,
      creates: target.__BDL_TEST_INVOKES__.filter((name) => name === 'environment_create_download_directory').length,
    };
  });
  expect(result.request.download_preset_id).toBe('video');
  expect(result.request.quality).toBe('125');
  expect(result.request.missing_quality_policy).toBe('lower');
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
  expect(result.saves).toBe(1);
});

test('download dialog toggles global media preferences, locks controls, and syncs two-way with presets', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    let injected = false;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await invoke(command, args);
      if (command === 'settings_get' && !injected) {
        injected = true;
        const snapshot = result as { download_presets: DownloadPreset[] };
        const base = structuredClone(snapshot.download_presets[0]!.workflow);
        const audioOnly = structuredClone(base);
        audioOnly.video.enabled = false;
        audioOnly.merge_media = false;
        audioOnly.audio.save = true;
        audioOnly.audio.format = 'mp3';
        const subsOnly = structuredClone(base);
        subsOnly.video.enabled = false;
        subsOnly.audio.enabled = false;
        subsOnly.merge_media = false;
        subsOnly.subtitles.enabled = true;
        return {
          ...snapshot,
          download_presets: [
            ...snapshot.download_presets,
            { id: 'audio_only', name: '仅音频测试', workflow: audioOnly },
            { id: 'subs_only', name: '仅字幕测试', workflow: subsOnly },
          ],
          missing_quality_policy: 'skip',
          media_preferences: {
            video: [],
            audio: [],
            video_codecs: ['avc', 'hevc', 'av1'],
            audio_codecs: [],
          },
        };
      }
      return result;
    };
  });

  await page.goto('/');
  const calls = await observeCommands(page, ['selection_estimate_size', 'selection_submit_tasks', 'settings_update']);

  // Single video download: switch defaults to ON, controls are disabled, Option A preserves global 'skip'
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  const globalSwitch = dialog.getByRole('switch', { name: '使用全局影音偏好设置', exact: true });
  await expect(globalSwitch).toBeChecked();
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('combobox', { name: '视频编码', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('combobox', { name: '音频质量', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('combobox', { name: '音频编码', exact: true })).toBeDisabled();
  await expect(dialog.getByRole('combobox', { name: '指定档位不可用时', exact: true })).toHaveCount(0);
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toContainText('最佳可用');
  await expect(dialog.getByRole('combobox', { name: '视频编码', exact: true })).toContainText('AVC / H.264');
  await expect(dialog.getByRole('combobox', { name: '音频质量', exact: true })).toContainText('最佳可用');
  await expect(dialog.getByRole('combobox', { name: '音频编码', exact: true })).toContainText('自动');
  await expect(dialog.getByText('所选档位不可用时将自动切换至其他可用档位。')).toHaveCount(0);

  await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect((await calls('selection_submit_tasks')).at(-1)?.request).toMatchObject({
    download_preset_id: 'video',
    missing_quality_policy: 'skip',
  });
  expect(await calls('settings_update')).toHaveLength(0);

  // Cancel discards unconfirmed switch/custom edits
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await globalSwitch.click();
  await expect(globalSwitch).not.toBeChecked();
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toBeEnabled();
  await dialog.getByRole('combobox', { name: '视频画质', exact: true }).click();
  await page.getByRole('option', { name: '4K', exact: true }).click();
  await dialog.getByRole('button', { name: '取消', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await calls('settings_update')).toHaveLength(0);

  // Reopen: still global ON; switch to mkv, disable global, pick custom 4K/HEVC/Hi-Res/FLAC, confirm syncs to preset
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await expect(globalSwitch).toBeChecked();

  await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
  await page.getByRole('option', { name: '仅音频测试', exact: true }).click();
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toHaveCount(0);
  await expect(globalSwitch).toBeChecked();
  await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
  await page.getByRole('option', { name: '仅字幕测试', exact: true }).click();
  await expect(globalSwitch).toHaveCount(0);
  await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
  await page.getByRole('option', { name: '封装 MKV（视频+字幕）', exact: true }).click();
  await expect(globalSwitch).toBeChecked();

  await globalSwitch.click();
  await expect(globalSwitch).not.toBeChecked();
  await dialog.getByRole('combobox', { name: '视频画质', exact: true }).click();
  await page.getByRole('option', { name: '4K', exact: true }).click();
  await dialog.getByRole('combobox', { name: '视频编码', exact: true }).click();
  await page.getByRole('option', { name: 'HEVC / H.265', exact: true }).click();
  await dialog.getByRole('combobox', { name: '音频质量', exact: true }).click();
  await page.getByRole('option', { name: 'Hi-Res 无损', exact: true }).click();
  await dialog.getByRole('combobox', { name: '音频编码', exact: true }).click();
  await page.getByRole('option', { name: 'FLAC', exact: true }).click();
  const missingPolicy = dialog.getByRole('combobox', { name: '指定档位不可用时', exact: true });
  await expect(missingPolicy).toContainText('允许自动换档');
  await expect(dialog.getByText('所选档位不可用时将自动切换至其他可用档位。')).toBeVisible();
  await missingPolicy.click();
  await page.getByRole('option', { name: '不换档', exact: true }).click();
  await expect(dialog.getByText('所选档位不可用时不创建任务。')).toBeVisible();
  await missingPolicy.click();
  await page.getByRole('option', { name: '允许自动换档', exact: true }).click();
  await expect(dialog.getByText('所选档位不可用时将自动切换至其他可用档位。')).toBeVisible();

  await expect
    .poll(async () => (await calls('selection_estimate_size')).at(-1)?.request)
    .toMatchObject({
      download_preset_id: 'mkv',
      quality: '120',
      audio_quality: '30251',
      missing_quality_policy: 'lower',
      media_preferences: {
        video: [],
        audio: [],
        video_codecs: ['hevc', 'avc', 'av1'],
        audio_codecs: ['flac', 'aac', 'eac3'],
      },
    });

  await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
  await expect(dialog).toBeHidden();

  expect((await calls('selection_submit_tasks')).at(-1)?.request).toMatchObject({
    download_preset_id: 'mkv',
    quality: '120',
    audio_quality: '30251',
    codec: 'auto',
    missing_quality_policy: 'lower',
    media_preferences: {
      video: [],
      audio: [],
      video_codecs: ['hevc', 'avc', 'av1'],
      audio_codecs: ['flac', 'aac', 'eac3'],
    },
  });
  const update = (await calls('settings_update')).at(-1) as {
    settings: { selected_download_preset: string; download_presets: DownloadPreset[] };
  };
  expect(update.settings.selected_download_preset).toBe('mkv');
  expect(update.settings.download_presets.find((p) => p.id === 'mkv')?.workflow).toMatchObject({
    use_global_media_preferences: false,
    quality: '120',
    audio_quality: '30251',
    codec: 'auto',
    missing_quality_policy: 'lower',
    media_preferences: {
      video: [],
      audio: [],
      video_codecs: ['hevc', 'avc', 'av1'],
      audio_codecs: ['flac', 'aac', 'eac3'],
    },
  });

  // Multi-select collection download: mkv preset synced with custom switch OFF and 4K/HEVC/Hi-Res/FLAC
  await page.getByRole('button', { name: '清除结果', exact: true }).click();
  await page.getByLabel('链接或 BV / AV').fill('https://space.bilibili.com/179632001/lists/8805852?type=season');
  await page.getByRole('button', { name: '开始解析' }).click();
  await selectVideos(page, '全部选择');
  await page.getByRole('button', { name: '下载所选 (5)', exact: true }).click();
  await expect(dialog.getByRole('combobox', { name: /^下载预设/ })).toContainText('封装 MKV（视频+字幕）');
  await expect(globalSwitch).not.toBeChecked();
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toBeEnabled();
  await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toContainText('4K');
  await expect(dialog.getByRole('combobox', { name: '视频编码', exact: true })).toContainText('HEVC / H.265');
  await expect(dialog.getByRole('combobox', { name: '音频质量', exact: true })).toContainText('Hi-Res 无损');
  await expect(dialog.getByRole('combobox', { name: '音频编码', exact: true })).toContainText('FLAC');
  await expect(dialog.getByRole('combobox', { name: '指定档位不可用时', exact: true })).toContainText('允许自动换档');

  await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
  await expect(dialog).toBeHidden();
  expect((await calls('selection_submit_tasks')).at(-1)?.request).toMatchObject({
    download_preset_id: 'mkv',
    quality: '120',
    audio_quality: '30251',
    missing_quality_policy: 'lower',
  });
  expect(await calls('settings_update')).toHaveLength(1);
});
