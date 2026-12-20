<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { DownloadPreset } from '../../api/dto';
import { useSettingsStore } from '../../stores/settings';
import { presetMediaSummary } from './useMediaOptions';
import { builtinDownloadPresets, cloneWorkflow, downloadDraft, downloadPresetsError, workflowOutputs } from '../../utils/downloadWorkflow';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import DownloadWorkflowEditor from './DownloadWorkflowEditor.vue';
import SettingsCard from './SettingsCard.vue';

const open = defineModel<boolean>({ default: false });
const props = withDefaults(
  defineProps<{ mode?: 'create' | 'edit' | 'copy'; presetId?: string; snapshot?: DownloadPreset }>(),
  {
    mode: 'create',
    presetId: '',
  },
);
const emit = defineEmits<{ saved: [id: string] }>();
const settings = useSettingsStore();
const saving = ref(false);
const edited = ref<DownloadPreset | null>(null);
const templateId = ref('video');
const templates = builtinDownloadPresets();
const saveError = ref('');
const creating = computed(() => props.mode !== 'edit');
const modalError = computed(() => {
  if (!edited.value) return '请选择下载预设';
  const next = creating.value
    ? [...settings.saved.download_presets, edited.value]
    : settings.saved.download_presets.map((p) => (p.id === edited.value?.id ? edited.value : p));
  return downloadPresetsError(next, edited.value.id);
});
watch(open, (value) => {
  if (!value) return;
  const savedPreset = settings.saved.download_presets.find((p) => p.id === props.presetId);
  if (!savedPreset && !creating.value) {
    edited.value = null;
    return;
  }
  const source = props.snapshot ?? savedPreset ?? templates[0];
  let name = props.mode === 'copy' ? `${source.name.slice(0, 32)} 副本` : '新预设';
  const baseName = name;
  for (let suffix = 2; settings.saved.download_presets.some((p) => p.name.trim() === name); suffix++)
    name = `${baseName} ${suffix}`;
  edited.value = {
    ...downloadDraft(settings.saved, source),
    id: creating.value ? `custom-${crypto.randomUUID()}` : source.id,
    name: creating.value ? name : savedPreset!.name,
  };
  templateId.value = settings.saved.download_presets.some((p) => p.id === props.presetId) ? 'current' : 'video';
  saveError.value = '';
});
const templateOptions = computed(() => {
  const source = settings.saved.download_presets.find((p) => p.id === props.presetId);
  return [
    ...(source ? [{ label: `当前预设：${source.name}`, value: 'current' }] : []),
    ...templates.map((p) => ({ label: p.name, value: p.id })),
  ];
});
const chooseTemplate = (id: string) => {
  const source =
    id === 'current'
      ? settings.saved.download_presets.find((p) => p.id === props.presetId)
      : templates.find((p) => p.id === id);
  if (source && edited.value) {
    const draft = downloadDraft(settings.saved, source);
    edited.value.workflow = draft.workflow;
    edited.value.custom_media = draft.custom_media;
  }
};
const save = async () => {
  if (!edited.value || modalError.value || saving.value) return;
  saving.value = true;
  saveError.value = '';
  const item = { ...edited.value, name: edited.value.name.trim(), workflow: cloneWorkflow(edited.value.workflow) };
  try {
    if (!(await settings.persistDownloadPreset(item, creating.value))) {
      saveError.value = '预设保存失败，请重试';
      return;
    }
    emit('saved', item.id);
    open.value = false;
  } finally {
    saving.value = false;
  }
};
</script>

<template>
  <UiDialog
    v-model="open"
    :title="snapshot ? (creating ? '另存为预设' : '更新预设') : mode === 'edit' ? '编辑预设' : mode === 'copy' ? '复制预设' : '新增预设'"
    :size="snapshot ? 'compact' : 'default'"
    :description="snapshot ? '目录和命名不随预设保存' : '选择下载内容与输出方式'"
    workspace-icon="i-tabler-package"
    :dismissible="!saving"
    :show-close="!saving"
  >
    <div v-if="edited" class="preset-editor grid min-w-0 gap-4">
      <template v-if="snapshot">
        <UiTextField v-if="creating" v-model="edited.name" label="预设名称" :disabled="saving" :maxlength="40" />
        <p v-else class="m-0 wrap-anywhere text-sm">用这次的选择覆盖「{{ edited.name }}」？</p>
        <div class="settings-note">{{ [...workflowOutputs(edited.workflow), presetMediaSummary(edited)].filter(Boolean).join(' · ') }}</div>
      </template>
      <SettingsCard v-else title="预设" icon="i-tabler-adjustments-horizontal" framed>
        <div class="preset-editor-fields">
          <UiTextField v-model="edited.name" label="预设名称" :disabled="saving" :maxlength="40" />
          <UiSelect
            v-if="creating"
            v-model="templateId"
            label="使用模板"
            :options="templateOptions"
            :disabled="saving"
            @update:model-value="chooseTemplate"
          />
        </div>
      </SettingsCard>
      <DownloadWorkflowEditor
        v-if="!snapshot" :key="edited.id + templateId"
        v-model="edited.workflow" v-model:custom-media="edited.custom_media" :disabled="saving"
      />
      <UiInlineNotice v-if="modalError || saveError" tone="danger">{{ saveError || modalError }}</UiInlineNotice>
    </div>
    <UiInlineNotice v-else tone="danger">该预设已不存在，请关闭后重新选择。</UiInlineNotice>
    <template #footer>
      <div class="flex flex-1 justify-end gap-2">
        <UiButton variant="secondary" :disabled="saving" @click="open = false">取消</UiButton>
        <UiButton :disabled="saving || !!modalError" @click="save">{{ saving ? '正在保存…' : snapshot && !creating ? '确认更新' : '保存预设' }}</UiButton>
      </div>
    </template>
  </UiDialog>
</template>

<style scoped>
.preset-editor-fields {
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr));
  align-items: start;
  gap: var(--space-12);
}

@media (width >= 38rem) {
  .workspace-dialog .preset-editor-fields {
    grid-template-columns: minmax(0, 1fr);
  }

  .workspace-dialog .preset-editor-fields :deep(.ui-form-field),
  .workspace-dialog .preset-editor :deep(.packaging-format) {
    display: grid;
    grid-template-columns: 5rem minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .workspace-dialog .preset-editor-fields :deep(.field-control),
  .workspace-dialog .preset-editor :deep(.packaging-format .field-control) {
    margin-top: 0;
    min-width: 0;
  }
}

@media (height <= 48rem) {
  .workspace-dialog .preset-editor :deep(.settings-card.is-framed) {
    gap: var(--space-8);
    padding-block: var(--space-12);
  }
}
</style>
