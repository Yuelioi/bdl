<script setup lang="ts">
import { open } from '@tauri-apps/plugin-dialog';
import { duplicateNamingOptions } from '../settings/settingsCatalog';
import NamingPresetSelect from '../settings/NamingPresetSelect.vue';
import DownloadPresetDialog from '../settings/DownloadPresetDialog.vue';
import { useUiStore } from '../../stores/ui';
import PresetSelectActions from '../settings/PresetSelectActions.vue';
import SettingsCard from '../settings/SettingsCard.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { computed, ref } from 'vue';
import type { SettingsSnapshot } from '../../api/dto';
import { isMobilePlatform } from '../../platform/environment';
import { useSettingsStore } from '../../stores/settings';
import UiButton from '../../ui/Button.vue';
import { workflowExtension, workflowOutputs } from '../../utils/downloadWorkflow';
defineProps<{ disabled?: boolean }>();
const emit = defineEmits<{ manage: []; error: [error: unknown] }>();
const downloadDir = defineModel<string>('downloadDir', { required: true });
const downloadPresetId = defineModel<string>('downloadPresetId', { required: true });
const namingTemplate = defineModel<string>('namingTemplate', { required: true });
const namingVersion = defineModel<1 | 2>('namingVersion', { required: true });
const duplicateNamingStrategy = defineModel<SettingsSnapshot['duplicate_naming_strategy']>('duplicateNamingStrategy', {
  required: true,
});
const settings = useSettingsStore();
const mobile = isMobilePlatform();
const selectedPreset = computed(() => settings.saved.download_presets.find((p) => p.id === downloadPresetId.value));
const effectiveOutputExtension = computed(() =>
  selectedPreset.value ? workflowExtension(selectedPreset.value.workflow) : 'mp4',
);
const outputPreview = computed(() => (selectedPreset.value ? workflowOutputs(selectedPreset.value.workflow) : []));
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
    <SettingsCard title="保存与命名" icon="i-tabler-folder-open" framed>
      <div v-if="!mobile" class="options-preset-row">
        <UiTextField v-model="downloadDir" label="保存目录" placeholder="留空时使用 downloads" :disabled="disabled" />
        <UiButton variant="secondary" :disabled="disabled" @click="chooseDownloadDir">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />选择
        </UiButton>
      </div>
      <slot v-else name="mobile-directory" />
      <NamingPresetSelect
        v-model="namingTemplate"
        v-model:version="namingVersion"
        :disabled="disabled"
        :extension="effectiveOutputExtension"
        @manage="emit('manage')"
      />
      <UiSelect v-model="duplicateNamingStrategy" label="重名处理" :options="duplicateNamingOptions" :disabled="disabled">
        <template #hint>
          <UPopover :content="{ side: 'top', align: 'start', collisionPadding: 16 }">
            <UButton
              icon="i-tabler-help-circle"
              aria-label="重名处理说明"
              variant="ghost"
              color="neutral"
              size="xs"
              class="planner-help"
              :ui="{ leadingIcon: 'size-3.5' }"
            />
            <template #content>
              <p class="m-0 max-w-64 p-3 text-(length:--font-12) leading-5 text-(--color-muted)">
                目标文件已存在时使用此策略；传输记录中的重复任务会另外提示。
              </p>
            </template>
          </UPopover>
        </template>
      </UiSelect>
    </SettingsCard>
  </div>
  <DownloadPresetDialog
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
  container-type: inline-size;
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

.planner-help {
  min-height: 1.25rem;
  padding: 0.125rem;
  border-radius: var(--radius-6);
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

@container (min-width: 29rem) {
  .options-fields :deep(.ui-form-field) {
    display: grid;
    grid-template-columns: 5.5rem minmax(0, 1fr);
    align-items: center;
    gap: var(--space-8);
  }

  .options-fields :deep(.field-control) {
    min-width: 0;
    margin-top: 0;
  }

  .options-preview,
  .options-fields :deep(.naming-preview) {
    margin-inline-start: 6rem;
  }
}

@container (max-width: 23rem) {
  .options-preset-row:has(> .preset-select-actions),
  .options-fields :deep(.naming-preset-row.has-actions) {
    grid-template-columns: minmax(0, 1fr);
  }

  .options-fields :deep(.preset-select-actions) {
    justify-content: end;
  }
}
</style>
