import { expect, test } from '@playwright/test';
import { installTauriMock, downloadAll, selectSettingsSection } from './fixtures';

for (const phone of [true, false]) {
  test(`self-check without tasks or failures on ${phone ? 'phone' : 'desktop'}`, async ({ page }) => {
    await page.setViewportSize({ width: phone ? 360 : 1200, height: 800 });
    await installTauriMock(page, phone ? 'light' : 'dark');
    await page.addInitScript((mobile) => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        reads: number;
        copied?: string;
      };
      target.reads = 0;
      Object.defineProperty(navigator, 'userAgent', {
        value: `${mobile ? 'Android 10 Mobile' : 'Windows'} Chrome/120.0.0.0 private-agent`,
      });
      let rejectCopy = mobile;
      Object.defineProperty(navigator, 'clipboard', {
        value: { writeText: async (text: string) => {
          if (rejectCopy) {
            rejectCopy = false;
            throw new Error('denied');
          }
          target.copied = text;
        } },
      });
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'diagnostics_operation_errors' || command === 'queue_list') return [];
        if (command === 'maintenance_log_usage')
          return { log_count: 0, log_bytes: 0, cleanable_log_count: 0, diagnostic_files: 0, diagnostic_bytes: 0 };
        if (command === 'account_get') {
          return {
            logged_in: mobile ? target.reads <= 2 : target.reads > 1,
            name: 'private-name', mid: '987654321', avatar_url: 'https://private-avatar', vip_label: 'private-vip',
          };
        }
        if (command === 'settings_get') {
          return {
            ...await invoke(command, args) as object,
            document_tree_output: mobile ? { tree_uri: 'content://private-folder', display_name: 'private-directory' } : null,
            download_dir: 'C:/private-downloads', ffmpeg_path: 'C:/private-ffmpeg.exe',
            proxy_mode: 'custom', proxy_url: 'https://private-proxy',
            global_speed_limit_bytes_per_second: 2_500_000,
          };
        }
        if (command === 'environment_health' && target.reads) {
          if (mobile) throw new Error('Android must not probe desktop paths');
          const { request } = args as { request: { download_dir: string; ffmpeg_path: string } };
          if (request.download_dir !== 'C:/private-downloads' || request.ffmpeg_path !== 'C:/private-ffmpeg.exe')
            throw new Error('not using saved paths');
          return {
            ready: target.reads === 1,
            download_directory: { status: 'ready', path: 'C:/private-downloads', message: 'private-message' },
            ffmpeg: {
              source: 'configured', status: target.reads === 1 ? 'ready' : 'missing',
              version: 'ffmpeg version 7.1.2-private-build Copyright private-name',
              path: 'C:/private-ffmpeg.exe', message: 'private-error',
            },
          };
        }
        if (command !== 'runtime_environment') return invoke(command, args);
        if (++target.reads === 1 && mobile) throw new Error('private-error');
        return {
          app_version: '1.2.3', os: mobile ? 'android' : 'windows', arch: mobile ? 'aarch64' : 'x86_64',
          os_version: mobile ? '14' : 'NT 10.0.26100', model: mobile ? 'Example phone' : null,
          android_sdk: mobile ? 34 : null, font_scale: mobile ? 1.25 : null,
          webview_package: mobile ? 'com.google.android.webview' : null,
          webview_version: '120.0.6099.43', unexpected: 'private-payload',
        };
      };
    }, phone);
    await page.goto('/');
    if (phone) {
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '我的' }).click();
      await page.getByRole('button', { name: '存储与诊断' }).click();
    } else {
      await page.getByRole('button', { name: '设置 偏好与维护' }).click();
      await selectSettingsSection(page, '高级');
      await page.getByText('存储与诊断', { exact: true }).click();
    }
    const panel = page.getByRole('region', { name: '应用自检' });
    const state = () => page.evaluate(() => {
      const { reads, copied } = window as unknown as { reads: number; copied?: string };
      return { reads, copied };
    });
    const copy = panel.getByRole('button', { name: '复制自检报告' });
    await expect(panel).toBeVisible();
    expect((await state()).reads).toBe(0);
    await panel.getByRole('button', { name: '开始自检' }).click();
    if (phone) {
      await expect(panel.getByRole('status')).not.toContainText('private-error');
      await panel.getByRole('button', { name: '重试' }).click();
    }
    await expect(panel).toContainText('120.0.6099.43');
    await expect(panel).toContainText(phone ? '已登录' : '未登录');
    await expect(panel).toContainText(phone ? '应用内置' : '7.1.2');
    await expect(panel).not.toContainText('private-');
    expect((await state()).copied).toBeUndefined();
    if (phone) {
      await copy.click();
      await expect(panel.getByRole('status')).toBeVisible();
      await expect(panel).toContainText('Example phone');
    }
    await copy.click();
    await expect(panel.getByRole('button', { name: '已复制' })).toBeVisible();
    const { copied } = await state();
    for (const value of phone
      ? ['Android 14', 'API 34', '125%', 'com.google.android.webview', '360 × 800', 'Chromium：120', '已登录', '应用内置', '已选择']
      : ['Windows NT 10.0.26100', 'WebView2', '1200 × 800', '未登录', '可用', '7.1.2', '手动指定', '可写']) {
      expect(copied).toContain(value);
    }
    expect(copied).toContain('手动设置代理');
    expect(copied).toContain('2.5 MB/s');
    expect(copied).not.toMatch(/private-|987654321|https?:\/\/|content:\/\//);
    await page.setViewportSize({ width: phone ? 385 : 1100, height: 750 });
    await panel.getByRole('button', { name: '刷新', exact: true }).click();
    await copy.click();
    const refreshed = (await state()).copied;
    expect(refreshed).toContain(phone ? '385 × 750' : '1100 × 750');
    expect(refreshed).toContain(phone ? '未登录' : '已登录');
    if (!phone) {
      expect(refreshed).toContain('未找到');
      expect(refreshed).not.toContain('7.1.2');
    }
    expect(refreshed).not.toContain('private-');
    await panel.getByRole('button', { name: '收起' }).click();
    await expect(copy).toHaveCount(0);
  });
}

