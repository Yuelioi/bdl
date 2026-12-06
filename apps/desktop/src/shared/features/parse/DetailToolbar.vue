<script setup lang="ts">
import UiButton from '../../ui/Button.vue';
import { usePhoneLayout } from '../../ui/phoneLayout';

const phone = usePhoneLayout();

defineProps<{ backLabel: string; statusLabel?: string; clearable?: boolean; refreshable?: boolean; refreshing?: boolean; busy?: boolean }>();
const emit = defineEmits<{ back: []; clear: []; refresh: [] }>();
</script>
<template>
  <header class="detail-toolbar">
    <UiButton class="toolbar-back" :disabled="refreshing" size="compact" variant="secondary" @click="emit('back')">
      <UIcon name="i-tabler-arrow-left" class="size-4" aria-hidden="true" />{{ backLabel }}
    </UiButton>
    <div v-if="$slots.default" class="toolbar-status" :role="statusLabel ? 'group' : undefined" :aria-label="statusLabel"><slot /></div>
    <div v-if="refreshable || clearable" class="toolbar-actions">
      <UiButton
        v-if="refreshable"
        size="compact"
        variant="ghost"
        :aria-label="refreshing ? '停止刷新' : '刷新当前来源'"
        :title="refreshing ? '停止刷新' : '刷新当前来源'"
        :disabled="busy && !refreshing"
        @click="emit('refresh')"
      >
        <UIcon :name="refreshing ? 'i-tabler-player-stop' : 'i-tabler-refresh'" class="size-4" aria-hidden="true" />
        <span v-if="!phone || refreshing">{{ refreshing ? '停止刷新' : '刷新' }}</span>
      </UiButton>
      <UiButton v-if="clearable" size="compact" variant="ghost" :disabled="busy || refreshing" @click="emit('clear')">
        <UIcon name="i-tabler-x" class="size-4" aria-hidden="true" />清除结果
      </UiButton>
    </div>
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

.toolbar-actions {
  display: flex;
  align-items: center;
  gap: var(--space-4);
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
