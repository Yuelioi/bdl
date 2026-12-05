<script setup lang="ts">
import UiButton from '../../ui/Button.vue';
const {
  disabled = false,
  createDisabled = false,
  manageLabel = '管理预设',
} = defineProps<{
  disabled?: boolean;
  createDisabled?: boolean;
  manageLabel?: string;
}>();
const emit = defineEmits<{ create: []; manage: [] }>();
</script>

<template>
  <div class="preset-select-actions">
    <UiButton title="新增预设" variant="secondary" :disabled="disabled || createDisabled" @click="emit('create')">
      <UIcon class="preset-action-icon" name="i-tabler-plus" aria-hidden="true" />
      <span class="preset-action-label">新增预设</span>
    </UiButton>
    <UiButton
      class="preset-manage"
      variant="secondary"
      :aria-label="manageLabel"
      :title="manageLabel"
      :disabled="disabled"
      @click="emit('manage')"
    >
      <UIcon class="preset-action-icon" name="i-tabler-settings" aria-hidden="true" />
      <span class="preset-action-label">管理</span>
    </UiButton>
  </div>
</template>

<style scoped>
.preset-select-actions {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.preset-manage {
  min-width: 0;
  padding-inline: var(--space-8);
}

.preset-action-icon {
  display: none;
}

@container download-fields (width < 26rem) {
  .preset-select-actions .ui-button {
    width: 1.75rem;
    height: 1.75rem;
    min-width: 0;
    min-height: 0;
    padding: 0;
  }

  .preset-action-icon {
    display: block;
    font-size: 0.9375rem;
  }

  .preset-action-label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
}
</style>
