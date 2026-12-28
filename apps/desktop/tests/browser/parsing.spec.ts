import { expect, test } from '@playwright/test';
import {
  installTauriMock,
  holdNextParsePage,
  confirmDownload,
  downloadAll,
  selectSettingsSection,
  observeCommands,
} from './fixtures';

test('parse source can be submitted with Ctrl+Enter', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');

  const input = page.getByLabel('Bilibili 链接或 BV / AV');
  await input.fill('BV1xx411c7mD');
  await page.evaluate(() => {
    const runtime = (
      window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> } }
    ).__TAURI_INTERNALS__;
    const invoke = runtime.invoke;
    let first = true;
    let cancel: (() => void) | undefined;
    runtime.invoke = async (cmd, args) => {
      if (cmd === 'parse_create_source' && first) {
        first = false;
        return new Promise((_resolve, reject) => {
          cancel = () => reject({ code: 'parse_cancelled', message: '解析已停止' });
        });
      }
      if (cmd === 'parse_cancel') {
        cancel?.();
        return;
      }
      return invoke(cmd, args);
    };
  });
  const calls = await observeCommands(page, ['parse_create_source', 'parse_cancel']);
  await input.press('Control+Enter');
  await page.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(input).toHaveValue('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析', exact: true }).click();
  await expect
    .poll(() => calls('parse_create_source'))
    .toMatchObject([{ request: { input: 'BV1xx411c7mD' } }, { request: { input: 'BV1xx411c7mD' } }]);
  expect(await calls('parse_cancel')).toMatchObject([{ reason: 'stop_requested' }]);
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

test('desktop parse separates the input from results and keeps the draft and selection when going back', async ({
  page,
}) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  const input = page.getByLabel('Bilibili 链接或 BV / AV');
  const collectionUrl = 'https://space.bilibili.com/179632001/lists/8805852';
  await input.fill(collectionUrl);
  await page.getByRole('button', { name: '开始解析' }).click();

  await expect(input).toHaveCount(0);
  await expect(page.getByRole('button', { name: '清除结果' })).toBeVisible();
  await expect(page.getByRole('button', { name: '刷新当前来源' })).toBeEnabled();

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
  await page.addInitScript(() =>
    Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
  );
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
  const calls = await observeCommands(page, ['parse_load_more', 'parse_cancel']);
  await page.getByRole('button', { name: '开始解析' }).click();
  expect(await calls('parse_load_more')).toHaveLength(0);
  await toolbar.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect.poll(() => calls('parse_load_more')).toHaveLength(1);
  await toolbar.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(toolbar.getByRole('button', { name: '继续解析', exact: true })).toBeVisible({ timeout: 1000 });
  const [held] = await calls('parse_load_more');
  expect(held.request.snapshot.source.loaded_count).toBe(9);
  expect(await calls('parse_cancel')).toContainEqual({ sourceId: held.request.operation_id, reason: 'stop_requested' });
  expect(await calls('parse_load_more')).toHaveLength(1);
});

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
  const calls = await observeCommands(page, ['parse_load_more', 'parse_cancel']);
  const cursors = async () => (await calls('parse_load_more')).map((a) => a.request.snapshot.source.loaded_count);
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  const through = (last: number) => Array.from({ length: (last - 9) / 20 + 1 }, (_, i) => 9 + 20 * i);
  await expect.poll(cursors).toEqual(through(149));
  await toolbar.getByRole('button', { name: '停止解析', exact: true }).click();
  const resume = toolbar.getByRole('button', { name: '继续解析', exact: true });
  await expect(resume).toBeEnabled();
  const held = (await calls('parse_load_more')).at(-1)!.request;
  expect(held.operation_id).toBeTruthy();
  expect(await calls('parse_cancel')).toContainEqual({ sourceId: held.operation_id, reason: 'stop_requested' });
  expect(await cursors()).toEqual(through(149));
  await resume.click();
  await expect.poll(cursors).toEqual([...through(149), ...through(389).slice(7)]);
  await expect(toolbar.getByRole('button', { name: '停止解析', exact: true })).toBeHidden();
});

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
            const failures = ids
              .filter((id) => id === target.__FAILED_PART__ && !target.__RETRY_ALLOWED__)
              .map((part_id) => ({
                part_id,
                title: '旅行记录',
                error: {
                  code: 'core_error',
                  message: 'planning error: `长标题' + '测试'.repeat(70) + '` 缺少视频流，请重新解析后再试。',
                },
              }));
            const accepted = ids.filter((id) => !failures.some((failure) => failure.part_id === id));
            const result = (await invoke(command, { ...args, request: { part_ids: accepted } })) as Record<
              string,
              unknown
            >;
            return { ...result, processed_part_ids: ids, failures };
          }
          return invoke(command, args);
        };
      });
      await page.goto('/');
      await holdNextParsePage(page, 29);
      const loads = await observeCommands(page, ['parse_load_more']);
      await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
      await page.getByRole('button', { name: '开始解析' }).click();
      await page.getByRole('button', { name: '继续解析', exact: true }).click();
      await expect
        .poll(async () => (await loads('parse_load_more')).map((a) => a.request.snapshot.source.loaded_count))
        .toEqual([9, 29]);
      await page.getByRole('button', { name: '停止解析', exact: true }).click();
      await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
      await downloadAll(page);
      await expect(page.getByRole('dialog', { name: '下载设置' })).toHaveCount(0);
      const status = page.getByRole('region', { name: '后台添加下载' });
      await expect(status.getByText(/1 项失败/)).toBeVisible({ timeout: 15000 });
      const before = await page.evaluate(
        () => (window as unknown as { __TASK_ATTEMPTS__: string[] }).__TASK_ATTEMPTS__.length,
      );
      expect(before).toBeGreaterThan(1);
      await status.getByRole('button', { name: '查看详情' }).focus();
      await page.keyboard.press('Enter');
      const failures = page.getByRole('dialog', { name: '添加下载任务' });
      await expect(failures.getByText(/缺少视频流/).first()).toBeVisible();
      for (const width of [1280, 375, 568]) {
        await page.setViewportSize({ width, height: width === 568 ? 356 : 844 });
      }
      await page.evaluate(() => {
        (window as unknown as { __RETRY_ALLOWED__: boolean }).__RETRY_ALLOWED__ = true;
      });
      await failures.getByRole('button', { name: '重试失败项' }).focus();
      await page.keyboard.press('Enter');
      await expect(failures).toBeHidden();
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
  const loads = await observeCommands(page, ['parse_load_more']);
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect
    .poll(async () => (await loads('parse_load_more')).map((a) => a.request.snapshot.source.loaded_count))
    .toEqual([9, 29]);
  await page.getByRole('button', { name: '停止解析', exact: true }).click();
  await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeVisible();
  const beforeDownload = await page.evaluate(
    () => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.length,
  );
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

