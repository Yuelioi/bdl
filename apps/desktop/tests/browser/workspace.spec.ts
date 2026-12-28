import { expect, test } from '@playwright/test';
import {
  installTauriMock,
  selectSettingsSection,
  openPresetSettings,
  openCurrentPresetEditor,
  observeCommands,
} from './fixtures';

test('mobile shell keeps navigation and downloads usable without desktop steps', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
  });
  await installTauriMock(page, 'light', true, true);
  await page.goto('/');

  await page.getByLabel('Bilibili 链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();

  const results = page.getByRole('list', { name: '解析结果' });
  const first = results.getByRole('listitem').first();
  await first.getByRole('checkbox').click();
  await expect(first.getByRole('checkbox')).toBeChecked();
  await expect(page.getByRole('button', { name: '下载所选 (1)', exact: true })).toBeEnabled();
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
  }
  await page.getByRole('button', { name: '下载所选 (1)', exact: true }).click();
  const downloadDialog = page.getByRole('dialog');
  await expect(downloadDialog).toBeVisible();
  await expect(downloadDialog.getByRole('button', { name: '选择目录', exact: true })).toBeVisible();
  await expect(downloadDialog.getByRole('button', { name: '开始下载', exact: true })).toBeDisabled();
});

test('keyboard navigation opens settings and returns to the parse draft', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  const draft = page.getByLabel('Bilibili 链接或 BV / AV');
  await draft.fill('BV1xx411c7mD');
  await page.keyboard.press('Control+4');
  await selectSettingsSection(page, '通用');
  await page.keyboard.press('Control+1');
  await expect(draft).toHaveValue('BV1xx411c7mD');
});

test('preset editing works offline without requests to icon services', async ({ page }) => {
  const external: string[] = [];
  await page.route(/^https:\/\/(?:api\.iconify\.design|api\.simplesvg\.com|api\.unisvg\.com)\//, (route) => {
    external.push(route.request().url());
    return route.abort();
  });
  await installTauriMock(page, 'light');
  await page.goto('/');
  await openPresetSettings(page);
  await openCurrentPresetEditor(page);
  const dialog = page.getByRole('dialog', { name: '编辑预设', exact: true });
  const cover = dialog.getByRole('checkbox', { name: '下载封面', exact: true });
  const original = await cover.isChecked();
  await cover.click();
  await expect(cover).toBeChecked({ checked: !original });
  expect(external).toEqual([]);
});

