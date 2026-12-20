<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { mobilePickExportDirectory } from '../../api/tauri';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import { useSettingsStore, validateNamingTemplate } from '../../stores/settings';
import { downloadWorkflowError } from '../../utils/downloadWorkflow';
import {
  applyMediaSelectionToPreset,
  presetMediaSelection,
  presetMediaSelectionChanged,
} from '../settings/mediaPreferenceOptions';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import DownloadOptionsFields from './DownloadOptionsFields.vue';
import {
  defaultRunOptions,
  mediaTaskOptionsForRun,
  type ConfirmedDownloadOptions,
  type DownloadEstimateOptions,
} from './runDownloadOptions';

const open = defineModel<boolean>({ required: true });
const props = defineProps<{ description?: string; disabled?: boolean; submitting?: boolean; estimate?: string }>();
const emit = defineEmits<{ confirm: [options: ConfirmedDownloadOptions]; estimate: [options: DownloadEstimateOptions] }>();
const settings = useSettingsStore();
const mobile = isMobilePlatform();
const draft = ref(defaultRunOptions(settings.saved));
const revision = ref(0);
const saving = ref(false);
const error = ref('');
const busy = computed(() => saving.value || props.submitting);
const preset = computed(() => settings.saved.download_presets.find(p => p.id === draft.value.downloadPresetId));
const invalid = computed(() => validateNamingTemplate(draft.value.namingTemplate)
  || (preset.value ? downloadWorkflowError(preset.value.workflow, isAndroidPlatform()) : '请选择下载预设'));

function reset() {
  draft.value = defaultRunOptions(settings.saved);
  revision.value++;
  error.value = '';
}
watch(open, visible => { if (visible) reset(); }, { immediate: true });
watch(
  () => draft.value.downloadPresetId,
  (nextId, prevId) => {
    if (!open.value || nextId === prevId || saving.value) return;
    const nextPreset = settings.saved.download_presets.find(p => p.id === nextId);
    Object.assign(draft.value, presetMediaSelection(nextPreset, settings.saved));
  },
);
watch(
  [
    open,
    () => preset.value?.id,
    () => draft.value.useGlobalMediaPreferences,
    () => draft.value.quality,
    () => draft.value.videoCodec,
    () => draft.value.audioQuality,
    () => draft.value.audioCodec,
    () => draft.value.missingQualityPolicy,
  ],
  ([visible, selectedId]) => {
    if (visible && selectedId && !saving.value) {
      emit('estimate', {
        downloadPresetId: selectedId,
        ...mediaTaskOptionsForRun(draft.value, settings.saved),
      });
    }
  },
  { immediate: true },
);
async function chooseDirectory() {
  try {
    const directory = await mobilePickExportDirectory();
    if (directory) {
      draft.value.documentTreeOutput = directory;
      error.value = '';
    }
  } catch (cause) {
    error.value = String(cause);
  }
}
async function confirm() {
  if (busy.value || props.disabled || invalid.value || (mobile && !draft.value.documentTreeOutput)) return;
  const options: ConfirmedDownloadOptions = {
    ...draft.value,
    downloadDir: draft.value.downloadDir.trim() || 'downloads',
    ...mediaTaskOptionsForRun(draft.value, settings.saved),
  };
  error.value = '';
  const selectedPreset = preset.value;
  const presetSwitched = options.downloadPresetId !== settings.saved.selected_download_preset;
  const mediaChanged = Boolean(selectedPreset && presetMediaSelectionChanged(selectedPreset, draft.value));
  if (selectedPreset && mediaChanged) {
    saving.value = true;
    try {
      await settings.persistDownloadPreset(
        applyMediaSelectionToPreset(selectedPreset, draft.value),
        false,
        presetSwitched,
      );
    } finally {
      saving.value = false;
    }
  } else if (presetSwitched) {
    saving.value = true;
    try {
      await settings.saveAppPreferences({
        selected_download_preset: options.downloadPresetId,
      });
    } finally {
      saving.value = false;
    }
  }
  if (open.value && !props.disabled) emit('confirm', options);
}
</script>

<template>
  <UiDialog
    v-model="open" title="下载设置" :description="description" workspace-icon="i-tabler-adjustments-horizontal"
    centered :dismissible="!busy" :show-close="!busy">
    <div class="download-dialog">
      <slot />
      <DownloadOptionsFields
        :key="revision"
        v-model:download-dir="draft.downloadDir"
        v-model:download-preset-id="draft.downloadPresetId"
        v-model:use-global-media-preferences="draft.useGlobalMediaPreferences"
        v-model:quality="draft.quality"
        v-model:video-codec="draft.videoCodec"
        v-model:audio-quality="draft.audioQuality"
        v-model:audio-codec="draft.audioCodec"
        v-model:missing-quality-policy="draft.missingQualityPolicy"
        v-model:naming-template="draft.namingTemplate"
        v-model:naming-version="draft.namingVersion"
        v-model:duplicate-naming-strategy="draft.duplicateNamingStrategy"
        :directory-name="draft.documentTreeOutput?.display_name"
        :disabled="busy"
        @choose-directory="chooseDirectory"
        @manage="open = false"
        @error="error = String($event)"
      />
      <UiInlineNotice v-if="error || invalid" tone="danger">{{ error || invalid }}</UiInlineNotice>
      <div class="preferences">
        <span v-if="estimate" class="estimate">{{ estimate }}</span>
        <UiButton size="compact" variant="ghost" :disabled="busy" @click="reset">恢复默认偏好</UiButton>
      </div>
    </div>
    <template #footer>
      <UiButton variant="secondary" :disabled="busy" @click="open = false">取消</UiButton>
      <UiButton :disabled="busy || disabled || !!invalid || (mobile && !draft.documentTreeOutput)" @click="confirm">
        <UIcon name="i-tabler-download" aria-hidden="true" />开始下载
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.download-dialog {
  display: grid;
  gap: var(--space-10);
  min-width: 0;
}

.preferences {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-4);
}

.estimate {
  margin-inline-end: auto;
  color: var(--workspace-muted);
  font-size: var(--font-12);
}
</style>
