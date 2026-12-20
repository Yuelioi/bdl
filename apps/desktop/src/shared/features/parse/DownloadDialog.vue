<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { DownloadWorkflow } from '../../api/dto';
import { mobilePickExportDirectory } from '../../api/tauri';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import { useSettingsStore, validateNamingTemplate } from '../../stores/settings';
import { cloneWorkflow, defaultDownloadDraft, downloadWorkflowError, workflowExtension, workflowOutputs } from '../../utils/downloadWorkflow';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import DownloadWorkflowEditor from '../settings/DownloadWorkflowEditor.vue';
import PresetManager from '../settings/PresetManager.vue';
import DownloadOptionsFields from './DownloadOptionsFields.vue';
import DownloadPresetBar from './DownloadPresetBar.vue';
import { defaultRunOptions, type RunDownloadOptions } from './runDownloadOptions';

const open = defineModel<boolean>({ required: true });
const props = defineProps<{ description?: string; disabled?: boolean; submitting?: boolean; estimate?: string }>();
const emit = defineEmits<{ confirm: [options: RunDownloadOptions]; estimate: [workflow: DownloadWorkflow | null] }>();
const settings = useSettingsStore();
const mobile = isMobilePlatform();
const draft = ref(defaultRunOptions(settings.saved));
const recipe = ref(defaultDownloadDraft(settings.saved));
const revision = ref(0);
const saving = ref(false);
const error = ref('');
const managerOpen = ref(false);
const managerKind = ref<'download' | 'naming'>('download');
const busy = computed(() => saving.value || props.submitting);
const workflow = computed(() => recipe.value.workflow);
const workflowProblem = computed(() => downloadWorkflowError(workflow.value, isAndroidPlatform()));
const outputs = computed(() => workflowOutputs(workflow.value));
const hasContent = computed(() => {
  const flow = workflow.value;
  return flow.nfo || [flow.video, flow.audio, flow.cover, flow.subtitles, flow.danmaku].some(rule => rule.enabled);
});
const namingProblem = computed(() => validateNamingTemplate(draft.value.namingTemplate));
const missingDirectory = computed(() => mobile && !draft.value.documentTreeOutput);
const canSaveLocation = computed(() => !namingProblem.value && !missingDirectory.value &&
  JSON.stringify(draft.value) !== JSON.stringify(defaultRunOptions(settings.saved)));

function reset() {
  draft.value = defaultRunOptions(settings.saved);
  recipe.value = defaultDownloadDraft(settings.saved);
  revision.value++;
  error.value = '';
}
watch(open, visible => {
  if (visible) reset();
  else managerOpen.value = false;
}, { immediate: true });
// Editing metadata and naming templates does not change the source streams or asset sizes.
watch(() => {
  const flow = workflow.value;
  return [open.value, workflowProblem.value, { ...flow, nfo_options: undefined }];
}, () => {
  if (open.value) emit('estimate', workflowProblem.value ? null : cloneWorkflow(workflow.value));
}, { deep: true, immediate: true });

function manage(kind: 'download' | 'naming') {
  managerKind.value = kind;
  managerOpen.value = true;
}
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
async function saveLocation() {
  if (busy.value || !canSaveLocation.value) return;
  saving.value = true;
  try {
    const options = draft.value;
    const saved = await settings.saveAppPreferences({
      naming_template: options.namingTemplate,
      naming_template_version: options.namingVersion,
      duplicate_naming_strategy: options.duplicateNamingStrategy,
      ...(mobile ? { document_tree_output: options.documentTreeOutput } : { download_dir: options.downloadDir.trim() || 'downloads' }),
    });
    error.value = saved ? '' : '目录与命名保存失败，可以重试或直接下载。';
    if (saved) draft.value = defaultRunOptions(settings.saved);
  } finally {
    saving.value = false;
  }
}
function confirm() {
  if (busy.value || props.disabled || workflowProblem.value || namingProblem.value || missingDirectory.value) return;
  emit('confirm', {
    ...draft.value,
    downloadDir: draft.value.downloadDir.trim() || 'downloads',
    downloadWorkflow: cloneWorkflow(workflow.value),
  });
}
</script>

<template>
  <UiDialog
    v-model="open" title="下载设置" :description="description" workspace-icon="i-tabler-adjustments-horizontal"
    centered :dismissible="!busy" :show-close="!busy">
    <div :key="revision" class="download-dialog">
      <slot />
      <DownloadPresetBar v-model="recipe" :disabled="busy" @manage="manage('download')" />
      <DownloadWorkflowEditor
        v-model="recipe.workflow"
        v-model:custom-media="recipe.custom_media"
        :disabled="busy"
        compact
      />
      <DownloadOptionsFields
        v-model:download-dir="draft.downloadDir"
        v-model:naming-template="draft.namingTemplate"
        v-model:naming-version="draft.namingVersion"
        v-model:duplicate-naming-strategy="draft.duplicateNamingStrategy"
        :directory-name="draft.documentTreeOutput?.display_name"
        :extension="workflowExtension(workflow)"
        :disabled="busy"
        :can-save="canSaveLocation"
        @choose-directory="chooseDirectory"
        @save="saveLocation"
        @manage="manage('naming')"
        @error="error = String($event)"
      />
      <UiInlineNotice v-if="error" tone="danger">{{ error }}</UiInlineNotice>
      <p v-else-if="!hasContent" class="settings-note" role="status">请至少选择一种下载内容。</p>
      <UiInlineNotice v-else-if="workflowProblem || namingProblem" tone="warning">
        {{ workflowProblem || namingProblem }}
      </UiInlineNotice>
      <div v-else class="output-preview" aria-label="本次输出预览">
        <span>将生成</span>
        <span>{{ outputs.join('、') }}</span>
      </div>
      <UiDialog v-model="managerOpen" title="管理预设" workspace-icon="i-tabler-list-details" centered>
        <PresetManager v-model:kind="managerKind" />
        <template #footer>
          <UiButton variant="secondary" @click="managerOpen = false">返回下载</UiButton>
        </template>
      </UiDialog>
    </div>
    <template #footer>
      <UiButton v-if="missingDirectory" :disabled="busy" @click="chooseDirectory">
        <UIcon name="i-tabler-folder-open" aria-hidden="true" />选择目录
      </UiButton>
      <span v-else-if="estimate" class="estimate" aria-live="polite">{{ estimate }}</span>
      <UiButton class="reset-draft" variant="ghost" size="compact" title="恢复默认偏好" aria-label="恢复默认偏好" :disabled="busy" @click="reset">
        <UIcon name="i-tabler-restore" class="size-4" aria-hidden="true" />
        <span class="reset-label">恢复默认</span>
      </UiButton>
      <UiButton variant="secondary" :disabled="busy" @click="open = false">取消</UiButton>
      <UiButton :disabled="busy || disabled || !!workflowProblem || !!namingProblem || missingDirectory" @click="confirm">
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

.download-dialog :deep(.workflow-editor) {
  gap: var(--space-10);
}

.download-dialog :deep(.disclosure-card > summary) {
  min-height: 2.75rem;
  padding: var(--space-10) var(--space-16);
}

.output-preview {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: var(--space-8);
  font-size: var(--font-13);
  color: var(--color-text);
}

.output-preview > span:first-child,
.estimate {
  color: var(--workspace-muted);
}

.reset-draft {
  margin-inline-start: auto;
}

@media (width < 32rem) {
  .reset-label {
    display: none;
  }
}

.estimate {
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}
</style>
