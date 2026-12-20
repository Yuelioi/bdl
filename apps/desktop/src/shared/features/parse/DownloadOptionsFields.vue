<script setup lang="ts">
import { open } from '@tauri-apps/plugin-dialog';
import { usePhoneLayout } from '../../ui/phoneLayout';
import { duplicateNamingOptions } from '../settings/settingsCatalog';
import NamingPresetSelect from '../settings/NamingPresetSelect.vue';
import DownloadPresetDialog from '../settings/DownloadPresetDialog.vue';
import { useUiStore } from '../../stores/ui';
import PresetSelectActions from '../settings/PresetSelectActions.vue';
import MediaPreferenceCard from '../settings/MediaPreferenceCard.vue';
import SettingsCard from '../settings/SettingsCard.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { computed, ref } from 'vue';
import type { AudioCodecPreference, SettingsSnapshot, VideoCodecPreference } from '../../api/dto';
import { isMobilePlatform } from '../../platform/environment';
import { useSettingsStore } from '../../stores/settings';
import UiButton from '../../ui/Button.vue';
import { workflowExtension, workflowOutputs } from '../../utils/downloadWorkflow';
defineProps<{ disabled?: boolean; directoryName?: string | null }>();
const emit = defineEmits<{ chooseDirectory: []; manage: []; error: [error: unknown] }>();
const downloadDir = defineModel<string>('downloadDir', { required: true });
const downloadPresetId = defineModel<string>('downloadPresetId', { required: true });
const useGlobalMediaPreferences = defineModel<boolean>('useGlobalMediaPreferences', { required: true });
const quality = defineModel<string>('quality', { required: true });
const videoCodec = defineModel<VideoCodecPreference>('videoCodec', { required: true });
const audioQuality = defineModel<string>('audioQuality', { required: true });
const audioCodec = defineModel<AudioCodecPreference | 'auto'>('audioCodec', { required: true });
const missingQualityPolicy = defineModel<'lower' | 'skip'>('missingQualityPolicy', { required: true });
const namingTemplate = defineModel<string>('namingTemplate', { required: true });
const namingVersion = defineModel<1 | 2>('namingVersion', { required: true });
const duplicateNamingStrategy = defineModel<SettingsSnapshot['duplicate_naming_strategy']>('duplicateNamingStrategy', {
  required: true,
});
const settings = useSettingsStore();
const phone = usePhoneLayout();
const namingOptions = computed(() => duplicateNamingOptions.map(option =>
  phone.value && option.value === 'skip_existing' ? { ...option, label: '跳过已有文件' } : option,
));
const mobile = isMobilePlatform();
const selectedPreset = computed(() => settings.saved.download_presets.find((p) => p.id === downloadPresetId.value));
const effectiveOutputExtension = computed(() =>
  selectedPreset.value ? workflowExtension(selectedPreset.value.workflow) : 'mp4',
);
const outputPreview = computed(() => (selectedPreset.value ? workflowOutputs(selectedPreset.value.workflow) : []));
const includesVideo = computed(() => selectedPreset.value?.workflow.video.enabled ?? true);
const includesAudio = computed(() => selectedPreset.value?.workflow.audio.enabled ?? true);
const downloadPresetOpen = ref(false);
const downloadPresetMode = ref<'create' | 'edit' | 'copy'>('create');
const openDownloadPreset = (mode: 'create' | 'edit' | 'copy' = 'create') => {
  downloadPresetMode.value = mode;
  downloadPresetOpen.value = true;
};
const ui = useUiStore();
const managePresets = () => {
  emit('manage');
  ui.openPresetSettings('download');
};
const chooseDownloadDir = async () => {
  if (isMobilePlatform()) return;
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择保存目录',
      defaultPath: downloadDir.value || settings.saved.download_dir || undefined,
    });
    if (typeof selected === 'string') {
      downloadDir.value = selected;
    }
  } catch (error) {
    emit('error', error);
  }
};
</script>
<template>
  <div class="options-fields">
    <SettingsCard title="下载内容" icon="i-tabler-package" framed>
      <div class="options-preset-row">
        <UiSelect
          v-model="downloadPresetId"
          label="下载预设"
          :options="settings.saved.download_presets.map((preset) => ({ label: preset.name, value: preset.id }))"
          :disabled="disabled"
        />
        <PresetSelectActions
          manage-label="管理下载预设"
          :disabled="disabled"
          :create-disabled="settings.saved.download_presets.length >= 32"
          @create="openDownloadPreset()"
          @manage="managePresets"
        />
      </div>
      <div v-if="outputPreview.length" class="options-preview" aria-label="本次输出预览">
        <span>将生成</span>
        <ul class="m-0 flex list-none flex-wrap gap-x-3 gap-y-1 p-0 text-(--color-text)">
          <li v-for="item in outputPreview" :key="item">{{ item }}</li>
        </ul>
      </div>
    </SettingsCard>
    <MediaPreferenceCard
      v-model:use-global="useGlobalMediaPreferences"
      v-model:quality="quality"
      v-model:video-codec="videoCodec"
      v-model:audio-quality="audioQuality"
      v-model:audio-codec="audioCodec"
      v-model:missing-quality-policy="missingQualityPolicy"
      :includes-video="includesVideo"
      :includes-audio="includesAudio"
      :disabled="disabled"
    />
    <SettingsCard title="保存与命名" icon="i-tabler-folder-open" framed>
      <div v-if="!mobile" class="options-preset-row">
        <UiTextField v-model="downloadDir" label="保存目录" placeholder="留空时使用 downloads" :disabled="disabled" />
        <UiButton variant="secondary" :disabled="disabled" @click="chooseDownloadDir">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />选择
        </UiButton>
      </div>
      <div v-else class="export-directory">
        <div>
          <strong>保存目录</strong>
          <span>{{ directoryName || '尚未选择目录' }}</span>
        </div>
        <UiButton :variant="directoryName ? 'secondary' : 'primary'" :disabled="disabled" @click="emit('chooseDirectory')">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />
          {{ directoryName ? '更换目录' : '选择目录' }}
        </UiButton>
      </div>
      <NamingPresetSelect
        v-model="namingTemplate"
        v-model:version="namingVersion"
        :disabled="disabled"
        :extension="effectiveOutputExtension"
        @manage="emit('manage')"
      />
      <UiSelect v-model="duplicateNamingStrategy" label="重名处理" :options="namingOptions" :disabled="disabled" />
    </SettingsCard>
  </div>
  <DownloadPresetDialog
    :apply-on-save="false"
    v-model="downloadPresetOpen"
    :mode="downloadPresetMode"
    :preset-id="downloadPresetId"
    @saved="
      (id) => {
        downloadPresetId = id;
      }
    "
  />