test.describe('specific failure diagnostics', () => {
  for (const device of ['desktop', 'phone'] as const) {
    test(`${device} copies redacted causes and exports task diagnostics`, async ({ page }) => {
      await page.setViewportSize(device === 'desktop' ? { width: 1280, height: 800 } : { width: 390, height: 844 });
      if (device === 'phone')
        await page.addInitScript(() =>
          Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
        );
      await installTauriMock(page, 'light', true, true);
      await page.addInitScript((structured: boolean) => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
          __COPIED_DIAGNOSTIC__: string;
          __EMPTY_LOGS__?: boolean;
          __DIAGNOSTIC_FOLDER_OPENS__?: number;
        };
        Object.defineProperty(navigator, 'clipboard', {
          configurable: true,
          value: {
            writeText: async (text: string) => {
              target.__COPIED_DIAGNOSTIC__ = text;
            },
          },
        });
        const task = {
          id: 'diagnostic-fixture',
          title: '403 下载测试',
          source_id: 'video:fixture',
          status: 'failed',
          resources: [],
          output_path: 'downloads/403.mp4',
          media_selection: null,
          scheduled_at: null,
          speed_limit_bytes_per_second: null,
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          if (command === 'diagnostics_environment')
            return {
              app_version: '0.8.4',
              os: 'android',
              arch: 'aarch64',
              device: { os_version: '16', android_sdk: 36, webview_version: '130.0' },
              device_info_available: true,
              segment_count: 4,
              concurrent_tasks: 2,
              retry_count: 5,
              proxy_mode: 'system',
            };
          if (command === 'queue_list') return [task];
          if (command === 'diagnostics_export') return { path: 'fixture-diagnostics.json', saved: true };
          if (command === 'diagnostics_open_directory') {
            target.__DIAGNOSTIC_FOLDER_OPENS__ = (target.__DIAGNOSTIC_FOLDER_OPENS__ ?? 0) + 1;
            return null;
          }
          if (command === 'queue_logs')
            return target.__EMPTY_LOGS__
              ? []
              : [
                  {
                    task_id: task.id,
                    ...(structured && { problem: { code: 'bdl.download.no_tracks', traceId: 'a'.repeat(32) } }),
                    level: 'error',
                    message: `[stage=download_video code=remote_forbidden] 请求资源长度失败: HTTP 403 Forbidden\n${'source=1 response cause; '.repeat(200)}\nsource=3 cause=last-source\nCookie: SESSDATA=private-cookie\nhttps://cdn.test/video?token=private-token`,
                    created_at: '2026-10-14T12:02:00Z',
                  },
                  { task_id: task.id, level: 'info', message: '重试任务', created_at: '2026-10-14T12:01:00Z' },
                  { task_id: task.id, level: 'error', message: 'Cookie 已失效', created_at: '2026-10-14T12:00:00Z' },
                ];
          return invoke(command, args);
        };
      }, device === 'desktop');
      await page.goto('/');
      await page.getByRole('button', { name: /传输/ }).click();
      const row = page
        .getByRole('list', { name: '传输任务', includeHidden: true })
        .getByRole('listitem', { includeHidden: true })
        .filter({ hasText: '403 下载测试' });
      const openDetail = () => row.getByRole('button', { name: '进入 403 下载测试' }).click();
      await openDetail();
      const dialog = page.getByRole('region', { name: '任务详情', exact: true });
      await expect(dialog.getByRole('button', { name: /设置限速|定时开始/ })).toHaveCount(0);
      const openLogs = dialog.getByRole('button', { name: '诊断日志' });
      await openLogs.click();
      await dialog.getByRole('button', { name: '复制诊断信息', exact: true }).click();
      const copied = await page.evaluate(
        () => (window as unknown as { __COPIED_DIAGNOSTIC__: string }).__COPIED_DIAGNOSTIC__,
      );
      if (device === 'desktop') {
        expect(copied).toContain('bdl.download.no_tracks');
        expect(copied).toContain('a'.repeat(32));
      }
      expect(copied).toContain('HTTP 403 Forbidden');
      expect(copied).toContain('stage=download_video');
      expect(copied).toContain('source=3 cause=last-source');
      expect(copied).toContain('android 16');
      expect(copied).toContain('aarch64');
      expect(copied).not.toContain('private-token');
      expect(copied).not.toContain('private-cookie');
      expect(copied).toContain('diagnostic-fixture');
      expect(copied).toContain('2026-10-14T12:02:00Z');
      await page.evaluate(() =>
        Object.defineProperty(navigator, 'clipboard', {
          configurable: true,
          value: {
            writeText: async () => {
              throw new Error('clipboard unavailable');
            },
          },
        }),
      );
      await dialog.getByRole('button', { name: /^(已复制|复制诊断信息)$/ }).click();
      await expect(dialog.getByRole('button', { name: '复制诊断信息', exact: true })).toBeVisible();
      await dialog.getByRole('button', { name: '导出任务诊断', exact: true }).click();
      if (device === 'desktop') {
        await dialog.getByRole('button', { name: '打开诊断文件夹', exact: true }).click();
        expect(
          await page.evaluate(
            () => (window as unknown as { __DIAGNOSTIC_FOLDER_OPENS__: number }).__DIAGNOSTIC_FOLDER_OPENS__,
          ),
        ).toBe(1);
        await expect(dialog.getByRole('button', { name: '导出任务诊断', exact: true })).toBeVisible({ timeout: 7000 });
      } else {
        await expect(dialog.getByRole('button', { name: '导出任务诊断', exact: true })).toBeVisible();
      }
      await page.addInitScript(() => {
        (window as unknown as { __EMPTY_LOGS__: boolean }).__EMPTY_LOGS__ = true;
      });
      await page.reload();
      await page.getByRole('button', { name: /传输/ }).click();
      await openDetail();
      await openLogs.click();
      await expect(dialog.getByRole('button', { name: '复制诊断信息', exact: true })).toBeDisabled();
    });
  }
});

