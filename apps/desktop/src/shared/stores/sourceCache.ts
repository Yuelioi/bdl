import type { LibraryCategory, NormalizedSourceTree } from '../api/dto'
import type { VideoSort } from '../features/parse/videoList'

export interface SourceSnapshot {
  tree: NormalizedSourceTree
  pages: Record<number, string[]>
  page: number
  sorts: Record<string, VideoSort>
}

// Keep opaque links and parameters that can change the requested content distinct.
function sourceKey(input: string): string {
  if (/^BV[\da-zA-Z]{10}$/.test(input)) return 'video:' + input
  if (/^av\d+$/i.test(input)) return 'video:' + input.toLowerCase()
  let url: URL
  try {
    url = new URL(input)
  } catch {
    return input
  }
  if (!/^https?:$/.test(url.protocol) || !/(^|\.)bilibili\.com$/.test(url.hostname)) return input
  const path = url.pathname.replace(/\/$/, '')
  const query = url.searchParams
  const favorite = /^\/(?:medialist\/(?:detail|play)|list)\/ml(\d+)$/.exec(path)
  if (favorite) return 'favorite:' + favorite[1]
  if (url.hostname === 'space.bilibili.com') {
    const fid = query.get('fid')
    if (/^\/\d+\/favlist$/.test(path) && fid && /^\d+$/.test(fid)) {
      return (query.get('ftype') === 'collect' && query.get('ctype') === '21' ? 'collection:' : 'favorite:') + fid
    }
    const list = /^\/\d+\/lists\/(\d+)$/.exec(path)
    if (list && !query.has('series_id') && ['season', 'collection'].includes(query.get('type') ?? '')) {
      return 'collection:' + (query.get('season_id') ?? list[1])
    }
    const season = /^\/\d+\/channel\/collectiondetail$/.test(path) && query.get('sid')
    if (season && /^\d+$/.test(season)) return 'collection:' + season
  }
  for (const key of ['spm_id_from', 'vd_source', 'share_source', 'share_medium', 'share_plat', 'share_session_id', 'share_tag', 'timestamp']) query.delete(key)
  const video = /^\/video\/(BV[\da-zA-Z]{10}|av\d+)$/i.exec(path)
  if (video && !query.size && !url.hash) return 'video:' + (video[1].startsWith('BV') ? video[1] : video[1].toLowerCase())
  query.sort()
  return url.href
}

export class SourceCache {
  private ids = new Map<string, string>()
  private entries = new Map<string, SourceSnapshot>()
  private active = new Set<string>()

  get(input: string) {
    const id = this.ids.get(sourceKey(input))
    return id ? this.entries.get(id) : undefined
  }

  // Only roots opened with the standard parse options belong here. Nested
  // video lookups can request streams or expand a video into its collection.
  bind(inputs: { input: string; tree: NormalizedSourceTree }[]) {
    this.active.clear()
    for (const { input, tree } of inputs) {
      this.active.add(tree.source.id)
      this.ids.set(sourceKey(input), tree.source.id)
      if (tree.source.input) this.ids.set(sourceKey(tree.source.input), tree.source.id)
    }
  }

  save(snapshot: (id: string) => SourceSnapshot | undefined) {
    for (const id of this.active) {
      const value = snapshot(id)
      if (value) this.entries.set(id, value)
    }
  }

  invalidate(category: LibraryCategory) {
    const kind = { created_favorite: 'favorite', collected_favorite: 'collection', watch_later: 'watch_later', history: null }[category]
    for (const [id, value] of this.entries) {
      if (value.tree.source.kind !== kind) continue
      this.entries.delete(id)
      this.active.delete(id)
    }
    for (const [key, id] of this.ids) if (!this.entries.has(id)) this.ids.delete(key)
  }
}
