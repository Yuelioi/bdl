import { expect, test, type Page } from '@playwright/test';
import type { StreamFormat } from '../../src/shared/api/dto';
import type { SelectionCreateTasksRequest } from '../../src/shared/api/tauri';
import { installTauriMock } from './fixtures';

const track = (quality: number, codec: StreamFormat['key']['codec'], bandwidth: number, preferred = false): StreamFormat => ({
  key: { quality, codec, bandwidth },
  kind: quality > 1000 ? 'audio' : 'video',
  details: quality > 1000
    ? { width: null, height: null, frame_rate: null, size: null }
    : { width: quality === 125 ? 1920 : 3840, height: quality === 125 ? 1080 : 2160, frame_rate: '60000/1001', size: 43_000_000 },
  preferred, selectable: true,
});

type Mock = {
  __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
  queries: number;
  request?: SelectionCreateTasksRequest;
  clipboard?: string;
  cancelled?: string;
  mode?: string;
};

async function single(page: Page, mobile = false) {
  if (mobile) {
    await page.setViewportSize({ width: 360, height: 800 });
    await page.addInitScript(() => Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }));
  }
  await installTauriMock(page, mobile ? 'dark' : 'light');
  await page.addInitScript(formats => {
    const target = window as unknown as Mock;
    const api = target.__TAURI_INTERNALS__;
    const invoke = api.invoke;
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: async (text: string) => { target.clipboard = text; } },
    });
    target.queries = 0;
    api.invoke = async (name, args) => {
      if (name === 'inspect_media_streams') {
        target.queries++;
        if (target.mode === 'hdr4k') return formats.map(f => f.key.quality === 125
          ? { ...f, details: { ...f.details, width: 3840, height: 2160 } } : f);
        if (target.mode === 'empty') return [];
        if (target.mode === 'failed') throw { code: 'test', message: '请求失败，请稍后刷新' };
        if (target.mode === 'loading') return new Promise(() => {});
        if (target.mode === 'changed') return formats.filter(f => f.key.codec !== 'av1');
        return formats;
      }
      if (name === 'parse_cancel') { target.cancelled = args?.sourceId as string; return; }
      if (name === 'mobile_pick_export_directory') return { tree_uri: 'content://directory', display_name: 'Movies' };
      if (name === 'selection_submit_tasks') target.request = args?.request as SelectionCreateTasksRequest;
      return invoke(name, args);
    };
  }, [
    track(125, 'hevc', 7_200_000, true), track(120, 'hevc', 12_000_000), track(120, 'av1', 8_000_000),
    track(30251, 'flac', 1_411_000), track(30280, 'aac', 192_000, true),
  ]);
  await page.goto('/');
  await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
  await page.getByRole('button', { name: '开始解析' }).click();
  const entry = page.getByRole('button', { name: '媒体流详情' });
  await expect(entry).toBeVisible();
  await expect(page.getByRole('button', { name: '下载视频', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as Mock).queries)).toBe(0);
  await entry.click();
  return page.getByRole('dialog', { name: '媒体流详情' });
}

test('single video inspects on demand and submits only the exact tracks selected', async ({ page }) => {
  const dialog = await single(page);
  await expect(dialog.getByRole('button', { name: /HDR/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(dialog.getByRole('button', { name: /HDR/ })).toContainText(/1920×1080.*59.94/);
  await expect(dialog.getByRole('button', { name: /4K.*AV1/ })).toContainText('3840×2160');
  await dialog.getByRole('button', { name: /AV1/ }).click();
  await dialog.getByRole('button', { name: /FLAC/ }).click();
  await dialog.getByRole('button', { name: '复制信息' }).click();
  const copied = await page.evaluate(() => (window as unknown as Mock).clipboard);
  expect(copied).toContain('AV1');
  expect(copied).toContain('FLAC');
  expect(copied).not.toMatch(/https?:|cookie|referer/i);
  await dialog.getByRole('button', { name: '刷新' }).click();
  await expect(dialog.getByRole('button', { name: /AV1/ })).toHaveAttribute('aria-pressed', 'true');
  await dialog.getByRole('button', { name: '下载所选流' }).click();
  await expect(dialog).toBeHidden();
  const request = await page.evaluate(() => (window as unknown as Mock).request);
  expect(request?.manual_streams).toEqual({
    part_id: 'part:video:fixture',
    video: { quality: 120, codec: 'av1', bandwidth: 8_000_000 },
    audio: { quality: 30251, codec: 'flac', bandwidth: 1_411_000 },
  });
  await page.getByRole('button', { name: '下载视频', exact: true }).click();
  await expect(page.getByRole('dialog', { name: '下载设置' })).toBeVisible();
});

test('phone can drop video and choose an Android destination for original audio', async ({ page }) => {
  const dialog = await single(page, true);
  const download = dialog.getByRole('button', { name: '下载所选流' });
  await expect(dialog.getByRole('button', { name: /HDR/ })).toBeVisible();
  await dialog.getByRole('button', { name: /HDR/ }).click();
  await dialog.getByRole('button', { name: /AAC/ }).click();
  await expect(download).toBeDisabled();
  await dialog.getByRole('button', { name: /FLAC/ }).click();
  await expect(dialog.getByText(/仅音频/)).toBeVisible();
  await dialog.getByRole('button', { name: '选择目录' }).click();
  await expect(download).toBeEnabled();
  await download.click();
  await expect(dialog).toBeHidden();
  const request = await page.evaluate(() => (window as unknown as Mock).request);
  expect(request?.manual_streams?.video).toBeNull();
  expect(request?.manual_streams?.audio?.quality).toBe(30251);
  expect(request?.document_tree_output?.tree_uri).toBe('content://directory');
});

test('refresh handles missing tracks, errors and cancellation without submitting', async ({ page }) => {
  const dialog = await single(page);
  const refresh = async (mode: string) => {
    await page.evaluate(mode => { (window as unknown as Mock).mode = mode; }, mode);
    await dialog.getByRole('button', { name: '刷新' }).click();
  };
  await dialog.getByRole('button', { name: /AV1/ }).click();
  await refresh('changed');
  await expect(dialog.getByText(/部分已选流/)).toBeVisible();
  await expect(dialog.getByRole('button', { name: /HDR/ })).toHaveAttribute('aria-pressed', 'false');
  await refresh('hdr4k');
  await expect(dialog.getByRole('button', { name: /HDR/ })).toContainText('3840×2160');
  await refresh('empty');
  await expect(dialog.getByText(/没有可用的媒体流/)).toBeVisible();
  await refresh('failed');
  await expect(dialog.getByRole('status')).toBeVisible();
  await refresh('loading');
  await expect(dialog.getByText(/正在获取媒体流/)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect.poll(() => page.evaluate(() => (window as unknown as Mock).cancelled)).toBeTruthy();
  expect(await page.evaluate(() => (window as unknown as Mock).request)).toBeUndefined();
});
