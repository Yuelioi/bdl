<script setup lang="ts">
import { computed } from 'vue';
import type { AudioCodecPreference, VideoCodecPreference } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import UiSelect from '../../ui/Select.vue';
import SettingsCard from './SettingsCard.vue';
import {
  audioCodecSelectOptions,
  audioQualitySelectOptions,
  emptyMediaPreferences,
  missingQualityPolicyOptions,
  normalizeMissingQualityPolicy,
  selectedAudioCodec,
  selectedVideoCodec,
  videoCodecSelectOptions,
  videoQualitySelectOptions,
} from './mediaPreferenceOptions';

const useGlobal = defineModel<boolean>('useGlobal', { required: true });
const quality = defineModel<string>('quality', { required: true });
const videoCodec = defineModel<VideoCodecPreference>('videoCodec', { required: true });
const audioQuality = defineModel<string>('audioQuality', { required: true });
const audioCodec = defineModel<AudioCodecPreference | 'auto'>('audioCodec', { required: true });
const missingQualityPolicy = defineModel<'lower' | 'skip'>('missingQualityPolicy', { required: true });

const props = defineProps<{
  includesVideo: boolean;
  includesAudio: boolean;
  disabled?: boolean;
}>();

const settings = useSettingsStore();
const emptyPreferences = emptyMediaPreferences();
const visible = computed(() => props.includesVideo || props.includesAudio);
const fieldsDisabled = computed(() => Boolean(props.disabled) || useGlobal.value);

const activePreferences = computed(() => (useGlobal.value ? settings.saved.media_preferences : emptyPreferences));
const videoQualityOptions = computed(() => videoQualitySelectOptions(activePreferences.value));
const videoCodecOptions = computed(() => videoCodecSelectOptions(activePreferences.value));
const audioQualityOptions = computed(() => audioQualitySelectOptions(activePreferences.value));
const audioCodecOptions = computed(() => audioCodecSelectOptions(activePreferences.value));

const needsMissingPolicy = computed(() => {
  const currentVideo = useGlobal.value ? settings.saved.quality || 'best' : quality.value;
  const currentAudio = useGlobal.value ? settings.saved.audio_quality || 'best' : audioQuality.value;
  return (props.includesVideo && currentVideo !== 'best') || (props.includesAudio && currentAudio !== 'best');
});

const displayQuality = computed({
  get: () => (useGlobal.value ? settings.saved.quality || 'best' : quality.value),
  set: (value: string) => {
    if (useGlobal.value) return;
    const wasAutomatic = !needsMissingPolicy.value;
    quality.value = value;
    if (wasAutomatic && value !== 'best') missingQualityPolicy.value = 'lower';
  },
});
const displayVideoCodec = computed({
  get: () => (useGlobal.value ? selectedVideoCodec(settings.saved) : videoCodec.value),
  set: (value: string) => {
    if (!useGlobal.value) videoCodec.value = value as VideoCodecPreference;
  },
});
const displayAudioQuality = computed({
  get: () => (useGlobal.value ? settings.saved.audio_quality || 'best' : audioQuality.value),
  set: (value: string) => {
    if (useGlobal.value) return;
    const wasAutomatic = !needsMissingPolicy.value;
    audioQuality.value = value;
    if (wasAutomatic && value !== 'best') missingQualityPolicy.value = 'lower';
  },
});
const displayAudioCodec = computed({
  get: () => (useGlobal.value ? selectedAudioCodec(settings.saved) : audioCodec.value),
  set: (value: string) => {
    if (!useGlobal.value) audioCodec.value = value as AudioCodecPreference | 'auto';
  },
});
const displayMissingQualityPolicy = computed({
  get: () =>
    useGlobal.value ? normalizeMissingQualityPolicy(settings.saved.missing_quality_policy) : missingQualityPolicy.value,
  set: (value: string) => {
    if (!useGlobal.value) missingQualityPolicy.value = normalizeMissingQualityPolicy(value);
  },
});
</script>

