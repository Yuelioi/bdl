import { createNfoOptions, normalizeNfoOptions, nfoOptionsError } from './nfo'
import type { DownloadPreset, DownloadWorkflow, SettingsSnapshot } from '../api/dto'

export const cloneWorkflow = (value: DownloadWorkflow): DownloadWorkflow => {
  const result = JSON.parse(JSON.stringify(value)) as DownloadWorkflow
  result.nfo_options = normalizeNfoOptions(result.nfo_options)
  result.media_preferences.video_codecs ??= []
  result.media_preferences.audio_codecs ??= []
  return result
}
export const cloneDownloadPresets = (presets: DownloadPreset[]): DownloadPreset[] => presets.map((preset) => ({ ...preset, workflow: cloneWorkflow(preset.workflow) }))
export const createWorkflow = (): DownloadWorkflow => ({
  video: { enabled: true, save: false, format: 'm4s', retain_original: false },
  audio: { enabled: true, save: false, format: 'm4s', retain_original: false },
  cover: { enabled: false, save: true, embed: false, format: 'original', retain_original: false },
  subtitles: { enabled: false, save: true, embed: false, format: 'srt', retain_original: false },
  danmaku: { enabled: false, save: true, embed: false, format: 'xml', retain_original: false },
  nfo: false, nfo_options: createNfoOptions(), merge_media: true, container: 'mp4', quality: 'best', audio_quality: 'best', codec: 'auto',
  media_preferences: { video: [], audio: [], video_codecs: [], audio_codecs: [] }, missing_quality_policy: 'lower',
})

export function globalMedia(saved: SettingsSnapshot) {
  return {
    quality: saved.quality,
    audio_quality: saved.audio_quality,
    codec: saved.codec,
    media_preferences: JSON.parse(JSON.stringify(saved.media_preferences)) as SettingsSnapshot['media_preferences'],
    missing_quality_policy: saved.missing_quality_policy,
  }
}

// An empty id means the draft has no saved source. Resolve media before editing or queueing.
export function downloadDraft(saved: SettingsSnapshot, preset?: DownloadPreset): DownloadPreset {
  const workflow = preset ? cloneWorkflow(preset.workflow) : createWorkflow()
  if (!preset?.custom_media) Object.assign(workflow, globalMedia(saved))
  return { id: preset?.id ?? '', name: preset?.name ?? '', workflow, custom_media: Boolean(preset?.custom_media) }
}

export function defaultDownloadDraft(saved: SettingsSnapshot) {
  return downloadDraft(saved, saved.download_presets.find(p => p.id === saved.selected_download_preset))
}

export const builtinDownloadPresets = (): DownloadPreset[] => {
  const base = createWorkflow()
  const all = cloneWorkflow(base)
  all.cover.enabled = all.subtitles.enabled = all.danmaku.enabled = all.nfo = true
  const mkv = cloneWorkflow(base)
  mkv.container = 'mkv'
  mkv.subtitles.enabled = mkv.subtitles.embed = true
  mkv.subtitles.save = false
  return [{ id: 'video', name: '快速下载', workflow: base }, { id: 'all', name: '下载全部资源', workflow: all }, { id: 'mkv', name: '封装 MKV（视频+字幕）', workflow: mkv }]
}

export const hasMp3Output = (flow: DownloadWorkflow): boolean => flow.audio.enabled && flow.audio.save && flow.audio.format === 'mp3'

export const workflowError = (flow: DownloadWorkflow): string | null => {
  if (flow.nfo) { const error = nfoOptionsError(normalizeNfoOptions(flow.nfo_options)); if (error) return error }
  const merge = flow.merge_media && flow.video.enabled
  if (![flow.video.enabled, flow.audio.enabled, flow.cover.enabled, flow.subtitles.enabled, flow.danmaku.enabled, flow.nfo].some(Boolean)) return '至少选择一种内容'
  for (const media of [flow.video, flow.audio]) if (media.enabled && !media.save && !media.retain_original && !merge) return '未生成媒体成品时，请保存独立音视频文件'
  for (const asset of [flow.cover, flow.subtitles, flow.danmaku]) {
    if (asset.enabled && !asset.save && !asset.embed && !asset.retain_original) return '所选内容需要独立保存、嵌入或保留原始文件'
  }
  const mkv = merge && flow.container === 'mkv'
  if (flow.cover.enabled && flow.cover.embed && !mkv && !hasMp3Output(flow)) return '嵌入封面需要生成 MKV 视频成品或 MP3 音频'
  if (flow.subtitles.enabled && flow.subtitles.embed && !mkv) return '嵌入字幕需要生成 MKV 视频成品'
  if (flow.subtitles.enabled && flow.subtitles.embed && flow.subtitles.format === 'original') return '嵌入字幕请选择 SRT 或 ASS'
  return null
}

