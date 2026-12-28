import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, vi } from 'vitest'
import type { NormalizedSourceTree } from '../api/dto'

export const api = {
  parseCreateSource: vi.fn(),
  parseLoadAll: vi.fn(),
  parseLoadMore: vi.fn(),
  parseLoadPage: vi.fn(),
  parseCancel: vi.fn(),
  parseRefreshSource: vi.fn(),
  selectionCreateTasks: vi.fn(),
  selectionEnqueueBatch: vi.fn<typeof import('../api/tauri').selectionEnqueueBatch>(),
  selectionEstimateSize: vi.fn(),
  selectionPrepare: vi.fn(),
  selectionSubmitTasks: vi.fn(),
}

export const sourceTree = (id: string, title: string): NormalizedSourceTree => ({
  source: {
    id,
    kind: 'video',
    input: id,
    title,
    loaded_count: 0,
    total_count: 0,
    has_more: false,
  },
  groups: [
    {
      id: `group:${id}`,
      kind: 'video',
      title,
      page: null,
      items: [
        {
          id: `item:${id}`,
          title,
          owner_name: null,
          cover_url: null,
          duration_seconds: 60,
          parts: [
            {
              id: `part:${id}`,
              title,
              aid: null,
              bvid: id,
              cid: null,
              duration_seconds: 60,
              streams: [],
              assets: [],
            },
          ],
        },
      ],
    },
  ],
})

vi.mock('../api/tauri', async (importOriginal) => {
  const { BdlCommandError } = await importOriginal<typeof import('../api/tauri')>()
  return { ...api, BdlCommandError }
})

beforeEach(() => {
  setActivePinia(createPinia())
  Object.values(api).forEach((mock) => mock.mockReset())
  api.parseCancel.mockResolvedValue(undefined)
})
