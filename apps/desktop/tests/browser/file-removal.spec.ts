import { expect, test } from '@playwright/test';
import { installTauriMock, selectSettingsSection, observeCommands } from './fixtures';

test.describe('safe file removal', () => {
  test.use({ deviceScaleFactor: 2.25 });
  for (const theme of ['light', 'dark'] as const) {
    for (const device of ['desktop', 'tablet', 'phone'] as const) {
      test(`${theme} ${device} previews explicit selection and confirms deletion`, async ({ page }) => {
        await page.setViewportSize(
          device === 'desktop'
            ? { width: 1280, height: 800 }
            : device === 'tablet'
              ? { width: 568, height: 356 }
              : { width: 320, height: 844 },
        );
        if (device !== 'desktop')
          await page.addInitScript(() =>
            Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
          );
        await installTauriMock(page, theme, true, true);
        await page.addInitScript(() => {
          const target = window as unknown as {
            __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
          };
          let tasks = ['selected', 'unselected'].map((id) => ({
            id,
            title: id === 'selected' ? '待删除任务' : '需要保留的任务',
            source_id: 'video:fixture',
            status: 'completed',
            resources: [],
            output_path: `downloads/${'很长的中文下载目录/'.repeat(20)}${id}.mp4`,
            media_selection: null,
            scheduled_at: null,
            speed_limit_bytes_per_second: null,
          }));
          let selectedIds: string[] = [];
          let failedOnce = false;
          let tempRemoved = false;
          const invoke = target.__TAURI_INTERNALS__.invoke;
          target.__TAURI_INTERNALS__.invoke = async (command, args) => {
            if (command === 'queue_list') return tasks;
            if (command === 'queue_logs') return [];
            if (command === 'queue_delete_preview') {
              selectedIds = (args?.request as { task_ids: string[] }).task_ids;
              return {
                token: 'fixture-confirmation',
                task_ids: selectedIds,
                files: tasks.filter((t) => selectedIds.includes(t.id)).map((t) => t.output_path),
                file_count: selectedIds.length,
                total_bytes: 8192,
                preserved: ['其他任务仍在使用：shared.mp4'],
                roots: [],
              };
            }
            if (command === 'queue_delete_files') {
              if (!failedOnce) {
                failedOnce = true;
                throw {
                  code: 'file_in_use',
                  message: '文件被占用，请关闭播放器后重新确认',
                  detail:
                    '[stage=file_cleanup code=file_in_use] 打开待删除文件失败：C:/downloads/selected.mp4；os_error=32\nCookie: SESSDATA=private-cookie',
                };
              }
              tasks = tasks.filter((t) => !selectedIds.includes(t.id));
              return { updated: [], removed: selectedIds, failed: [] };
            }
            if (command === 'maintenance_cleanup_cache') {
              if (tempRemoved && !args?.treeUri) return { removed_files: 0, removed_bytes: 0, unverified_exports: 0 };
              if (args?.treeUri === 'content://old/videos')
                return { removed_files: 1, removed_bytes: 8192, unverified_exports: 0 };
              return {
                removed_files: 1,
                removed_bytes: 1024,
                unverified_exports: /Android/.test(navigator.userAgent) ? 1 : 0,
              };
            }
            if (command === 'mobile_pick_export_directory') {
              if (args?.persist !== false) throw new Error('Cleanup folder selection must be temporary');
              return { tree_uri: 'content://old/videos', display_name: '旧视频' };
            }
            if (command === 'maintenance_temp_preview' && tempRemoved) {
              return {
                token: 'empty',
                task_ids: [],
                files: [],
                file_count: 0,
                total_bytes: 0,
                preserved: [],
                roots: ['downloads'],
              };
            }
            if (command === 'maintenance_temp_preview')
              return {
                token: 'temp-confirmation',
                task_ids: [],
                files: ['downloads/orphan.video.m4s.bdlpart.seg0'],
                file_count: 1,
                total_bytes: 4096,
                preserved: ['仍有任务使用的文件'],
                roots: ['downloads'],
              };
            if (command === 'maintenance_cleanup_temp') {
              tempRemoved = true;
              return { removed_files: 1, removed_bytes: 4096, unverified_exports: 0 };
            }
            return invoke(command, args);
          };
        });
        await page.goto('/');
        const calls = await observeCommands(page, [
          'queue_delete_preview',
          'queue_delete_files',
          'maintenance_temp_preview',
          'maintenance_cleanup_temp',
          'maintenance_cleanup_cache',
        ]);
        await page.getByRole('button', { name: /传输/ }).click();
        await page.getByRole('tab', { name: /已完成/ }).click();
        const row = page
          .getByRole('list', { name: '传输任务', includeHidden: true })
          .getByRole('listitem', { includeHidden: true })
          .filter({ hasText: '待删除任务' });
        await row.getByRole('button', { name: '进入 待删除任务' }).click();
        await page.getByRole('button', { name: '删除任务', exact: true }).click();
        await page.getByRole('menuitem', { name: '删除任务及文件', exact: true }).click();
        const dialog = page.getByRole('dialog', { name: '删除任务及文件', exact: true });
        await expect(dialog.getByRole('button', { name: '确认删除任务及文件', exact: true })).toBeEnabled();
        expect(await calls('queue_delete_files')).toHaveLength(0);
        await dialog.getByRole('button', { name: '取消', exact: true }).click();
        await expect(dialog).toBeHidden();
        expect(await calls('queue_delete_files')).toHaveLength(0);
        await page.getByRole('button', { name: '返回传输' }).click();

        await row.getByRole('checkbox').check();
        await page.getByRole('button', { name: '批量操作', exact: true }).click();
        await page.getByRole('menuitem', { name: '删除所选任务及文件', exact: true }).click();
        await dialog.getByText('查看将删除的文件', { exact: true }).click();
        await expect(dialog.getByText(/selected.mp4/, { exact: false })).toBeVisible();
        await dialog.getByRole('button', { name: '确认删除任务及文件', exact: true }).click();
        await dialog.getByText('错误详情', { exact: true }).click();
        await expect(dialog.getByText(/os_error=32/)).toBeVisible();
        await expect(dialog).not.toContainText('private-cookie');
        await expect(dialog.getByRole('button', { name: '复制错误信息', exact: true })).toBeVisible();
        await expect(dialog.getByRole('button', { name: '确认删除任务及文件', exact: true })).toBeDisabled();
        await expect(row).toBeVisible();
        await dialog.getByRole('button', { name: '重新查看文件', exact: true }).click();
        await dialog.getByRole('button', { name: '确认删除任务及文件', exact: true }).click();
        await expect(dialog).toBeHidden();
        await expect(row).toHaveCount(0);
        await expect(page.getByText('需要保留的任务', { exact: true })).toBeVisible();
        const previews = await calls('queue_delete_preview');
        expect(previews.map((args) => args.request.task_ids)).toEqual([['selected'], ['selected'], ['selected']]);
        expect(await calls('queue_delete_files')).toHaveLength(2);
        if (device !== 'phone') {
          await page.getByRole('button', { name: /^设置(?: 偏好与维护)?$/ }).click();
          await selectSettingsSection(page, '高级');
          await page.getByText('存储与诊断', { exact: true }).click();
        } else {
          await page
            .getByRole('navigation', { name: '主导航' })
            .getByRole('button', { name: '我的', exact: true })
            .click();
          await page.getByRole('button', { name: '存储与诊断', exact: true }).click();
        }
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        const cleanup = page.getByRole('dialog', { name: '清理下载临时文件', exact: true });
        await expect(cleanup.getByRole('button', { name: '确认清理', exact: true })).toBeEnabled();
        await cleanup.getByRole('button', { name: '取消', exact: true }).click();
        expect(await calls('maintenance_cleanup_temp')).toHaveLength(0);
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        await cleanup.getByRole('button', { name: '确认清理', exact: true }).click();
        await expect(cleanup).toBeHidden();
        expect(await calls('maintenance_cleanup_temp')).toHaveLength(1);
        if (device !== 'desktop') {
          await page.getByRole('button', { name: '选择原保存文件夹' }).click();
          await expect
            .poll(async () => (await calls('maintenance_cleanup_cache')).at(-1))
            .toMatchObject({ treeUri: 'content://old/videos' });
          await expect(page.getByRole('button', { name: '选择原保存文件夹' })).toHaveCount(0);
        }
        await page.getByRole('button', { name: '开始清理', exact: true }).click();
        await expect.poll(() => calls('maintenance_temp_preview')).toHaveLength(3);
        await expect(cleanup).toBeHidden();
        expect(await calls('maintenance_cleanup_temp')).toHaveLength(1);
      });
    }
  }
});
