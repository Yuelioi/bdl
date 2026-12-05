<script setup lang="ts">
import { computed } from 'vue';
import type { TransferTaskView } from '../stores/transferView';
import type { TransferTaskAction } from '../features/transfer/useTransferTaskActions';
import { contextIcon } from '../features/transfer/useTransferContextMenu';
import UiButton from './Button.vue';

const props = defineProps<{ view: TransferTaskView; disabled?: boolean }>();
const emit = defineEmits<{ action: [action: TransferTaskAction] }>();
const actions = computed(() =>
  props.view.secondaryActions.filter(
    ({ kind }) => kind !== 'remove' && kind !== 'delete_files' && kind !== 'open_source',
  ),
);
const deletionOptions = computed(() =>
  props.view.secondaryActions
    .filter(({ kind }) => kind === 'remove' || kind === 'delete_files')
    .map(({ kind, label }) => ({
      label,
      icon: kind === 'remove' ? 'i-tabler-file-minus' : 'i-tabler-trash',
      color: kind === 'delete_files' ? ('error' as const) : ('neutral' as const),
      onSelect: () => emit('action', kind),
    })),
);
</script>

<template>
  <div class="task-action-menu">
    <UiButton
      class="primary-action"
      v-if="view.primaryAction !== 'none'"
      :disabled="disabled"
      @click="emit('action', view.primaryAction)"
    >
      <UIcon :name="contextIcon(view.primaryActionIcon)" aria-hidden="true" />{{ view.primaryActionLabel }}
    </UiButton>
    <UiButton
      v-for="action in actions"
      :key="action.kind"
      variant="secondary"
      :aria-label="action.kind === 'open_dir' ? action.label : undefined"
      :disabled="disabled"
      @click="emit('action', action.kind)"
    >
      <UIcon :name="contextIcon(action.icon)" aria-hidden="true" /><template v-if="action.kind === 'open_dir'"
        ><span class="wide-label">{{ action.label }}</span
        ><span class="short-label">文件夹</span></template
      >
      <template v-else>{{ action.kind === 'cancel' ? '取消任务' : action.label }}</template>
    </UiButton>
    <UDropdownMenu v-if="deletionOptions.length" :items="deletionOptions" :content="{ align: 'end' }">
      <UiButton variant="secondary" :disabled="disabled">
        <UIcon name="i-tabler-trash" aria-hidden="true" />删除任务<UIcon
          name="i-tabler-chevron-down"
          class="delete-caret"
          aria-hidden="true"
        />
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

.short-label {
  display: none;
}

@container detail-page (34rem <= width < 50rem) {
  .task-action-menu {
    gap: var(--space-4);
  }

  .task-action-menu :deep(.ui-button) {
    min-width: 0;
    padding-inline: 0.4375rem;
    gap: var(--space-4);
  }
}

@container detail-page (width < 34rem) {
  .task-action-menu {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(3rem, 1fr));
    gap: 0.25rem;
    padding-top: 0.625rem;
    border-top: 1px solid var(--workspace-edge);
  }

  .task-action-menu :deep(.ui-button) {
    min-width: 0;
    flex-direction: column;
    gap: 0.25rem;
    min-height: 3rem;
    padding: 0.25rem 0;
    border: 0;
    border-radius: 0.625rem;
    background: transparent;
    box-shadow: none;
    color: var(--workspace-muted);
    font-size: var(--font-12);
    font-weight: 500;
    white-space: normal;
    line-height: 1.3;
  }

  .task-action-menu :deep(.ui-button:hover),
  .task-action-menu :deep(.ui-button:focus-visible) {
    background: var(--color-accent-faint);
    color: var(--color-accent-strong);
  }

  .task-action-menu :deep(.ui-button .iconify) {
    width: 1.25rem;
    height: 1.25rem;
  }

  .task-action-menu :deep(.ui-button.primary-action) {
    color: var(--color-accent-strong);
  }

  .short-label {
    display: inline;
  }

  .wide-label,
  .task-action-menu :deep(.delete-caret) {
    display: none;
  }
}
</style>
