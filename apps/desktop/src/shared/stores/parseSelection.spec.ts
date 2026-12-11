import { describe, expect, it } from 'vitest'
import { api, sourceTree } from './parse.fixture'
import { useParseStore } from './parse'
import { useSettingsStore } from './settings'

describe('selection and download requests', () => {
  it('aggregates duplicate confirmation across selected sources', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    parse.upsertSource(sourceTree('source:one', '视频一'))
    parse.upsertSource(sourceTree('source:two', '视频二'))
    api.selectionCreateTasks
      .mockResolvedValueOnce({
        created: [],
        duplicates: [
          {
            proposed_task_id: 'task:one',
            title: '视频一',
            existing_task_id: 'task:existing',
            existing_status: 'completed',
          },
        ],
        skipped_existing: 0,
        requires_confirmation: true,
      })
      .mockResolvedValueOnce({ created: [], duplicates: [], skipped_existing: 0, requires_confirmation: false })

    const result = await parse.createTasksForSources(['source:one', 'source:two'])

    expect(api.selectionCreateTasks).toHaveBeenCalledTimes(2)
    expect(result?.pendingSourceIds).toEqual(['source:one'])
  })

  it('passes a per-download naming template to task creation', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    parse.upsertSource(sourceTree('source:direct', '直接保存'))
    api.selectionCreateTasks.mockResolvedValue({
      created: [],
      duplicates: [],
      skipped_existing: 0,
      requires_confirmation: false,
    })

    await parse.createTasksForSelection('source:direct', {
      namingTemplate: '{title} - P{part_index} - {part_title}.{ext}',
    })

    expect(api.selectionCreateTasks.mock.calls[0]?.[0]).toEqual(
      expect.objectContaining({
        naming_template: '{title} - P{part_index} - {part_title}.{ext}',
      }),
    )
  })

  it('uses the saved publish-date naming template when creating tasks', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    settings.saved.naming_template = '{publish_date} - {date} - {title}.{ext}'
    parse.upsertSource(sourceTree('source:saved-naming', '保存后的命名'))
    api.selectionCreateTasks.mockResolvedValue({
      created: [],
      duplicates: [],
      skipped_existing: 0,
      requires_confirmation: false,
    })

    await parse.createTasksForSelection('source:saved-naming')

    expect(api.selectionCreateTasks.mock.calls[0]?.[0]).toEqual(
      expect.objectContaining({
        naming_template: '{publish_date} - {date} - {title}.{ext}',
      }),
    )
  })

  it('lets an explicit per-download quality override saved preference ordering', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    settings.saved.media_preferences.video = [{ quality: '80', codec: 'hevc' }]
    settings.saved.media_preferences.audio = ['30280']
    parse.upsertSource(sourceTree('source:quality-override', '单次画质覆盖'))
    api.selectionCreateTasks.mockResolvedValue({
      created: [],
      duplicates: [],
      skipped_existing: 0,
      requires_confirmation: false,
    })

    await parse.createTasksForSelection('source:quality-override', {
      quality: '64',
      codec: 'avc',
      audioQuality: '30216',
      mediaPreferences: settings.saved.media_preferences,
    })

    expect(api.selectionCreateTasks.mock.calls[0]?.[0]).toEqual(
      expect.objectContaining({
        quality: '64',
        codec: 'avc',
        audio_quality: '30216',
        media_preferences: {
          video: [],
          audio: [],
        },
      }),
    )
  })

  it('uses the same explicit quality overrides when estimating download size', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    settings.saved.media_preferences.video = [{ quality: '80', codec: 'hevc' }]
    settings.saved.media_preferences.audio = ['30280']
    const tree = sourceTree('source:size-estimate', '大小估算')
    parse.upsertSource(tree)
    const prepared = structuredClone(tree)
    prepared.groups[0]!.items[0]!.parts[0]!.cid = 123
    prepared.groups[0]!.items[0]!.parts[0]!.streams.push({
      id: 'audio', kind: 'audio', quality: { kind: 'best' }, codec: 'aac',
      bandwidth: 128000, urls: [], headers: [], acquired_at: new Date().toISOString(),
    })
    api.selectionPrepare.mockResolvedValueOnce(prepared)
    api.selectionEstimateSize.mockResolvedValue({
      estimated_bytes: 123_456_789,
      estimated_parts: 1,
      unknown_streams: 0,
    })

    const estimate = await parse.estimateDownloadSizeForSources(['source:size-estimate'], {
      quality: '64',
      codec: 'avc',
      audioQuality: '30216',
      mediaPreferences: settings.saved.media_preferences,
    })

    expect(api.selectionPrepare).toHaveBeenCalledWith(tree.source.id, ['part:source:size-estimate'], tree, expect.any(String))
    expect(api.selectionEstimateSize.mock.calls[0]?.[1]).toEqual(prepared)
    expect(api.selectionEstimateSize.mock.calls[0]?.[0]).toEqual(
      expect.objectContaining({
        quality: '64',
        codec: 'avc',
        audio_quality: '30216',
        media_preferences: {
          video: [],
          audio: [],
        },
      }),
    )
    expect(estimate.estimated_bytes).toBe(123_456_789)
    await parse.estimateDownloadSizeForSources([tree.source.id])
    expect(api.selectionPrepare).toHaveBeenCalledTimes(1)
  })

  it('reports existing final outputs skipped during task creation', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    parse.upsertSource(sourceTree('source:skip-existing', '已有下载'))
    parse.selectPartIds('source:skip-existing', ['part:source:skip-existing'])
    api.selectionCreateTasks.mockResolvedValue({
      created: [],
      duplicates: [],
      skipped_existing: 1,
      requires_confirmation: false,
    })

    const result = await parse.createTasksForSelection('source:skip-existing')

    expect(result?.skipped_existing).toBe(1)
    expect(result?.created).toEqual([])
    expect(result?.requires_confirmation).toBe(false)
  })

  it('returns task-creation failures without polluting parse-page feedback', async () => {
    const parse = useParseStore()
    const settings = useSettingsStore()
    settings.loaded = true
    parse.upsertSource(sourceTree('source:failed-download', '下载失败来源'))
    api.selectionCreateTasks.mockRejectedValue(
      new Error('Bilibili 暂时拒绝了请求（HTTP 412），请稍后重试。'),
    )

    const result = await parse.createTasksForSources(['source:failed-download'])

    expect(result?.failures).toEqual([
      {
        sourceId: 'source:failed-download',
        detail: expect.stringContaining('HTTP 412'),
        stopBackground: true,
        message: 'Bilibili 暂时拒绝了请求（HTTP 412），请稍后重试。',
      },
    ])
    expect(parse.notice).toBeNull()
    expect(parse.errorsBySource['source:failed-download']).toBeNull()
  })
})
