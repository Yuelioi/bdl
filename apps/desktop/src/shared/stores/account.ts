import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'

import type { AccountSummary, QrLoginSession, QrLoginStatus } from '../api/dto'
import {
  accountGet,
  accountImportCookie,
  accountLoginQrPoll,
  accountLoginQrStart,
  accountLoginQrCancel,
  accountLogout,
  accountVerify,
} from '../api/tauri'
import { useUiStore } from './ui'

interface AccountState {
  profile: AccountSummary
  cookieError: string
  qrSession: QrLoginSession | null
  qrStatus: QrLoginStatus | null
  qrMessage: string
  qrError: string
  qrLoading: boolean
  qrPolling: boolean
  qrPollTimer: number | null
  qrRequestId: number
  qrRequestToken: string | null
  profileRequestId: number
  sessionGeneration: number
  loading: boolean
  saving: boolean
  listening: boolean
  unlisten: UnlistenFn | null
}

const loggedOutAccount = (): AccountSummary => ({
  logged_in: false,
  name: null,
  avatar_url: null,
  mid: null,
  vip_label: null,
})

export const useAccountStore = defineStore('account', {
  state: (): AccountState => ({
    profile: loggedOutAccount(),
    cookieError: '',
    qrSession: null,
    qrStatus: null,
    qrMessage: '',
    qrError: '',
    qrLoading: false,
    qrPolling: false,
    qrPollTimer: null,
    qrRequestId: 0,
    qrRequestToken: null,
    profileRequestId: 0,
    sessionGeneration: 0,
    loading: false,
    saving: false,
    listening: false,
    unlisten: null,
  }),
  getters: {
    displayName(state): string {
      if (state.profile.name) {
        return state.profile.name
      }

      if (state.profile.mid) {
        return `UID ${state.profile.mid}`
      }

      return '登录'
    },
    avatarLabel(state): string {
      return (state.profile.name ?? state.profile.mid ?? '未').slice(0, 1).toUpperCase()
    },
    statusLabel(state): string {
      return state.profile.logged_in ? '已登录' : '未登录'
    },
    qrImageSrc(state): string | null {
      if (!state.qrSession) {
        return null
      }

      return `data:image/svg+xml;utf8,${encodeURIComponent(state.qrSession.qr_image_svg)}`
    },
  },
  actions: {
    async load() {
      const ui = useUiStore()
      const generation = this.sessionGeneration
      const request = ++this.profileRequestId
      this.loading = true
      try {
        const account = await accountGet()
        if (generation === this.sessionGeneration && request === this.profileRequestId) this.profile = account
      } catch (error) {
        if (generation === this.sessionGeneration && request === this.profileRequestId) ui.pushToast(errorMessage(error), 'danger')
      } finally {
        if (generation === this.sessionGeneration && request === this.profileRequestId) this.loading = false
      }
    },
    async startEventListeners() {
      if (this.listening) {
        return
      }

      this.listening = true
      this.unlisten = await listen<AccountSummary>('account://updated', () => {
        void this.load()
      })
    },
    async importCookie(cookie: string): Promise<boolean> {
      this.cookieError = ''
      const trimmed = cookie.trim()
      if (!trimmed) {
        this.cookieError = '请粘贴 B 站登录 Cookie'
        return false
      }

      this.saving = true
      const generation = ++this.sessionGeneration
      this.profileRequestId += 1
      this.loading = false
      this.resetQrLogin()
      try {
        const account = await accountImportCookie({ cookie: trimmed })
        if (generation !== this.sessionGeneration) return false
        this.profile = account
        await this.verify()
        if (generation !== this.sessionGeneration) return false
        if (!this.profile.logged_in) {
          this.cookieError = '哔哩哔哩未确认登录。请在浏览器中重新登录后复制新的 Cookie，或改用扫码登录。'
          return false
        }
        return true
      } catch (error) {
        if (generation === this.sessionGeneration) this.cookieError = errorMessage(error)
        return false
      } finally {
        if (generation === this.sessionGeneration) this.saving = false
      }
    },
    async startQrLogin() {
      const ui = useUiStore()
      const requestId = this.qrRequestId + 1
      this.qrRequestId = requestId
      const requestToken = crypto.randomUUID()
      this.qrRequestToken = requestToken
      this.stopQrPolling()
      this.qrPolling = false
      this.qrSession = null
      this.qrStatus = null
      this.qrMessage = ''
      this.qrError = ''
      this.qrLoading = true
      try {
        const session = await accountLoginQrStart(requestToken)
        if (requestId !== this.qrRequestId) {
          return
        }

        this.qrSession = session
        this.qrStatus = 'waiting'
        this.qrMessage = '等待扫码'
        this.startQrPolling()
      } catch (error) {
        if (requestId !== this.qrRequestId) {
          return
        }

        this.qrError = errorMessage(error)
        this.qrMessage = '二维码获取失败，请检查网络后重试'
        ui.pushToast(this.qrError, 'danger')
      } finally {
        if (requestId === this.qrRequestId) {
          this.qrLoading = false
        }
      }
    },
    startQrPolling() {
      if (!this.qrSession) {
        return
      }

      this.stopQrPolling()
      void this.pollQrLogin()
      this.qrPollTimer = window.setInterval(() => {
        void this.pollQrLogin()
      }, 2500)
    },
    async pollQrLogin() {
      const ui = useUiStore()
      if (!this.qrSession || this.qrPolling) {
        return
      }

      this.qrPolling = true
      const requestId = this.qrRequestId
      const key = this.qrSession.qrcode_key
      try {
        const response = await accountLoginQrPoll({
          qrcode_key: this.qrSession.qrcode_key,
        })
        if (requestId !== this.qrRequestId || this.qrSession?.qrcode_key !== key) return
        this.qrStatus = response.status
        this.qrMessage = response.message || qrStatusText(response.status)

        if (response.account) {
          this.profile = response.account
          this.stopQrPolling()
          this.qrSession = null
          await this.verify()
        } else if (response.status === 'expired') {
          this.stopQrPolling()
        }
      } catch (error) {
        if (requestId !== this.qrRequestId) return
        this.stopQrPolling()
        ui.pushToast(errorMessage(error), 'danger')
      } finally {
        if (requestId === this.qrRequestId) this.qrPolling = false
      }
    },
    stopQrPolling() {
      if (this.qrPollTimer !== null) {
        window.clearInterval(this.qrPollTimer)
        this.qrPollTimer = null
      }
    },
    resetQrLogin() {
      if (this.qrRequestToken) {
        void accountLoginQrCancel(this.qrRequestToken).catch((error) => useUiStore().pushToast(errorMessage(error), 'danger'))
      }
      this.qrRequestToken = null
      this.qrRequestId += 1
      this.stopQrPolling()
      this.qrSession = null
      this.qrStatus = null
      this.qrMessage = ''
      this.qrError = ''
      this.qrLoading = false
      this.qrPolling = false
    },
    async logout() {
      const ui = useUiStore()
      const generation = ++this.sessionGeneration
      this.profileRequestId += 1
      this.loading = false
      this.saving = true
      try {
        this.resetQrLogin()
        const account = await accountLogout()
        if (generation === this.sessionGeneration) this.profile = account
      } catch (error) {
        ui.pushToast(errorMessage(error), 'danger')
      } finally {
        if (generation === this.sessionGeneration) this.saving = false
      }
    },
    async verify() {
      const ui = useUiStore()
      const generation = this.sessionGeneration
      this.profileRequestId += 1
      this.loading = true
      try {
        const account = await accountVerify()
        if (generation === this.sessionGeneration) this.profile = account
      } catch (error) {
        if (generation === this.sessionGeneration) ui.pushToast(errorMessage(error), 'danger')
      } finally {
        if (generation === this.sessionGeneration) this.loading = false
      }
    },
  },
})

const qrStatusText = (status: QrLoginStatus): string => {
  switch (status) {
    case 'waiting':
      return '等待扫码'
    case 'scanned':
      return '已扫码'
    case 'confirmed':
      return '登录成功'
    case 'expired':
      return '二维码已过期'
    case 'unknown':
      return '未知状态'
  }
}

const errorMessage = (error: unknown): string => {
  if (error instanceof Error) {
    return error.message
  }

  return String(error)
}
