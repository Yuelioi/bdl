import { expect, test } from '@playwright/test';
import type { NormalizedSourceTree } from '../../src/shared/api/dto';
import { selectVideos, installTauriMock, confirmDownload, observeCommands } from './fixtures';

test('opening a folder loads its first page once and supports return navigation', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();

  const enterFolder = page.getByRole('button', { name: '进入 Web' });

  await enterFolder.click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
  const calls = await page.evaluate(
    () => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__,
  );
  expect(calls.filter((command) => command === 'parse_create_source')).toHaveLength(1);
  expect(calls).not.toContain('parse_load_more');
  await page.getByRole('button', { name: '返回收藏', exact: true }).click();
  await expect(enterFolder).toBeVisible();
  await enterFolder.click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await expect(enterFolder).toBeVisible();
});

test('collected favorite folders open through the collection resolver with matching totals', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();

  const enterFolder = page.getByRole('button', { name: '进入 双赢之路' });
  await expect(enterFolder).toBeVisible();
  await enterFolder.click();

  await expect(page.getByRole('checkbox', { name: /^选择 合集视频/ })).toHaveCount(5);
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

  const firstCard = page
    .getByRole('listitem')
    .filter({ has: page.getByRole('checkbox', { name: '选择 合集视频 1', exact: true }) });
  await expect(firstCard.getByText('合集作者', { exact: true })).toBeVisible();
});

test('leaving a library folder does not leak its parse session into the parse workspace', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();
  await expect(page.getByRole('checkbox', { name: /^选择 合集视频/ })).toHaveCount(5);

  await page.getByRole('button', { name: '解析 添加与选择' }).click();

  const input = page.getByLabel('Bilibili 链接或 BV / AV');
  await expect(input).toHaveValue('');
  const calls = await observeCommands(page, ['parse_create_source']);
  await input.fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect.poll(() => calls('parse_create_source')).toMatchObject([{ request: { input: 'BV1xx411c7mD' } }]);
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
  await expect(page.getByRole('checkbox', { name: /^选择 合集视频/ })).toHaveCount(5);
  await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => (window as any).__BDL_TEST_INVOKES__)).not.toContain('parse_load_more');

  await expect(page.getByRole('navigation', { name: '集合内容分页', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^下载所选/ })).toBeDisabled();
  await page.getByRole('button', { name: '全部下载', exact: true }).click();
  await confirmDownload(page);
  await expect(page.getByRole('status').filter({ hasText: /已加入队列 [1-9]/ })).toBeVisible();
  await expect(page.getByRole('region', { name: '后台添加下载' })).toBeHidden();
  expect(
    await page.evaluate(
      () => (window as unknown as { __LIBRARY_ENQUEUE_ORDER__: string[][] }).__LIBRARY_ENQUEUE_ORDER__,
    ),
  ).toEqual([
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
  await expect(page.getByRole('button', { name: '下载所选 (5)' })).toBeEnabled();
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

  const pending = page.getByLabel('正在加载合集内容');
  await expect(pending).toBeVisible({ timeout: 250 });
  await expect(pending).toBeHidden();
  await expect(page.getByRole('list', { name: '集合内容' }).getByRole('listitem')).toHaveCount(5);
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
  await expect(page.getByRole('heading', { name: '测试视频' }).getByRole('link')).toHaveAttribute(
    'href',
    /bilibili\.com\/video\/BV1xx411c7mD/,
  );
});

test('library video rows preserve selection across detail navigation and support select-all', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');
  await page.getByRole('button', { name: '收藏 视频与合集' }).click();
  await page.getByRole('tab', { name: /订阅合集/ }).click();
  await page.getByRole('button', { name: '进入 双赢之路' }).click();

  const firstCard = page
    .getByRole('listitem')
    .filter({ has: page.getByRole('checkbox', { name: '选择 合集视频 1', exact: true }) });
  await expect(firstCard.getByRole('checkbox', { name: '选择 合集视频 1' })).not.toBeChecked();

  await firstCard.getByRole('checkbox').click();
  await firstCard.getByRole('button', { name: '进入 合集视频 1' }).click();
  await page.getByRole('button', { name: '返回合集' }).click();
  await expect(firstCard.getByRole('checkbox', { name: '选择 合集视频 1' })).toBeChecked();

  await firstCard.getByRole('checkbox').click();
  await expect(firstCard.getByRole('checkbox')).not.toBeChecked();
  await firstCard.getByRole('checkbox').click();
  await expect(firstCard.getByRole('checkbox')).toBeChecked();
  await firstCard.getByRole('checkbox').click();
  await selectVideos(page, '全部选择');
  await expect(page.getByRole('button', { name: '下载所选 (5)' })).toBeEnabled();
  await expect(page.getByRole('checkbox', { name: /^选择 合集视频/, checked: true })).toHaveCount(5);
});

for (const device of ['desktop', 'android'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`library reuses recent pages and keeps rows visible during manual refresh ${device} ${theme}`, async ({
      page,
    }) => {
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
      for (const category of device === 'android' ? ['收藏', '订阅'] : ['我的收藏', '订阅']) {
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
