import { describe, expect, it } from 'vitest'
import { api, sourceTree } from './parse.fixture'
import { useParseStore } from './parse'
import type { NormalizedSourceTree } from '../api/dto'
import { useSettingsStore } from './settings'
import { useUiStore } from './ui'

describe('parse store', () => {
  it.each(['loadNextPage', 'loadPage'] as const)('retains diagnostics through %s and clears them after retry', async (method) => {
    const parse = useParseStore()
    const tree = sourceTree('source:page-error', '分页来源')
    tree.source.has_more = true
    parse.upsertSource(tree)
    const failure = Object.assign(new Error('解析失败'), { code: 'bilibili_api_error', detail: 'HTTP 429; token=private-token' })
    api.parseLoadMore.mockRejectedValueOnce(failure)
    api.parseLoadPage.mockRejectedValueOnce(failure)
    if (method === 'loadNextPage') await parse.loadNextPage(tree.source.id)
    else await parse.loadPage(tree.source.id, 2)
    expect(parse.errorDetailsBySource[tree.source.id]).toContain('HTTP 429')
    expect(parse.errorDetailsBySource[tree.source.id]).not.toContain('private-token')
    parse.upsertSource(tree)
    expect(parse.errorDetailsBySource[tree.source.id]).toBeNull()
  })
  it('stops background work when the restriction is only in command detail and retains it', async () => {
    const parse = useParseStore()
    useSettingsStore().loaded = true
    const tree = sourceTree('source:background-error', '后台来源')
    tree.groups[0]!.items.push(sourceTree('second', '第二条').groups[0]!.items[0]!)
    parse.upsertSource(tree)
    api.selectionEnqueueBatch.mockRejectedValue(Object.assign(new Error('解析失败'), {
      code: 'bilibili_api_error', detail: 'HTTP 429; token=private-token',
    }))
    await parse.startBackgroundDownload(tree.source.id)
    expect(api.selectionEnqueueBatch).toHaveBeenCalledTimes(1)
    expect(parse.backgroundJob?.status).toBe('failed')
    expect(parse.backgroundJob?.detail).toContain('HTTP 429')
    expect(parse.backgroundJob?.detail).not.toContain('private-token')
  })

  it('retains redacted command diagnostics for initial parse and download planning failures', async () => {
    const parse = useParseStore()
    useSettingsStore().loaded = true
    const error = Object.assign(new Error('解析失败，请稍后重试'), {
      code: 'bilibili_api_error',
      detail: 'bpi error: HTTP 412; SESSDATA=secret-cookie',
    })
    api.parseCreateSource.mockRejectedValueOnce(error)
    await parse.createSource('BV1xx411c8m1')
    expect(parse.notice?.detail).toContain('bilibili_api_error')
    expect(parse.notice?.detail).toContain('HTTP 412')
    expect(parse.notice?.detail).toContain('BV1xx411c8m1')
    expect(parse.notice?.detail).not.toContain('secret-cookie')
    parse.upsertSource(sourceTree('source:diagnostic', '测试视频'))
    const selectedIds = [...parse.selectionBySource['source:diagnostic']!]
    useUiStore().activeTab = 'library'
    api.selectionCreateTasks.mockImplementationOnce(async () => {
      useUiStore().activeTab = 'transfer'
      await parse.clearWorkspace()
      throw error
    })
    const result = await parse.createTasksForSources(['source:diagnostic'])
    expect(result?.failures[0]?.detail).toContain('HTTP 412')
    expect(result?.failures[0]?.detail).toContain('测试视频')
    expect(result?.failures[0]?.detail).toContain('提交入口: library')
    expect(result?.failures[0]?.detail).toContain('来源类型: video')
    expect(result?.failures[0]?.detail).toContain(`所选分集数: ${selectedIds.length}`)
    selectedIds.forEach((id) => expect(result?.failures[0]?.detail).toContain(id))
    expect(result?.failures[0]?.detail).not.toContain('secret-cookie')
  })

  it('parses only the requested batch, retains failures and retries without creating downloads', async () => {
    const parse = useParseStore()
    const tree = sourceTree('watch_later:batch', '稍后再看')
    tree.source.kind = 'watch_later'
    tree.groups[0]!.items = Array.from({ length: 1000 }, (_, i) => sourceTree(`video:${i}`, `视频 ${i}`).groups[0]!.items[0]!)
    parse.upsertSource(tree)
    let attempts = 0
    api.selectionPrepare.mockImplementation(async (_id: string, ids: string[]) => {
      attempts++
      if (attempts === 2) throw new Error('该视频已失效')
      const result = JSON.parse(JSON.stringify(parse.activeSource)) as NormalizedSourceTree
      for (const part of result.groups.flatMap(group => group.items.flatMap(item => item.parts))) {
        if (ids.includes(part.id)) { part.cid = 1; part.streams = [{ id: 'fixture' } as never] }
      }
      return result
    })
    await parse.prepareLoadedVideos(tree.source.id, 'next', 20)
    expect(api.selectionPrepare).toHaveBeenCalledTimes(20)
    expect(parse.preparationBySource[tree.source.id]?.failures).toHaveLength(1)
    await parse.prepareLoadedVideos(tree.source.id, 'retry')
    expect(api.selectionPrepare).toHaveBeenCalledTimes(21)
    expect(parse.preparationBySource[tree.source.id]?.failures).toHaveLength(0)
    expect(api.selectionCreateTasks).not.toHaveBeenCalled()
  })
  it('stops preparation without processing the next item and ignores results after leaving', async () => {
    const parse = useParseStore()
    const tree = sourceTree('watch_later:stop', '稍后再看')
    tree.groups[0]!.items.push(sourceTree('other', '另一视频').groups[0]!.items[0]!)
    parse.upsertSource(tree)
    let resolve!: (tree: NormalizedSourceTree) => void
    api.selectionPrepare.mockReturnValue(new Promise(done => { resolve = done }))
    const pending = parse.prepareLoadedVideos(tree.source.id, 'all')
    parse.stopPacedParsing(tree.source.id)
    let cancelled!: () => void
    api.parseCancel.mockReturnValueOnce(new Promise<void>(done => { cancelled = done }))
    const closing = parse.clearWorkspace()
    expect(parse.activeSource).toBeNull()
    expect(parse.operationsBySource).toEqual({})
    cancelled()
    await closing
    resolve(tree)
    await pending
    expect(api.selectionPrepare).toHaveBeenCalledTimes(1)
    expect(api.parseCancel).toHaveBeenCalledWith(expect.any(String), 'stop_requested')
    expect(api.parseCancel).toHaveBeenCalledWith(expect.any(String), 'workspace_cleared')
    expect(parse.activeSource).toBeNull()
    expect(parse.preparationBySource).toEqual({})
  })
  it('keeps a selected watch-later video selected when estimation expands its parts', () => {
    const parse = useParseStore()
    const tree = sourceTree('watch_later:170001', '稍后再看')
    tree.source.kind = 'watch_later'
    parse.upsertSource(tree)
    parse.selectAllLoaded(tree.source.id)
    const hydrated = structuredClone(tree)
    const part = hydrated.groups[0]!.items[0]!.parts[0]!
    hydrated.groups[0]!.items[0]!.parts = [
      { ...part, id: 'part:BVtest:1', cid: 1 },
      { ...part, id: 'part:BVtest:2', cid: 2 },
    ]
    parse.upsertSource(hydrated)
    expect(parse.activeSelection).toEqual(['part:BVtest:1'])
    parse.selectPartIds(tree.source.id, ['part:BVtest:2'], 'replace')
    parse.upsertSource(hydrated)
    expect(parse.activeSelection).toEqual(['part:BVtest:1'])
  })
  it('does not restore a private list after leaving its workspace', async () => {
    let resolve!: (tree: NormalizedSourceTree) => void;
    api.parseCreateSource.mockReturnValueOnce(new Promise((done) => { resolve = done }))
    const parse = useParseStore()
    const pending = parse.createSource('https://www.bilibili.com/list/watchlater')
    await parse.clearWorkspace()
    const tree = sourceTree('watch_later:old', '稍后再看')
    tree.source.kind = 'watch_later'
    resolve(tree)
    await expect(pending).resolves.toBe(false)
    expect(parse.activeSourceId).toBeNull()
    expect(parse.operationsBySource).toEqual({})
  })

  it('keeps initial parsing metadata-only so large multi-part videos stay fast', async () => {
    api.parseCreateSource.mockRejectedValue(new Error('request captured'))
    const parse = useParseStore()

    await parse.createSource('https://www.bilibili.com/video/av807178613/')

    expect(api.parseCreateSource).toHaveBeenCalledWith({
      input: 'https://www.bilibili.com/video/av807178613/',
      fetch_streams: false,
      expand_video_collection: false,
    }, expect.any(String))
  })

  it('opens a video without replacing it with its parent collection', async () => {
    const parse = useParseStore()
    api.parseCreateSource.mockResolvedValue(sourceTree('video:one', '单个视频'))
    expect(await parse.createSource('BV1xx411c7mD')).toBe(true)
    expect(api.parseCreateSource).toHaveBeenCalledWith({ input: 'BV1xx411c7mD', fetch_streams: false, expand_video_collection: false }, expect.any(String))
    expect(parse.activeSourceId).toBe('video:one')
    expect(parse.isBatch).toBe(false)
  })

  it.each(['https://space.bilibili.com/42/lists/7?type=season', 'https://b23.tv/abc'])('opens a collection resolved from %s', async (input) => {
    const parse = useParseStore()
    const container = sourceTree('collection:42', '合集')
    container.source.kind = 'collection'
    api.parseCreateSource.mockResolvedValue(container)
    expect(await parse.createSource(input)).toBe(true)
    expect(parse.activeSource?.source.kind).toBe('collection')
    expect(parse.isBatch).toBe(false)
  })

  it('rejects an empty submission without treating an existing result as a new parse', async () => {
    const parse = useParseStore()
    parse.upsertSource(sourceTree('source:existing', '已有结果'))

    const parsed = await parse.createSource('   ')

    expect(parsed).toBe(false)
    expect(api.parseCreateSource).not.toHaveBeenCalled()
    expect(parse.activeSource?.source.id).toBe('source:existing')
    expect(parse.notice).not.toBeNull()
  })

  it('uses the button transition as success feedback instead of a redundant completion notice', async () => {
    api.parseCreateSource.mockResolvedValue(sourceTree('source:new', '新来源'))
    const parse = useParseStore()

    const parsed = await parse.createSource('BV-new')

    expect(parsed).toBe(true)
    expect(parse.notice).toBeNull()
  })

  it('keeps parsed links and leaves the unprocessed links in the input on stop', async () => {
    const parse = useParseStore()
    const inputs = Array.from({ length: 23 }, (_, index) => 'BV' + (index + 1))
    api.parseCreateSource.mockImplementation(async ({ input }: { input: string }) => {
      if (input === inputs[21]) {
        void parse.stopPacedParsing('__create__')
        throw { code: 'parse_cancelled', message: '解析已停止' }
      }
      return sourceTree('source:' + input, input)
    })
    parse.input = inputs.join('\n')
    expect(await parse.createSource()).toBe(true)
    expect(parse.sourceOrder).toEqual(inputs.slice(0, 21).map(input => 'source:' + input))
    expect(parse.input.split('\n')).toEqual(inputs.slice(21))
    expect(parse.selectedBatchEntryIds).toHaveLength(21)
    expect(api.parseCreateSource).toHaveBeenCalledTimes(22)
    expect(parse.notice).toBeNull()
    api.parseCreateSource.mockImplementation(async ({ input }: { input: string }) => sourceTree('source:' + input, input))
    expect(await parse.createSource()).toBe(true)
    expect(parse.sourceOrder).toEqual(inputs.map(input => 'source:' + input))
    expect(api.parseCreateSource).toHaveBeenCalledTimes(24)
  })

  it('retains invalid explicit parts for correction and submits only valid batch entries', async () => {
    const parse = useParseStore()
    useSettingsStore().loaded = true
    const tree = sourceTree('source:multi', '视频')
    const parts = tree.groups[0].items[0].parts
    parts.push({ ...parts[0], id: 'second' })
    api.parseCreateSource.mockResolvedValue(tree)
    api.selectionSubmitTasks.mockResolvedValue({ status: 'queued' })
    const bad = ['9', '0', '-1', '2abc', ''].map(p => 'https://example.test/video?p=' + p)
    await parse.createSource([...bad, 'https://example.test/video?p=2'].join('\n'))
    await parse.submitTasksForSources(parse.sourceOrder)
    expect(api.selectionSubmitTasks.mock.calls.map(([request]) => request.part_ids)).toEqual([['second']])
    expect(parse.input.split('\n')).toEqual(bad)
  })

  it('submits only selections still present after refreshing a list', async () => {
    const parse = useParseStore()
    useSettingsStore().loaded = true
    const fresh = sourceTree('favorite:1', '收藏夹')
    fresh.source.kind = 'favorite'
    const old = structuredClone(fresh)
    const item = old.groups[0].items[0]
    old.groups[0].items.push({ ...item, id: 'removed', parts: [{ ...item.parts[0], id: 'gone' }] })
    api.parseCreateSource.mockResolvedValueOnce(old).mockResolvedValueOnce(fresh)
    api.selectionSubmitTasks.mockResolvedValue({ status: 'queued' })
    await parse.createSource('favorite:1')
    parse.selectionBySource['favorite:1'] = ['part:favorite:1', 'gone']
    await parse.toggleRefresh()
    await parse.submitTasksForSources(parse.sourceOrder)
    expect(parse.activeSelection).toEqual(['part:favorite:1'])
    expect(api.selectionSubmitTasks.mock.calls.map(([request]) => request.part_ids)).toEqual([['part:favorite:1']])
  })

  it('keeps two links to different parts of one source as two video entries', async () => {
    const tree = sourceTree('source:multi', '多 P 视频')
    tree.groups[0]!.items[0]!.parts.push({
      id: 'part:source:multi:2',
      title: '第二 P',
      aid: null,
      bvid: 'source:multi',
      cid: null,
      duration_seconds: 60,
      streams: [],
      assets: [],
    })
    api.parseCreateSource.mockResolvedValue(tree)
    const parse = useParseStore()

    await parse.createSource('https://example.test/video?p=1\nhttps://example.test/video?p=2')

    expect(parse.batchEntries.map((entry) => entry.partId)).toEqual(['part:source:multi', 'part:source:multi:2'])
    expect(parse.selectionBySource['source:multi']).toEqual(['part:source:multi', 'part:source:multi:2'])
  })

  it('replaces the previous workspace after a new source parses successfully', async () => {
    api.parseCreateSource.mockResolvedValue(sourceTree('source:new', '新来源'))
    const parse = useParseStore()
    parse.upsertSource(sourceTree('source:old', '旧来源'))

    await parse.createSource('BV-new')

    expect(parse.sources['source:old']).toBeUndefined()
    expect(parse.sourceOrder).toEqual(['source:new'])
    expect(parse.activeSource?.source.title).toBe('新来源')
  })

  it('clears the entire parse workspace when returning to the source step', async () => {
    const parse = useParseStore()
    parse.input = 'BV-old'
    parse.upsertSource(sourceTree('source:one', '来源一'))
    parse.upsertSource(sourceTree('source:two', '来源二'))
    parse.selectionBySource['source:one'] = ['part:source:one']
    parse.errorsBySource['source:one'] = '旧错误'

    await parse.clearWorkspace()

    expect(parse.input).toBe('')
    expect(parse.sourceOrder).toEqual([])
    expect(parse.sources).toEqual({})
    expect(parse.selectionBySource).toEqual({})
    expect(parse.errorsBySource).toEqual({})
    expect(parse.activeSource).toBeNull()
    expect(parse.operationsBySource).toEqual({})
  })
})
