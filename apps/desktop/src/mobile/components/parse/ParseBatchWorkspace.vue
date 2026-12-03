<script setup lang="ts">
import { computed } from 'vue';
import MediaArtwork from '../../../shared/ui/MediaArtwork.vue';
import { sourceMediaByPart } from '../../../shared/utils/sourceMedia';
import UiButton from '../../../shared/ui/Button.vue';
import UiCheckbox from '../../../shared/ui/Checkbox.vue';

import { useParseBatchWorkspace } from '../../../shared/features/parse/useParseBatchWorkspace';
const { embedded = false, inlineDownload = false } = defineProps<{ embedded?: boolean; inlineDownload?: boolean }>();
const emit = defineEmits<{ download: [] }>();
const {
  parse,
  entries,
  selectedSet,
  selectedCount,
  allSelected,
  loading,
  toggleAll,

} = useParseBatchWorkspace();
const mediaBySource = computed(() => new Map(parse.sourceOrder.map(id => [id, sourceMediaByPart(parse.sources[id])])));
</script>
<template>
  <section class="mobile-batch" :class="{ embedded }">
    <div class="batch-panel">
      <div class="mobile-selection-bar">
        <UiCheckbox
          select-all
          :model-value="allSelected"
          label="全选全部"
          :disabled="loading"
          @update:model-value="toggleAll"
        /><span>{{ parse.batchEntries.length }} 个链接</span>
      </div>
      <div class="batch-list" role="list" aria-label="批量解析结果">
        <div v-for="entry in entries" :key="entry.id" class="batch-row" :class="{ selected: selectedSet.has(entry.id) }" role="listitem">
          <UiCheckbox
            :model-value="selectedSet.has(entry.id)"
            :label="`选择 ${entry.title}`"
            compact
            :disabled="loading"
            @update:model-value="parse.toggleBatchEntry(entry.id)"
          />
          <MediaArtwork class="batch-cover" :src="mediaBySource.get(entry.sourceId)?.get(entry.partId)?.cover" :duration="mediaBySource.get(entry.sourceId)?.get(entry.partId)?.duration" />
          <UButton
            variant="ghost"
            color="neutral"
            :ui="{ base: 'p-0', label: 'contents' }"
            class="batch-copy"
            type="button"
            :disabled="loading"
            @click="parse.toggleBatchEntry(entry.id)"
          >
            <strong>{{ entry.title }}</strong
            ><span>{{ entry.input }}</span></UButton
          ><UButton
            variant="ghost"
            color="neutral"
            :ui="{ base: 'p-0', label: 'contents' }"
            class="mobile-icon-button"
            type="button"
            aria-label="移除这个链接"
            :disabled="loading"
            @click="parse.removeBatchEntry(entry.id)"
          >
            <UIcon name="i-tabler-x" />
          </UButton>
        </div>
        <p v-if="!entries.length">暂无解析结果</p>
      </div>
    </div>
    <footer v-if="!inlineDownload" class="mobile-download-footer">
      <span
        >已选 <strong>{{ selectedCount }}</strong> 项</span
      ><UiButton :disabled="!selectedCount || loading" @click="emit('download')"
        >下载所选 ({{ selectedCount }})</UiButton
      >
    </footer>
  </section>
</template>
<style scoped>
.mobile-batch {
  min-height: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
}

.batch-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-12);
  background: var(--color-surface);
}

.batch-list {
  min-height: 0;
  overflow-y: auto;
}

.batch-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 4.375rem;
  padding: 0.375rem var(--space-8);
  border-bottom: 0.0625rem solid var(--color-border);
}

.batch-copy {
  display: grid;
  gap: 0.125rem;
  flex: 1;
  min-width: 0;
  border: 0;
  background: transparent;
  text-align: left;
  color: var(--color-text);
}

.batch-copy strong {
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  font-size: var(--mobile-font-item-title);
  font-weight: 500;
  line-height: 1.5;
}

.batch-copy span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--mobile-font-body);
  color: var(--color-muted);
}

.mobile-selection-bar {
  padding: var(--space-8);
  background: var(--color-inset);
}

.batch-cover {
  width: 4.25rem;
  aspect-ratio: 16 / 9;
}

.batch-row.selected {
  background: var(--color-selected-surface);
}
</style>
