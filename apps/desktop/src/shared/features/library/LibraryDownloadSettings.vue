<script setup lang="ts">
import { computed, ref } from 'vue';
import { mobilePickExportDirectory } from '../../api/tauri';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import { useSettingsStore, validateNamingTemplate } from '../../stores/settings';
import { downloadWorkflowError } from '../../utils/downloadWorkflow';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import DownloadOptionsFields from '../parse/DownloadOptionsFields.vue';
import { defaultRunOptions, type RunDownloadOptions } from '../parse/runDownloadOptions';

const open = defineModel<boolean>('open', { required: true });
defineProps<{ downloadLabel?: string; disabled?: boolean }>();
const emit = defineEmits<{ download: [] }>();
const options = defineModel<RunDownloadOptions | null>('options', { required: true });
const settings = useSettingsStore();
const draft = ref({ ...(options.value ?? defaultRunOptions(settings.saved)) });
const error = ref('');
const mobile = isMobilePlatform();
const validation = computed(() => {
  const preset = settings.saved.download_presets.find((p) => p.id === draft.value.downloadPresetId);
  return (
    validateNamingTemplate(draft.value.namingTemplate) ||
    (preset ? downloadWorkflowError(preset.workflow, isAndroidPlatform()) : '请选择下载预设')
  );
});
async function chooseDirectory() {
  try {
    const directory = await mobilePickExportDirectory();
    if (directory) draft.value.documentTreeOutput = directory;
  } catch (cause) {
    error.value = String(cause);
  }
}
function apply() {
  options.value = { ...draft.value, downloadDir: draft.value.downloadDir.trim() || 'downloads' };
  open.value = false;
  if (!mobile) emit('download');
}
</script>
<template>
  <UiDialog v-model="open" title="下载设置" workspace-icon="i-tabler-adjustments-horizontal">
    <div class="grid gap-4">
      <DownloadOptionsFields
        v-model:download-dir="draft.downloadDir"
        v-model:download-preset-id="draft.downloadPresetId"
        v-model:naming-template="draft.namingTemplate"
        v-model:naming-version="draft.namingVersion"
        v-model:duplicate-naming-strategy="draft.duplicateNamingStrategy"
        @manage="open = false"
        @error="error = String($event)"
      >
        <template v-if="mobile" #mobile-directory>
          <div class="library-download-directory">
            <div class="min-w-0">
              <strong>保存目录</strong>
              <span>{{ draft.documentTreeOutput?.display_name || '尚未选择目录' }}</span>
            </div>
            <UiButton variant="secondary" @click="chooseDirectory">
              <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />
              {{ draft.documentTreeOutput ? '更换目录' : '选择目录' }}
            </UiButton>
          </div>
        </template>
      </DownloadOptionsFields>
      <UiInlineNotice v-if="error || validation" tone="danger">{{ error || validation }}</UiInlineNotice>
    </div>
    <template #footer>
      <UiButton variant="secondary" @click="open = false">取消</UiButton>
      <UiButton :disabled="disabled || Boolean(validation) || (mobile && !draft.documentTreeOutput)" @click="apply">{{ mobile ? '应用到本次下载' : downloadLabel }}</UiButton>
    </template>
  </UiDialog>
</template>
<style scoped>
.library-download-directory {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-12);
  font-size: var(--font-13);
}

.library-download-directory strong,
.library-download-directory span {
  display: block;
  overflow-wrap: anywhere;
}

.library-download-directory strong {
  font-weight: 500;
}

.library-download-directory span {
  color: var(--color-muted);
  font-size: var(--font-12);
}
</style>
