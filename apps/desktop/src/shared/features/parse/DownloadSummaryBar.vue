<script setup lang="ts">
import type { RunDownloadOptions } from './runDownloadOptions';
import { computed } from 'vue';
import { useSettingsStore } from '../../stores/settings';
import { isMobilePlatform } from '../../platform/environment';
import { workflowOutputs } from '../../utils/downloadWorkflow';

const props = defineProps<{ mobile?: boolean; options?: RunDownloadOptions | null }>();
const settings = useSettingsStore();
const savedPreset = computed(() =>
  settings.saved.download_presets.find((preset) => preset.id === (props.options?.downloadPresetId ?? settings.saved.selected_download_preset)),
);
const savedOutput = computed(() =>
  savedPreset.value ? workflowOutputs(savedPreset.value.workflow).join('、') : '请选择下载预设',
);
const savedDirectory = computed(() =>
  isMobilePlatform()
    ? settings.saved.document_tree_output?.display_name || '选择导出目录'
    : props.options?.downloadDir || settings.saved.download_dir || 'downloads',
);
</script>
<template>
  <footer class="parse-download-summary" :class="{ 'is-mobile': mobile }" aria-label="下载操作">
    <div v-if="!mobile" class="download-summary-details">
      <span class="truncate" :title="savedOutput"><strong>{{ savedPreset?.name || '下载预设' }}</strong> · {{ savedOutput }}</span>
      <span v-if="savedDirectory" class="download-summary-directory">
        <UIcon name="i-tabler-folder" class="size-4 shrink-0" aria-hidden="true" />
        <span class="truncate" :title="savedDirectory">{{ savedDirectory }}</span>
      </span>
    </div>
    <slot />
  </footer>
</template>
<style scoped>
.parse-download-summary {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding-top: 0.75rem;
  border-top: 1px solid var(--color-border);
}

.download-summary-details {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
  max-width: 25rem;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.parse-download-summary:not(.is-mobile) {
  padding: var(--space-8) var(--space-12);
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.download-summary-details strong {
  color: var(--color-text);
  font-weight: 500;
}

.download-summary-directory {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.parse-download-summary.is-mobile {
  display: block;
  container-type: inline-size;
  padding-block: var(--space-8);
}

</style>
