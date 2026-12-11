import { expect, test } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import type { NormalizedSourceTree, DownloadTask } from '../../src/shared/api/dto';
import { selectVideos, longMediaTitle, installTauriMock } from './fixtures';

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

    await parsed.getByRole('button', { name: '播放本地文件', exact: true }).click();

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

    const libraryRow = page
      .getByRole('listitem')
      .filter({ has: page.getByRole('button', { name: '进入 ' + longTitle, exact: true }) });

    const longEntry = libraryRow.getByRole('checkbox');
    await longEntry.press('Space');
    await expect(longEntry).toBeChecked();
    await longEntry.press('Space');
    await expect(longEntry).not.toBeChecked();
    await libraryRow.getByRole('button', { name: `进入 ${longTitle}`, exact: true }).click();
    await page.getByRole('button', { name: '返回合集', exact: true }).click();
    await expect(libraryRow.getByRole('checkbox')).not.toBeChecked();
    await page.keyboard.press('Control+3');
    await page.getByRole('tab', { name: /活动/ }).click();
    const tasks = page.getByRole('list', { name: '传输任务' }).getByRole('listitem');
    await expect(tasks).toHaveCount(1);
    await page.getByRole('tab', { name: /已完成/ }).click();
    await expect(tasks).toHaveCount(5);
    await tasks.first().getByRole('button', { name: '播放', exact: true }).click();
    expect(
      await page.evaluate(
        () =>
          (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__.filter(
            (command) => command === 'queue_open_file',
          ).length,
      ),
    ).toBe(2);
    await tasks.first().click({ button: 'right' });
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
  const body = page.getByRole('list').filter({ has: page.getByRole('checkbox', { name: /^选择 / }) });
  const rows = body.getByRole('listitem');
  await expect(rows.first()).toHaveAttribute('aria-setsize', '10000');

  await rows.first().getByRole('checkbox').focus();
  const first = rows.first().getByRole('checkbox');
  const initiallyChecked = await first.isChecked();
  await first.press('Space');
  await expect(first).toBeChecked({ checked: !initiallyChecked });
  await first.press('Space');
  await expect(first).toBeChecked({ checked: initiallyChecked });
  expect(await rows.count()).toBeLessThan(30);
  await selectVideos(page, '全部选择');
  await expect(page.getByRole('button', { name: '下载所选 (10000)' })).toBeEnabled();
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

test('offline HTML danmaku renders safe text and synchronizes seeking', async ({ page }) => {
  const template = await readFile(
    new URL('../../../../crates/bdl-core/src/danmaku-viewer.html', import.meta.url),
    'utf8',
  );
  const xml = '<i><d p="1,1,25,16777215">中文弹幕</d><d p="2,5,25,0">&lt;img src=x onerror=alert(1)&gt;</d></i>';
  await page.setContent(template.replace('__BDL_XML__', JSON.stringify(xml).replaceAll('<', '\\u003c')));

  await expect(page.locator('#rows')).toContainText('<img src=x onerror=alert(1)>');
  await expect(page.locator('img')).toHaveCount(0);
  await page.locator('#seek').evaluate((input: HTMLInputElement) => {
    input.value = '2';
    input.dispatchEvent(new Event('input'));
  });
  await expect(page.locator('#overlay')).toContainText('中文弹幕');
  await expect(page.locator('#overlay')).toContainText('<img src=x onerror=alert(1)>');
});