for (const device of ['desktop', 'phone'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`parse failure diagnostics ${device} ${theme}`, async ({ page }) => {
      await page.setViewportSize({ width: device === 'phone' ? 375 : 1280, height: 800 });
      await installTauriMock(page, theme);
      await page.addInitScript(
        ({ phone }) => {
          if (phone) Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
          const target = window as unknown as {
            __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
            copiedDiagnostic?: string;
            failCopy?: boolean;
            feedbackUrl?: string;
          };
          Object.defineProperty(navigator, 'clipboard', {
            value: {
              writeText: async (text: string) => {
                if (target.failCopy) throw new Error('clipboard denied');
                target.copiedDiagnostic = text;
              },
            },
          });
          const invoke = target.__TAURI_INTERNALS__.invoke;
          target.__TAURI_INTERNALS__.invoke = async (command, args) => {
            if (command === 'parse_create_source')
              throw {
                code: 'bilibili_api_error',
                message: 'bpi error: failed to decode response',
                detail: 'HTTP 412; response field missing; SESSDATA=secret-cookie; ' + 'long_reason_'.repeat(100),
              };
            if (command === 'open_external_url') {
              target.feedbackUrl = (args as { url: string }).url;
              return;
            }
            return invoke(command, args);
          };
        },
        { phone: device === 'phone' },
      );
      await page.goto('/');
      await page.getByLabel('Bilibili 链接或 BV / AV').fill('BV1xx411c7mD');
      await page.getByRole('button', { name: '开始解析' }).click();
      await expect(page.getByRole('button', { name: '复制诊断信息' })).toBeEnabled();
      const summary = page.getByText('错误详情', { exact: true });
      await summary.focus();
      await page.keyboard.press('Enter');
      await expect(page.locator('pre')).toBeVisible();
      await expect(page.locator('pre')).toContainText('HTTP 412');
      await expect(page.locator('pre')).not.toContainText('secret-cookie');
      await page.getByRole('button', { name: '复制诊断信息' }).click();
      const copied = await page.evaluate(() => (window as unknown as { copiedDiagnostic: string }).copiedDiagnostic);
      expect(copied).toContain('bilibili_api_error');
      expect(copied).toContain('BV1xx411c7mD');
      expect(copied).not.toContain('secret-cookie');
      await page.getByRole('button', { name: '反馈问题' }).click();
      expect(await page.evaluate(() => (window as unknown as { feedbackUrl: string }).feedbackUrl)).toBe(
        'https://github.com/Yuelioi/bdl/issues/new/choose',
      );
      await page.evaluate(() => {
        (window as unknown as { failCopy: boolean }).failCopy = true;
      });
      await page.getByRole('button', { name: '已复制' }).click();
      await expect(page.getByRole('button', { name: '复制诊断信息' })).toBeEnabled();
      await summary.click();
      await expect(page.locator('pre')).not.toBeVisible();
      await page.getByRole('button', { name: '调整解析节奏' }).click();
      await expect(page.getByRole('combobox', { name: '翻页间隔', exact: true })).toBeVisible();
    });
  }
}

