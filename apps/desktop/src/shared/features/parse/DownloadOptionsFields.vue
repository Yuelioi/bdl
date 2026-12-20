<script setup lang="ts">
import { open } from '@tauri-apps/plugin-dialog';
import { usePhoneLayout } from '../../ui/phoneLayout';
import { duplicateNamingOptions } from '../settings/settingsCatalog';
import NamingPresetSelect from '../settings/NamingPresetSelect.vue';
import DisclosureCard from '../../ui/DisclosureCard.vue';
import UiSelect from '../../ui/Select.vue';
import UiTextField from '../../ui/TextField.vue';
import { computed } from 'vue';
import type { SettingsSnapshot } from '../../api/dto';
import { isMobilePlatform } from '../../platform/environment';
import { useSettingsStore } from '../../stores/settings';
import UiButton from '../../ui/Button.vue';
defineProps<{ disabled?: boolean; directoryName?: string | null; extension: string; canSave: boolean }>();
const emit = defineEmits<{ chooseDirectory: []; manage: []; save: []; error: [error: unknown] }>();
const downloadDir = defineModel<string>('downloadDir', { required: true });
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
  <DisclosureCard title="保存与命名" icon="i-tabler-folder-open">
    <template #meta><span class="directory-summary">{{ mobile ? directoryName || '未设置目录' : downloadDir || 'downloads' }}</span></template>
    <div class="options-fields">
      <div v-if="!mobile" class="options-preset-row">
        <UiTextField v-model="downloadDir" label="保存目录" placeholder="留空时使用 downloads" :disabled="disabled" />
        <UiButton variant="secondary" :disabled="disabled" @click="chooseDownloadDir">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />选择
        </UiButton>
      </div>
      <div v-else-if="directoryName" class="export-directory">
        <div>
          <strong>保存目录</strong>
          <span>{{ directoryName }}</span>
        </div>
        <UiButton variant="secondary" :disabled="disabled" @click="emit('chooseDirectory')">
          <UIcon name="i-tabler-folder-open" class="size-4" aria-hidden="true" />
          更换目录
        </UiButton>
      </div>
      <NamingPresetSelect
        v-model="namingTemplate"
        v-model:version="namingVersion"
        :disabled="disabled"
        :extension="extension"
        @manage="emit('manage')"
      />
      <UiSelect v-model="duplicateNamingStrategy" label="重名处理" :options="namingOptions" :disabled="disabled" />
      <div class="flex justify-end">
        <UiButton variant="secondary" size="compact" :disabled="disabled || !canSave" @click="emit('save')">
          将目录和命名设为默认
        </UiButton>
      </div>
    </div>
  </DisclosureCard>
</template>
<style scoped>
.directory-summary {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

:deep(.disclosure-meta) {
  min-width: 0;
  flex: 1;
}

:deep(summary > span:not(.disclosure-meta)) {
  flex-shrink: 0;
}

.options-fields {
  --option-label: 5.5rem;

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

.workspace-dialog .options-fields :deep(.naming-preview) {
  border-radius: var(--radius-8);
  background: light-dark(#f3f5fc, #292e3b);
  color: var(--workspace-muted);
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

  .options-fields :deep(.naming-preview) {
    margin-inline-start: calc(var(--option-label, 5.5rem) + var(--space-8));
  }
}

@container download-fields (width < 29rem) {
  .options-fields :deep(.ui-form-field),
  .export-directory {
    --option-label: 3.25rem;
    --height-input: 1.875rem;
  }

  .options-fields :deep(.ui-form-field) {
    min-width: 0;
  }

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
  .options-fields :deep(.naming-preset-row.has-actions) {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
