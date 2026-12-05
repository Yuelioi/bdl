import { commandDiagnostic } from '../utils/commandDiagnostic'
import { markRaw } from 'vue'
import { defineStore } from 'pinia'

import type { LibraryCategory, LibraryBrowsePage, LibraryBrowseItem, NormalizedSourceTree, PlaybackCursor } from '../api/dto'
import { accountLibraryList, accountPlaybackHistory, parseCreateSource } from '../api/tauri'

const PAGE_SIZE = 20

const FRESH_MS = 60_000

// Each account gets a separate cache. In-flight requests stay with the old
// instance on logout, even if they finish after another account signs in.
class Recent<T> {
  private entries = new Map<string, { value: T; expires: number }>()
  private pending = new Map<string, Promise<T>>()

  get(key: string) {
    const now = Date.now()
    for (const [id, entry] of this.entries) if (entry.expires <= now) this.entries.delete(id)
    return this.entries.get(key)?.value
  }

  invalidate(prefix: string) {
    for (const key of this.entries.keys()) if (key.startsWith(prefix)) this.entries.delete(key)
    for (const key of this.pending.keys()) if (key.startsWith(prefix)) this.pending.delete(key)
  }

  set(key: string, value: T) {
    this.entries.set(key, { value, expires: Date.now() + FRESH_MS })
  }

  async read(key: string, fetch: () => Promise<T>): Promise<T> {
    const cached = this.get(key) ?? this.pending.get(key)
    if (cached) return cached
    const request = fetch().then(value => {
      if (this.pending.get(key) === request) this.set(key, value)
      return value
    }).finally(() => {
      if (this.pending.get(key) === request) this.pending.delete(key)
    })
    this.pending.set(key, request)
    return request
  }
}

function newCache() {
  return markRaw({
    folders: new Recent<NormalizedSourceTree>(),
    pages: new Recent<LibraryBrowsePage>(),
    watchLater: new Recent<LibraryBrowseItem[]>(),
    history: new Recent<{ page: LibraryBrowsePage; cursor: PlaybackCursor | null }>(),
  })
}

async function fetchWatchLater(): Promise<LibraryBrowseItem[]> {
  const tree = await parseCreateSource({ input: 'https://www.bilibili.com/list/watchlater', fetch_streams: false, expand_video_collection: false }, crypto.randomUUID())
  return tree.groups.flatMap(group => group.items).map(item => {
    const part = item.parts[0]
    return {
      kind: 'watch_later' as const, duration_seconds: item.duration_seconds, media_id: item.id, title: item.title,
      bvid: part?.bvid, aid: part?.aid, cid: part?.cid,
      play_count: item.statistics?.view,
      description: null, cover_url: item.cover_url, owner_name: item.owner_name, owner_avatar_url: item.owner_avatar_url,
      owner_mid: item.owner_mid == null ? null : String(item.owner_mid), media_count: 0, expired: false,
      source_url: part?.bvid ? `https://www.bilibili.com/video/${part.bvid}` : `https://www.bilibili.com/video/av${part?.aid}`,
    }
  })
}

async function fetchHistory(page: number, previous: LibraryBrowsePage | null, cursor: PlaybackCursor | null) {
  const data = await accountPlaybackHistory(cursor)
  const items = [...(previous?.items ?? [])]
  const seen = new Set(items.map(item => item.media_id))
  for (const entry of data.items) {
    if (seen.has(entry.media_id)) continue
    seen.add(entry.media_id)
    items.push({ ...entry, kind: 'history', description: null, media_count: 1, expired: false })
  }
  return {
    page: { items, total: null, page, page_size: PAGE_SIZE, has_more: !!data.next_cursor },
    cursor: data.next_cursor,
  }
}

interface LibraryState {
  cache: ReturnType<typeof newCache>
  activeKind: LibraryCategory
  pages: Record<LibraryCategory, LibraryBrowsePage | null>
  watchLaterItems: LibraryBrowseItem[] | null
  loading: boolean
  errorDetail: string | null
  error: string | null
  historyCursor: PlaybackCursor | null
  requestGeneration: number
}