for (const device of ['desktop', 'phone'] as const) {
  test(`library failure chain ${device}`, async ({ page }) => {
    await page.setViewportSize({ width: device === 'phone' ? 375 : 1280, height: 800 });
    await installTauriMock(page, 'light', true, true);
    await page.addInitScript(
      ({ phone }) => {
        if (phone) Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' });
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
          if (cmd === 'account_library_list' || cmd === 'parse_create_source')
            throw { code: 'bilibili_api_error', message: '加载失败', detail: 'HTTP 429; token=secret-value' };
          return invoke(cmd, args);
        };
      },
      { phone: device === 'phone' },
    );
    await page.goto('/');
    await page.getByRole('button', { name: device === 'phone' ? '收藏' : '收藏 视频与合集', exact: true }).click();
    for (const category of device === 'phone' ? ['收藏', '订阅', '待看'] : ['我的收藏', '订阅合集', '稍后再看']) {
      await page.getByRole('tab', { name: new RegExp(category) }).click();
      await expect(page.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
      await page.getByText('错误详情', { exact: true }).click();
      await expect(page.locator('pre')).toBeVisible();
      await expect(page.locator('pre')).toContainText('HTTP 429');
      await expect(page.locator('pre')).not.toContainText('secret-value');
    }
  });
}

test('pagination and background keep real causes from transport to controls', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
      attempts?: number;
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.attempts = 0;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'selection_enqueue_batch') target.attempts!++;
      if (cmd === 'parse_load_more' || cmd === 'selection_enqueue_batch')
        throw {
          code: 'bilibili_api_error',
          message: '操作失败',
          detail: 'HTTP 429: retry later; SESSDATA=hidden-cookie',
        };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('favorite:fixture');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '继续解析', exact: true }).click();
  await expect(page.getByRole('button', { name: '复制诊断信息' })).toBeEnabled();
  await page.getByText('错误详情', { exact: true }).click();
  await expect(page.locator('pre')).toContainText('HTTP 429');
  await downloadAll(page);
  const status = page.getByRole('region', { name: '后台添加下载' });
  await status.getByRole('button', { name: '查看详情' }).click();
  const dialog = page.getByRole('dialog', { name: '添加下载任务' });
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('pre')).toContainText('HTTP 429');
  await expect(dialog.locator('pre')).not.toContainText('hidden-cookie');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.getByText('错误详情', { exact: true })).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { attempts: number }).attempts)).toBe(1);
});

