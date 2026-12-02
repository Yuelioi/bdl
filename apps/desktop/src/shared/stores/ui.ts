import { defineStore } from 'pinia'
import { FEEDBACK_AUTO_DISMISS_MS } from './feedback'
import type { DesktopSettingsSection, SettingsDetailPage, SettingsTarget } from '../features/settings/settingsSections'

export type AppTab = 'parse' | 'library' | 'transfer' | 'settings' | 'about'
type NavigationGuard = (leave: () => void) => void

export interface ToastMessage {
  id: number
  tone: 'info' | 'success' | 'warning' | 'danger'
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
        tasks: { desktop: 'transfer', mobile: 'tasks' },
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
    pushToast(message: string, tone: ToastMessage['tone'] = 'info', action?: ToastAction) {
      const id = this.nextToastId
      this.toasts.push({ id, message, tone, action })
      this.nextToastId += 1

      if (tone !== 'danger' && typeof window !== 'undefined') {
        window.setTimeout(() => {
          this.removeToast(id)
        }, FEEDBACK_AUTO_DISMISS_MS)
      }
    },
    removeToast(id: number) {
      this.toasts = this.toasts.filter((toast) => toast.id !== id)
    },
  },
})
