<script setup lang="ts">
import UiButton from '../../ui/Button.vue';

defineProps<{ backLabel: string; statusLabel?: string; clearable?: boolean; busy?: boolean }>();
const emit = defineEmits<{ back: []; clear: [] }>();
</script>
<template>
  <header class="detail-toolbar">
    <UiButton class="toolbar-back" size="compact" variant="secondary" @click="emit('back')">
      <UIcon name="i-tabler-arrow-left" class="size-4" aria-hidden="true" />{{ backLabel }}
    </UiButton>
    <div v-if="$slots.default" class="toolbar-status" :role="statusLabel ? 'group' : undefined" :aria-label="statusLabel"><slot /></div>
    <UiButton v-if="clearable" class="toolbar-clear" size="compact" variant="ghost" :disabled="busy" @click="emit('clear')">
      <UIcon name="i-tabler-x" class="size-4" aria-hidden="true" />清除结果
    </UiButton>
  </header>
</template>
<style scoped>
.detail-toolbar,
.toolbar-status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

.detail-toolbar {
  flex: none;
  padding: var(--space-8) var(--space-12);
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.toolbar-status:not(:empty) {
  border-inline-start: 1px solid var(--detail-rule);
  padding-inline-start: var(--space-12);
}

.toolbar-clear {
  margin-inline-start: auto;
}

.workspace-canvas .detail-toolbar {
  padding: 0;
  border: 0;
  background: transparent;
}

.workspace-canvas .toolbar-back {
  min-height: var(--height-button);
  padding-inline: var(--space-12);
  border-radius: 999px;
  border-color: var(--workspace-edge);
  box-shadow: 0 2px 7px var(--workspace-shadow);
  font-size: var(--font-13);
}
</style>