test('recent failure report survives page changes and can be cleared', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      exportedErrors?: string;
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
    };
    const records: Array<Record<string, unknown>> = [];
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'diagnostics_record_operation_error') {
        const value = args as { command: string; error: Record<string, unknown> };
        records.unshift({
          id: records.length + 1,
          command: value.command,
          ...value.error,
          environment: {},
          created_at: new Date().toISOString(),
        });
        return records.length;
      }
      if (cmd === 'diagnostics_operation_errors') return records;
      if (cmd === 'maintenance_log_usage')
        return {
          log_count: records.length,
          log_bytes: 100,
          cleanable_log_count: records.length,
          diagnostic_files: 0,
          diagnostic_bytes: 0,
        };
      if (cmd === 'maintenance_cleanup_logs') {
        records.length = 0;
        return { removed_logs: 1, task_ids: [] };
      }
      if (cmd === 'diagnostics_export') {
        target.exportedErrors = JSON.stringify(records);
        return { path: 'fixture-diagnostics.json', saved: true };
      }
      if (cmd === 'parse_create_source')
        throw { code: 'bilibili_api_error', message: '失败', detail: 'API diagnostic sentinel; token=do-not-copy' };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await expect(page.getByRole('button', { name: '复制诊断信息' })).toBeEnabled();
  await page.getByRole('button', { name: '设置 偏好与维护' }).click();
  await selectSettingsSection(page, '高级');
  await page.getByText('存储与诊断', { exact: true }).click();
  await page.getByText('最近的操作错误', { exact: true }).click();
  await page.getByText('错误详情', { exact: true }).click();
  await expect(page.locator('pre')).toContainText('API diagnostic sentinel');
  await expect(page.locator('pre')).not.toContainText('do-not-copy');
  await page.getByRole('button', { name: '导出全部诊断', exact: true }).click();
  const exported = await page.evaluate(() => (window as unknown as { exportedErrors: string }).exportedErrors);
  expect(exported).toContain('API diagnostic sentinel');
  expect(exported).not.toContain('do-not-copy');
  await page.getByRole('button', { name: '清理日志', exact: true }).click();
  await page
    .getByRole('dialog', { name: '清理日志', exact: true })
    .getByRole('button', { name: '确认清理', exact: true })
    .click();
  await expect(page.getByText('最近的操作错误', { exact: true })).toHaveCount(0);
});

test('size estimation failure is inspectable without disabling download', async ({ page }) => {
  await installTauriMock(page, 'light');
  await page.addInitScript(() => {
    const target = window as unknown as {
      __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
    };
    const invoke = target.__TAURI_INTERNALS__.invoke;
    target.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'selection_estimate_size')
        throw { code: 'bilibili_api_error', message: '解析失败', detail: 'estimate-cause-sentinel' };
      return invoke(cmd, args);
    };
  });
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '下载设置' });
  await expect(dialog.getByRole('button', { name: '复制诊断信息' })).toBeVisible();
  await dialog.getByText('错误详情', { exact: true }).click();
  await expect(dialog.locator('pre')).toContainText('estimate-cause-sentinel');
  await expect(dialog.getByRole('button', { name: '开始下载' })).toBeEnabled();
});
