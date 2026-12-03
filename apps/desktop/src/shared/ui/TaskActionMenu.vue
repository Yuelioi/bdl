<script setup lang="ts">
import { computed } from 'vue';
import type { TransferTaskView } from '../stores/transferView';
import type { TransferTaskAction } from '../features/transfer/useTransferTaskActions';
import { contextIcon } from '../features/transfer/useTransferContextMenu';
import UiButton from './Button.vue';

const props = defineProps<{ view: TransferTaskView; disabled?: boolean }>();
const emit = defineEmits<{ action: [action: TransferTaskAction] }>();
const actions = computed(() => props.view.secondaryActions.filter(
  ({ kind }) => kind !== 'remove' && kind !== 'delete_files' && kind !== 'open_source',
));
const deletionOptions = computed(() => props.view.secondaryActions
  .filter(({ kind }) => kind === 'remove' || kind === 'delete_files')
  .map(({ kind, label }) => ({
    label,
    icon: kind === 'remove' ? 'i-tabler-file-minus' : 'i-tabler-trash',
    color: kind === 'delete_files' ? 'error' as const : 'neutral' as const,
    onSelect: () => emit('action', kind),
  })));
</script>

<template>
  <div class="task-action-menu">
    <UiButton
      v-if="view.primaryAction !== 'none'"
      :disabled="disabled"
      @click="emit('action', view.primaryAction)"
    >
      <UIcon :name="contextIcon(view.primaryActionIcon)" aria-hidden="true" />{{ view.primaryActionLabel }}
    </UiButton>
    <UiButton
      v-for="action in actions" :key="action.kind" variant="secondary"
      :disabled="disabled" @click="emit('action', action.kind)"
    >
      <UIcon :name="contextIcon(action.icon)" aria-hidden="true" />{{ action.kind === 'cancel' ? '取消任务' : action.label }}
    </UiButton>
    <UDropdownMenu v-if="deletionOptions.length" :items="deletionOptions" :content="{ align: 'end' }">
      <UiButton variant="secondary" :disabled="disabled">
        <UIcon name="i-tabler-trash" aria-hidden="true" />删除任务<UIcon name="i-tabler-chevron-down" aria-hidden="true" />
      </UiButton>
    </UDropdownMenu>
  </div>
</template>

<style scoped>
.task-action-menu {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}
</style>
