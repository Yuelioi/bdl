import type {
  AudioCodecPreference,
  DownloadPreset,
  DownloadWorkflow,
  MediaPreferences,
  SettingsSnapshot,
  VideoCodecPreference,
} from '../../api/dto'
import { cloneWorkflow } from '../../utils/downloadWorkflow'
import type { SelectOption } from '../../ui/Select.vue'
import {
  audioCodecOptions as audioCodecCatalog,
  audioQualityOptions,
  codecOptions,
  videoQualityLevels,
  videoQualityOptions,
} from './settingsCatalog'

export const videoCodecLevels = codecOptions.filter((option) => option.value !== 'auto')
export const audioQualityLevels = audioQualityOptions.filter((option) => option.value !== 'best')

export const rankedOptions = (options: readonly SelectOption[], order: readonly string[]): SelectOption[] =>
  [...options].sort((a, b) => {
    const aRank = order.indexOf(a.value)
    const bRank = order.indexOf(b.value)
    return (aRank < 0 ? order.length : aRank) - (bRank < 0 ? order.length : bRank)
  })

export const completeOrder = (options: readonly SelectOption[], order: readonly string[]): string[] => [
  ...order,
  ...options.filter((option) => !order.includes(option.value)).map((option) => option.value),
]

export const videoQualitySelectOptions = (preferences: MediaPreferences): SelectOption[] => [
  videoQualityOptions[0]!,
  ...rankedOptions(
    videoQualityLevels,
    preferences.video.map((rule) => rule.quality),
  ),
]

export const audioQualitySelectOptions = (preferences: MediaPreferences): SelectOption[] => [
  audioQualityOptions[0]!,
  ...rankedOptions(audioQualityLevels, preferences.audio),
]

export const videoCodecSelectOptions = (preferences: MediaPreferences): SelectOption[] => [
  codecOptions[0]!,
  ...rankedOptions(videoCodecLevels, preferences.video_codecs ?? []),
]

export const audioCodecSelectOptions = (preferences: MediaPreferences): SelectOption[] => [
  { label: '自动', value: 'auto' },
  ...rankedOptions(audioCodecCatalog, preferences.audio_codecs ?? []),
]

export const selectedVideoCodec = (
  source: Pick<SettingsSnapshot, 'codec' | 'media_preferences'>,
): VideoCodecPreference => source.media_preferences.video_codecs?.[0] ?? source.codec ?? 'auto'

export const selectedAudioCodec = (
  source: Pick<SettingsSnapshot, 'media_preferences'>,
): AudioCodecPreference | 'auto' => source.media_preferences.audio_codecs?.[0] ?? 'auto'

export const videoCodecsForSelection = (
  value: string,
  currentOrder?: readonly Exclude<VideoCodecPreference, 'auto'>[],
): Exclude<VideoCodecPreference, 'auto'>[] =>
  value === 'auto'
    ? []
    : (completeOrder(videoCodecLevels, [
        value,
        ...(currentOrder ?? []).filter((codec) => codec !== value),
      ]) as Exclude<VideoCodecPreference, 'auto'>[])

export const audioCodecsForSelection = (
  value: string,
  currentOrder?: readonly AudioCodecPreference[],
): AudioCodecPreference[] =>
  value === 'auto'
    ? []
    : (completeOrder(audioCodecCatalog, [
        value,
        ...(currentOrder ?? []).filter((codec) => codec !== value),
      ]) as AudioCodecPreference[])

/**
 * Build per-download media preferences from saved priority orders and the dialog's 4 selections.
 */
export function mediaPreferencesForSelection(
  saved: Pick<SettingsSnapshot, 'codec' | 'media_preferences'>,
  selection: {
    quality: string
    videoCodec: VideoCodecPreference
    audioQuality: string
    audioCodec: AudioCodecPreference | 'auto'
  },
): MediaPreferences {
  const savedVideoCodecs = saved.media_preferences.video_codecs ?? []
  const savedAudioCodecs = saved.media_preferences.audio_codecs ?? []
  const videoCodecs =
    selection.videoCodec === selectedVideoCodec(saved) && savedVideoCodecs.length
      ? [...savedVideoCodecs]
      : videoCodecsForSelection(selection.videoCodec, savedVideoCodecs)
  const audioCodecs =
    selection.audioCodec === selectedAudioCodec(saved) && savedAudioCodecs.length
      ? [...savedAudioCodecs]
      : audioCodecsForSelection(selection.audioCodec, savedAudioCodecs)
  return {
    video: selection.quality === 'best' ? saved.media_preferences.video.map((rule) => ({ ...rule })) : [],
    audio: selection.audioQuality === 'best' ? [...saved.media_preferences.audio] : [],
    ...(videoCodecs.length ? { video_codecs: videoCodecs } : {}),
    ...(audioCodecs.length ? { audio_codecs: audioCodecs } : {}),
  }
}

export const missingQualityPolicyOptions = [
  { label: '允许自动换档', value: 'lower' },
  { label: '不换档', value: 'skip' },
] as const

export const normalizeMissingQualityPolicy = (value?: string): 'lower' | 'skip' =>
  value === 'lower' ? 'lower' : 'skip'

export interface PresetMediaSelection {
  useGlobalMediaPreferences: boolean
  quality: string
  videoCodec: VideoCodecPreference
  audioQuality: string
  audioCodec: AudioCodecPreference | 'auto'
  missingQualityPolicy: 'lower' | 'skip'
}

