import { expect, test } from '@playwright/test';
import { installTauriMock, observeCommands } from './fixtures';

for (const theme of ['light', 'dark'] as const) {
  test(`Android update and transfer speed ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
          transformCallback: (callback: (event: unknown) => void) => number;
        };
        __EMIT_MOBILE__: (event: string, payload: unknown) => void;
        __APK_URL__?: string;
      };
      const callbacks = new Map<number, (event: unknown) => void>();
      const listeners = new Map<string, number>();
      let id = 1000;
      target.__TAURI_INTERNALS__.transformCallback = (callback) => {
        callbacks.set(++id, callback);
        return id;
      };
      target.__EMIT_MOBILE__ = (event, payload) =>
        callbacks.get(listeners.get(event) ?? -1)?.({ event, id: listeners.get(event), payload });
      const invoke = target.__TAURI_INTERNALS__.invoke;
      const task = {
        id: 'mobile-speed',
        title: '一个很长的下载任务标题，手机和平板都应显示速度与进度',
        source_id: 'video:fixture',
        status: 'downloading',
        output_path: 'downloads/test.mp4',
        refresh_intent: null,
        media_selection: null,
        scheduled_at: null,
        speed_limit_bytes_per_second: null,
        resources: [{ id: 'video', intent: 'video', status: 'downloading', target_path: 'downloads/test.m4s' }],
      };
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'update_distribution')
          return {
            release: { version: '0.8.3', fileName: 'BDL-v0.8.3-android-arm64.apk' },
            releaseNotes: '手机端更新与速度显示\n[安装指引](https://github.com/Yuelioi/bdl/' + 'a'.repeat(128) + ')',
            sources: [
              {
                id: 'github',
                kind: 'github',
                label: 'GitHub',
                delivery: {
                  mode: 'file',
                  authenticationRequired: false,
                  url: 'https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL-v0.8.3-android-arm64.apk',
                },
              },
            ],
          };
        if (command === 'plugin:app|version') return '0.8.2';
        if (command === 'plugin:event|listen') {
          listeners.set(args?.event as string, args?.handler as number);
          return id++;
        }
        if (command === 'queue_list') return [task];
        if (command === 'queue_logs') return [];
        if (command === 'update_open_download') {
          target.__APK_URL__ = args?.url as string;
          return null;
        }
        return invoke(command, args);
      };
    });
    await page.goto('/');
    const nav = page.getByRole('navigation', { name: '主导航' });
    await nav.getByRole('button', { name: '我的', exact: true }).click();
    await page
      .getByRole('button', { name: /应用更新/ })
      .or(page.getByRole('tab', { name: '更新', exact: true }))
      .click();
    await expect(page.getByRole('switch', { name: '启动时检测更新' })).not.toBeChecked();
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    const download = page.getByRole('button', { name: '下载 APK' });
    await expect(download).toBeInViewport({ ratio: 1 });
    await download.click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __APK_URL__?: string }).__APK_URL__))
      .toBe('https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL-v0.8.3-android-arm64.apk');
    await nav.getByRole('button', { name: /传输/ }).click();
    await page.evaluate(() => {
      const emit = (window as unknown as { __EMIT_MOBILE__: (event: string, payload: unknown) => void })
        .__EMIT_MOBILE__;
      const time = Date.now();
      for (const [downloaded, offset] of [
        [512 * 1024 * 1024, -1000],
        [1024 * 1024 * 1024, 0],
      ])
        emit('queue://progress-updated', {
          task_id: 'mobile-speed',
          resource_id: 'video',
          downloaded_bytes: downloaded,
          total_bytes: 4 * 1024 * 1024 * 1024,
          created_at: new Date(time + offset).toISOString(),
        });
    });
    const meta = page.getByRole('list', { name: '传输任务' }).getByRole('listitem').first();
    await expect(meta).toContainText('MB/s');
    await expect(
      page
        .getByRole('list', { name: '传输任务' })
        .getByRole('listitem')
        .first()
        .getByRole('progressbar', { name: '25%' }),
    ).toBeVisible();
    for (const size of [
      { width: 320, height: 844 },
      { width: 568, height: 356 },
      { width: 1280, height: 800 },
    ]) {
      await page.setViewportSize(size);
      await expect(meta).toBeVisible();
    }
    await page.evaluate(() => {
      (window as unknown as { __EMIT_MOBILE__: (event: string, payload: unknown) => void }).__EMIT_MOBILE__(
        'queue://task-updated',
        {
          id: 'mobile-speed',
          title: '已暂停',
          source_id: 'video:fixture',
          status: 'paused',
          resources: [],
          output_path: 'downloads/test.mp4',
          refresh_intent: null,
          media_selection: null,
          scheduled_at: null,
          speed_limit_bytes_per_second: null,
        },
      );
    });
    await expect(meta).not.toContainText('MB/s');
  });
}

test('desktop update sends the advertised version to the native updater', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (command, args) =>
      command === 'update_distribution'
        ? {
            release: { version: '0.8.3', fileName: 'BDL.exe' },
            releaseNotes: '桌面更新',
            sources: [
              {
                id: 'github',
                kind: 'github',
                label: 'GitHub',
                delivery: {
                  mode: 'file',
                  authenticationRequired: false,
                  url: 'https://github.com/Yuelioi/bdl/releases/download/v0.8.3/BDL.exe',
                },
              },
            ],
          }
        : command === 'plugin:app|version'
          ? '0.8.2'
          : invoke(command, args);
  });
  await page.goto('/');
  await page.getByRole('button', { name: '关于 版本与链接' }).click();
  const calls = await observeCommands(page, ['update_check', 'update_open_download']);
  await page.getByRole('button', { name: '检测更新', exact: true }).click();
  await page.getByRole('button', { name: '下载并安装' }).click();
  await expect.poll(() => calls('update_check')).toMatchObject([{ version: '0.8.3' }]);
  expect(await calls('update_open_download')).toEqual([]);
});

for (const [width, theme] of [
  [390, 'light'],
  [1280, 'dark'],
  [390, 'dark'],
  [1280, 'light'],
] as const) {
  test(`update source selection ${width} ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 });
    if (width === 390)
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
      );
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const file = navigator.userAgent.includes('Android') ? 'BDL-v99.0.0-android-arm64.apk' : 'BDL.exe';
      const source = navigator.userAgent.includes('Android') ? 'quark' : 'official:https://retired.test/{path}';
      localStorage.setItem('bdl.update-source', JSON.stringify({ source }));
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        __UPDATE_TEMPLATE__?: string;
        __UPDATE_URL__?: string;
      };
      const original = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'plugin:app|version') return '0.8.5';
        if (command === 'desktop_read_clipboard_text' || command === 'mobile_read_clipboard_text') return '';
        if (command === 'update_distribution')
          return {
            release: { version: '99.0.0', fileName: file },
            releaseNotes: '多来源更新测试',
            sources: [
              {
                id: 'github',
                kind: 'github',
                label: 'GitHub',
                delivery: {
                  mode: 'file',
                  authenticationRequired: false,
                  url: 'https://github.com/Yuelioi/bdl/releases/download/v99.0.0/' + file,
                },
              },
              {
                id: 'proxy',
                kind: 'external_link',
                label: 'GitHub 加速 · GH-Proxy',
                delivery: {
                  mode: 'file',
                  authenticationRequired: false,
                  url: 'https://gh-proxy.com/https://github.com/Yuelioi/bdl/releases/download/v99.0.0/' + file,
                },
              },
              {
                id: 'retired',
                kind: 'cloud_drive',
                label: 'Retired share',
                delivery: { mode: 'browser', authenticationRequired: false, url: 'https://drive.test/s/test' },
              },
            ],
          };
        if (command === 'update_check') {
          target.__UPDATE_TEMPLATE__ = (args as { template: string }).template;
          return { rid: 99, currentVersion: '0.8.5', version: '99.0.0', body: '镜像更新', rawJson: {} };
        }
        if (command === 'update_open_download') {
          target.__UPDATE_URL__ = (args as { url: string }).url;
          return;
        }
        return original(command, args);
      };
    });
    await page.goto('/');
    const recorded = await observeCommands(page, ['update_check']);
    if (width === 390) {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的', exact: true }).click();
      await page.getByRole('button', { name: '请求间隔与剪贴板', exact: true }).click();
    } else await page.getByRole('button', { name: /^设置/ }).click();
    const clipboard = page.getByRole('switch', { name: '返回应用时识别剪贴板链接' });
    await expect(clipboard).not.toBeChecked();
    await clipboard.focus();
    await page.keyboard.press('Space');
    await expect(clipboard).toBeChecked();
    await clipboard.uncheck();
    await expect(clipboard).not.toBeChecked();
    if (width === 390) {
      await page.getByRole('button', { name: '返回我的', exact: true }).click();
      await page.getByRole('button', { name: /应用更新/ }).click();
    } else await page.getByRole('button', { name: '关于 版本与链接' }).click();
    await expect(page.getByRole('button', { name: '检测更新', exact: true })).toBeDisabled();
    await page.getByRole('combobox', { name: '下载来源' }).click();
    await expect(page.getByRole('option', { name: 'Retired share' })).toHaveCount(0);
    await page.getByRole('option', { name: 'GitHub 加速 · GH-Proxy' }).click();
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    if (width === 390) {
      await page.getByRole('button', { name: '下载 APK' }).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_URL__: string }).__UPDATE_URL__))
        .toBe('https://gh-proxy.com/https://github.com/Yuelioi/bdl/releases/download/v99.0.0/BDL-v99.0.0-android-arm64.apk');
    } else {
      await page.getByRole('button', { name: '下载并安装' }).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_TEMPLATE__: string }).__UPDATE_TEMPLATE__))
        .toBe('https://gh-proxy.com/{url}');
    }
    await page.getByRole('combobox', { name: '下载来源' }).click();
    await page.getByRole('option', { name: '自定义加速', exact: true }).click();
    const checked = await recorded('update_check');
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    expect(await recorded('update_check')).toEqual(checked);
    await page.getByLabel('自定义加速地址').fill('https://mirror.example/{url}');
    await page.getByRole('button', { name: '检测更新', exact: true }).click();
    await expect(page.getByRole('button', { name: width === 390 ? '下载 APK' : '下载并安装' })).toBeVisible();
    if (width !== 390) {
      await page.getByRole('button', { name: '下载并安装' }).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_TEMPLATE__: string }).__UPDATE_TEMPLATE__))
        .toBe('https://mirror.example/{url}');
    }
    await page.getByRole('combobox', { name: '下载来源' }).focus();
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: 'GitHub 下载', exact: true }).click();
    await expect(page.getByRole('button', { name: width === 390 ? '下载 APK' : '下载并安装' })).toHaveCount(0);
    await page.getByRole('button', { name: '检测更新', exact: true }).focus();
    await page.keyboard.press('Enter');
    await page.getByRole('button', { name: width === 390 ? '下载 APK' : '下载并安装' }).click();
    if (width === 390) {
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_URL__: string }).__UPDATE_URL__))
        .toBe('https://github.com/Yuelioi/bdl/releases/download/v99.0.0/BDL-v99.0.0-android-arm64.apk');
    } else {
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __UPDATE_TEMPLATE__?: string }).__UPDATE_TEMPLATE__))
        .toBeUndefined();
    }
  });
}
