import type {
  AudioCodecPreference,
  DocumentTreeDirectory,
  MediaPreferences,
  MissingQualityPolicy,
  SettingsSnapshot,
  VideoCodecPreference,
} from '../../api/dto'
import {
  cloneMediaPreferences,
  customMediaPreferencesForSelection,
  presetMediaSelection,
} from '../settings/mediaPreferenceOptions'

export interface RunDownloadOptions {
  downloadPresetId: string
  useGlobalMediaPreferences: boolean
  quality: string
  videoCodec: VideoCodecPreference
  audioQuality: string
  audioCodec: AudioCodecPreference | 'auto'
  missingQualityPolicy: 'lower' | 'skip'
  downloadDir: string
  namingTemplate: string
  namingVersion: 1 | 2
  duplicateNamingStrategy: SettingsSnapshot['duplicate_naming_strategy']
  documentTreeOutput: DocumentTreeDirectory | null
}

export interface RunMediaTaskOptions {
  quality: string
  audioQuality: string
  codec: VideoCodecPreference
  mediaPreferences: MediaPreferences
  missingQualityPolicy: MissingQualityPolicy
}

export type DownloadEstimateOptions = { downloadPresetId: string } & RunMediaTaskOptions
export type ConfirmedDownloadOptions = Omit<RunDownloadOptions, 'missingQualityPolicy'> & RunMediaTaskOptions

export function defaultRunOptions(saved: SettingsSnapshot): RunDownloadOptions {
  const selectedPreset = saved.download_presets.find((preset) => preset.id === saved.selected_download_preset)
  return {
    downloadPresetId: saved.selected_download_preset,
    ...presetMediaSelection(selectedPreset, saved),
    downloadDir: saved.download_dir || 'downloads',
    namingTemplate: saved.naming_template,
    namingVersion: saved.naming_template_version ?? 2,
    duplicateNamingStrategy: saved.duplicate_naming_strategy,
    documentTreeOutput: saved.document_tree_output ?? null,
  }
}

/**
 * Convert the dialog's media toggle, 4 selectors, and missing-quality policy into task options (Option A):
 * following global settings preserves global policy; custom presets use the preset's chosen policy.
 */
export function mediaTaskOptionsForRun(
  options: Pick<
    RunDownloadOptions,
    'useGlobalMediaPreferences' | 'quality' | 'videoCodec' | 'audioQuality' | 'audioCodec' | 'missingQualityPolicy'
  >,
  saved: SettingsSnapshot,
): RunMediaTaskOptions {
  if (options.useGlobalMediaPreferences) {
    return {
      quality: saved.quality || 'best',
      audioQuality: saved.audio_quality || 'best',
      codec: saved.codec ?? 'auto',
      mediaPreferences: cloneMediaPreferences(saved.media_preferences),
      missingQualityPolicy: saved.missing_quality_policy,
    }
  }
  return {
    quality: options.quality,
    audioQuality: options.audioQuality,
    codec: 'auto',
    mediaPreferences: customMediaPreferencesForSelection(options),
    missingQualityPolicy: options.missingQualityPolicy,
  }
}
