<script setup lang="ts">
import { computed } from 'vue';

export interface TabItem {
  label: string;
  value: string;
  count?: number;
  icon?: string;
}

const model = defineModel<string>({ required: true });
const { tabs, stretch = false, rounded = false, embedded = false } = defineProps<{
  tabs: TabItem[];
  stretch?: boolean;
  rounded?: boolean;
  embedded?: boolean;
}>();
const items = computed(() => tabs.map(({ label, value, icon, count }) => ({ label, value, icon, badge: count })));
</script>

<template>
  <UTabs
    :model-value="model"
    :items="items"
    :content="Boolean($slots.content)"
    class="ui-tabs"
    :class="{ 'tabs-stretch': stretch, 'tabs-embedded': embedded }"
    variant="pill"
    size="sm"
    :ui="{
      list: rounded ? 'tab-strip workspace-surface workspace-tabs' : 'tab-strip',
      trigger: 'page-tab',
      indicator: 'hidden',
      leadingIcon: 'size-4 shrink-0',
      trailingBadge: 'tab-count',
    }"
    @update:model-value="(value: string | number) => (model = String(value))"
  >
    <template #content="{ item }"><slot name="content" :value="item.value" /></template>
  </UTabs>
</template>

<style scoped>
.ui-tabs {
  width: 100%;
  min-width: 0;
  gap: 0;
}

.ui-tabs > :deep(.tab-strip) {
  width: 100%;
  min-width: 0;
  flex: none;
  justify-content: flex-start;
  gap: var(--space-4);
  overflow-x: auto;
}

.ui-tabs:not(.tabs-embedded) > :deep(.tab-strip:not(.workspace-surface)) {
  padding: var(--space-4);
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.tabs-embedded > :deep(.tab-strip) {
  border: 0;
  padding: 0;
  background: transparent;
}

.ui-tabs :deep(.page-tab) {
  min-height: var(--height-button);
  flex: 0 0 auto;
  gap: var(--space-6);
  justify-content: center;
  padding: var(--space-4) var(--space-10);
  border: 1px solid transparent;
  border-radius: var(--tab-radius, var(--radius-6));
  background: transparent;
  color: var(--color-text);
  font-size: var(--font-13);
  font-weight: 500;
  cursor: pointer;
}

.tabs-stretch :deep(.page-tab) {
  flex: 1 0 auto;
  min-height: 2.75rem;
}

.ui-tabs :deep(.page-tab:hover) {
  background: var(--color-hover-surface);
}

.ui-tabs :deep(.page-tab[data-state='active']) {
  border-color: var(--active-tab-edge, var(--color-accent-soft));
  background: var(--active-tab-fill, var(--color-selected-surface));
  box-shadow: var(--active-tab-shadow, none);
  color: var(--color-text-strong);
  font-weight: 600;
}

.ui-tabs :deep(.page-tab[data-state='active'] [data-slot='leadingIcon']) {
  color: var(--color-accent);
}

.ui-tabs :deep(.page-tab:focus-visible) {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: -2px;
}

.ui-tabs :deep(.tab-count) {
  min-width: 1.25rem;
  justify-content: center;
  padding: 0 var(--space-4);
  border-radius: var(--radius-4);
  background: var(--color-inset);
  color: var(--color-muted);
  box-shadow: none;
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.ui-tabs :deep(.page-tab[data-state='active'] .tab-count) {
  background: var(--color-accent-soft);
  color: var(--color-text);
}

:root[data-theme='dark'] .ui-tabs :deep(.page-tab[data-state='active'] .tab-count) {
  background: transparent;
  color: #ffacc7;
}

@media (width <= 640px) {
  .ui-tabs :deep(.page-tab) {
    gap: var(--space-4);
    padding-inline: var(--space-6);
  }
}
</style>
