import { describe, expect, it } from 'vitest'
import { builtinDownloadPresets, cloneWorkflow, downloadPresetsError, workflowError, workflowOutputs, workflowExtension } from './downloadWorkflow'
function subtitleWorkflow() {
  const flow = builtinDownloadPresets()[0].workflow
  flow.video.enabled = flow.audio.enabled = false
  flow.merge_media = false
  flow.subtitles.enabled = true
  return flow
}

describe('download recipes', () => {
  it('provides three clear common presets and supports custom content-only output', () => {
    const presets = builtinDownloadPresets()
    expect(downloadPresetsError(presets, 'video')).toBeNull()
    expect(presets.map((p) => p.id)).toEqual(['video', 'all', 'mkv'])
    const subtitles = subtitleWorkflow()
    expect(subtitles.video.enabled || subtitles.audio.enabled).toBe(false)
    expect(workflowExtension(subtitles)).toBe('srt')
    const mkv = presets.find(p => p.id === 'mkv')!.workflow
    expect(workflowExtension(mkv)).toBe('mkv')
    expect(mkv.subtitles).toMatchObject({ enabled: true, embed: true })
  })
  it('keeps copied recipes independent and rejects empty or incompatible output', () => {
    const original = builtinDownloadPresets()[0].workflow
    const copy = cloneWorkflow(original)
    copy.video.enabled = false
    copy.audio.enabled = false
    expect(workflowError(copy)).toBeTruthy()
    expect(original.video.enabled).toBe(true)
    copy.subtitles.enabled = true
    copy.subtitles.embed = true
    expect(workflowError(copy)).toContain('MKV')
  })
  it('rejects duplicate names and a removed default', () => {
    const presets = builtinDownloadPresets()
    expect(downloadPresetsError(presets, 'removed')).toBeTruthy()
    presets[1].name = presets[0].name
    expect(downloadPresetsError(presets, 'video')).toBeTruthy()
  })
  it('previews raw-only output extensions and does not duplicate unchanged XML', () => {
    const flow = subtitleWorkflow()
    flow.subtitles.save = false
    flow.subtitles.retain_original = true
    expect(workflowExtension(flow)).toBe('json')
    expect(workflowOutputs(flow)).toHaveLength(1)
    flow.subtitles.enabled = false
    flow.danmaku.enabled = true
    flow.danmaku.retain_original = true
    expect(workflowExtension(flow)).toBe('xml')
    expect(workflowOutputs(flow)).toHaveLength(1)
  })
})
