<script setup lang="ts">
import LibrarySourceSummary from '../../../shared/features/library/LibrarySourceSummary.vue';
import CollectionTree from '../../../shared/ui/CollectionTree.vue';
import { hasCollectionSections } from '../../../shared/features/parse/collectionTree';
import ParseResultListMobile from '../parse/ParseResultListMobile.vue';
import MobilePagination from '../MobilePagination.vue';
import UiButton from '../../../shared/ui/Button.vue';
import { computed, ref, watch } from 'vue';
import { useMobileBack } from '../../app/useMobileBack';
import MobileListActions from '../MobileListActions.vue';
import MobileListSearch from '../MobileListSearch.vue';
import UiCheckbox from '../../../shared/ui/Checkbox.vue';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';

import ParseDownloadPlanner from '../../../shared/features/parse/ParseDownloadPlanner.vue';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';

import { useLibraryFolderDetail } from '../../../shared/features/library/useLibraryFolderDetail';
import type { LibraryContentSource } from '../../../shared/api/dto';
const props = defineProps<{
  folder: LibraryContentSource;
  backLabel: string;
  categoryLabel?: string;
  embedded?: boolean;
  loadingInitial?: boolean;
  stoppingInitial: boolean;
  initialOperationSource: string;
  ensureFirstPage: () => Promise<string | undefined>;
}>();
const emit = defineEmits<{ back: []; parseVideo: [url: string]; start: []; stopInitial: [] }>();
const {
  parse,
  subscribedCollection,
  pageSize,
  currentPage,
  source,
  items,
  canOpenVideo,

  totalCount,
  pageItems,
  selectedCount,
  sourceRequestLoading,
  sourceId,
  pacedParsing,

  pacedStopping,
  loading,
  activeError,
  activeErrorDetail,
  hasMore,
  rows,
  currentPageSelected,
  toggleItem,
  toggleCurrentPageSelection,
  clearSelection,
  parseAll,
  stopParsing,
  goToPage,
} = useLibraryFolderDetail(props);
const query = ref('');
const searching = ref(false);
watch(sourceId, () => {
  searching.value = false;
  query.value = '';
});
const searchOpen = computed({
  get: () => searching.value,
  set: (open: boolean) => {
    searching.value = open;
    if (!open) query.value = '';
  },
});
useMobileBack('library', () => {
  if (!searchOpen.value) return false;
  searchOpen.value = false;
  return true;
}, 1);
const visibleRows = computed(() => {
  const term = query.value.trim().toLocaleLowerCase();
  return term
    ? rows.value.filter(row => `${row.title} ${row.meta}`.toLocaleLowerCase().includes(term))
    : rows.value;
});
</script>
<template>
  <section class="mobile-folder" :aria-busy="loading">
    <header class="mobile-detail-heading folder-heading">
      <UButton
        variant="ghost"
        color="neutral"
        type="button"
        class="mobile-icon-button"
        v-if="!embedded"
        :aria-label="backLabel"
        @click="emit('back')"
      >
        <UIcon name="i-tabler-arrow-left" />
      </UButton>
      <div class="mobile-detail-copy">
        <h2>{{ subscribedCollection ? '合集详情' : categoryLabel || '内容库' }}</h2>
      </div>
      <MobileListActions v-if="source" v-model:search-open="searchOpen" search-label="搜索本页视频" />
    </header>
    <div class="folder-source-toolbar">
      <LibrarySourceSummary :folder="folder" :total="source || folder.media_count ? totalCount : null" :video="source?.source.kind === 'video'" />
      <div v-if="!subscribedCollection && (!source || hasMore || pacedParsing)" class="folder-parse-actions">
        <span v-if="source" class="folder-loaded-count">已解析 {{ source.source.kind === 'video' ? items.length : source.source.loaded_count }} 项</span>
        <SourceParseControls
          :initial="!source"
          :source-id="sourceId ?? initialOperationSource"
          :has-more="hasMore"
          :loading="loadingInitial || sourceRequestLoading"
          :parsing-all="pacedParsing"
          :stopping="loadingInitial ? stoppingInitial : pacedStopping"
          @parse-all="source ? parseAll() : emit('start')"
          @stop="loadingInitial ? emit('stopInitial') : stopParsing()"
        />
      </div>
    </div>
    <MobileListSearch v-model="query" v-model:open="searchOpen" label="搜索本页视频" placeholder="搜索本页标题或作者" />
    <UiInlineNotice v-if="parse.notice" :tone="parse.notice.tone" :detail="parse.notice.detail">{{
      parse.notice.message
    }}</UiInlineNotice>
    <UiInlineNotice v-if="activeError" tone="danger" :detail="activeErrorDetail ?? undefined">{{
      activeError
    }}</UiInlineNotice>
    <template v-if="subscribedCollection && !source">
      <span v-if="loadingInitial" role="status" class="text-sm text-(--color-muted)">正在加载合集内容…</span>
      <UiButton v-else variant="secondary" class="self-start" @click="ensureFirstPage()">重新加载</UiButton>
    </template>
    <template v-if="source && !loadingInitial">
      <div class="folder-selection-controls">
        <UiCheckbox
          :model-value="
            currentPageSelected
              ? true
              : pageItems.some((item) => item.parts.some((part) => parse.activeSelection.includes(part.id)))
                ? 'indeterminate'
                : false
          "
          label="全选本页"
          :disabled="loading"
          @update:model-value="toggleCurrentPageSelection"
        />
        <UiButton v-if="selectedCount" class="folder-clear-selection" size="compact" variant="ghost" :disabled="loading" aria-label="清空选择" @click="clearSelection">
          清空
        </UiButton>
      </div>
      <CollectionTree
        v-if="hasCollectionSections(source)"
        :source="source"
        :selected-ids="parse.activeSelection"
        :visible-item-ids="pageItems.map((item) => item.id)"
        :can-open-video="canOpenVideo"
        @open-video="emit('parseVideo', $event)"
        :disabled="loading"
        :query="query"
        @toggle="parse.togglePartIds(source.source.id, $event)"
      />
      <ParseResultListMobile
        v-else-if="visibleRows.length"
        roomy
        :rows="visibleRows"
        :source="source"
        :can-parse-video="canOpenVideo"
        @parse-video="emit('parseVideo', $event)"
        managing
        :selected-ids="parse.activeSelection"
        :disabled="loading"
        @toggle="
          (id) => {
            const item = pageItems.find((item) => item.id === id);
            if (item) toggleItem(item);
          }
        "
      />
      <UiEmptyState
        v-else-if="!activeError"
        :title="query ? '没有匹配的视频' : '这个集合暂时没有内容'"
        icon="i-tabler-folder-open"
        layout="stacked"
        compact
        embedded
      />
      <div v-if="totalCount > pageSize" class="folder-pagination">
        <MobilePagination
          :page="currentPage"
          :total="totalCount"
          :items-per-page="pageSize"
          :disabled="loading"
          label="集合内容分页"
          @update:page="goToPage"
        />

      </div>

    </template>
    <div class="mt-auto"><ParseDownloadPlanner inline :pending="!source" :ensure-first-page="ensureFirstPage" /></div>
  </section>
</template>
<style scoped>
.folder-source-toolbar {
  display: grid;
  gap: var(--space-8);
}

.folder-parse-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8);
}

.folder-loaded-count {
  margin-inline-end: auto;
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.folder-pagination {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
  color: var(--color-muted);
  font-size: var(--font-12);
  flex-shrink: 0;
}

.folder-pagination > .mobile-pagination {
  width: auto;
  flex: 1 0 auto;
}

.mobile-folder {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: var(--space-8);
  min-height: 0;
  min-width: 0;
}

.folder-selection-controls {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  white-space: nowrap;
}

.folder-selection-controls > .folder-clear-selection {
  min-width: 2.75rem;
  min-height: 2.75rem;
}

</style>
