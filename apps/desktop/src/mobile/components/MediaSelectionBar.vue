<script setup lang="ts">
import UiCheckbox from '../../shared/ui/Checkbox.vue';
import UiButton from '../../shared/ui/Button.vue';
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
      select-all
      :model-value="checked"
      label="全选"
      :disabled="disabled || submitting"
      @update:model-value="emit('toggle')"
    />
    <div class="selection-actions">
      <UiButton v-if="settings" variant="secondary" aria-label="调整下载设置" :disabled="settingsDisabled" @click="emit('settings')">
        下载设置
      </UiButton>
      <UiButton :disabled="!count || disabled || submitting" @click="emit('download')">
        {{ submitting ? '正在添加…' : count ? '下载所选 (' + count + ')' : '下载所选' }}
      </UiButton>
    </div>
  </footer>
</template>
<style scoped>
.media-selection-bar {
  display: flex;
  flex: none;
  align-items: center;
  min-height: 3rem;
  padding-inline: 0.375rem;
  border-top: 1px solid var(--color-border);
}

.selection-actions {
  margin-inline-start: auto;
  display: flex;
  align-items: center;
  gap: var(--space-6);
}

.selection-actions button {
  min-width: 0;
  min-height: 2.375rem;
  padding-inline: var(--space-10);
}
</style>
