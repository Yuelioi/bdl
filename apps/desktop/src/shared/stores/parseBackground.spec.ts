import { describe, expect, it, beforeEach } from 'vitest'
import { api, sourceTree } from './parse.fixture'
import { useParseStore } from './parse'
import { useSettingsStore } from './settings'
import { problemMessage } from '../utils/publicError'

const enqueued = (ids: string[], options: Partial<Awaited<ReturnType<typeof api.selectionEnqueueBatch>>> = {}) => ({
  created: [], skipped: ids.length, processed_part_ids: ids, failures: [], blocked: null, ...options,
})

describe('background parse and download', () => {
  beforeEach(() => {
    useSettingsStore().loaded = true
    api.selectionEnqueueBatch.mockImplementation(async request => enqueued(request.part_ids))
  })

  it('starts a new complete download after refreshing the same source and changing preset', async () => {
    const parse = useParseStore()
    const first = sourceTree('favorite:1', '收藏夹')
    first.source.kind = 'favorite'
    first.source.has_more = true
    first.source.loaded_count = 1
    first.groups[0].page = { page_number: 1, page_size: 1, loaded_count: 1, total_count: 2, has_more: true }
    const last = structuredClone(first)
    last.source.has_more = false
    last.source.loaded_count = 2
    const item = last.groups[0].items[0]
    last.groups[0].items.push({ ...item, id: 'item:2', parts: [{ ...item.parts[0], id: 'part:2' }] })
    api.parseCreateSource.mockImplementation(async () => structuredClone(first))
    api.parseLoadMore.mockImplementation(async () => structuredClone(last))
    await parse.createSource(first.source.id)
    await parse.startBackgroundDownload(first.source.id, false, { downloadPresetId: 'video' })
    await parse.toggleRefresh()
    await parse.startBackgroundDownload(first.source.id, false, { downloadPresetId: 'mkv' })
    expect(api.selectionEnqueueBatch.mock.calls.map(([r]) => [r.part_ids, r.download_workflow?.container])).toEqual([
      [['part:favorite:1'], 'mp4'], [['part:2'], 'mp4'], [['part:favorite:1'], 'mkv'], [['part:2'], 'mkv'],
    ])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 2, skipped: 2 })
  })

  it('keeps the unsaved output and media choices through a background retry with no preset', async () => {
    const parse = useParseStore()
    const saved = useSettingsStore().saved
    const draft = JSON.parse(JSON.stringify(saved.download_presets[0].workflow))
    draft.quality = '120'
    draft.media_preferences.video_codecs = ['hevc', 'avc']
    draft.subtitles.enabled = true
    saved.selected_download_preset = ''
    saved.download_presets = []
    const tree = sourceTree('series:one', '系列')
    tree.source.kind = 'series'
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockResolvedValueOnce(enqueued([], { blocked: { code: 'login_required', message: 'login' } }))
    await parse.startBackgroundDownload(tree.source.id, false, { downloadWorkflow: draft })
    draft.quality = '64'
    draft.subtitles.enabled = false
    draft.media_preferences.video_codecs.reverse()
    saved.quality = '80'
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch).toHaveBeenCalledTimes(2)
    for (const [request] of api.selectionEnqueueBatch.mock.calls) {
      expect(request.download_preset_id).toBeUndefined()
      expect(request.download_workflow).toMatchObject({
        quality: '120', subtitles: { enabled: true }, media_preferences: { video_codecs: ['hevc', 'avc'] },
      })
    }
  })

  it('keeps the confirmed recipe through edits, deletion and continuation after interruption', async () => {
    const parse = useParseStore()
    const saved = useSettingsStore().saved
    saved.quality = '80'
    const tree = sourceTree('series:1', '系列')
    tree.source.kind = 'series'
    const item = tree.groups[0].items[0]
    tree.groups[0].items = ['a', 'b', 'c'].map(id => ({ ...item, id, parts: [{ ...item.parts[0], id }] }))
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockImplementationOnce(async request => {
      saved.quality = '120'
      saved.download_presets.find(p => p.id === 'video')!.workflow.container = 'mkv'
      return enqueued(request.part_ids)
    }).mockResolvedValueOnce(enqueued([], { blocked: { code: 'login_required', message: 'login' } }))
    await parse.startBackgroundDownload(tree.source.id, false, { downloadPresetId: 'video' })
    saved.download_presets = saved.download_presets.filter(p => p.id !== 'video')
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch.mock.calls.map(([r]) => [r.part_ids, r.download_workflow?.container, r.download_workflow?.quality])).toEqual([
      [['a'], 'mp4', '80'], [['b'], 'mp4', '80'], [['b'], 'mp4', '80'], [['c'], 'mp4', '80'],
    ])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 3 })
  })

  it.each([
    ['uploader', 30, true],
    ['uploader', 30, false],
    ['favorite', 20, false],
    ['collection', 20, false],
    ['series', 20, false],
    ['watch_later', 20, false],
  ] as const)('enqueues %s with page size %i and known parts %s', async (kind, pageSize, knownParts) => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    const first = sourceTree('source:background', '后台来源')
    const initialCount = pageSize * 2
    const initialIds = Array.from({ length: initialCount }, (_, index) => `part:video-${index}`)
    const template = first.groups[0].items[0]
    first.groups[0].items = initialIds.map((id, index) => ({
      ...template,
      id: `item:${id}`,
      nfo_metadata: { index: index + 1 },
      parts: [{ ...template.parts[0], id, cid: knownParts ? index + 1 : null }],
    }))
    first.source.kind = kind
    first.source.loaded_count = initialCount
    first.source.has_more = kind !== 'watch_later'
    if (first.source.has_more) {
      first.groups[0].page = { page_number: 2, page_size: pageSize, loaded_count: initialCount, total_count: initialCount + 1, has_more: true }
      first.groups.unshift({ id: 'intro', kind: 'section', title: '', items: [], page: null })
    }
    const next = structuredClone(first)
    next.source.loaded_count = initialCount + 1
    next.source.has_more = false
    const laterItem = { ...template, id: 'item:next', nfo_metadata: { index: initialCount + 1 }, parts: [{ ...template.parts[0], id: 'part:next' }] }
    next.groups.at(-1)?.items.push(laterItem)
    if (kind === 'collection') {
      // A jump ahead already merged this video into the results, but the
      // sequential download cursor has not reached its page yet.
      first.groups.at(-1)?.items.unshift(laterItem)
      first.source.loaded_count++
      next.groups.at(-1)!.page!.page_number = 3
    }
    parse.upsertSource(first)
    parse.selectionBySource[first.source.id] = []
    settings.saved.naming_template = '{title}.{ext}'
    const order: string[] = []
    api.selectionEnqueueBatch.mockImplementation(async request => {
      order.push('download')
      settings.saved.naming_template = '{bvid}.{ext}'
      return enqueued(request.part_ids)
    })
    api.parseLoadMore.mockImplementation(async () => { order.push('page'); return next })
    await parse.startBackgroundDownload(first.source.id)
    const batches = kind === 'collection' || kind === 'series'
      ? initialIds.map(id => [id])
      : [initialIds.slice(0, pageSize), initialIds.slice(pageSize)]
    const expectedOrder = batches.map(() => 'download')
    if (first.source.has_more) expectedOrder.push('page', 'download')
    expect(order).toEqual(expectedOrder)
    if (first.source.has_more) batches.push(['part:next'])
    expect(api.selectionEnqueueBatch.mock.calls.map(([request]) => request.part_ids)).toEqual(batches)
    expect(api.selectionEnqueueBatch.mock.calls.every(([request]) => request.naming_template === '{title}.{ext}' && request.duplicate_policy === 'skip')).toBe(true)
    expect(parse.selectionBySource[first.source.id]).toEqual([])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: initialCount + Number(first.source.has_more) })
  })

  it('continues past a missing stream and retries only failed parts with the saved recipe', async () => {
    const parse = useParseStore()
    const tree = sourceTree('source:partial', '收藏夹')
    const first = tree.groups[0].items[0]
    tree.groups[0].items = ['first', 'bad', 'last'].map((name, index) => ({ ...first, id: `item:${name}`, parts: [{ ...first.parts[0], id: `part:${name}`, title: name, cid: index + 1 }] }))
    parse.upsertSource(tree)
    useSettingsStore().saved.naming_template = '{title}.{ext}'
    api.selectionEnqueueBatch.mockImplementation(async (request) => {
      return enqueued(request.part_ids, {
        skipped: 2,
        failures: [{ part_id: 'part:bad', title: 'bad', error: { code: 'core_error', message: '缺少视频流' } }],
      })
    })
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch.mock.calls.map(([r]) => r.part_ids)).toEqual([['part:first', 'part:bad', 'part:last']])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 3, skipped: 2, failures: [{ partId: 'part:bad', title: 'bad' }] })
    useSettingsStore().saved.naming_template = '{bvid}.{ext}'
    api.selectionEnqueueBatch.mockClear().mockImplementation(async request => enqueued(request.part_ids))
    await parse.startBackgroundDownload(tree.source.id, true)
    expect(api.selectionEnqueueBatch).toHaveBeenCalledTimes(1)
    expect(api.selectionEnqueueBatch.mock.calls[0][0]).toMatchObject({ part_ids: ['part:bad'], naming_template: '{title}.{ext}' })
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 3, skipped: 3, failures: [] })
  })

  it('shows the public error for a blocked batch and keeps its diagnostic only with the batch', async () => {
    const parse = useParseStore()
    const tree = sourceTree('source:blocked', '收藏夹')
    parse.upsertSource(tree)
    const blocked = {
      problem: { code: 'bdl.parse.upstream_failed', traceId: 'a'.repeat(32) },
      code: 'bilibili_api_error', message: '操作失败', detail: 'upstream failed; SESSDATA=fixture-cookie',
    }
    api.selectionEnqueueBatch.mockResolvedValueOnce(enqueued([], { blocked }))
    await parse.startBackgroundDownload(tree.source.id)
    expect(parse.backgroundJob).toMatchObject({ status: 'failed', error: problemMessage(blocked) })
    expect(parse.backgroundJob?.detail).toContain(blocked.problem.traceId)
    expect(parse.backgroundJob?.detail).toContain('upstream failed')
    expect(parse.backgroundJob?.detail).not.toContain('fixture-cookie')
    expect(parse.errorsBySource[tree.source.id]).toBeNull()
    expect(parse.errorDetailsBySource[tree.source.id]).toBeNull()
  })

  it('keeps unavailable videos separate from pending work when a retry hits a restriction', async () => {
    const parse = useParseStore()
    const tree = sourceTree('favorite:batch', '收藏夹')
    tree.source.kind = 'favorite'
    const first = tree.groups[0].items[0]
    tree.groups[0].items = ['before', 'hidden', 'private', 'after', 'blocked', 'last'].map(name => ({
      ...first, id: `item:${name}`, parts: [{ ...first.parts[0], id: name, title: name }],
    }))
    parse.upsertSource(tree)
    const error = {
      problem: { code: 'bdl.parse.video_unavailable', traceId: 'e'.repeat(32) },
      code: 'bdl.parse.video_unavailable', message: '操作失败', detail: 'code=62002; SESSDATA=fixture-secret',
    }
    const blocked = { code: 'bdl.source.rate_limited', message: 'HTTP 429' }
    api.selectionEnqueueBatch.mockResolvedValueOnce(enqueued(['before', 'hidden', 'private', 'after'], {
      skipped: 2, failures: [{ part_id: 'hidden', title: '旅行记录', error }, { part_id: 'private', title: '日出', error }], blocked,
    }))
    const attempted = () => api.selectionEnqueueBatch.mock.calls.flatMap(([request]) => request.part_ids)
    await parse.startBackgroundDownload(tree.source.id)
    expect(attempted()).toEqual(['before', 'hidden', 'private', 'after', 'blocked', 'last'])
    expect(api.selectionEnqueueBatch).toHaveBeenCalledTimes(1)
    expect(parse.backgroundJob).toMatchObject({ status: 'failed', processed: 4, skipped: 2, blockedTitle: 'blocked' })
    expect(parse.backgroundJob?.failures[0].message).toBe(problemMessage(error))
    expect(parse.backgroundJob?.failures[0].title).toBe('旅行记录')
    expect(parse.backgroundJob?.failures[0].detail).not.toContain('fixture-secret')
    api.selectionEnqueueBatch.mockClear().mockResolvedValueOnce(enqueued([], { blocked }))
    await parse.startBackgroundDownload(tree.source.id, true)
    expect(attempted()).toEqual(['hidden', 'private'])
    expect(parse.backgroundJob?.donePartIds).toEqual(['before', 'hidden', 'private', 'after'])
    api.selectionEnqueueBatch.mockClear().mockImplementation(async request => enqueued(request.part_ids))
    await parse.startBackgroundDownload(tree.source.id)
    expect(attempted()).toEqual(['blocked', 'last'])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 6, skipped: 4 })
    api.selectionEnqueueBatch.mockClear()
    await parse.startBackgroundDownload(tree.source.id, { partId: 'after' })
    await parse.startBackgroundDownload(tree.source.id, { partId: 'private' })
    expect(attempted()).toEqual(['private'])
    expect(parse.backgroundJob).toMatchObject({ processed: 6, skipped: 5, failures: [{ partId: 'hidden' }] })
    await parse.startBackgroundDownload(tree.source.id, true)
    expect(attempted()).toEqual(['private', 'hidden'])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 6, skipped: 6, failures: [] })
  })

  it.each(['源站限制了请求，至少暂停60秒。HTTP 429', '登录状态可能已失效，请重新登录后重试。'])('stops on %s and resumes without replaying successful parts', async (message) => {
    const parse = useParseStore()
    const tree = sourceTree('source:restricted', '收藏夹')
    const first = tree.groups[0].items[0]
    tree.groups[0].items = ['first', 'blocked', 'last'].map((name, index) => ({
      ...first, id: `item:${name}`, parts: [{ ...first.parts[0], id: `part:${name}`, title: name, cid: index + 1 }],
    }))
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockResolvedValueOnce(enqueued(['part:first'], { blocked: { code: 'login_required', message } }))
    await parse.startBackgroundDownload(tree.source.id)
    expect(parse.backgroundJob).toMatchObject({ status: 'failed', processed: 1, failures: [], error: message, blockedTitle: 'blocked' })
    expect(api.selectionEnqueueBatch).toHaveBeenCalledTimes(1)
    api.selectionEnqueueBatch.mockClear().mockImplementation(async request => enqueued(request.part_ids))
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch.mock.calls.map(([r]) => r.part_ids)).toEqual([['part:blocked', 'part:last']])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 3 })
    expect(parse.backgroundJob?.blockedTitle).toBeUndefined()
  })

  it('keeps hydrated multi-part IDs in its checkpoint when resuming', async () => {
    const parse = useParseStore()
    const tree = sourceTree('source:hydrate', '多P')
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockImplementationOnce(async request => {
      const loaded = structuredClone(tree)
      const part = loaded.groups[0].items[0].parts[0]
      loaded.groups[0].items[0].parts = [{ ...part, id: 'part:p1' }, { ...part, id: 'part:p2' }]
      parse.upsertSource(loaded)
      parse.stopPacedParsing(tree.source.id)
      return enqueued(request.part_ids, { skipped: 2 })
    })
    await parse.startBackgroundDownload(tree.source.id)
    expect(parse.backgroundJob?.failures).toEqual([])
    expect(parse.backgroundJob?.donePartIds).toEqual(expect.arrayContaining(['part:p1', 'part:p2']))
    api.selectionEnqueueBatch.mockClear()
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch).not.toHaveBeenCalled()
    expect(parse.backgroundJob?.status).toBe('completed')
  })

  it('keeps unprocessed work resumable after retrying a failure from a paused batch', async () => {
    const parse = useParseStore()
    const tree = sourceTree('source:retry-paused', '收藏夹')
    const first = tree.groups[0].items[0]
    tree.groups[0].items.push({ ...first, id: 'item:blocked', parts: [{ ...first.parts[0], id: 'part:blocked' }] })
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockResolvedValueOnce(enqueued(['part:source:retry-paused'], {
      skipped: 0,
      failures: [{ part_id: 'part:source:retry-paused', title: '待重试', error: { code: 'core_error', message: '缺少视频流' } }],
      blocked: { code: 'source_rate_limited', message: 'HTTP 429' },
    }))
    await parse.startBackgroundDownload(tree.source.id)
    expect(parse.backgroundJob?.status).toBe('failed')
    api.selectionEnqueueBatch.mockClear().mockImplementation(async request => enqueued(request.part_ids))
    await parse.startBackgroundDownload(tree.source.id, true)
    expect(parse.backgroundJob).toMatchObject({ status: 'stopped', processed: 1, failures: [] })
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch.mock.calls.map(([r]) => r.part_ids)).toEqual([['part:source:retry-paused'], ['part:blocked']])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 2 })
  })

  it('stops after an in-flight task group without paging or cancelling downloads', async () => {
    const parse = useParseStore()
    const first = sourceTree('source:stop', '停止')
    first.source.has_more = true
    parse.upsertSource(first)
    api.selectionEnqueueBatch.mockImplementation(async () => {
      parse.stopPacedParsing(first.source.id)
      throw { code: 'parse_cancelled', message: '已停止' }
    })
    await parse.startBackgroundDownload(first.source.id)
    expect(parse.backgroundJob?.status).toBe('stopped')
    expect(api.parseLoadMore).not.toHaveBeenCalled()
    expect(api.parseCancel).toHaveBeenCalledWith(api.selectionEnqueueBatch.mock.calls[0][2], 'stop_requested')

    // Logout must also stop the producer, even if it returns a late batch.
    api.selectionEnqueueBatch.mockImplementationOnce(async request => {
      await parse.clearWorkspace('account_changed')
      return enqueued(request.part_ids)
    })
    await parse.startBackgroundDownload(first.source.id)
    expect(api.parseCancel).toHaveBeenLastCalledWith(api.selectionEnqueueBatch.mock.calls[1][2], 'account_changed')
    expect(api.parseLoadMore).not.toHaveBeenCalled()
    expect(parse.activeSource).toBeNull()
    expect(parse.backgroundJob).toBeNull()
    expect(parse.loadingBySource).toEqual({})
  })

  it('keeps a paging error with the background job and resumes from the last completed page', async () => {
    const parse = useParseStore()
    const first = sourceTree('source:background-pages', '收藏夹')
    first.source.has_more = true
    parse.upsertSource(first)
    const id = first.source.id
    const part = first.groups[0].items[0].parts[0]
    api.parseLoadMore.mockRejectedValueOnce(new Error('HTTP 412'))
    await parse.startBackgroundDownload(id)
    expect(parse.backgroundJob).toMatchObject({ status: 'failed', processed: 1, donePartIds: [part.id] })
    expect(parse.backgroundJob?.detail).toContain('HTTP 412')
    expect(parse.errorsBySource[id]).toBeNull()
    expect(parse.errorDetailsBySource[id]).toBeNull()

    const next = structuredClone(first)
    next.source.has_more = false
    next.groups[0].items[0].parts.push({ ...part, id: 'part:next' })
    api.parseLoadMore.mockResolvedValueOnce(next)
    await parse.startBackgroundDownload(id)
    expect(api.selectionEnqueueBatch.mock.calls.map(([request]) => request.part_ids)).toEqual([[part.id], ['part:next']])
    expect(parse.backgroundJob).toMatchObject({ status: 'completed', processed: 2, error: null })
    expect(parse.backgroundJob?.detail).toBeUndefined()
  })

  it('retains completed pages and stops on a pagination error', async () => {
    const parse = useParseStore()
    const first = sourceTree('source:failure', '失败')
    first.source.loaded_count = 20
    first.source.has_more = true
    const next = structuredClone(first)
    next.source.loaded_count = 40
    parse.upsertSource(first)
    api.parseLoadMore.mockResolvedValueOnce(next).mockRejectedValueOnce(new Error('HTTP 412'))
    expect(await parse.parseAllPages(first.source.id)).toBe('failed')
    expect(parse.sources[first.source.id].source.loaded_count).toBe(40)
    expect(parse.errorsBySource[first.source.id]).toContain('412')
    expect(api.parseLoadMore).toHaveBeenCalledTimes(2)
  })
})
