import { expect, test } from '@playwright/test';
import { installTauriMock, selectSettingsSection, observeCommands } from './fixtures';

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
  await interval.click();
  await page.getByRole('option', { name: '120 秒', exact: true }).click();
  await page.getByRole('button', { name: '保存', exact: true }).click();
  await expect(page.getByRole('button', { name: '保存', exact: true })).toBeDisabled();
  expect(await page.evaluate(() => (window as unknown as { __RULES__: unknown }).__RULES__)).toEqual({
    interval_seconds: 120,
    auto_parse: true,
  });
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
    const helpPanel = page.getByRole('button', { name: '下载 FFmpeg', exact: true });
    await helpPanel.click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __FFMPEG_HELP_URL__: string }).__FFMPEG_HELP_URL__))
      .toBe('https://apps.yuelili.com/software/ffmpeg');
    for (const width of [1280, 375]) {
      await page.setViewportSize({ width, height: 900 });
      await expect(helpPanel).toBeEnabled();
    }
    await page.setViewportSize({ width: 1280, height: 900 });
    await help.click();
    const path = page.getByRole('textbox', { name: 'FFmpeg 路径', exact: true, includeHidden: true });
    const custom = 'D:\\自定义工具\\' + 'long-directory-'.repeat(12) + 'ffmpeg.exe';
    const health = await observeCommands(page, ['environment_health']);
    await path.fill(custom);
    const summary = page.getByRole('region', { name: '运行环境' });
    expect(await health('environment_health')).toHaveLength(0);
    await summary.getByRole('button', { name: '重新检查' }).click();
    await expect.poll(() => health('environment_health')).toMatchObject([{ request: { ffmpeg_path: custom } }]);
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
