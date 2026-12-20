import { computed } from 'vue'
import type { AudioCodecPreference, DownloadPreset, DownloadWorkflow, VideoCodecPreference } from '../../api/dto'
import type { SelectOption } from '../../ui/Select.vue'
import {
  audioQualityOptions,
  audioCodecOptions as audioCodecCatalog,
  codecOptions,
  videoQualityOptions,
  videoQualityLevels,
} from './settingsCatalog'

export const videoCodecLevels = codecOptions.filter((option) => option.value !== 'auto');
export const audioLevels = audioQualityOptions.filter((option) => option.value !== 'best');
const rankedOptions = (options: readonly SelectOption[], order: readonly string[]) =>
  [...options].sort((a, b) => {
    const aRank = order.indexOf(a.value);
    const bRank = order.indexOf(b.value);
    return (aRank < 0 ? order.length : aRank) - (bRank < 0 ? order.length : bRank);
  });
export const completeOrder = (options: readonly SelectOption[], order: readonly string[]) => [
  ...order,
  ...options.filter((option) => !order.includes(option.value)).map((option) => option.value),
];
export const policyOptions = [
  { label: '允许自动换档', value: 'lower' },
  { label: '不换档', value: 'skip' },
];

export function useMediaOptions(target: () => Pick<DownloadWorkflow, 'media_preferences' | 'codec'>) {
  const videoCodecOptions = computed(() => [
    codecOptions[0]!,
    ...rankedOptions(videoCodecLevels, target().media_preferences.video_codecs ?? []),
  ]);
  const audioCodecOptions = computed(() => [
    { label: '自动', value: 'auto' },
    ...rankedOptions(audioCodecCatalog, target().media_preferences.audio_codecs ?? []),
  ]);
  const videoCodec = computed({
    get: () => target().media_preferences.video_codecs?.[0] ?? target().codec,
    set: (value: string) => {
      target().codec = 'auto';
      target().media_preferences.video_codecs =
        value === 'auto'
          ? []
          : (completeOrder(videoCodecLevels, [
              value,
              ...(target().media_preferences.video_codecs ?? []).filter((codec) => codec !== value),
            ]) as Exclude<VideoCodecPreference, 'auto'>[]);
    },
  });
  const audioCodec = computed({
    get: () => target().media_preferences.audio_codecs?.[0] ?? 'auto',
    set: (value: string) => {
      target().media_preferences.audio_codecs =
        value === 'auto'
          ? []
          : (completeOrder(audioCodecCatalog, [
              value,
              ...(target().media_preferences.audio_codecs ?? []).filter((codec) => codec !== value),
            ]) as AudioCodecPreference[]);
    },
  });
  const videoOptions = computed(() => [
    videoQualityOptions[0]!,
    ...rankedOptions(
      videoQualityLevels,
      target().media_preferences.video.map((rule) => rule.quality),
    ),
  ]);
  const audioOptions = computed(() => [
    audioQualityOptions[0]!,
    ...rankedOptions(audioLevels, target().media_preferences.audio),
  ]);
  return { videoCodecOptions, audioCodecOptions, videoCodec, audioCodec, videoOptions, audioOptions }
}

export function presetMediaSummary(preset: DownloadPreset) {
  const flow = preset.workflow
  if (!flow.video.enabled && !flow.audio.enabled) return ''
  if (!preset.custom_media) return '跟随全局影音偏好'
  const labels: string[] = []
  if (flow.video.enabled) {
    const videoCodec = flow.media_preferences.video_codecs?.[0] ?? flow.codec
    labels.push(flow.quality === 'best' ? '最佳画质' : videoQualityOptions.find(o => o.value === flow.quality)?.label ?? flow.quality)
    if (videoCodec !== 'auto') labels.push(codecOptions.find(o => o.value === videoCodec)?.label ?? videoCodec)
  }
  if (flow.audio.enabled) {
    const audioCodec = flow.media_preferences.audio_codecs?.[0]
    labels.push(flow.audio_quality === 'best' ? '最佳音质' : audioQualityOptions.find(o => o.value === flow.audio_quality)?.label ?? flow.audio_quality)
    if (audioCodec) labels.push(audioCodecCatalog.find(o => o.value === audioCodec)?.label ?? audioCodec)
  }
  if (flow.missing_quality_policy !== 'lower' && ((flow.video.enabled && flow.quality !== 'best') ||
    (flow.audio.enabled && flow.audio_quality !== 'best'))) labels.push('不换档')
  return labels.join(' · ')
}
