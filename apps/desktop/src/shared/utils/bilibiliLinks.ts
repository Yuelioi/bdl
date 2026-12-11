import shortLinkHostsText from '../../../../../crates/bdl-core/src/short-link-hosts.txt?raw'
import type { AccountLibraryFolderKind, DownloadTask, NormalizedItem } from '../api/dto'

const SHORT_LINK_HOSTS = new Set(shortLinkHostsText.trim().split(/\r?\n/))
const SHARE_URL_PATTERN = /https?:\/\/[^\s<>"'`]+|(?:^|\s)([a-z0-9.-]+\.[a-z0-9-]+)\/[^\s<>"'`]+/gi
const INPUT_ID_PATTERN = /BV[0-9A-Za-z]{10}|[aA][vV]\d+/g
const TRAILING_SHARE_PUNCTUATION = /[,.;!?)\]}，。；！？、）】》」』]+$/u

const isBilibiliHost = (host: string): boolean => {
  const normalized = host.toLowerCase()
  return (
    normalized === 'bilibili.com' ||
    normalized.endsWith('.bilibili.com') ||
    SHORT_LINK_HOSTS.has(normalized)
  )
}

export const extractBilibiliInputs = (text: string): string[] => {
  const candidates: Array<{ index: number; value: string }> = []
  const urlRanges: Array<{ start: number; end: number }> = []

  for (const match of text.matchAll(SHARE_URL_PATTERN)) {
    const index = match.index ?? 0
    const raw = match[0]
    urlRanges.push({ start: index, end: index + raw.length })
    const bareHost = match[1]
    const link = raw.trimStart().replace(TRAILING_SHARE_PUNCTUATION, '')
    const candidate = bareHost ? `https://${link}` : link
    try {
      const url = new URL(candidate)
      if (isBilibiliHost(url.hostname)) candidates.push({ index, value: candidate })
    } catch {
      // Ignore malformed URL-like text and let normal input validation handle the rest.
    }
  }

  for (const match of text.matchAll(INPUT_ID_PATTERN)) {
    const index = match.index ?? 0
    const value = match[0]
    const end = index + value.length
    if (urlRanges.some((range) => index >= range.start && index < range.end)) continue

    const before = index > 0 ? text[index - 1] : ''
    const after = end < text.length ? text[end] : ''
    if ((before && /[0-9A-Za-z]/.test(before)) || (after && /[0-9A-Za-z]/.test(after))) continue

    candidates.push({ index, value })
  }

  candidates.sort((left, right) => left.index - right.index)
  return Array.from(new Set(candidates.map((candidate) => candidate.value)))
}

export const bilibiliUserUrl = (mid: string | number | null | undefined): string | null => {
  const value = String(mid ?? '').trim()
  return /^\d+$/.test(value) ? `https://space.bilibili.com/${value}` : null
}

export const bilibiliFavoriteCategoryUrl = (
  mid: string | number | null | undefined,
  kind: AccountLibraryFolderKind,
): string | null => {
  const profileUrl = bilibiliUserUrl(mid)
  if (!profileUrl) return null
  return `${profileUrl}/favlist?ftype=${kind === 'created_favorite' ? 'create' : 'collect'}`
}

export const bilibiliVideoUrl = (item: NormalizedItem): string | null => {
  const part = item.parts.find((candidate) => candidate.bvid || candidate.aid)
  if (part?.bvid) return `https://www.bilibili.com/video/${part.bvid}`
  if (part?.aid) return `https://www.bilibili.com/video/av${part.aid}`
  return null
}

export const bilibiliTaskUrl = (task: DownloadTask): string | null => {
  const input = task.refresh_intent?.input
  const page = task.refresh_intent?.page_number
  const pageQuery = page && page > 1 ? `?p=${page}` : ''
  if (input?.kind === 'video_bvid') return `https://www.bilibili.com/video/${input.bvid}${pageQuery}`
  if (input?.kind === 'video_aid') return `https://www.bilibili.com/video/av${input.aid}${pageQuery}`
  if (input?.kind === 'bangumi_episode') return `https://www.bilibili.com/bangumi/play/ep${input.ep_id}`
  if (input?.kind === 'cheese_episode') return `https://www.bilibili.com/cheese/play/ep${input.ep_id}`

  const uploader = task.source_id.match(/^uploader:(\d+):videos$/)
  if (uploader) return `https://space.bilibili.com/${uploader[1]}/video`
  return null
}
