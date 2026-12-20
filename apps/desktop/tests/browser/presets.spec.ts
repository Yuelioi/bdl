import { expect, test } from '@playwright/test';
import {
  installTauriMock,
  confirmDownload,
  selectSettingsSection,
  openPresetSettings,
  openCurrentPresetEditor,
  installPresetPersistence,
} from './fixtures';

for (const theme of ['light', 'dark'] as const) {
  test(`settings cleanup ${theme} desktop media and direct attachments`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);

    await selectSettingsSection(page, '下载');
    await page.getByRole('combobox', { name: '视频画质', exact: true }).click();
    await page.getByRole('option', { name: '1080P', exact: true }).click();
    await page.getByRole('button', { name: '保存', exact: true }).click();
    await selectSettingsSection(page, '预设');
    await page.getByRole('button', { name: '设为默认 下载全部资源', exact: true }).click();
    await selectSettingsSection(page, '下载');
    await expect(page.getByRole('combobox', { name: '视频画质', exact: true })).toContainText('1080P');
    await selectSettingsSection(page, '预设');
    await page.getByRole('button', { name: '设为默认 快速下载', exact: true }).click();
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });

    const globalSwitch = editor.getByRole('switch', { name: '使用全局影音偏好设置', exact: true });
    await expect(globalSwitch).toBeChecked();
    await expect(editor.getByRole('combobox', { name: '视频画质', exact: true })).toBeDisabled();
    await globalSwitch.click();
    await expect(editor.getByRole('combobox', { name: '视频画质', exact: true })).toBeEnabled();
    await editor.getByRole('combobox', { name: '视频画质', exact: true }).click();
    await page.getByRole('option', { name: '4K', exact: true }).click();
    await editor.getByRole('combobox', { name: '视频编码', exact: true }).click();
    await page.getByRole('option', { name: 'HEVC / H.265', exact: true }).click();
    const missingPolicy = editor.getByRole('combobox', { name: '指定档位不可用时', exact: true });
    await expect(missingPolicy).toContainText('允许自动换档');
    await missingPolicy.click();
    await page.getByRole('option', { name: '不换档', exact: true }).click();

    const cover = editor.getByRole('checkbox', { name: '下载封面', exact: true });
    await cover.focus();
    await page.keyboard.press('Space');
    await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();

    await editor.getByRole('tab', { name: '封装', exact: true }).click();
    const embed = editor.getByRole('checkbox', { name: '嵌入字幕', exact: true });
    await embed.focus();
    await page.keyboard.press('Space');
    const format = editor.getByRole('combobox', { name: '封装格式', exact: true });
    await expect(format).toContainText('MKV');
    await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
    await format.click();
    await page.getByRole('option', { name: 'MP4', exact: true }).click();
    await expect(embed).not.toBeChecked();
    await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).not.toBeChecked();
    await embed.check();
    await page.setViewportSize({ width: 900, height: 700 });
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await expect(page.getByText('有未保存的修改')).toHaveCount(0);
    await expect(page.getByRole('button', { name: '恢复默认', exact: true })).toHaveCount(0);

    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
    expect(saved.download_presets.find((p: { id: string }) => p.id === 'video').workflow).toMatchObject({
      container: 'mkv',
      cover: { enabled: true, save: true, embed: false },
      subtitles: { enabled: true, save: true, embed: true },
      use_global_media_preferences: false,
      quality: '120',
      missing_quality_policy: 'skip',
      media_preferences: {
        video: [],
        audio: [],
        video_codecs: ['hevc', 'avc', 'av1'],
      },
    });
    await expect(page.getByRole('listitem', { name: '快速下载', exact: true })).toContainText('4K HEVC / H.265');
    await expect(page.getByRole('listitem', { name: '快速下载', exact: true })).toContainText('不换档');

    // Navigate back to Parse and confirm DownloadDialog inherits the edited preset settings.
    await page.getByRole('button', { name: /解析/ }).first().click();
    await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
    await page.getByRole('button', { name: '开始解析' }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    await expect(dialog.getByRole('switch', { name: '使用全局影音偏好设置', exact: true })).not.toBeChecked();
    await expect(dialog.getByRole('combobox', { name: '视频画质', exact: true })).toContainText('4K');
    await expect(dialog.getByRole('combobox', { name: '视频编码', exact: true })).toContainText('HEVC / H.265');
    await expect(dialog.getByRole('combobox', { name: '指定档位不可用时', exact: true })).toContainText('不换档');
  });

  test(`settings cleanup ${theme} one-time download options`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 });
    await installTauriMock(page, theme);
    await page.addInitScript(() => {
      const target = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
        __CLEAN_REQUEST__?: unknown;
      };
      const invoke = target.__TAURI_INTERNALS__.invoke;
      target.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'selection_submit_tasks') target.__CLEAN_REQUEST__ = args?.request;
        return invoke(command, args);
      };
    });
    await page.goto('/');
    await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
    await page.getByRole('button', { name: '开始解析' }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '下载设置' });

    await expect(dialog.getByRole('checkbox', { name: '记住本次选择' })).toHaveCount(0);
    await dialog.getByRole('combobox', { name: /^下载预设/ }).click();
    await page.getByRole('option', { name: '封装 MKV（视频+字幕）', exact: true }).click();
    await expect(dialog.getByLabel('本次输出预览')).toContainText('内含字幕');
    await page.setViewportSize({ width: 900, height: 700 });
    await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __CLEAN_REQUEST__?: unknown }).__CLEAN_REQUEST__))
      .toMatchObject({ download_preset_id: 'mkv' });
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`settings cleanup ${theme} mobile attachments and MKV`, async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 844 });
    await page.addInitScript(() =>
      Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
    );
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);

    await page.getByRole('button', { name: '设为默认 封装 MKV（视频+字幕）', exact: true }).click();
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });

    await editor.getByRole('tab', { name: '封装', exact: true }).click();
    const embed = editor.getByRole('checkbox', { name: '嵌入字幕', exact: true });
    await expect(embed).toBeChecked();
    await embed.uncheck();
    await expect(embed).toBeDisabled();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByRole('checkbox', { name: '保存独立字幕', exact: true }).check();
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await page.getByRole('button', { name: '返回我的', exact: true }).click();
    await page.getByRole('button', { name: '速度与续传', exact: true }).click();
    await expect(page.getByRole('combobox', { name: '单任务分段数', exact: true })).toBeEnabled();
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
    expect(saved.download_presets.find((p: { id: string }) => p.id === 'mkv').workflow.subtitles).toMatchObject({
      enabled: true,
      save: true,
      embed: false,
    });
  });
}

