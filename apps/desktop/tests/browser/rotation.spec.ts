import { expect, test } from '@playwright/test';
import type { NormalizedSourceTree } from '../../src/shared/api/dto';
import {
  selectVideos,
  installTauriMock,
  openPresetSettings,
  openCurrentPresetEditor,
  installPresetPersistence,
} from './fixtures';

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
      for (const viewport of [
        { width: 390, height: 844 },
        { width: 568, height: 356 },
      ]) {
        await page.setViewportSize(viewport);
        await expect(results.getByRole('checkbox')).toHaveCount(40);
        await expect(results.getByRole('checkbox', { checked: true })).toHaveCount(0);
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

      await nav.getByRole('button', { name: '传输', exact: true }).click();

      await nav.getByRole('button', { name: '设置', exact: true }).click();
      await expect(page.getByRole('tab', { name: '通用', exact: true })).toBeVisible();
      await nav.getByRole('button', { name: '解析', exact: true }).click();
      await expect(download).toBeEnabled();
      const calls = await page.evaluate(
        () => (window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__,
      );
      expect(calls.filter((command) => command === 'parse_create_source')).toHaveLength(1);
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
    await page.getByRole('list', { name: '解析结果' }).getByRole('listitem').first().getByRole('checkbox').click();
    await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: /^保存与命名/ }).click();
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
