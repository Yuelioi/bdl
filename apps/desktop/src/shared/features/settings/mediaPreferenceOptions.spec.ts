import { describe, expect, it } from 'vitest'
import type { MediaPreferences } from '../../api/dto'
import { createWorkflow } from '../../utils/downloadWorkflow'
import {
  applyMediaSelectionToWorkflow,
  audioCodecSelectOptions,
  audioQualitySelectOptions,
  mediaPreferencesForSelection,
  presetMediaSelection,
  presetMediaSelectionChanged,
  selectedAudioCodec,
  selectedVideoCodec,
  videoCodecSelectOptions,
  videoQualitySelectOptions,
  workflowMediaSummary,
} from './mediaPreferenceOptions'

describe('mediaPreferenceOptions', () => {
  it('ranks select options by saved priority while keeping automatic option first', () => {
    const preferences: MediaPreferences = {
      video: [
        { quality: '80', codec: 'auto' },
        { quality: '125', codec: 'auto' },
      ],
      audio: ['30280', '30251'],
      video_codecs: ['hevc', 'av1', 'avc'],
      audio_codecs: ['flac', 'eac3', 'aac'],
    }

    expect(videoQualitySelectOptions(preferences).slice(0, 3).map((option) => option.value)).toEqual([
      'best',
      '80',
      '125',
    ])
    expect(audioQualitySelectOptions(preferences).slice(0, 3).map((option) => option.value)).toEqual([
      'best',
      '30280',
      '30251',
    ])
    expect(videoCodecSelectOptions(preferences).map((option) => option.value)).toEqual([
      'auto',
      'hevc',
      'av1',
      'avc',
    ])
    expect(audioCodecSelectOptions(preferences).map((option) => option.value)).toEqual([
      'auto',
      'flac',
      'eac3',
      'aac',
    ])
  })

  it('preserves codec priority order and falls back to legacy codec when needed', () => {
    const legacy = {
      codec: 'avc' as const,
      media_preferences: {
        video: [{ quality: '120', codec: 'auto' as const }],
        audio: ['30251'],
      },
    }

    expect(selectedVideoCodec(legacy)).toBe('avc')
    expect(selectedAudioCodec(legacy)).toBe('auto')
    expect(
      mediaPreferencesForSelection(legacy, {
        quality: 'best',
        videoCodec: 'avc',
        audioQuality: 'best',
        audioCodec: 'auto',
      }),
    ).toEqual({
      video: [{ quality: '120', codec: 'auto' }],
      audio: ['30251'],
      video_codecs: ['avc', 'hevc', 'av1'],
    })
  })

  it('clears quality order for explicit tiers while keeping or clearing codec order', () => {
    const saved = {
      codec: 'auto' as const,
      media_preferences: {
        video: [{ quality: '125', codec: 'auto' as const }],
        audio: ['30280'],
        video_codecs: ['hevc', 'av1', 'avc'] as ('hevc' | 'av1' | 'avc')[],
        audio_codecs: ['flac', 'eac3', 'aac'] as ('flac' | 'eac3' | 'aac')[],
      },
    }

    expect(
      mediaPreferencesForSelection(saved, {
        quality: '120',
        videoCodec: 'hevc',
        audioQuality: '30251',
        audioCodec: 'auto',
      }),
    ).toEqual({
      video: [],
      audio: [],
      video_codecs: ['hevc', 'av1', 'avc'],
    })

    expect(
      mediaPreferencesForSelection(saved, {
        quality: 'best',
        videoCodec: 'av1',
        audioQuality: 'best',
        audioCodec: 'eac3',
      }),
    ).toEqual({
      video: [{ quality: '125', codec: 'auto' }],
      audio: ['30280'],
      video_codecs: ['av1', 'hevc', 'avc'],
      audio_codecs: ['eac3', 'flac', 'aac'],
    })
  })

  it('derives, applies, compares, and summarizes preset global vs custom media settings', () => {
    const saved = {
      quality: '80',
      audio_quality: '30280',
      codec: 'auto' as const,
      missing_quality_policy: 'skip' as const,
      media_preferences: {
        video: [{ quality: '125', codec: 'auto' as const }],
        audio: ['30280'],
        video_codecs: ['avc', 'hevc', 'av1'] as ('avc' | 'hevc' | 'av1')[],
        audio_codecs: ['aac', 'flac', 'eac3'] as ('aac' | 'flac' | 'eac3')[],
      },
    }
    const globalWorkflow = createWorkflow()
    expect(presetMediaSelection({ workflow: globalWorkflow }, saved)).toEqual({
      useGlobalMediaPreferences: true,
      quality: '80',
      videoCodec: 'avc',
      audioQuality: '30280',
      audioCodec: 'aac',
      missingQualityPolicy: 'skip',
    })
    expect(workflowMediaSummary(globalWorkflow)).toBe('跟随全局影音偏好')
    expect(presetMediaSelectionChanged({ workflow: globalWorkflow }, {
      useGlobalMediaPreferences: true,
      quality: '120',
      videoCodec: 'hevc',
      audioQuality: '30251',
      audioCodec: 'flac',
      missingQualityPolicy: 'skip',
    })).toBe(false)

    const customSelection = {
      useGlobalMediaPreferences: false,
      quality: '120',
      videoCodec: 'hevc' as const,
      audioQuality: '30251',
      audioCodec: 'flac' as const,
      missingQualityPolicy: 'lower' as const,
    }
    const customWorkflow = applyMediaSelectionToWorkflow(globalWorkflow, customSelection)
    expect(customWorkflow).toMatchObject({
      use_global_media_preferences: false,
      quality: '120',
      audio_quality: '30251',
      codec: 'auto',
      missing_quality_policy: 'lower',
      media_preferences: {
        video: [],
        audio: [],
        video_codecs: ['hevc', 'avc', 'av1'],
        audio_codecs: ['flac', 'aac', 'eac3'],
      },
    })
    expect(presetMediaSelectionChanged({ workflow: customWorkflow }, customSelection)).toBe(false)
    expect(presetMediaSelection({ workflow: customWorkflow }, saved)).toEqual(customSelection)
    expect(workflowMediaSummary(customWorkflow)).toBe('4K HEVC / H.265 / Hi-Res 无损 FLAC')

    const skipSelection = { ...customSelection, missingQualityPolicy: 'skip' as const }
    expect(presetMediaSelectionChanged({ workflow: customWorkflow }, skipSelection)).toBe(true)
    const skipWorkflow = applyMediaSelectionToWorkflow(globalWorkflow, skipSelection)
    expect(skipWorkflow.missing_quality_policy).toBe('skip')
    expect(presetMediaSelection({ workflow: skipWorkflow }, saved)).toEqual(skipSelection)
    expect(workflowMediaSummary(skipWorkflow)).toBe('4K HEVC / H.265 / Hi-Res 无损 FLAC · 不换档')

    const assetsOnly = createWorkflow()
    assetsOnly.video.enabled = false
    assetsOnly.audio.enabled = false
    assetsOnly.subtitles.enabled = true
    expect(workflowMediaSummary(assetsOnly)).toBeNull()
  })
})
