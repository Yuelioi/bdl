<script setup lang="ts">
import UiCheckbox from '../../shared/ui/Checkbox.vue';
defineProps<{
  checked: boolean | 'indeterminate';
  settings?: boolean;
  settingsDisabled?: boolean;
  count: number;
  disabled?: boolean;
  submitting?: boolean;
}>();
const emit = defineEmits<{ toggle: []; settings: []; download: [] }>();
</script>
<template>
  <footer class="media-selection-bar">
    <UiCheckbox
      :model-value="checked"
      label="全选"
      :disabled="disabled || submitting"
      @update:model-value="emit('toggle')"
    />
    <div class="selection-actions">
      <button v-if="settings" type="button" aria-label="调整下载设置" :disabled="settingsDisabled" @click="emit('settings')">
        下载设置
      </button>
      <button class="download" type="button" :disabled="!count || disabled || submitting" @click="emit('download')">
        {{ submitting ? '正在添加…' : count ? '下载所选 (' + count + ')' : '下载所选' }}
      </button>
    </div>
  </footer>
</template>
<style scoped>
.media-selection-bar {
  display: flex;
  flex: none;
  align-items: center;
  min-height: 2.375rem;
  padding-inline: 0.375rem;
  border-top: 1px solid var(--color-border);
}

.media-selection-bar :deep(.ui-checkbox [data-slot='container']) {
  width: 1.5rem;
  align-items: center;
  justify-content: center;
}

.media-selection-bar :deep(.ui-checkbox-box) {
  border-radius: 50%;
  width: 0.875rem;
  height: 0.875rem;
}

.media-selection-bar :deep(.ui-checkbox-label),
.selection-actions button {
  font-size: var(--font-12);
  font-weight: 400;
}

.selection-actions {
  margin-inline-start: auto;
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.selection-actions button {
  min-height: 2.375rem;
  color: var(--color-muted);
  white-space: nowrap;
}

.selection-actions .download {
  color: var(--color-accent);
}

.selection-actions button:disabled {
  color: var(--color-muted);
}
</style>