export function downloadWorkflowError(flow: DownloadWorkflow, android: boolean): string | null {
  if (android && (flow.subtitles.enabled && flow.subtitles.embed ||
      flow.cover.enabled && flow.cover.embed && (!hasMp3Output(flow) || (flow.video.enabled && flow.merge_media && flow.container === 'mkv')))) {
    return 'Android 仅支持在 MP3 中嵌入封面，视频附件请保存独立文件';
  }
  return workflowError(flow)
}

export const downloadPresetsError = (presets: DownloadPreset[], selected: string): string | null => {
  if (presets.length > 32) return '最多保存 32 个下载预设'
  const names = new Set<string>()
  const ids = new Set<string>()
  for (const preset of presets) {
    if (!preset.name.trim() || preset.name.length > 40 || names.has(preset.name.trim()) || !preset.id || ids.has(preset.id)) return '预设名称不能为空或重复，最多 40 个字符'
    names.add(preset.name.trim())
    ids.add(preset.id)
    const error = workflowError(preset.workflow)
    if (error) return `${preset.name}：${error}`
  }
  return !selected || ids.has(selected) ? null : '请选择默认下载预设'
}

export const workflowOutputs = (flow: DownloadWorkflow): string[] => {
  const outputs: string[] = []
  if (flow.merge_media && flow.video.enabled) {
    const embedded = [flow.cover.enabled && flow.cover.embed && flow.container === 'mkv' ? '封面' : '', flow.subtitles.enabled && flow.subtitles.embed ? '字幕' : ''].filter(Boolean)
    outputs.push(`${flow.container.toUpperCase()} ${flow.audio.enabled ? '音频+视频' : '视频'}${embedded.length ? `（内含${embedded.join('、')}）` : ''}`)
  }
  if (flow.video.enabled && flow.video.save) outputs.push('独立视频 m4s')
  if (flow.audio.enabled && flow.audio.save) outputs.push(`独立音频 ${flow.audio.format.toUpperCase()}${hasMp3Output(flow) && flow.cover.enabled && flow.cover.embed ? '（内含封面）' : ''}`)
  for (const [rule, name] of [[flow.cover, '封面'], [flow.subtitles, '字幕'], [flow.danmaku, '弹幕']] as const) {
    if (rule.enabled && rule.save) outputs.push(`${name}${rule.format === 'original' ? '原文件' : ` ${rule.format.toUpperCase()}`}`)
    if (rule.enabled && rule.retain_original && ((!['original', 'xml'].includes(rule.format)) || !rule.save)) outputs.push(`原始${name}`)
  }
  if (flow.video.enabled && flow.video.retain_original && !flow.video.save) outputs.push('原始视频 m4s')
  if (flow.audio.enabled && flow.audio.retain_original && (!flow.audio.save || flow.audio.format !== 'm4s')) outputs.push('原始音频 m4s')
  if (flow.nfo) outputs.push('NFO 信息文件')
  return outputs
}

export const workflowExtension = (flow: DownloadWorkflow): string => {
  if (flow.merge_media && flow.video.enabled) return flow.container
  if (flow.video.enabled) return 'm4s'
  if (flow.audio.enabled) return flow.audio.save ? flow.audio.format : 'm4s'
  if (flow.cover.enabled) return 'jpg'
  if (flow.subtitles.enabled) return !flow.subtitles.save || flow.subtitles.format === 'original' ? 'json' : flow.subtitles.format
  if (flow.danmaku.enabled) return flow.danmaku.save ? flow.danmaku.format : 'xml'
  return 'nfo'
}
