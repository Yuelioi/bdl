import { expect, test } from '@playwright/test';
import type { DownloadPreset } from '../../src/shared/api/dto';
import { installTauriMock, confirmDownload, selectSettingsSection } from './fixtures';

test('a partial favorite batch offers individual and remaining retries without resubmitting its successes', async ({ page }) => {
  await installTauriMock(page, 'dark');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      retries: unknown[];
    };
    target.retries = [];
    const invoke = target.__TAURI_INTERNALS__.invoke;
    const failures = ['甲', '乙'].map((name, index) => ({
      part_id: `part:${index}`, title: `不可见的视频${name}`,
      error: {
        problem: { code: 'bdl.parse.video_unavailable', traceId: String(index).repeat(32) },
        code: 'bdl.parse.video_unavailable', message: '操作失败',
        detail: `[stage=parse_resolve] item=${index + 2}/6 code=62002; SESSDATA=fixture-secret`,
      },
    }));
    const job = {
      id: 'batch', title: '示例收藏夹', origin: 'library', input: 'fixture', source_id: 'fixture',
      status: 'completed', created: 3, skipped_existing: 1, processed: 6, total: 6, duplicates: [],
      created_at: new Date().toISOString(), failures, can_retry: true, error: null,
    };
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'preparation_list') return [structuredClone(job)];
      if (command === 'preparation_retry') {
        target.retries.push(args);
        const acknowledgement = { ...job, status: 'queued', can_retry: false };
        const pending = job.failures.filter(failure => args?.partId && args.partId !== failure.part_id);
        job.created += job.failures.length - pending.length;
        job.failures = pending;
        return acknowledgement;
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  const status = page.getByRole('region', { name: '下载任务准备' });
  await expect(status).toContainText('已入队 3 个任务');
  await expect(status).toContainText('2 项不可见');
  const details = status.getByRole('button', { name: '查看详情' });
  await details.click();
  const dialog = page.getByRole('dialog', { name: '添加下载任务' });
  await dialog.getByRole('combobox', { name: '查看失败项' }).click();
  await page.getByRole('option', { name: /不可见的视频乙/ }).click();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('pre')).toContainText('item=3/6');
  await expect(dialog.locator('pre')).not.toContainText('fixture-secret');
  await dialog.getByRole('button', { name: '重试此项' }).click();
  await expect(status).toContainText('已入队 4 个任务');
  await expect(status).toContainText('1 项不可见');
  await details.click();
  await expect(dialog).toContainText('不可见的视频甲');
  await dialog.getByRole('button', { name: '重试失败项' }).click();
  await expect(status).toBeHidden();
  expect(await page.evaluate(() => (window as unknown as { retries: unknown[] }).retries)).toEqual([
    { jobId: 'batch', partId: 'part:1' }, { jobId: 'batch' },
  ]);
  await expect(page.getByRole('status').filter({ hasText: '已加入队列 1 项' })).toBeVisible();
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

test('a long list of duplicate tasks stays readable before confirming a batch', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      confirmed?: Record<string, unknown>;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    const duplicates = Array.from({ length: 70 }, (_, index) => ({
      title: `重复视频 ${index + 1}`,
      proposed_task_id: `task-${index}`,
    }));
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'preparation_list') {
        return target.confirmed ? [] : [{
          id: 'batch', title: '收藏夹', status: 'awaiting_confirmation', duplicates,
          processed: duplicates.length, total: duplicates.length, created: 0, skipped_existing: 0,
        }];
      }
      if (command === 'preparation_confirm') {
        target.confirmed = args;
        return;
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  const region = page.getByRole('region', { name: '下载任务准备' });
  await region.getByRole('button', { name: '查看详情' }).click();
  const dialog = page.getByRole('dialog', { name: '添加下载任务' });
  const items = dialog.getByRole('list', { name: '重复任务' });
  await expect(items.getByText('重复视频 1', { exact: true })).toBeVisible();
  const last = items.getByText('重复视频 70', { exact: true });
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeVisible();
  await dialog.getByRole('button', { name: '跳过重复项' }).click();
  await expect(dialog).toBeHidden();
  await expect(region).toBeHidden();
  expect(await page.evaluate(() => (window as unknown as { confirmed: unknown }).confirmed)).toMatchObject({
    jobId: 'batch', policy: 'skip',
  });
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
  await expect(dialog.getByRole('combobox', { name: '视频画质' })).toContainText('最佳可用');
  await expect(dialog.getByRole('combobox', { name: '视频编码' })).toContainText('HEVC');
  await expect(dialog.getByRole('combobox', { name: '音频编码' })).toContainText('FLAC');
  await dialog.getByRole('button', { name: '开始下载' }).click();
  const result = await page.evaluate(() => {
    const target = window as unknown as {
      __BDL_MEDIA_REQUEST__: { download_workflow: DownloadPreset["workflow"] };
      __BDL_MEDIA_SETTINGS__: { download_presets: { id: string; workflow: { media_preferences: unknown } }[] };
    };
    return {
      request: target.__BDL_MEDIA_REQUEST__,
      preferences: (JSON.parse(localStorage.getItem('fixture-media-priorities')!) as { media_preferences: unknown })
        .media_preferences,
    };
  });
  expect(result.request.download_workflow.media_preferences).toEqual(result.preferences);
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
      __BDL_HDR_REQUEST__: { download_workflow: DownloadPreset["workflow"]; quality?: string };
      __BDL_TEST_INVOKES__: string[];
    };
    return {
      request: target.__BDL_HDR_REQUEST__,
      creates: target.__BDL_TEST_INVOKES__.filter((name) => name === 'environment_create_download_directory').length,
    };
  });
  expect(result.request.download_workflow).toMatchObject({ quality: '125', media_preferences: { audio: ['30280'] } });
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
  await dialog.getByRole('button', { name: /^保存与命名/ }).click();
  const initialFilename = await dialog.getByText('文件名预览：').innerText();
  await dialog.getByRole('combobox', { name: '命名预设', exact: true }).click();
  await page.getByRole('option', { name: '我的收藏', exact: true }).click();
  await dialog.getByRole('combobox', { name: /重名处理/ }).click();
  await page.getByRole('option', { name: '扩展文件名', exact: true }).click();
  await dialog.getByRole('button', { name: '取消', exact: true }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await dialog.getByRole('button', { name: /^保存与命名/ }).click();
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
  await dialog.getByRole('button', { name: /^保存与命名/ }).click();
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
  expect(result.request).toMatchObject({ download_workflow: {
    container: 'mp4', cover: { enabled: false, embed: false }, subtitles: { enabled: false, embed: false },
    video: { enabled: true, retain_original: false }, audio: { enabled: true, retain_original: false },
  } });
  expect(result.request.download_preset_id).toBeUndefined();
  expect(result.request.embed_subtitles).toBeUndefined();
  expect(result.saves).toBe(0);
});
