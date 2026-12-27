import { version as packageVersion } from '../../../package.json'
import { fillMissingDefaults } from '../utils/settingsDefaults'
import { distributionUpdate, checkUpdate, openUpdateDownload } from '../api/updateSources'
vi.mock('../api/updateSources', async (original) => ({ ...await original<object>(), distributionUpdate: vi.fn(), checkUpdate: vi.fn(), openUpdateDownload: vi.fn() }))
import { useSettingsStore } from './settings'
import { settingsUpdate } from '../api/tauri'
vi.mock('../api/tauri', () => ({ settingsUpdate: vi.fn() }))
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const { relaunch } = vi.hoisted(() => ({ relaunch: vi.fn() }))
const check = vi.mocked(checkUpdate)

vi.mock('@tauri-apps/api/app', () => ({ getVersion: vi.fn().mockResolvedValue('1.2.3') }))
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch }))

import { useUpdateStore } from './update'

describe('update preferences', () => {
  beforeEach(() => {
    localStorage.clear()
    vi.mocked(distributionUpdate).mockReset().mockResolvedValue(site)
    vi.mocked(checkUpdate).mockReset()
    setActivePinia(createPinia())
    const settings = useSettingsStore()
    settings.loaded = true
    vi.mocked(settingsUpdate).mockImplementation(async (changes) => fillMissingDefaults(useSettingsStore().saved, changes))
    check.mockReset().mockResolvedValue(null)
    relaunch.mockReset()
    vi.mocked(openUpdateDownload).mockReset().mockResolvedValue(undefined)
  })

  it('does not check automatically by default', async () => {
    const update = useUpdateStore()
    expect(update.currentVersion).toBe(packageVersion)
    await update.initialize()
    expect(update.autoCheck).toBe(false)
    expect(check).not.toHaveBeenCalled()
    expect(update.currentVersion).toBe('1.2.3')
  })

  it('keeps version reporting but disables updater commands on unsupported platforms', async () => {
    useSettingsStore().saved.auto_check_updates = true
    const update = useUpdateStore()
    await update.initialize(false)

    expect(update.supported).toBe(false)
    expect(update.currentVersion).toBe('1.2.3')
    expect(update.autoCheck).toBe(false)
    expect(check).not.toHaveBeenCalled()
  })

  it('persists and immediately enables automatic checks', async () => {
    const update = useUpdateStore()
    await update.setAutoCheck(true)
    await vi.waitFor(() => expect(update.checked).toBe(true))
    expect(distributionUpdate).toHaveBeenCalledOnce()
    expect(check).not.toHaveBeenCalled()
    expect(useSettingsStore().saved.auto_check_updates).toBe(true)
  })

  it('checks Android releases and opens the APK without calling desktop installation', async () => {
    const url = 'https://github.com/Yuelioi/bdl/releases/download/v1.2.4/BDL-v1.2.4-android-arm64.apk'
    vi.mocked(distributionUpdate).mockResolvedValue({ ...site, release: {version:'1.2.4', fileName:'BDL-v1.2.4-android-arm64.apk'}, sources: [{ ...site.sources[0]!, delivery: {...site.sources[0]!.delivery, url} }] })
    const update = useUpdateStore()
    await update.initialize(false, true)
    expect(update.supported).toBe(true)
    expect(distributionUpdate).not.toHaveBeenCalled()
    await update.checkForUpdate()
    expect(distributionUpdate).toHaveBeenCalledOnce()
    expect(update.hasUpdate).toBe(true)
    await update.install()
    expect(openUpdateDownload).toHaveBeenCalledWith(url, undefined)
    expect(check).not.toHaveBeenCalled()
    expect(relaunch).not.toHaveBeenCalled()
    vi.mocked(distributionUpdate).mockResolvedValue({ ...site, release:{...site.release, version:'1.2.3'} })
    await update.checkForUpdate()
    expect(update.hasUpdate).toBe(false)
  })

  it('supports silent startup checks on Android when explicitly enabled', async () => {
    useSettingsStore().saved.auto_check_updates = true
    const update = useUpdateStore()
    await update.initialize(false, true)
    await vi.waitFor(() => expect(distributionUpdate).toHaveBeenCalledOnce())
    expect(check).not.toHaveBeenCalled()
  })

  it('keeps silent startup failures out of the interface', async () => {
    vi.mocked(distributionUpdate).mockRejectedValue(new Error('offline'))
    useSettingsStore().saved.auto_check_updates = true
    const update = useUpdateStore()
    await update.initialize()
    await vi.waitFor(() => expect(update.checking).toBe(false))
    expect(update.error).toBeNull()
  })

  it('keeps updater class instances callable after storing them', async () => {
    class PrivateUpdate {
      #installed = false

      close = vi.fn()
      version = '1.2.4'
      body = 'hotfix'

      async downloadAndInstall() {
        if (!this.#installed) this.#installed = true
      }
    }

    check.mockResolvedValue(new PrivateUpdate() as unknown as Awaited<ReturnType<typeof checkUpdate>>)
    const update = useUpdateStore()
    await update.initialize()
    await update.checkForUpdate()
    await update.install()

    expect(update.error).toBeNull()
    expect(relaunch).toHaveBeenCalledOnce()
  })
  const site = {
    release: { version: '1.2.4', fileName: 'BDL.exe' }, releaseNotes: '修复',
    sources: [
      { id: 'github', kind: 'github', label: 'GitHub', delivery: { mode: 'file', authenticationRequired: false, url: 'https://github.com/Yuelioi/bdl/releases/download/v1.2.4/BDL.exe' } },
      { id: 'mirror', kind: 'external_link', label: '加速', delivery: { mode: 'file', authenticationRequired: false, url: 'https://mirror.test/https://github.com/Yuelioi/bdl/releases/download/v1.2.4/BDL.exe' } },
      { id: 'path', kind: 'external_link', label: 'Path mirror', delivery: { mode: 'file', authenticationRequired: false, url: 'https://path-mirror.test/github.com/Yuelioi/bdl/releases/download/v1.2.4/BDL.exe' } },
    ],
  }
  it('uses the native updater for official and custom mirrors with saved network settings', async () => {
    vi.mocked(distributionUpdate).mockResolvedValue(site)
    vi.mocked(checkUpdate).mockResolvedValue(null)
    useSettingsStore().saved.proxy_url = 'http://127.0.0.1:7890'
    const update = useUpdateStore()
    await update.initialize()
    await update.loadSources()
    const mirrors = update.sourceOptions.filter(option => option.value.startsWith('official:'))
    expect(mirrors.map(option => option.value)).toEqual(['official:https://mirror.test/{url}', 'official:https://path-mirror.test/{path}'])
    update.setSource(mirrors[0]!.value)
    await update.checkForUpdate()
    expect(checkUpdate).not.toHaveBeenCalled()
    await update.install()
    expect(checkUpdate).toHaveBeenCalledWith('1.2.4', 'https://mirror.test/{url}')
    await update.install()
    expect(openUpdateDownload).toHaveBeenCalledWith(
      site.sources[1]!.delivery.url,
      { template: 'https://mirror.test/{url}', officialUrl: site.sources[0]!.delivery.url },
    )
    update.setSource(mirrors[1]!.value)
    await update.checkForUpdate()
    await update.install()
    await update.install()
    expect(openUpdateDownload).toHaveBeenLastCalledWith(site.sources[2]!.delivery.url, {
      template: 'https://path-mirror.test/{path}', officialUrl: site.sources[0]!.delivery.url,
    })
    vi.mocked(distributionUpdate).mockResolvedValue({ ...site, sources: site.sources.filter(source => source.id !== 'path') })
    await update.checkForUpdate()
    expect(update.hasUpdate).toBe(false)
    expect(update.error).toBeTruthy()
    expect(update.source).toBe(mirrors[1]!.value)
    expect(update.selectedSource).toBeUndefined()
    update.setSource('mirror')
    await update.checkForUpdate()
    expect(update.error).toBeTruthy()
    expect(update.packageUrl).toBeFalsy()
    expect(update.hasUpdate).toBe(false)
    update.setSource('mirror', 'https://custom.test/{url}')
    await update.checkForUpdate()
    await update.install()
    expect(checkUpdate).toHaveBeenLastCalledWith('1.2.4', 'https://custom.test/{url}')
    const restored = useUpdateStore(createPinia())
    await restored.initialize()
    expect(restored.source).toBe('mirror')
    expect(restored.customMirror).toBe('https://custom.test/{url}')
  })
  it('invalidates a pending browser download when the source changes', async () => {
    const update = useUpdateStore()
    await update.initialize()
    await update.checkForUpdate()
    await update.install()
    expect(update.manualDownloadUrl).toBe(site.sources[0]!.delivery.url)
    update.setSource('mirror')
    expect(update.hasUpdate).toBe(false)
    expect(update.checked).toBe(false)
    expect(update.manualDownloadUrl).toBeNull()
    await update.install()
    expect(openUpdateDownload).not.toHaveBeenCalled()
    expect(relaunch).not.toHaveBeenCalled()
  })
  it('offers explicit manual download if the signed service fails', async () => {
    vi.mocked(distributionUpdate).mockResolvedValue(site)
    check.mockRejectedValue(new Error('offline'))
    const update = useUpdateStore()
    await update.initialize()
    await update.checkForUpdate()
    await update.install()
    expect(update.warning).toBeTruthy()
    expect(update.manualDownloadUrl).toBe(site.sources[0]!.delivery.url)
    expect(relaunch).not.toHaveBeenCalled()
  })
  it.each(['quark', 'official:https://retired.test/{path}'])('requires a new choice for withdrawn source %s', async source => {
    localStorage.setItem('bdl.update-source', JSON.stringify({ source, customMirror: 'https://custom.test/' }))
    const update = useUpdateStore()
    await update.initialize()
    await update.loadSources()
    expect(update.selectedSource).toBeUndefined()
    expect(update.sourceOptions.some(option => option.value === source)).toBe(false)
    await update.checkForUpdate()
    await update.install()
    expect(update.error).toBeTruthy()
    expect(update.hasUpdate).toBe(false)
    expect(update.checked).toBe(false)
    expect(openUpdateDownload).not.toHaveBeenCalled()
    expect(check).not.toHaveBeenCalled()
    update.setSource('github')
    await update.checkForUpdate()
    expect(update.error).toBeNull()
    expect(update.packageUrl).toBe(site.sources[0]!.delivery.url)
    const restored = useUpdateStore(createPinia())
    await restored.initialize()
    expect(restored.selectedSource).toBe('github')
    expect(restored.customMirror).toBe('https://custom.test/')
  })
  it('restores a saved official mirror only after it is available from the site', async () => {
    const source = 'official:https://mirror.test/{url}'
    localStorage.setItem('bdl.update-source', JSON.stringify({ source }))
    const update = useUpdateStore()
    await update.initialize()
    vi.mocked(distributionUpdate).mockRejectedValueOnce(new Error('site offline'))
    await update.loadSources()
    expect(update.sourcesError).toBe('site offline')
    expect(update.loadingSources).toBe(false)
    expect(update.selectedSource).toBeUndefined()
    expect(openUpdateDownload).not.toHaveBeenCalled()
    await update.loadSources()
    expect(update.sourcesError).toBeNull()
    expect(update.selectedSource).toBe(source)
    await update.checkForUpdate()
    expect(update.packageUrl).toBe(site.sources[1]!.delivery.url)
  })
  it('discards a pending update if the site withdraws the selected mirror', async () => {
    const update = useUpdateStore()
    await update.initialize()
    update.setSource('official:https://mirror.test/{url}')
    await update.checkForUpdate()
    expect(update.hasUpdate).toBe(true)
    vi.mocked(distributionUpdate).mockResolvedValue({ ...site, sources: [site.sources[0]!] })
    await update.loadSources()
    expect(update.selectedSource).toBeUndefined()
    expect(update.hasUpdate).toBe(false)
    expect(update.checked).toBe(false)
    expect(update.packageUrl).toBeNull()
    expect(update.downloadMirror).toBeUndefined()
    await update.install()
    expect(check).not.toHaveBeenCalled()
    expect(openUpdateDownload).not.toHaveBeenCalled()
  })
  it('does not report latest after a silent failure or retain stale update', async () => {
    const update = useUpdateStore()
    update.availableVersion = '1.2.4'
    vi.mocked(distributionUpdate).mockRejectedValue(new Error('offline'))
    await update.checkForUpdate(true)
    expect(update.checked).toBe(false)
    expect(update.hasUpdate).toBe(false)
  })

})
