import { fillMissingDefaults } from '../utils/settingsDefaults'
import { useSettingsStore } from './settings'
import { settingsUpdate } from '../api/tauri'
vi.mock('../api/tauri', () => ({ settingsUpdate: vi.fn() }))
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { parseThemePreference, resolveEffectiveTheme, useThemeStore } from './theme'

describe('theme preference', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    const settings = useSettingsStore()
    settings.loaded = true
    vi.mocked(settingsUpdate).mockImplementation(async (changes) => fillMissingDefaults(useSettingsStore().saved, changes))
    document.documentElement.classList.remove('dark')
    delete document.documentElement.dataset.theme
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
  it('follows the operating system when preference is system', () => {
    expect(resolveEffectiveTheme('system', true)).toBe('dark')
    expect(resolveEffectiveTheme('system', false)).toBe('light')
  })

  it('keeps an explicit user choice regardless of the system', () => {
    expect(resolveEffectiveTheme('dark', false)).toBe('dark')
    expect(resolveEffectiveTheme('light', true)).toBe('light')
  })

  it('falls back to system for missing or damaged persisted values', () => {
    expect(parseThemePreference(null)).toBe('system')
    expect(parseThemePreference('sepia')).toBe('system')
  })

  it('persists and applies an explicit dark preference', async () => {
    const theme = useThemeStore()

    theme.setPreference('dark')

    await vi.waitFor(() => expect(useSettingsStore().saved.theme_preference).toBe('dark'))
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
  })

  it('reacts to operating-system changes while following the system', () => {
    const query = { matches: true, onchange: null } as MediaQueryList
    vi.stubGlobal('matchMedia', () => query)
    const theme = useThemeStore()

    theme.initialize()
    expect(theme.effectiveTheme).toBe('dark')
    query.onchange?.({ matches: false } as MediaQueryListEvent)

    expect(theme.effectiveTheme).toBe('light')
    expect(document.documentElement.dataset.theme).toBe('light')
  })

  it('removes the operating-system listener when disposed', () => {
    const query = { matches: false, onchange: null } as MediaQueryList
    vi.stubGlobal('matchMedia', () => query)
    const theme = useThemeStore()

    theme.initialize()
    theme.dispose()

    query.onchange?.({ matches: true } as MediaQueryListEvent)
    expect(theme.effectiveTheme).toBe('light')
    expect(theme.initialized).toBe(false)
  })
})
