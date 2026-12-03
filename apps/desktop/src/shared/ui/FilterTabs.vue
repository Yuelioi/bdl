<script setup lang="ts">
import UiTabs, { type TabItem } from './Tabs.vue';

const model = defineModel<string>({ required: true });
defineProps<{ tabs: TabItem[]; mobile?: boolean; rounded?: boolean }>();
</script>
<template>
  <div class="filter-bar" :class="{ 'mobile-filters': mobile, 'workspace-surface workspace-tabs': rounded }">
    <UiTabs v-model="model" :tabs="tabs" :stretch="mobile" embedded class="filter-tabs" />
    <div v-if="$slots.default" class="filter-tools"><slot /></div>
    <div v-if="$slots.expanded" class="filter-expanded"><slot name="expanded" /></div>
  </div>
</template>
<style scoped>
.filter-bar {
  container: filter-bar / inline-size;
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4) var(--space-8);
  width: 100%;
  min-width: 0;
}

.filter-bar:not(.workspace-surface) {
  padding: var(--space-4);
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.filter-tabs {
  width: max-content;
  max-width: 100%;
  flex: 1 1 auto;
}

.filter-tools {
  display: flex;
  flex: 0 1 auto;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-6);
  min-width: 0;
  max-width: 100%;
  margin-inline-start: auto;
}

.filter-tools :deep(.filter-tool-button) {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-6);
  min-width: var(--height-button);
  height: var(--height-button);
  padding-inline: var(--space-8);
  border-radius: var(--radius-6);
  color: var(--color-muted);
  font-size: var(--font-13);
  cursor: pointer;
}

.filter-tools :deep(.filter-tool-button:is(:hover, :focus-visible, [aria-expanded='true'])) {
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

.workspace-surface .filter-tools :deep(.filter-tool-button),
.workspace-surface .filter-tools :deep(.filter-search-box) {
  padding-inline: 0.75rem;
  border: 1px solid var(--workspace-edge);
  border-radius: 999px;
  background: var(--detail-surface);
}

.workspace-surface .filter-tools :deep(.filter-search-box:focus-within) {
  border-color: var(--color-accent);
}

@container filter-bar (max-width: 42rem) {
  .filter-tools :deep(.filter-tool-label) {
    display: none;
  }

  .filter-tools:has(.filter-search-box) {
    flex: 1 1 100%;
  }

  .filter-tools :deep(.filter-search-box) {
    flex: 1;
  }
}

.mobile-filters {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
}

.mobile-filters .filter-tabs {
  width: 100%;
}

.mobile-filters .filter-tabs:only-child {
  grid-column: 1 / -1;
}

@container filter-bar (max-width: 25rem) {
  .mobile-filters .filter-tabs :deep([data-slot='leadingIcon']) {
    display: none;
  }
}

@container filter-bar (max-width: 22rem) {
  .mobile-filters .filter-tabs :deep(.tab-count) {
    display: none;
  }
}

.filter-expanded {
  grid-column: 1 / -1;
  min-width: 0;
}
</style>
