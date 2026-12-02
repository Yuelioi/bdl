<script setup lang="ts">
import UiTabs, { type TabItem } from './Tabs.vue';

const model = defineModel<string>({ required: true });
defineProps<{ tabs: TabItem[]; mobile?: boolean }>();
</script>
<template>
  <div class="filter-bar" :class="{ 'mobile-filters': mobile }">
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

.filter-tools :slotted(.filter-search) {
  width: 14rem;
  min-width: 0;
}

.filter-tools :deep(input),
.filter-tools :deep(button[role='combobox']) {
  height: var(--height-button);
  min-height: var(--height-button);
}

@container filter-bar (max-width: 42rem) {
  .filter-tools {
    flex-grow: 1;
  }

  .filter-tools :slotted(.filter-search) {
    flex: 1 1 9rem;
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