for (const width of [375, 900, 1280]) {
  test(`keyboard theme selection applies the chosen theme at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    if (width === 375) {
      await page.addInitScript(() => {
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
      });
    }
    await installTauriMock(page, 'dark');
    await page.goto('/');
    if (width === 375) {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的' }).click();
    } else {
      await page.getByRole('button', { name: '设置 偏好与维护' }).click();
      await page.getByRole('region', { name: '设置', exact: true }).getByRole('tab', { name: '通用' }).click();
      await expect(page.getByRole('radio', { name: '深色' })).toBeChecked();
      for (const label of ['跟随系统', '浅色', '深色']) {
        const radio = page.getByRole('radio', { name: label });
        await radio.press('Space');
        await expect(radio).toBeChecked();
        await expect(page.locator('html')).toHaveAttribute('data-theme', label === '深色' ? 'dark' : 'light');
      }
      const tray = page.getByRole('switch', { name: '启用系统托盘' });
      const closeToTray = page.getByRole('switch', { name: '关闭窗口时收起到托盘' });
      await expect(closeToTray).toBeDisabled();
      await tray.click();
      await closeToTray.click();
      await expect(closeToTray).toBeChecked();
      await tray.click();
      await expect(closeToTray).toBeDisabled();
      await expect(closeToTray).not.toBeChecked();
      return;
    }
    const appearance = page.getByRole('button', { name: /^外观：/ });
    for (const label of ['跟随系统', '浅色', '深色']) {
      await appearance.focus();
      await appearance.press('Enter');
      const item = page.getByRole('menuitemcheckbox', { name: label, exact: true });
      await expect(item).toBeVisible();
      await item.focus();
      await item.press('Enter');
      await page.keyboard.press('Escape');
      await expect(page.getByRole('menu')).not.toBeVisible();
      await expect(appearance).toBeFocused();

      await expect(page.locator('html')).toHaveAttribute('data-theme', label === '深色' ? 'dark' : 'light');
    }
  });
}

test('native browser context menu is suppressed', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await expect(page.getByRole('heading', { name: /^(解析链接|从一个链接开始)$/ })).toBeVisible();

  const contextMenuAllowed = await page.evaluate(() =>
    document.body.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })),
  );

  expect(contextMenuAllowed).toBe(false);
});

test('Cookie login keeps the dialog open until the session is verified', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    let attempts = 0;
    target.__TAURI_INTERNALS__.invoke = async (command, args) => {
      if (command === 'account_import_cookie') {
        attempts += 1;
        if (attempts === 1) {
          const code = 'bdl.account.cookie_csrf_missing';
          throw { code, problem: { code, traceId: 'c'.repeat(32) }, message: '账号操作失败' };
        }
        return { logged_in: true, mid: '42' };
      }
      if (command === 'account_verify' && attempts > 0) {
        return attempts === 2 ? { logged_in: false, mid: null } : { logged_in: true, mid: '42', name: '测试登录' };
      }
      return invoke(command, args);
    };
  });
  await page.goto('/');
  await page.getByRole('button', { name: '登录' }).click();
  await page.getByRole('menuitem', { name: '登录' }).click();
  const dialog = page.getByRole('dialog', { name: '登录' });
  await dialog.getByText('Cookie', { exact: true }).click();
  const input = dialog.getByRole('textbox');
  const submit = dialog.getByRole('button', { name: '导入 Cookie' });

  await input.fill('SESSDATA=fixture');
  await submit.click();
  await expect(dialog.getByText(/bili_jct/).filter({ visible: true })).toBeVisible();
  await input.fill('Cookie: SESSDATA=expired; bili_jct=test');
  await submit.click();
  await expect(dialog.getByText(/重新登录/)).toBeVisible();
  await input.fill('{"SESSDATA":"current","bili_jct":"test"}');
  await submit.click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: /测试登录/ })).toBeVisible();
});

test('refreshing QR login switches polling to the new session', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await expect(page.getByRole('heading', { name: /^(解析链接|从一个链接开始)$/ })).toBeVisible();

  await page.getByRole('button', { name: '登录' }).click();
  await page.getByRole('menuitem', { name: '登录' }).click();

  const dialog = page.getByRole('dialog', { name: '登录' });
  const calls = await observeCommands(page, ['account_login_qr_start', 'account_login_qr_poll']);
  await dialog.getByRole('button', { name: '获取登录二维码' }).click();
  await expect.poll(() => calls('account_login_qr_poll')).toContainEqual({ request: { qrcode_key: 'fixture-1' } });
  await dialog.getByRole('button', { name: '刷新二维码' }).click();
  await expect
    .poll(async () => (await calls('account_login_qr_poll')).at(-1))
    .toEqual({ request: { qrcode_key: 'fixture-2' } });
  const starts = await calls('account_login_qr_start');
  expect(starts).toHaveLength(2);
  expect(starts[0].requestId).toBeTruthy();
  expect(starts[1].requestId).toBeTruthy();
  expect(starts[1].requestId).not.toBe(starts[0].requestId);
});

test('startup environment warnings do not block parsing', async ({ page }) => {
  await installTauriMock(page, 'light', false);
  await page.goto('/');

  const dialog = page.getByRole('dialog', { name: '下载环境未就绪' });
  await expect(dialog).not.toBeVisible();
  await expect(page.getByRole('button', { name: '开始解析' })).toBeEnabled();
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(page.getByRole('heading', { name: '测试视频', exact: true })).toBeVisible();

  const environmentChecks = await page.evaluate(
    () =>
      ((window as unknown as { __BDL_TEST_INVOKES__: string[] }).__BDL_TEST_INVOKES__ ?? []).filter(
        (command) => command === 'environment_health',
      ).length,
  );
  expect(environmentChecks).toBe(1);
});

test('keyboard navigation changes the active settings section', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.goto('/');
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();

  const general = page.getByRole('tab', { name: '通用', exact: true });
  await expect(general).toHaveAttribute('aria-selected', 'true');
  await general.press('ArrowRight');
  const download = page.getByRole('tabpanel', { name: '下载', exact: true });
  await expect(download.getByRole('combobox', { name: '重名处理', exact: true })).toBeEnabled();
});

for (const scenario of ['confirmed', 'first-run', 'save-failure'] as const) {
  test(`native preferences startup without browser preference storage: ${scenario}`, async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await installTauriMock(page, 'dark');
    await page.addInitScript(
      ({ scenario }) => {
        // Vite's Vue devtools use their own storage at import time. Deny all BDL
        // preferences while leaving development-only tooling outside this test.
        const getItem = Storage.prototype.getItem;
        const setItem = Storage.prototype.setItem;
        Storage.prototype.getItem = function (key) {
          if (key.startsWith('bdl.')) throw new DOMException('Storage denied', 'SecurityError');
          return getItem.call(this, key);
        };
        Storage.prototype.setItem = function (key, value) {
          if (key.startsWith('bdl.')) throw new DOMException('Storage denied', 'SecurityError');
          return setItem.call(this, key, value);
        };
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: { settings?: unknown }) => Promise<unknown> };
          __SAVED_PREFERENCES__?: unknown;
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'settings_get') {
            return { ...((await invoke(command)) as object), usage_notice_acknowledged: scenario === 'confirmed' };
          }
          if (command === 'settings_update') {
            if (scenario === 'save-failure') throw new Error('Settings are read only');
            const updated = await invoke(command, args);
            target.__SAVED_PREFERENCES__ = updated;
            return updated;
          }
          return invoke(command, args);
        };
      },
      { scenario },
    );
    await page.goto('/');

    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    const saves = await observeCommands(page, ['settings_update']);
    if (scenario !== 'confirmed') {
      await page.getByRole('button', { name: '我已阅读并了解，继续使用' }).click();
      await expect(page.getByRole('dialog', { name: '使用前请阅读' })).toBeHidden();
      if (scenario === 'first-run') {
        await expect
          .poll(() =>
            page.evaluate(
              () =>
                (window as unknown as { __SAVED_PREFERENCES__?: { usage_notice_acknowledged: boolean } })
                  .__SAVED_PREFERENCES__?.usage_notice_acknowledged,
            ),
          )
          .toBe(true);
      } else {
        await expect
          .poll(() => saves('settings_update'))
          .toMatchObject([{ settings: { usage_notice_acknowledged: true } }]);
        await expect(page.getByText(/Settings are read only/)).toBeVisible();
        expect(
          await page.evaluate(() => (window as unknown as { __SAVED_PREFERENCES__?: unknown }).__SAVED_PREFERENCES__),
        ).toBeUndefined();
      }
    } else {
      await expect(page.getByRole('dialog', { name: '使用前请阅读' })).toHaveCount(0);
      expect(await saves('settings_update')).toHaveLength(0);
    }
    await expect(page.getByLabel('Bilibili 链接或 BV / AV')).toBeVisible();
    expect(errors).toEqual([]);
  });
}
