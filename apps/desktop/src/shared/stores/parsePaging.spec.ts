import { describe, expect, it } from 'vitest'
import { api, sourceTree } from './parse.fixture'
import { useParseStore } from './parse'
import type { NormalizedSourceTree } from '../api/dto'

describe('source pagination', () => {
  it('requests only the target page and preserves selections; failed requests can retry', async () => {
    const parse = useParseStore()
    const tree = sourceTree('favorite:42', '收藏夹')
    parse.upsertSource(tree)
    parse.selectionBySource[tree.source.id] = ['part:favorite:42']
    api.parseLoadPage.mockRejectedValueOnce(new Error('网络错误'))
      .mockResolvedValueOnce({ tree, item_ids: ['item:page:8'] })
    expect(await parse.loadPage(tree.source.id, 8)).toBeNull()
    expect(parse.errorsBySource[tree.source.id]).toBe('网络错误')
    expect(await parse.loadPage(tree.source.id, 8)).toEqual(['item:page:8'])
    expect(api.parseLoadPage.mock.lastCall?.[0]).toMatchObject({ source_id: tree.source.id, page_number: 8, operation_id: expect.any(String), snapshot: expect.objectContaining({ source: expect.objectContaining({ id: tree.source.id }) }) })
    expect(api.parseLoadMore).not.toHaveBeenCalled()
    expect(parse.selectionBySource[tree.source.id]).toEqual(['part:favorite:42'])
    expect(parse.errorsBySource[tree.source.id]).toBeNull()
  })

  it('continues sequential parsing through a page already loaded by a jump', async () => {
    const parse = useParseStore()
    const tree = sourceTree('favorite:42', '收藏夹')
    tree.source.loaded_count = 40
    tree.source.has_more = true
    tree.groups[0].page = { page_number: 1, page_size: 20, loaded_count: 40, total_count: 60, has_more: true }
    const duplicate = structuredClone(tree)
    duplicate.groups[0].page!.page_number = 2
    const last = structuredClone(duplicate)
    last.source.loaded_count = 60
    last.source.has_more = false
    last.groups[0].page!.page_number = 3
    parse.upsertSource(tree)
    api.parseLoadMore.mockResolvedValueOnce(duplicate).mockResolvedValueOnce(last)
    expect(await parse.parseAllPages(tree.source.id)).toBe('completed')
    expect(api.parseLoadMore).toHaveBeenCalledTimes(2)
  })

  it.each([20, 30])('parses native pages of %i items until a partial final page', async (size) => {
    const first = sourceTree('favorite:paged', '分页来源')
    first.source.loaded_count = size
    first.source.total_count = 0
    first.source.has_more = true
    const parse = useParseStore()
    parse.upsertSource(first)
    const total = size * 12 + 3
    api.parseLoadMore.mockImplementation(async ({ snapshot }: { snapshot: NormalizedSourceTree }) => {
      const next = structuredClone(snapshot)
      next.source.loaded_count = Math.min(total, snapshot.source.loaded_count + size)
      next.source.has_more = next.source.loaded_count < total
      return next
    })
    expect(await parse.parseAllPages(first.source.id)).toBe('completed')
    expect(parse.sources[first.source.id]?.source.loaded_count).toBe(total)
    expect(api.parseLoadMore).toHaveBeenCalledTimes(12)
    expect(new Set(api.parseLoadMore.mock.calls.map(([request]) => request.operation_id)).size).toBe(12)
  })

  it('cancels an in-flight backend wait without losing loaded results or showing failure', async () => {
    const tree = sourceTree('favorite:wait', '等待中的收藏夹')
    tree.source.loaded_count = 100
    tree.source.total_count = 200
    tree.source.has_more = true
    let rejectWait!: (error: Error) => void
    api.parseLoadMore.mockImplementation(() => new Promise((_resolve, reject) => { rejectWait = reject }))
    api.parseCancel.mockImplementation(async () => { rejectWait(new Error('解析已停止')) })
    const parse = useParseStore()
    parse.upsertSource(tree)
    const parsing = parse.parseAllPages(tree.source.id)
    parse.stopPacedParsing(tree.source.id)
    expect(api.parseCancel).toHaveBeenCalledWith(expect.any(String), 'stop_requested')
    await expect(parsing).resolves.toBe('stopped')
    expect(parse.sources[tree.source.id]?.source.loaded_count).toBe(100)
    expect(parse.errorsBySource[tree.source.id]).toBeNull()

    const batch = parse.parseAllPages(tree.source.id)
    expect(await parse.parseAllPages(tree.source.id)).toBe('stopped')
    await parse.stopPacedParsing(tree.source.id)
    await batch
    expect(api.parseLoadMore).toHaveBeenCalledTimes(2)
  })

  it('loads only the next page when parsing more from a large source', async () => {
    const firstPage = sourceTree('uploader:42', '大型 UP 主空间')
    firstPage.source.kind = 'uploader'
    firstPage.source.loaded_count = 50
    firstPage.source.total_count = 20_000
    firstPage.source.has_more = true
    const secondPage = structuredClone(firstPage)
    secondPage.source.loaded_count = 100
    api.parseLoadMore.mockResolvedValue(secondPage)
    const parse = useParseStore()
    parse.upsertSource(firstPage)

    await parse.loadNextPage('uploader:42')

    expect(api.parseLoadMore).toHaveBeenCalledOnce()
    expect(api.parseLoadMore.mock.calls[0]?.[0]).toMatchObject({ source_id: 'uploader:42', operation_id: expect.any(String) })
    expect(parse.activeSource?.source.loaded_count).toBe(100)
    expect(parse.notice).toBeNull()
  })
})
