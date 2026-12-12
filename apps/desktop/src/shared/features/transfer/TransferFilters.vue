<script setup lang="ts">
import { computed, ref } from 'vue';
import FilterTabs from '../../ui/FilterTabs.vue';
import FilterRefresh from '../../ui/FilterRefresh.vue';
import FilterSearch from '../../ui/FilterSearch.vue';
import type { useTransferPage } from './useTransferPage';

const props = defineProps<{ model: ReturnType<typeof useTransferPage>; hidden: boolean }>();
const { queue, queueFilter, tabs, taskSearch, transferSort, transferSortOptions } = props.model;
const search = ref<InstanceType<typeof FilterSearch>>();
defineExpose({ closeSearch: () => search.value?.close() ?? false });

const sortItems = computed(() => transferSortOptions.value.map(option => ({
  label: option.label,
  type: 'checkbox' as const,
  checked: transferSort.value === option.value,
  onSelect: () => { transferSort.value = option.value; },
})));
</script>

<template>
  <FilterTabs v-model="queueFilter" :tabs="tabs" :header-tab="hidden ? undefined : 'transfer'" show-counts rounded>
    <FilterSearch ref="search" v-model="taskSearch" :label="queue.activeFilter === 'completed' ? '搜索已完成任务' : '搜索任务'" />
    <UDropdownMenu :items="sortItems" :content="{ align: 'end' }">
      <button type="button" class="filter-tool-button" aria-label="排序" title="排序">
        <UIcon name="i-tabler-arrows-sort" aria-hidden="true" /><span class="filter-tool-label">排序</span>
      </button>
    </UDropdownMenu>
    <FilterRefresh :disabled="queue.loading || queue.bulkBusy" @click="queue.list()" />
  </FilterTabs>
</template>
