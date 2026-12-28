import { expect, test } from '@playwright/test';
import { installTauriMock, holdNextParsePage, confirmDownload } from './fixtures';

test('watch later continues after an invisible video but retains the rest on a login failure', async ({ page }) => {
  await installTauriMock(page, 'light', true, true);
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: { request?: { input: string } }) => Promise<unknown> };
      lookups: string[];
      retry: boolean;
    };
    target.lookups = [];
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command !== 'parse_create_source') return invoke(command, args);
      const input = args!.request!.input;
      if (input.includes('watchlater')) {
        return {
          source: { id: 'watch_later:fixture', title: '稍后再看', kind: 'watch_later', input, loaded_count: 5, has_more: false },
          groups: [{
            id: 'watch', kind: 'watch_later', title: '稍后再看',
            items: Array.from({ length: 5 }, (_, index) => ({
              id: `item:${index}`, title: `待看 ${index}`, parts: [{ id: `part:${index}`, bvid: `BV1xx411c8m${index}` }],
            })),
          }],
        };
      }
      const name = input.slice(-1);
      target.lookups.push(name);
      if (!target.retry && ['1', '3'].includes(name)) {
        const code = name === '1' ? 'bdl.parse.video_unavailable' : 'bdl.account.login_required';
        throw { problem: { code, traceId: 'b'.repeat(32) }, code, message: '操作失败' };
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByRole('button', { name: /^收藏/ }).click();
  await page.getByRole('tab', { name: /^稍后再看/ }).click();
  await page.getByRole('button', { name: '全部下载', exact: true }).click();
  await confirmDownload(page);
  await expect(page.getByRole('button', { name: '下载所选 (3)' })).toBeEnabled();
  const lookups = () => page.evaluate(() => (window as unknown as { lookups: string[] }).lookups);
  expect(await lookups()).toEqual(['0', '1', '2', '3']);
  await page.evaluate(() => { Object.assign(window, { retry: true, lookups: [] }); });
  await page.getByRole('button', { name: '下载所选 (3)' }).click();
  await confirmDownload(page);
  await expect.poll(lookups).toEqual(['1', '3', '4']);
  await expect(page.getByRole('button', { name: '下载所选', exact: true })).toBeDisabled();
});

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
    await expect(cards.first()).toHaveAccessibleName('进入 待看视频 21');
    await page.getByRole('tab', { name: device === 'android' ? /^收藏(?:\s|$)/ : /^我的收藏/ }).click();
    await expect(page.getByRole('button', { name: '进入 Web', exact: true })).toBeEnabled();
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
            page: {
              page_number: 1,
              page_size: 20,
              total_count: 45,
              loaded_count: complete ? 45 : 20,
              has_more: !complete,
            },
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
            Object.assign(window, { sectionDownload: (args as { request: { part_ids: string[] } }).request.part_ids });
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
      const requestedGroups = () => page.evaluate(() => (window as unknown as { sectionLoads: string[] }).sectionLoads);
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
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { sectionDownload?: string[] }).sectionDownload))
        .toEqual(Array.from({ length: 25 }, (_, i) => `part:tree:${i + 20}:0`));
      await page.getByRole('button', { name: '返回系列', exact: true }).click();
      await expect(directory.getByRole('checkbox', { name: '选择 丧尸类' })).toBeChecked();
      await expect(directory.getByRole('checkbox', { name: '选择 鬼片，鬼故事' })).toHaveAttribute(
        'aria-checked',
        'mixed',
      );
      if (device === 'android') await page.getByRole('button', { name: '返回解析首页', exact: true }).click();
      await page.getByRole('button', { name: /^收藏/ }).click();
      await page.getByRole('tab', { name: device === 'android' ? /^订阅(?:\s|$)/ : /^订阅合集/ }).click();
      await page.getByRole('button', { name: '进入 双赢之路', exact: true }).click();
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
          if (command === 'mobile_pick_export_directory')
            return { tree_uri: 'content://test/downloads', display_name: '下载' };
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
                      ...item(i),
                      list_structure: null,
                      parts: [{ ...part(i), bvid: 'BV1member' + i }],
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
                  items: [
                    {
                      ...item(1),
                      collection: args.request.input.includes('BV1xx411c7mD')
                        ? {
                            season_id: 2,
                            title: '猫咪精选',
                            section: null,
                            index: 1,
                            section_count: 1,
                            episode_count: 61,
                          }
                        : count === 25
                          ? {
                              season_id: 3,
                              title: '仅此稿件',
                              section: null,
                              index: 1,
                              section_count: 1,
                              episode_count: 1,
                            }
                          : null,
                      parts: Array.from({ length: count }, (_, i) => part(i)),
                    },
                  ],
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

      await cards.first().focus();
      await page.keyboard.press('Enter');
      await expect.poll(() => page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length)).toBe(2);
      await expect(page.getByRole('heading', { name: /普通视频/ })).toBeVisible();
      await expect(page.getByRole('button', { name: '下载视频', exact: true })).toBeEnabled();
      await expect(page.getByRole('checkbox')).toHaveCount(0);
      await page.getByRole('button', { name: /所属合集.*猫咪精选/ }).click();
      await holdNextParsePage(page, 20);
      await page.getByRole('button', { name: '继续解析', exact: true }).click();
      const rows = page.getByRole('listitem').filter({ has: page.getByRole('checkbox', { name: /^选择 / }) });
      await expect(rows.first()).toBeVisible();

      await page.getByRole('button', { name: '停止解析', exact: true }).click();
      await expect(page.getByRole('button', { name: '继续解析', exact: true })).toBeEnabled();

      await expect(rows.first().getByRole('button', { name: '进入 待看视频 1', exact: true })).toBeVisible();
      await rows.first().getByRole('checkbox').check();
      await expect(rows.first().getByRole('checkbox')).toBeChecked();
      await page.getByRole('button', { name: '返回视频', exact: true }).click();
      await page
        .getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true })
        .click();
      await expect(cards).toHaveCount(20);
      await expect(cards.first()).toHaveAccessibleName('进入 待看视频 1');

      await cards.nth(1).click();
      await expect(rows.first().getByRole('checkbox', { name: '选择 分 P 1', exact: true })).toBeEnabled();
      await expect(page.getByRole('heading', { name: /多分 P 视频/ })).toBeVisible();
      await page.getByRole('button', { name: /下一页|Next Page/ }).click();
      await expect(rows).toHaveCount(5);
      await expect(rows.first().getByRole('checkbox', { name: '选择 分 P 21', exact: true })).toBeEnabled();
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
        await expect
          .poll(() => page.evaluate(() => (window as any).__LIBRARY_SUBMISSION__?.part_ids))
          .toEqual(['part:20']);
      }
      await page
        .getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true })
        .click();
      await cards.nth(2).click();
      await expect(page.getByRole('heading', { name: /普通视频/ })).toBeVisible();
      await expect(page.getByRole('button', { name: /所属(?:合集|系列)/ })).toHaveCount(0);
      await page
        .getByRole('button', { name: device === 'android' ? '返回收藏' : '收藏 视频与合集', exact: true })
        .click();
      const requests = await page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length);

      const multipart = page.getByRole('checkbox', { name: '选择 待看视频 2', exact: true });
      await multipart.check();
      expect(await page.evaluate(() => (window as any).__DETAIL_REQUESTS__.length)).toBe(requests);
      await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
      await confirmDownload(page);
      await expect
        .poll(() => page.evaluate(() => (window as any).__LIBRARY_SUBMISSION__?.part_ids))
        .toEqual(['part:0']);
      await expect(multipart).not.toBeChecked();
      for (const width of device === 'desktop' ? [1280, 800, 375] : [390, 1024]) {
        await page.setViewportSize({ width, height: 850 });
        await expect(cards.nth(2)).toBeVisible();
      }
    });
  }
}
