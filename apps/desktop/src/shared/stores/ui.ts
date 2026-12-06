import { defineStore } from 'pinia'
import { FEEDBACK_AUTO_DISMISS_MS, type NoticeTone } from './feedback'
import type { DesktopSettingsSection, SettingsDetailPage, SettingsTarget } from '../features/settings/settingsSections'

export type AppTab = 'parse' | 'library' | 'transfer' | 'settings' | 'about'
export type MediaListScope = 'parse' | 'library' | 'transfer'
export type MediaListView = 'cards' | 'list'
type NavigationGuard = (leave: () => void) => void

function readMediaListView(scope: MediaListScope): MediaListView {
  try {
    return localStorage.getItem(`bdl.media-list-view.${scope}`) === 'list' ? 'list' : 'cards'
  } catch {
    return 'cards'
  }
}

export interface ToastMessage {
  id: number
  key: number
  tone: NoticeTone
  message: string
  action?: ToastAction
}

export interface ToastAction {
  label: string
  tab: AppTab
}

export const useUiStore = defineStore('ui', {
  state: () => ({
    activeTab: 'parse' as AppTab,
    mediaListViews: {
      parse: readMediaListView('parse'),
      library: readMediaListView('library'),
      transfer: readMediaListView('transfer'),
    },
    libraryHomeRequest: 0,
    mobilePersonalPage: 'home' as 'home' | 'settings' | 'about',
    mobileSettingsPath: [] as SettingsDetailPage[],
    mobileSettingsReturnTab: null as 'parse' | 'library' | null,
    drawerOpen: false,
    dialogOpen: false,
    toasts: [] as ToastMessage[],
    nextToastId: 1,
    loginDialogOpen: false,
    environmentDialogOpen: false,
    settingsNavigationGuard: null as NavigationGuard | null,
    settingsSection: 'general' as DesktopSettingsSection,
    settingsFocus: null as SettingsTarget | null,
    settingsPresetKind: 'download' as 'download' | 'naming',
  }),
  actions: {
    setMediaListView(scope: MediaListScope, view: MediaListView) {
      this.mediaListViews[scope] = view
      try {
        localStorage.setItem(`bdl.media-list-view.${scope}`, view)
      } catch {
        // The view still applies to the running app.
      }
    },
    openPresetSettings(kind: 'download' | 'naming') {
      this.settingsSection = 'presets'
      this.settingsFocus = null
      this.settingsPresetKind = kind
      if (this.activeTab === 'settings' && this.mobilePersonalPage === 'settings') {
        if (this.mobileSettingsPath.at(-1) !== 'presets') this.mobileSettingsPath.push('presets')
      } else {
        this.openMobileSettings('presets')
        if (this.activeTab === 'parse' || this.activeTab === 'library') this.mobileSettingsReturnTab = this.activeTab
      }
      this.setTab('settings')
    },
    openMobileSettings(page: SettingsDetailPage) {
      this.mobileSettingsPath = [page]
      this.mobileSettingsReturnTab = null
      this.mobilePersonalPage = 'settings'
    },
    openSettingsSection(target: SettingsTarget) {
      const destinations = {
        ffmpeg: { desktop: 'advanced', mobile: 'saving' },
        parse: { desktop: 'general', mobile: 'links' },
        tasks: { desktop: 'download', mobile: 'tasks' },
      } as const
      const leave = () => {
        const from = this.activeTab
        this.settingsSection = destinations[target].desktop
        this.settingsFocus = target
        this.openMobileSettings(destinations[target].mobile)
        if (from === 'parse' || from === 'library') this.mobileSettingsReturnTab = from
        this.activeTab = 'settings'
      }
      if (this.activeTab === 'settings' && this.settingsNavigationGuard) this.settingsNavigationGuard(leave)
      else leave()
    },
    setTab(tab: AppTab) {
      if (tab === this.activeTab) return
      const leave = () => { this.activeTab = tab }
      const guard = this.activeTab === 'settings' ? this.settingsNavigationGuard : null
      if (guard) guard(leave)
      else leave()
    },
    setSettingsNavigationGuard(guard: NavigationGuard | null) {
      this.settingsNavigationGuard = guard
    },
    openLoginDialog() {
      this.loginDialogOpen = true
    },
    openEnvironmentDialog() {
      this.environmentDialogOpen = true
    },
    notifyQueued(created: number, skipped: number) {
      const summary = [created && `已加入队列 ${created} 项`, skipped && `已跳过 ${skipped} 项`].filter(Boolean).join('，')
      if (!summary) return
      const action = created && this.activeTab !== 'transfer' ? { label: '查看队列', tab: 'transfer' as const } : undefined
      this.pushToast(summary, created ? 'success' : 'info', action)
    },
    pushToast(message: string, tone: NoticeTone = 'info', action?: ToastAction, duration = FEEDBACK_AUTO_DISMISS_MS) {
      const id = this.nextToastId++
      const brief = !action && (tone === 'info' || tone === 'success')
      const index = this.toasts.findIndex(toast => {
        if (action?.tab === 'transfer' && tone === 'success' && toast.tone === tone && toast.action?.tab === action.tab && toast.action.label === action.label) return true
        if (brief) return !toast.action && (toast.tone === 'info' || toast.tone === 'success')
        return toast.message === message && toast.tone === tone &&
          toast.action?.tab === action?.tab && toast.action?.label === action?.label
      })
      // Reuse the visible card, but give each update its own expiry.
      const next = { id, key: this.toasts[index]?.key ?? id, message, tone, action }
      if (index < 0) this.toasts.unshift(next)
      else this.toasts[index] = next
      if (tone !== 'danger' && duration > 0 && typeof window !== 'undefined') {
        window.setTimeout(() => this.removeToast(id), duration)
      }
      return id
    },
    removeToast(id: number) {
      const index = this.toasts.findIndex(toast => toast.id === id)
      if (index >= 0) this.toasts.splice(index, 1)
    },
  },
})
