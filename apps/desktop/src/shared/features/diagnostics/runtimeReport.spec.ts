import { invoke } from '@tauri-apps/api/core';
import { describe, expect, it, vi } from 'vitest';
import { runtimeChecks } from '../../api/tauri';
import { runtimeReport, runtimeReportText } from './runtimeReport';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const settings = {
  proxy_mode: 'direct', concurrent_tasks: 2, segment_count: 4, retry_count: 3, log_level: 'info',
  download_dir: '/private-folder', ffmpeg_path: null, proxy_url: 'https://private-proxy',
};

async function check(responses: Record<string, unknown>) {
  vi.mocked(invoke).mockImplementation(async command => {
    if (!(command in responses)) throw new Error('private-error');
    return responses[command];
  });
  const report = runtimeReport(await runtimeChecks());
  const text = runtimeReportText(report);
  expect(text).not.toContain('private-');
  const commands = vi.mocked(invoke).mock.calls.map(([command]) => command);
  expect(commands).not.toContain('diagnostics_record_operation_error');
  expect(commands).not.toContain('account_verify');
  return text;
}

describe('local self-checks', () => {
  it('distinguishes failed checks from signed out or missing FFmpeg', async () => {
    const text = await check({
      runtime_environment: { os: 'macos', webview_version: '620.1' }, settings_get: settings,
    });
    expect(text).toContain('WebKit：620.1');
    expect(text).toContain('读取失败');
    expect(text).toContain('未能检查');
    expect(text).not.toMatch(/未登录|未找到/);
  });

  it('does not probe default paths when saved settings cannot be read', async () => {
    const text = await check({
      runtime_environment: { os: 'windows' }, account_get: { logged_in: true, name: 'private-user' },
    });
    expect(text).toContain('已登录');
    expect(text).toContain('读取失败');
    expect(invoke).not.toHaveBeenCalledWith('environment_health', expect.anything());
  });

  it('keeps Android document selection separate from desktop writability', async () => {
    const text = await check({
      runtime_environment: { os: 'android' }, account_get: { logged_in: false }, settings_get: settings,
    });
    expect(text).toContain('尚未选择');
    expect(text).not.toContain('可写');
    expect(invoke).not.toHaveBeenCalledWith('environment_health', expect.anything());
  });

  it.each([
    ['ready', 'ffmpeg version n8.1.2-private-build', 'n8.1.2'],
    ['ready', 'ffmpeg version N-123456-gabcdef private-name', 'N-123456'],
    ['ready', 'ffmpeg version private-user@example.com', '可用'],
    ['invalid', null, '无法运行'],
  ])('exposes only a recognized version or status for %s with %s', async (status, version, expected) => {
    const text = await check({
      runtime_environment: { os: 'linux' }, account_get: { logged_in: false }, settings_get: settings,
      environment_health: {
        ffmpeg: { status, version, source: 'system', path: '/private-ffmpeg', message: 'private-details' },
        download_directory: { status: 'unwritable', path: '/private-folder' },
      },
    });
    expect(text).toContain(expected);
    expect(text).toContain('系统路径');
    expect(text).toContain('无法写入');
  });
});
