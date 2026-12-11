import { afterEach, describe, expect, it, vi } from 'vitest'
import { diagnosticsEnvironment } from '../api/tauri'
import { captureDiagnosticEnvironment } from './diagnosticEnvironment'

vi.mock('../api/tauri', () => ({ diagnosticsEnvironment: vi.fn() }))
afterEach(() => { vi.resetAllMocks(); vi.unstubAllGlobals() })

describe('copied diagnostic environment', () => {
  it('uses native Android version and only includes safe download configuration', async () => {
    vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (Linux; Android 10) Chrome/130' })
    vi.mocked(diagnosticsEnvironment).mockResolvedValue({
      app_version: '0.8.4', os: 'android', arch: 'aarch64', device_info_available: true,
      device: { os_version: '16', android_sdk: 36, webview_version: '130.0' },
      segment_count: 11, concurrent_tasks: 7, retry_count: 9, proxy_mode: 'custom',
    })
    const text = await captureDiagnosticEnvironment()
    for (const value of ['android 16', 'aarch64', '36', '130.0', '0.8.4', '11', '7', '9']) {
      expect(text).toContain(value)
    }
    expect(text).toContain(navigator.userAgent)
  })

  it('still allows copying logs when native environment collection fails', async () => {
    vi.mocked(diagnosticsEnvironment).mockRejectedValue(new Error('fixture failure with private details'))
    const text = await captureDiagnosticEnvironment()
    expect(text).toContain(navigator.userAgent)
    expect(text).not.toContain('private details')
  })
})
