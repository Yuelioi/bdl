import { expect, test } from '@playwright/test';
import type { NormalizedSourceTree } from '../../src/shared/api/dto';
import { installTauriMock, holdNextParsePage, observeCommands } from './fixtures';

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

  const settingsCalls = await observeCommands(page, ['settings_update']);
  await page.getByRole('button', { name: '速度与续传', exact: true }).click();
  await page.getByRole('combobox', { name: '下载总限速', exact: true }).click();
  await page.getByRole('option', { name: '10 MB/s', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await expect
    .poll(() => settingsCalls('settings_update'))
    .toMatchObject([{ settings: { global_speed_limit_bytes_per_second: 10_000_000 } }]);
  await nav.getByRole('button', { name: '传输' }).click();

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
    const firstCollection = page.getByRole('button', { name: '进入 默认收藏夹' });

    await expect(firstCollection).toBeEnabled();
    await page.setViewportSize({ width: 568, height: 356 });
    await page.setViewportSize({ width: 390, height: 844 });
    await firstCollection.click();
    await holdNextParsePage(page, 40);
    const requests = await observeCommands(page, ['parse_load_more', 'parse_cancel']);
    await page.getByRole('button', { name: '继续解析', exact: true }).click();
    await expect(page.getByRole('list', { name: '集合内容' }).getByRole('listitem').first()).toBeVisible();
    await expect.poll(() => requests('parse_load_more')).toHaveLength(1);
    await page.getByRole('button', { name: '停止解析', exact: true }).click();
    const [held] = await requests('parse_load_more');
    expect(held.request.snapshot.source.loaded_count).toBe(40);
    expect(await requests('parse_cancel')).toContainEqual({
      sourceId: held.request.operation_id,
      reason: 'stop_requested',
    });

    await expect(page.getByRole('button', { name: '继续解析', exact: true })).toHaveCount(1);

    const pagination = page.getByRole('navigation', { name: '集合内容分页' });
    await expect(pagination.getByRole('button', { name: '上一页' })).toBeDisabled();
    await expect(pagination.getByRole('button', { name: '下一页' })).toBeEnabled();
    await expect(pagination.getByRole('button', { name: '第 1 页', exact: true })).toHaveAttribute(
      'aria-current',
      'page',
    );
    for (const width of [390, 320]) {
      await page.setViewportSize({ width, height: 844 });
    }
    await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: '返回收藏', exact: true }).click();
    await nav.getByRole('button', { name: /传输/ }).click();
    await expect(page.getByRole('list', { name: '传输任务' })).toBeVisible();

    await expect(
      page.getByRole('list', { name: '传输任务' }).getByRole('listitem').filter({ hasText: '下载视频中' }),
    ).toHaveCount(1);
    await page.getByRole('tab', { name: /失败/ }).click();
    await expect(
      page
        .getByRole('list', { name: '传输任务' })
        .getByRole('listitem')
        .first()
        .getByRole('button', { name: '重试', exact: true }),
    ).toBeVisible();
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

    await expect(
      page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first().getByRole('button', { name: '播放' }),
    ).toBeVisible();

    const firstTask = page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first();
    await firstTask.getByRole('checkbox').click();

    await expect(firstTask.getByRole('checkbox')).toBeChecked();
    await firstTask.getByRole('checkbox').click();

    await expect(firstTask.getByRole('checkbox')).not.toBeChecked();
    await firstTask.getByRole('button', { name: /^进入 / }).click();
    await expect(page.getByRole('region', { name: '任务详情' })).toBeVisible();
    await page.getByRole('button', { name: '返回传输' }).click();
    // Exercise virtualization with both row sizes, including its final window.
    const tasks = page.getByRole('list', { name: '传输任务' });
    for (const viewport of [
      { width: 568, height: 356, row: 64 },
      { width: 390, height: 844, row: 62 },
    ]) {
      await page.setViewportSize({ width: viewport.width, height: viewport.height });
      if (viewport.width === 568) {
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

    await page.setViewportSize({ width: 844, height: 390 });
    await expect(nav.getByRole('button', { name: '设置', exact: true })).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: '速度与续传', exact: true }).click();
    await expect(page.getByRole('combobox', { name: '下载总限速', exact: true })).toBeVisible();
    await page.getByRole('button', { name: '返回我的', exact: true }).click();
    await page
      .getByRole('button', { name: /外观：/ })
      .first()
      .click();
    await page.getByRole('menuitemcheckbox', { name: '深色' }).click();
    await page.keyboard.press('Escape');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await expect(page.getByRole('alert')).toHaveCount(0);
    await page.getByRole('button', { name: '下载与保存', exact: true }).click();
    await nav.getByRole('button', { name: /传输/ }).click();
    await expect(page.getByRole('list', { name: '传输任务' })).toBeVisible();

    // A cached settings page must not intercept toolbar taps after rotation.
    await page.setViewportSize({ width: 844, height: 390 });
    await expect(nav.getByRole('button', { name: '设置', exact: true })).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(nav.getByRole('button', { name: '我的' })).toBeVisible();
    await page.getByRole('button', { name: '排序', exact: true }).click();
    await page.getByRole('menuitemcheckbox', { name: '名称（升序）' }).click();
    await page.getByRole('button', { name: '排序', exact: true }).click();
    await expect(page.getByRole('menuitemcheckbox', { name: '名称（升序）' })).toBeChecked();
    await page.keyboard.press('Escape');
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