export const useLibraryStore = defineStore('library', {
  state: (): LibraryState => ({
    cache: newCache(),
    activeKind: 'created_favorite',
    pages: {
      watch_later: null,
      history: null,
      created_favorite: null,
      collected_favorite: null,
    },
    loading: false,
    watchLaterItems: null,
    error: null,
    errorDetail: null,
    requestGeneration: 0,
    historyCursor: null,
  }),
  getters: {
    activePage(state): LibraryBrowsePage | null {
      return state.pages[state.activeKind]
    },
  },
  actions: {
    async selectKind(kind: LibraryCategory) {
      if (kind === this.activeKind) return
      this.activeKind = kind
      this.error = null
      this.errorDetail = null
      await this.load(kind)
    },
    async loadMoreHistory() {
      if (this.activeKind === 'history' && this.historyCursor && !this.loading) {
        await this.load('history', (this.pages.history?.page ?? 0) + 1)
      }
    },
    async load(kind?: LibraryCategory, requestedPage?: number) {
      const targetKind = kind ?? this.activeKind
      const page = requestedPage ?? (targetKind === 'history' ? 1 : this.pages[targetKind]?.page ?? 1)
      const generation = ++this.requestGeneration
      const cache = this.cache
      this.loading = true
      this.error = null
      this.errorDetail = null
      try {
        let result: LibraryBrowsePage
        if (targetKind === 'history') {
          const data = page > 1 && this.pages.history
            ? await fetchHistory(page, this.pages.history, this.historyCursor)
            : await cache.history.read('first', () => fetchHistory(1, null, null))
          if (generation !== this.requestGeneration) return
          // Keep appended rows and their cursor together without extending the first page's lifetime.
          const first = cache.history.get('first')
          if (first && page > 1) Object.assign(first, data)
          this.historyCursor = data.cursor
          result = data.page
        } else if (targetKind === 'watch_later') {
          const entries = await cache.watchLater.read('all', fetchWatchLater)
          if (generation !== this.requestGeneration) return
          this.watchLaterItems = entries
          const currentPage = Math.min(Math.max(1, page), Math.max(1, Math.ceil(entries.length / PAGE_SIZE)))
          result = { items: entries.slice((currentPage - 1) * PAGE_SIZE, currentPage * PAGE_SIZE), total: entries.length, page: currentPage, page_size: PAGE_SIZE, has_more: currentPage * PAGE_SIZE < entries.length }
        } else {
          result = await cache.pages.read(`${targetKind}:${page}`, () => accountLibraryList({ kind: targetKind, page, page_size: PAGE_SIZE }))
        }
        if (generation === this.requestGeneration) {
          this.pages[targetKind] = result
        }
      } catch (error) {
        if (generation === this.requestGeneration) {
          this.error = error instanceof Error ? error.message : String(error)
          this.errorDetail = commandDiagnostic(error, `操作: 加载收藏\n分类: ${targetKind}\n页码: ${page}`)
        }
      } finally {
        if (generation === this.requestGeneration) this.loading = false
      }
    },
    refresh() {
      const kind = this.activeKind
      if (kind === 'history') this.cache.history = new Recent()
      else if (kind === 'watch_later') this.cache.watchLater = new Recent()
      else {
        this.cache.pages.invalidate(kind + ':')
        this.cache.folders.invalidate(kind + ':')
      }
      return this.load(kind)
    },
    clear() {
      this.cache = newCache()
      this.requestGeneration += 1
      this.pages.created_favorite = null
      this.pages.collected_favorite = null
      this.pages.history = null
      this.historyCursor = null
      this.pages.watch_later = null
      this.watchLaterItems = null
      this.loading = false
      this.error = null
      this.errorDetail = null
    },
  },
})