export const emptyMediaPreferences = (): MediaPreferences => ({
  video: [],
  audio: [],
  video_codecs: [],
  audio_codecs: [],
})

export function cloneMediaPreferences(preferences: MediaPreferences): MediaPreferences {
  return {
    video: preferences.video.map((rule) => ({ ...rule })),
    audio: [...preferences.audio],
    video_codecs: [...(preferences.video_codecs ?? [])],
    audio_codecs: [...(preferences.audio_codecs ?? [])],
  }
}

export function customMediaPreferencesForSelection(
  selection: Pick<PresetMediaSelection, 'videoCodec' | 'audioCodec'>,
): MediaPreferences {
  const videoCodecs = videoCodecsForSelection(selection.videoCodec)
  const audioCodecs = audioCodecsForSelection(selection.audioCodec)
  return {
    video: [],
    audio: [],
    video_codecs: videoCodecs,
    audio_codecs: audioCodecs,
  }
}

export function presetMediaSelection(
  preset: Pick<DownloadPreset, 'workflow'> | undefined,
  saved: Pick<SettingsSnapshot, 'quality' | 'audio_quality' | 'codec' | 'media_preferences' | 'missing_quality_policy'>,
): PresetMediaSelection {
  const useGlobal = preset?.workflow.use_global_media_preferences ?? true
  const source = useGlobal || !preset ? saved : preset.workflow
  return {
    useGlobalMediaPreferences: useGlobal,
    quality: source.quality || 'best',
    videoCodec: selectedVideoCodec(source),
    audioQuality: source.audio_quality || 'best',
    audioCodec: selectedAudioCodec(source),
    missingQualityPolicy: normalizeMissingQualityPolicy(source.missing_quality_policy),
  }
}

export function applyMediaSelectionToWorkflow(
  workflow: DownloadWorkflow,
  selection: PresetMediaSelection,
): DownloadWorkflow {
  const next = cloneWorkflow(workflow)
  next.use_global_media_preferences = selection.useGlobalMediaPreferences
  if (selection.useGlobalMediaPreferences) {
    next.quality = 'best'
    next.audio_quality = 'best'
    next.codec = 'auto'
    next.media_preferences = emptyMediaPreferences()
    next.missing_quality_policy = 'lower'
  } else {
    next.quality = selection.quality || 'best'
    next.audio_quality = selection.audioQuality || 'best'
    next.codec = 'auto'
    next.media_preferences = customMediaPreferencesForSelection(selection)
    next.missing_quality_policy = selection.missingQualityPolicy
  }
  return next
}

export function applyMediaSelectionToPreset(
  preset: DownloadPreset,
  selection: PresetMediaSelection,
): DownloadPreset {
  return {
    ...preset,
    workflow: applyMediaSelectionToWorkflow(preset.workflow, selection),
  }
}

export function presetMediaSelectionChanged(
  preset: Pick<DownloadPreset, 'workflow'>,
  selection: PresetMediaSelection,
): boolean {
  const workflow = preset.workflow
  const savedUseGlobal = workflow.use_global_media_preferences ?? true
  if (savedUseGlobal !== selection.useGlobalMediaPreferences) return true
  if (selection.useGlobalMediaPreferences) return false
  return (
    (workflow.quality || 'best') !== (selection.quality || 'best') ||
    (workflow.audio_quality || 'best') !== (selection.audioQuality || 'best') ||
    selectedVideoCodec(workflow) !== selection.videoCodec ||
    selectedAudioCodec(workflow) !== selection.audioCodec ||
    workflow.codec !== 'auto' ||
    normalizeMissingQualityPolicy(workflow.missing_quality_policy) !== selection.missingQualityPolicy ||
    workflow.media_preferences.video.length > 0 ||
    workflow.media_preferences.audio.length > 0
  )
}

const optionLabel = (options: readonly SelectOption[], value: string) =>
  options.find((option) => option.value === value)?.label ?? value

export function workflowMediaSummary(workflow: DownloadWorkflow): string | null {
  if (!workflow.video.enabled && !workflow.audio.enabled) return null
  if (workflow.use_global_media_preferences !== false) return '跟随全局影音偏好'
  const parts: string[] = []
  if (workflow.video.enabled) {
    const qualityLabel = optionLabel(videoQualityOptions, workflow.quality || 'best')
    const codec = selectedVideoCodec(workflow)
    const codecLabel = codec === 'auto' ? '' : optionLabel(codecOptions, codec)
    parts.push(codecLabel ? `${qualityLabel} ${codecLabel}` : qualityLabel)
  }
  if (workflow.audio.enabled) {
    const qualityLabel = optionLabel(audioQualityOptions, workflow.audio_quality || 'best')
    const codec = selectedAudioCodec(workflow)
    const codecLabel = codec === 'auto' ? '' : optionLabel(audioCodecCatalog, codec)
    parts.push(codecLabel ? `${qualityLabel} ${codecLabel}` : qualityLabel)
  }
  const hasExplicitQuality =
    (workflow.video.enabled && (workflow.quality || 'best') !== 'best') ||
    (workflow.audio.enabled && (workflow.audio_quality || 'best') !== 'best')
  const summary = parts.join(' / ')
  return hasExplicitQuality && workflow.missing_quality_policy !== 'lower' ? `${summary} · 不换档` : summary
}