for (const [format, width, theme, danmakuFormat] of [
  ['m4s', 1280, 'light', 'HTML（离线播放）'],
  ['mp3', 900, 'dark', 'SRT（字幕显示）'],
  ['mp3', 375, 'light', 'ASS（滚动弹幕）'],
] as const) {
  test(`download recipe remembers ${format} at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    if (width === 375)
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'userAgent', { value: 'Mozilla/5.0 (Linux; Android 12) Mobile' }),
      );
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    if (width === 375)
      await page.addInitScript(() => {
        const target = window as unknown as {
          __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        };
        const invoke = target.__TAURI_INTERNALS__.invoke;
        target.__TAURI_INTERNALS__.invoke = async (command, args) => {
          const result = await invoke(command, args);
          return command === 'settings_get'
            ? {
                ...(result as object),
                document_tree_output: { tree_uri: 'content://fixture/downloads', display_name: '下载' },
              }
            : result;
        };
      });
    await page.goto('/');
    await openPresetSettings(page);
    await page.getByRole('button', { name: '新增预设', exact: true }).click();
    const editor = page.getByRole('dialog', { name: '新增预设', exact: true });
    await editor.getByRole('textbox', { name: '预设名称', exact: true }).fill('我的音频与字幕');
    await editor.getByRole('checkbox', { name: '下载视频', exact: true }).uncheck();
    await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();
    await editor.getByRole('checkbox', { name: '下载弹幕', exact: true }).check();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
    await page.getByRole('option', { name: format === 'm4s' ? '不转换（m4s）' : '转为 MP3', exact: true }).click();
    if (format === 'mp3') {
      await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
      await expect(editor.getByRole('checkbox', { name: '下载封面', exact: true })).toBeChecked();
      await editor.getByRole('checkbox', { name: '保存独立封面', exact: true }).uncheck();
      await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
      await page.getByRole('option', { name: '不转换（m4s）', exact: true }).click();
      await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).toBeHidden();
      await expect(editor.getByRole('checkbox', { name: '保存独立封面', exact: true })).toBeChecked();
      await editor.getByRole('combobox', { name: '独立音频格式', exact: true }).click();
      await page.getByRole('option', { name: '转为 MP3', exact: true }).click();
      await expect(editor.getByRole('checkbox', { name: '嵌入封面', exact: true })).not.toBeChecked();
      await editor.getByRole('checkbox', { name: '嵌入封面', exact: true }).check();
      await editor.getByRole('checkbox', { name: '保存独立封面', exact: true }).uncheck();
    }
    await editor.getByRole('combobox', { name: '字幕格式', exact: true }).click();
    await page.getByRole('option', { name: 'ASS', exact: true }).click();
    await editor.getByRole('combobox', { name: '弹幕格式', exact: true }).click();
    await page.getByRole('option', { name: danmakuFormat, exact: true }).click();
    await editor.getByRole('checkbox', { name: '额外保留原始弹幕（XML）', exact: true }).check();
    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await expect(editor).not.toBeVisible();
    await page.getByRole('button', { name: '设为默认 我的音频与字幕', exact: true }).click();
    const desktopParse = page.getByRole('button', { name: /^解析(?: 添加与选择| · Ctrl\+1)$/ });
    if (await desktopParse.isVisible()) await desktopParse.click();
    else
      await page.getByRole('navigation', { name: '主导航' }).getByRole('button', { name: '解析', exact: true }).click();
    const openDownload = async () => {
      await page.getByLabel('链接或 BV / AV').fill('BV1xx411c7mD');
      await page.getByRole('button', { name: '开始解析' }).click();
      const downloadSettings = page.getByRole('button', { name: '下载视频', exact: true });
      await expect(downloadSettings).toBeEnabled();
      await downloadSettings.click();
    };
    await openDownload();
    const dialog = page.getByRole('dialog', { name: '下载设置' });
    const preset = dialog.getByRole('combobox', { name: /^下载预设/ });
    await expect(preset).toContainText('我的音频与字幕');
    await dialog.getByRole('button', { name: '取消', exact: true }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    await expect(preset).toContainText('我的音频与字幕');
    await dialog.getByRole('button', { name: '开始下载', exact: true }).click();
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings')!));
    const selected = saved.download_presets.find((p: { id: string }) => p.id === saved.selected_download_preset);
    expect(selected).toMatchObject({
      name: '我的音频与字幕',
      workflow: {
        video: { enabled: false },
        audio: { enabled: true, format },
        subtitles: { enabled: true, format: 'ass' },
        danmaku: { enabled: true, format: danmakuFormat.split('（')[0].toLowerCase(), retain_original: true },
      },
    });
    if (format === 'mp3') expect(selected.workflow.cover).toMatchObject({ embed: true, save: false });
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __FORMAT_REQUEST__: unknown }).__FORMAT_REQUEST__))
      .toMatchObject({ download_preset_id: saved.selected_download_preset });
    await page.reload();
    await openDownload();
    await expect(preset).toContainText('我的音频与字幕');
    await preset.click();
    await page.getByRole('option', { name: '快速下载', exact: true }).click();
    await dialog.getByRole('button', { name: '取消', exact: true }).click();
    await page.getByRole('button', { name: '下载视频', exact: true }).click();
    await expect(preset).toContainText('我的音频与字幕');
    await preset.click();
    await page.getByRole('option', { name: '快速下载', exact: true }).click();
    await confirmDownload(page);
    await expect(dialog).toBeHidden();
    await page.reload();
    await openDownload();
    await expect(preset).toContainText('快速下载');
  });
}

test('custom preset creation validates names and deleting the default selects a saved fallback', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await installTauriMock(page, 'light');
  await installPresetPersistence(page);
  await page.goto('/');
  await openPresetSettings(page);
  await page.getByRole('button', { name: '新增预设', exact: true }).click();
  const editor = page.getByRole('dialog', { name: '新增预设', exact: true });
  const name = editor.getByRole('textbox', { name: '预设名称', exact: true });
  const save = editor.getByRole('button', { name: '保存预设', exact: true });
  await name.fill('快速下载');
  await expect(save).toBeDisabled();
  await name.fill('');
  await expect(save).toBeDisabled();
  await name.fill('学习字幕');
  await editor.getByRole('checkbox', { name: '下载视频', exact: true }).uncheck();
  await editor.getByRole('checkbox', { name: '下载音频', exact: true }).uncheck();
  await expect(save).toBeDisabled();
  await editor.getByRole('checkbox', { name: '下载字幕', exact: true }).check();
  await save.click();
  await expect(editor).not.toBeVisible();
  await page.getByRole('button', { name: '设为默认 学习字幕', exact: true }).click();
  await openCurrentPresetEditor(page);
  const editing = page.getByRole('dialog', { name: '编辑预设', exact: true });
  await editing.getByRole('textbox', { name: '预设名称', exact: true }).fill('取消不改');
  await page.keyboard.press('Escape');
  await expect(editing).not.toBeVisible();
  const unchanged = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings')!));
  expect(
    unchanged.download_presets.find((p: { id: string }) => p.id === unchanged.selected_download_preset),
  ).toMatchObject({
    name: '学习字幕',
    workflow: { subtitles: { enabled: true, format: 'srt' } },
  });
  await page
    .getByRole('region', { name: '预设管理', exact: true })
    .getByRole('button', { name: '删除预设 学习字幕', exact: true })
    .click();
  const after = await page.evaluate(() => JSON.parse(localStorage.getItem('fixture-download-settings') || '{}'));
  expect(after.selected_download_preset).toBe('video');
  expect(after.download_presets.some((p: { name: string }) => p.name === '学习字幕')).toBe(false);
});

for (const [width, theme] of [
  [390, 'light'],
  [1280, 'dark'],
] as const) {
  test(`NFO preset configuration ${width} ${theme}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 });
    await installTauriMock(page, theme);
    await installPresetPersistence(page);
    await page.goto('/');
    await openPresetSettings(page);
    await openCurrentPresetEditor(page);
    const editor = page.getByRole('dialog', { name: '编辑预设', exact: true });
    await editor.getByRole('checkbox', { name: '生成 NFO', exact: true }).check();

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await editor.getByLabel('NFO 标题模板', { exact: true }).fill('{video_title} - {part_title}');
    await editor.getByRole('textbox', { name: /^自定义标签/ }).fill('教程, 收藏');
    await editor.getByRole('checkbox', { name: '将 UP 主加入人物列表' }).check();
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByRole('textbox', { name: '排序标题', exact: true }).fill('排序：');
    await editor.getByRole('button', { name: '排序标题：插入变量', exact: true }).focus();
    await page.keyboard.press('Enter');
    await page.locator('[data-variable="part_index:03"]').click();
    await page.keyboard.press('Escape');

    await expect(editor.getByRole('textbox', { name: '排序标题', exact: true })).toHaveValue('排序：{part_index:03}');
    await editor.getByRole('textbox', { name: '作品集名称', exact: true }).fill('{video_title}');
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByText('模板变量与示例', { exact: true }).click();

    await editor.getByRole('button', { name: '保存预设', exact: true }).click();
    await openCurrentPresetEditor(page);

    await editor.getByRole('tab', { name: '转换', exact: true }).click();
    await expect(editor.getByRole('textbox', { name: /^自定义标签/ })).toHaveValue('教程, 收藏');
    await expect(editor.getByRole('checkbox', { name: '将 UP 主加入人物列表' })).toBeChecked();
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await expect(editor.getByRole('textbox', { name: '排序标题', exact: true })).toHaveValue('排序：{part_index:03}');
    await editor.getByText('进阶字段：排序、作品集与制作信息', { exact: true }).click();
    await editor.getByText('套用展示方案', { exact: true }).click();
    await editor.getByRole('combobox', { name: 'NFO 展示方案', exact: true }).click();
    await page.getByRole('option', { name: '多 P 视频归组', exact: true }).click();
    await editor.getByRole('button', { name: '套用方案', exact: true }).click();
    await expect(editor.getByLabel('NFO 标题模板', { exact: true })).toHaveValue(
      '{video_title} - P{part_index} - {part_title}',
    );

    await editor.getByLabel('NFO 标题模板', { exact: true }).fill('{unknown}');
    await expect(editor.getByRole('button', { name: '保存预设', exact: true })).toBeDisabled();
  });
}