</template>
<style scoped>
.options-fields {
  container: download-fields / inline-size;
  display: grid;
  gap: var(--space-12);
}

.options-preset-row {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: var(--space-8);
}

.export-directory {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-12);
  font-size: var(--font-13);
  overflow-wrap: anywhere;
}

.export-directory strong {
  font-weight: 500;
}

.export-directory span {
  display: block;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.options-preview,
.options-fields :deep(.naming-preview) {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-4) var(--space-8);
  padding: var(--space-8) var(--space-12);
  border-radius: var(--radius-6);
  background: var(--color-inset);
  color: var(--color-muted);
  font-size: var(--font-12);
  overflow-wrap: anywhere;
}

.options-fields :deep(.naming-preview code) {
  color: var(--color-text);
}

.workspace-dialog .options-preview,
.workspace-dialog .options-fields :deep(.naming-preview) {
  border-radius: var(--radius-8);
  background: light-dark(#f3f5fc, #292e3b);
  color: var(--workspace-muted);
}

@media (height <= 40rem) {
  .workspace-dialog .options-fields :deep(.settings-card) {
    gap: var(--space-8);
    padding-block: var(--space-10);
  }
}

@container download-fields (min-width: 17rem) {
  .options-fields :deep(.ui-form-field) {
    display: grid;
    grid-template-columns: var(--option-label, 5.5rem) minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .options-fields :deep(.field-control) {
    min-width: 0;
    margin-top: 0;
  }

  .options-preview,
  .options-fields :deep(.naming-preview) {
    margin-inline-start: calc(var(--option-label, 5.5rem) + var(--space-8));
  }
}

@container download-fields (width < 29rem) {
  .options-fields :deep(.settings-card) {
    --option-label: 3.25rem;
    --height-input: 1.875rem;
  }

  .options-fields :deep(.ui-form-field) {
    min-width: 0;
  }

  .options-preview,
  .options-fields :deep(.naming-preview) {
    padding: 0.3125rem 0.5rem;
  }

  .export-directory > div {
    display: grid;
    grid-template-columns: var(--option-label) minmax(0, 1fr);
    gap: var(--space-8);
    align-items: center;
  }
}

@container download-fields (width < 15rem) {
  .options-preset-row:has(> .preset-select-actions),
  .options-fields :deep(.naming-preset-row.has-actions) {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