test('batch select-all toggles every result and restores the selection', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '多行输入', exact: true }).click();
  await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD\nBV1xx411c7mE');
  await page.getByRole('button', { name: '开始解析' }).click();

  const all = page.getByRole('checkbox', { name: '全选全部', exact: true });
  await expect(all).toBeChecked();
  const items = page.getByRole('checkbox', { name: /^选择 / });
  await expect(items).toHaveCount(2);
  await all.click();
  await expect(all).not.toBeChecked();
  await expect(items.first()).not.toBeChecked();
  await expect(items.last()).not.toBeChecked();
  await all.click();
  await expect(items.first()).toBeChecked();
  await expect(items.last()).toBeChecked();
  await expect(page.getByRole('button', { name: '下载所选 (2)' })).toBeEnabled();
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
  await expect(dialog.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.getByText(/bilibili_request_rejected/)).toBeVisible();

  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await page.getByRole('region', { name: '下载任务准备' }).getByRole('button', { name: '查看详情' }).click();
  await expect(dialog.getByRole('button', { name: '关闭记录' })).toBeEnabled();
  await dialog.getByRole('button', { name: '关闭记录', exact: true }).click();
  await expect(dialog.getByRole('button', { name: '关闭记录' })).toHaveCount(0);
  await expect(page.getByRole('region', { name: '下载任务准备' })).toHaveCount(0);
});

test('a blocked download and a previous preparation share details without discarding a settings draft', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
      copiedDiagnostic: string;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    const error = {
      problem: { code: 'bdl.parse.video_unavailable', traceId: 'a'.repeat(32) },
      code: 'bdl.parse.video_unavailable',
      message: '操作失败',
      detail: 'video view returned code=62002; SESSDATA=fixture-cookie',
    };
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: async (text: string) => { target.copiedDiagnostic = text; } },
    });
    const previous = {
      id: 'previous', title: '收藏记录', origin: 'library', input: 'favorite:previous', source_id: 'favorite:previous',
      status: 'failed', created: 0, skipped_existing: 0, processed: 1, total: 3, duplicates: [],
      created_at: new Date().toISOString(), error,
    };
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'preparation_list') return [previous];
      if (command === 'selection_enqueue_batch')
        return {
          created: [], skipped: 0, processed_part_ids: [], failures: [],
          blocked: {
            problem: { code: 'bdl.parse.upstream_failed', traceId: 'b'.repeat(32) },
            code: 'bilibili_api_error', message: '操作失败', detail: 'upstream failure; SESSDATA=fixture-cookie',
          },
        };
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await downloadAll(page);
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '高级');
  await page.getByText('FFmpeg', { exact: true }).click();
  const draft = page.getByRole('textbox', { name: 'FFmpeg 路径', exact: true });
  await draft.fill('E:/fixture/ffmpeg.exe');
  const status = page.getByRole('region', { name: '后台添加下载' });
  await expect(status).not.toContainText('[object Object]');
  await expect(page.getByRole('region', { name: '下载任务准备' })).toHaveCount(0);
  await status.getByRole('button', { name: '查看详情' }).click();
  const dialog = page.getByRole('dialog', { name: '添加下载任务' });
  await expect(dialog.getByRole('button', { name: '继续添加' })).toBeEnabled();
  await expect(dialog).not.toContainText('[object Object]');
  await expect(dialog).toContainText('分页视频 1');
  await expect(dialog.getByText(/哔哩哔哩接口请求失败/).first()).toBeVisible();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('pre')).toContainText('bdl.parse.upstream_failed');
  await dialog.getByRole('button', { name: '复制诊断信息' }).click();
  const copied = () => page.evaluate(() => (window as unknown as { copiedDiagnostic: string }).copiedDiagnostic);
  await expect.poll(copied).toContain('upstream failure');
  expect(await copied()).not.toContain('fixture-cookie');
  await dialog.getByRole('combobox', { name: '选择准备批次' }).click();
  await page.getByRole('option', { name: /收藏记录/ }).click();
  await expect(dialog.getByRole('article', { name: '收藏记录' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: '继续添加' })).toHaveCount(0);
  await expect(dialog.getByText(/稿件不可见/).first()).toBeVisible();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('pre')).toContainText('bdl.parse.video_unavailable');
  await dialog.getByRole('button', { name: '复制诊断信息' }).click();
  await expect.poll(copied).toContain('video view returned code=62002');
  expect(await copied()).not.toContain('fixture-cookie');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(draft).toHaveValue('E:/fixture/ffmpeg.exe');
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeEnabled();
});
