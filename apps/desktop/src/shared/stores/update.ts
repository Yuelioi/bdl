import { getVersion } from '@tauri-apps/api/app'
import { version as packageVersion } from '../../../package.json'
import { relaunch } from '@tauri-apps/plugin-process'
import { defineStore } from 'pinia'

import { useSettingsStore } from './settings'
import { distributionUpdate, checkUpdate, openUpdateDownload, mirrorTemplate, mirrorUrl, newer, type DistributionUpdate } from '../api/updateSources'

type UpdateSource = 'github' | 'mirror' | `official:${string}`

function isUpdateSource(value: string): value is UpdateSource {
  return value === 'github' || value === 'mirror' || value.startsWith('official:')
}

export const useUpdateStore = defineStore('update', {
  state: () => ({
    supported: true,
    source: 'github' as UpdateSource | undefined,
    customMirror: '',
    distribution: null as DistributionUpdate | null,
    loadingSources: false,
    sourcesError: null as string | null,
    manualDownloadUrl: null as string | null,
    downloadMirror: undefined as { template: string; officialUrl: string } | undefined,
    warning: null as string | null,
    android: false,
    packageUrl: null as string | null,
    currentVersion: packageVersion,
    autoCheck: false,
    checking: false,
    checked: false,
    installing: false,
    progress: 0,
    availableVersion: null as string | null,
    notes: null as string | null,
    error: null as string | null,
  }),
  getters: {
    hasUpdate: (state) => Boolean(state.availableVersion),
    sourceOptions(state) {
      const options: { label: string; value: UpdateSource }[] = [{ label: 'GitHub 下载', value: 'github' }]
      const sources = state.distribution?.sources ?? []
      const github = sources.find(s => s.kind === 'github')?.delivery.url
      if (github) {
        for (const source of sources) {
          const template = mirrorTemplate(source, github)
          if (template) options.push({ label: source.label, value: `official:${template}` })
        }
      }
      options.push({ label: '自定义加速', value: 'mirror' })
      return options
    },
    selectedSource(): UpdateSource | undefined {
      return this.sourceOptions.find(option => option.value === this.source)?.value
    },
  },
  actions: {
    clearUpdate() {
      this.packageUrl = null
      this.manualDownloadUrl = null
      this.downloadMirror = undefined
      this.availableVersion = null
      this.notes = null
      this.checked = false
      this.error = null
      this.warning = null
    },
    async loadSources() {
      if (this.loadingSources || this.checking || this.installing) return
      this.loadingSources = true
      this.sourcesError = null
      try {
        this.distribution = await distributionUpdate()
        if (!this.selectedSource) this.clearUpdate()
      } catch (error) {
        this.sourcesError = error instanceof Error ? error.message : String(error)
      } finally {
        this.loadingSources = false
      }
    },
    setSource(source: UpdateSource, customMirror?: string) {
      if (this.checking || this.installing) return
      this.source = source
      this.customMirror = (customMirror ?? this.customMirror).trim()
      this.clearUpdate()
      try { localStorage.setItem('bdl.update-source', JSON.stringify({ source, customMirror: this.customMirror })) } catch { /* Storage may be unavailable. */ }
    },
    async initialize(supported = true, android = false) {
      try {
        const saved = JSON.parse(localStorage.getItem('bdl.update-source') ?? '{}')
        if (typeof saved.source === 'string') this.source = isUpdateSource(saved.source) ? saved.source : undefined
        if (typeof saved.customMirror === 'string') this.customMirror = saved.customMirror
      } catch { /* Ignore invalid preferences. */ }
      this.android = android
      this.supported = supported || android
      const settings = useSettingsStore()
      await settings.ensureLoaded()
      this.autoCheck = this.supported && settings.saved.auto_check_updates
      try {
        this.currentVersion = await getVersion()
      } catch {
        // Browser previews use the package fallback.
      }
      if (this.autoCheck) void this.checkForUpdate(true)
    },
    async setAutoCheck(value: boolean) {
      if (!this.supported) return
      if (!await useSettingsStore().saveAppPreferences({ auto_check_updates: value })) return
      this.autoCheck = value
      if (value) void this.checkForUpdate(true)
    },
    async checkForUpdate(silent = false) {
      if (!this.supported) return
      if (this.checking || this.installing) return
      this.checking = true
      this.clearUpdate()
      try {
        if (!this.source) throw new Error('原下载来源已停用，请重新选择下载来源。')
        const site = await distributionUpdate()
        this.distribution = site
        this.sourcesError = null
        if (!this.selectedSource) throw new Error('软件站已不再提供所选加速源，请重新选择下载来源。')
        if (!newer(site.release.version, this.currentVersion)) {
          this.checked = true
          return
        }
        const github = site.sources.find(s => s.kind === 'github')?.delivery.url
        let template: string | undefined
        if (this.source.startsWith('official:')) {
          template = this.source.slice('official:'.length)
        } else if (this.source === 'mirror') {
          template = this.customMirror
          if (!template) throw new Error('请填写自定义加速地址，或选择软件站提供的更新来源。')
        }
        const { version, fileName } = site.release
        if (!github || !fileName || github !== `https://github.com/Yuelioi/bdl/releases/download/v${version}/${encodeURIComponent(fileName)}`) {
          throw new Error('软件站尚未提供此版本的官方下载地址。')
        }
        if (this.android && fileName !== `BDL-v${version}-android-arm64.apk`) {
          throw new Error('新版本的 Android 安装包尚未就绪，请稍后重试。')
        }
        this.packageUrl = template ? mirrorUrl(template, github) : github
        if (template) this.downloadMirror = { template, officialUrl: github }
        this.availableVersion = version
        this.notes = site.releaseNotes
        this.checked = true
      } catch (error) {
        if (!silent) this.error = error instanceof Error ? error.message : String(error)
      } finally {
        this.checking = false
      }
    },
    async install() {
      if (!this.supported || this.installing || !this.availableVersion || !this.selectedSource) return
      this.installing = true
      this.error = null
      this.progress = 0
      try {
        const manualUrl = this.manualDownloadUrl ?? (this.android ? this.packageUrl : null)
        if (manualUrl) {
          await openUpdateDownload(manualUrl, this.downloadMirror)
          return
        }
        let update
        try {
          update = await checkUpdate(this.availableVersion, this.downloadMirror?.template)
        } catch {
          this.manualDownloadUrl = this.packageUrl
          this.warning = '自动安装服务暂不可用，可在浏览器下载此版本后手动安装。'
          return
        }
        if (!update || update.version !== this.availableVersion) {
          await update?.close()
          this.manualDownloadUrl = this.packageUrl
          this.warning = '此版本的自动安装尚未就绪，可先下载后手动安装。'
          return
        }
        let downloaded = 0
        let total = 0
        try {
          await update.downloadAndInstall((event) => {
            if (event.event === 'Started') total = event.data.contentLength ?? 0
            if (event.event === 'Progress') downloaded += event.data.chunkLength
            if (total > 0) this.progress = Math.min(100, Math.round((downloaded / total) * 100))
            if (event.event === 'Finished') this.progress = 100
          })
          await relaunch()
        } finally {
          await update.close()
        }
      } catch (error) {
        this.error = error instanceof Error ? error.message : String(error)
      } finally {
        this.installing = false
      }
    },
  },
})
