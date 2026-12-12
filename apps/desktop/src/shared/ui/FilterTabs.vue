<script setup lang="ts">
import PhoneHeader from './PhoneHeader.vue';
import type { AppTab } from '../stores/ui';
import UiTabs, { type TabItem } from './Tabs.vue';

const model = defineModel<string>({ required: true });
defineProps<{ tabs: TabItem[]; rounded?: boolean; headerTab?: AppTab; showCounts?: boolean }>();
</script>
<template>
  <div class="filter-bar" :class="{ 'workspace-surface workspace-tabs': rounded }">
    <UiTabs v-model="model" :tabs="tabs" embedded class="filter-tabs" :class="{ 'show-counts': showCounts }" />
    <PhoneHeader v-if="$slots.default" :tab="headerTab" v-slot="{ inHeader, visible }">
      <div v-show="visible" class="filter-tools" :class="{ 'in-header': inHeader }"><slot /></div>
    </PhoneHeader>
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

:root[data-theme='dark'] .workspace-surface .filter-tools :deep(.filter-tool-button) {
  border-color: #40404f;
  background: linear-gradient(125deg, #252531, #31313f);
  box-shadow: inset 0 1px rgb(255 255 255 / 5%);
}

.workspace-surface .filter-tools :deep(.filter-search-box:focus-within) {
  border-color: var(--color-accent);
}

.filter-tools.in-header {
  --height-button: 2.25rem;

  flex-wrap: nowrap;
  gap: 0.25rem;
}

.filter-tools.in-header :deep(.filter-search-box) {
  flex: 1;
  border: 1px solid var(--workspace-edge);
  border-radius: var(--radius-action);
  background: var(--detail-surface);
}

.filter-tools.in-header :deep(.filter-tool-button) {
  flex: none;
  border: 0;
  background: transparent;
  font-size: 1.0625rem;
  width: var(--height-button);
  padding: 0;
}

.filter-tools.in-header :deep(.filter-tool-label) {
  display: none;
}

.filter-tools.in-header :deep(.filter-search-box:focus-within) {
  border-color: var(--color-accent);
}

@container filter-bar (max-width: 38rem) {
  .filter-tools :deep(.filter-tool-label) {
    display: none;
  }

  .workspace-surface .filter-tools :deep(.filter-tool-button) {
    width: var(--height-button);
    padding: 0;
  }

  .filter-tools:has(.filter-search-box) {
    flex: 1 1 100%;
  }

  .filter-tools :deep(.filter-search-box) {
    flex: 1;
  }
}

@container filter-bar (max-width: 26rem) {
  .filter-tabs:not(.show-counts) :deep(.page-tab:not([data-state='active']) .tab-count) {
    display: none;
  }
}
</style>