<template>
  <SettingsCard v-if="visible" title="影音偏好" icon="i-tabler-movie" framed>
    <div class="media-preference-card">
      <label class="media-global-toggle">
        <span class="media-global-label">使用全局影音偏好设置</span>
        <USwitch v-model="useGlobal" aria-label="使用全局影音偏好设置" :disabled="disabled" />
      </label>
      <div class="media-preference-grid" :class="{ 'is-locked': useGlobal }">
        <UiSelect
          v-if="includesVideo"
          v-model="displayQuality"
          label="视频画质"
          tall-menu
          :options="videoQualityOptions"
          :disabled="fieldsDisabled"
        />
        <UiSelect
          v-if="includesVideo"
          v-model="displayVideoCodec"
          label="视频编码"
          :options="videoCodecOptions"
          :disabled="fieldsDisabled"
        />
        <UiSelect
          v-if="includesAudio"
          v-model="displayAudioQuality"
          label="音频质量"
          :options="audioQualityOptions"
          :disabled="fieldsDisabled"
        />
        <UiSelect
          v-if="includesAudio"
          v-model="displayAudioCodec"
          label="音频编码"
          :options="audioCodecOptions"
          :disabled="fieldsDisabled"
        />
        <UiSelect
          v-if="needsMissingPolicy"
          v-model="displayMissingQualityPolicy"
          class="media-missing-policy"
          label="指定档位不可用时"
          :options="missingQualityPolicyOptions"
          :disabled="fieldsDisabled"
        />
      </div>
      <p v-if="!useGlobal && needsMissingPolicy" class="media-fallback-note" role="status" aria-live="polite">
        {{ missingQualityPolicy === 'lower' ? '所选档位不可用时将自动切换至其他可用档位。' : '所选档位不可用时不创建任务。' }}
      </p>
    </div>
  </SettingsCard>
</template>

<style scoped>
.media-preference-card {
  container: media-preference-card / inline-size;
  min-width: 0;
  display: grid;
  gap: var(--space-12);
}

.media-global-toggle {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-12);
  cursor: pointer;
}

.media-global-label {
  color: var(--color-muted);
  font-size: var(--font-13);
  font-weight: 500;
  line-height: 1.125rem;
}

.media-preference-grid {
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-12);
  transition: opacity 150ms ease;
}

.media-preference-grid.is-locked {
  opacity: 0.56;
}

.media-preference-grid.is-locked :deep(.ui-select) {
  cursor: not-allowed;
}

.media-preference-grid :deep(.media-missing-policy) {
  grid-column: 1 / -1;
}

.media-preference-card .media-preference-grid :deep(.ui-form-field) {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-6);
}

.media-preference-card .media-preference-grid :deep(.field-control) {
  min-width: 0;
  margin-top: 0;
}

.media-fallback-note {
  margin: 0;
  color: var(--color-muted);
  font-size: var(--font-12);
  line-height: 1.5;
}

@media (prefers-reduced-motion: reduce) {
  .media-preference-grid {
    transition: none;
  }
}

@media (width <= 32rem) {
  .media-preference-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-8);
  }

  .media-preference-card .media-preference-grid :deep(.ui-form-field) {
    grid-template-columns: 3.5rem minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .media-preference-card .media-preference-grid :deep(.media-missing-policy.ui-form-field) {
    grid-template-columns: minmax(0, 1fr);
    align-items: stretch;
    gap: var(--space-6);
  }
}

@container media-preference-card (width < 29rem) {
  .media-preference-grid {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-8);
  }

  .media-preference-card .media-preference-grid :deep(.ui-form-field) {
    grid-template-columns: 3.5rem minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .media-preference-card .media-preference-grid :deep(.media-missing-policy.ui-form-field) {
    grid-template-columns: minmax(0, 1fr);
    align-items: stretch;
    gap: var(--space-6);
  }
}
</style>
