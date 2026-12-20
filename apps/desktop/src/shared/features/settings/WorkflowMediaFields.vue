<script setup lang="ts">
import { computed } from 'vue';
import type { DownloadWorkflow } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import { globalMedia } from '../../utils/downloadWorkflow';
import UiCheckbox from '../../ui/Checkbox.vue';
import UiSelect from '../../ui/Select.vue';
import SettingsCard from './SettingsCard.vue';
import { policyOptions, useMediaOptions } from './useMediaOptions';

const flow = defineModel<DownloadWorkflow>({ required: true });
const custom = defineModel<boolean>('custom', { required: true });
defineProps<{ disabled?: boolean }>();
const settings = useSettingsStore();
const { videoCodecOptions, audioCodecOptions, videoCodec, audioCodec, videoOptions, audioOptions } =
  useMediaOptions(() => flow.value);
const explicitQuality = computed(() =>
  (flow.value.video.enabled && flow.value.quality !== 'best') ||
  (flow.value.audio.enabled && flow.value.audio_quality !== 'best'),
);
function followGlobal(value: boolean | 'indeterminate') {
  custom.value = !value;
  if (value) Object.assign(flow.value, globalMedia(settings.saved));
}
function chooseQuality(key: 'quality' | 'audio_quality', value: string) {
  if (!explicitQuality.value && value !== 'best') flow.value.missing_quality_policy = 'lower';
  flow.value[key] = value;
  custom.value = true;
}
const policy = computed({
  get: () => flow.value.missing_quality_policy === 'lower' ? 'lower' : 'skip',
  set: (value: string) => {
    flow.value.missing_quality_policy = value === 'lower' ? 'lower' : 'skip';
    custom.value = true;
  },
});
</script>

<template>
  <SettingsCard v-if="flow.video.enabled || flow.audio.enabled" title="影音偏好" icon="i-tabler-adjustments" framed>
    <template #title-actions>
      <UiCheckbox
        class="ms-auto"
        :model-value="!custom"
        label="跟随全局"
        :disabled="disabled"
        @update:model-value="followGlobal"
      />
    </template>
    <div class="media-fields">
      <template v-if="flow.video.enabled">
        <UiSelect
          :model-value="flow.quality" label="视频画质" tall-menu :options="videoOptions" :disabled="disabled"
          @update:model-value="chooseQuality('quality', $event)"
        />
        <UiSelect
          v-model="videoCodec" label="视频编码" :options="videoCodecOptions" :disabled="disabled"
          @update:model-value="custom = true" />
      </template>
      <template v-if="flow.audio.enabled">
        <UiSelect
          :model-value="flow.audio_quality" label="音频质量" :options="audioOptions" :disabled="disabled"
          @update:model-value="chooseQuality('audio_quality', $event)"
        />
        <UiSelect
          v-model="audioCodec" label="音频编码" :options="audioCodecOptions" :disabled="disabled"
          @update:model-value="custom = true" />
      </template>
      <UiSelect
        v-if="explicitQuality" v-model="policy" class="media-policy" label="指定档位不可用时"
        :options="policyOptions" :disabled="disabled" />
    </div>
  </SettingsCard>
</template>

<style scoped>
.media-fields {
  container: media-fields / inline-size;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-10) var(--space-16);
}

.media-policy {
  grid-column: 1 / -1;
}

.media-fields :deep(.field-control) {
  min-width: 0;
}

@container media-fields (min-width: 26rem) {
  .media-fields :deep(.ui-form-field) {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .media-fields :deep(.field-control) {
    margin-top: 0;
  }
}

@container media-fields (width < 16rem) {
  .media-fields :deep(.ui-form-field) {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    align-items: center;
    gap: var(--space-6);
  }
}
</style>
