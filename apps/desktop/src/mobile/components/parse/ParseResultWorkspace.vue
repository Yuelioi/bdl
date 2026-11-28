<script setup lang="ts">
import { computed, ref } from 'vue';
import MobilePagination from '../MobilePagination.vue';
import ParseResultListMobile from './ParseResultListMobile.vue';
import type { LibraryContentSource, NormalizedSourceTree } from '../../../shared/api/dto';
import { hasMultipleCollectionSections } from '../../../shared/features/parse/collectionTree';
import { resultCountLabel, sourcePartCount, selectsWholePosts } from '../../../shared/features/parse/parseResultTree';
import { useParseResultWorkspace } from '../../../shared/features/parse/useParseResultWorkspace';
import { useResultPages } from '../../../shared/features/parse/useResultPages';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';
import ParseActivityStatus from '../../../shared/ui/ParseActivityStatus.vue';
import CollectionTree from '../../../shared/ui/CollectionTree.vue';
import ExternalLinkButton from '../../../shared/ui/ExternalLinkButton.vue';
import UiButton from '../../../shared/ui/Button.vue';
import UiCheckbox from '../../../shared/ui/Checkbox.vue';
import AuthorLabel from '../../../shared/ui/AuthorLabel.vue';
import UiDialog from '../../../shared/ui/Dialog.vue';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';

const props = defineProps<{
  source: NormalizedSourceTree | null;
  backLabel: string;
  folder?: LibraryContentSource;
  loadingInitial?: boolean;
  stoppingInitial?: boolean;
  initialOperationSource?: string;
}>();
const emit = defineEmits<{ back: []; openCollection: []; parseVideo: [url: string]; retry: []; stopInitial: [] }>();
const source = computed(() => props.source);
const { pageSize, currentPage, totalCount, totalPages, pageItems, goToPage } = useResultPages(
  source,
  () => props.folder?.media_count ?? 0,
);
const pageIds = computed(() => new Set(pageItems.value.map((item) => item.id)));
const pageTree = computed(() => {
  const tree = source.value;
  if (!tree || totalPages.value === 1) return tree;
  const groups = tree.groups.map((group) => ({
    ...group,
    items:
      tree.source.kind === 'video'
        ? group.items.map((item) => ({ ...item, parts: item.parts.filter((part) => pageIds.value.has(part.id)) }))
        : group.items.filter((item) => pageIds.value.has(item.id)),
  }));
  return { ...tree, groups };
});
const {
  parse,
  selectedIds,
  tableRows,
  sourceRequestLoading,
  pacedParsing,
  pacedStopping,
  activeLoading,
  activeError,
  activeErrorDetail,
  hasMore,
  allRowsSelected,
  toggleAllResults,
  parseAll,
  stopParsing,
  toggleNode,
} = useParseResultWorkspace(pageTree);
const busy = computed(() => props.loadingInitial || activeLoading.value);
const canOpenVideo = computed(() => !!props.folder && !!source.value && selectsWholePosts(source.value.source.kind));
const title = computed(() => source.value?.source.title || props.folder?.title);
const loaded = computed(() =>
  source.value?.source.kind === 'video' ? totalCount.value : (source.value?.source.loaded_count ?? 0),
);
const selectLabel = computed(() => (props.folder ? '全选本页' : '全选已加载'));
const selectionState = computed(() => {
  if (!props.folder && source.value) {
    if (!selectedIds.value.length) return false;
    return selectedIds.value.length === sourcePartCount(source.value) || 'indeterminate';
  }
  if (allRowsSelected.value) return true;
  const selected = new Set(selectedIds.value);
  return tableRows.value.some((row) => row.partIds.some((id) => selected.has(id))) ? 'indeterminate' : false;
});
function toggleSelection() {
  if (props.folder || !source.value) return toggleAllResults();
  if (selectionState.value === true) parse.clearSelection(source.value.source.id);
  else parse.selectAllLoaded(source.value.source.id);
}
const details = ref(false);
</script>

<template>
  <section class="mobile-result-workspace" :aria-busy="busy">
    <header class="result-heading">
      <UButton
        color="neutral"
        variant="ghost"
        class="mobile-icon-button"
        icon="i-tabler-arrow-left"
        :aria-label="backLabel"
        @click="emit('back')"
      />
      <div class="result-heading-copy">
        <h2 :title="title">
          <ExternalLinkButton v-if="folder" class="max-w-full" :href="folder.source_url" :label="`在 Bilibili 打开 ${title}`"
            ><span class="result-link-title">{{ title }}</span></ExternalLinkButton
          >
          <button v-else type="button" class="result-title" aria-label="查看来源详情" @click="details = true">
            {{ title }}
          </button>
        </h2>
        <div class="result-byline">
          <AuthorLabel v-if="folder?.owner_name" :name="folder.owner_name" :avatar="folder.owner_avatar_url" />
          <span v-if="source && (hasMore || pacedParsing)"
            >已解析 {{ loaded }}<template v-if="source.source.total_count != null"> / {{ totalCount }}</template></span
          >
          <span v-else-if="source">{{ resultCountLabel(totalCount) }}</span>
          <span v-else-if="loadingInitial" role="status">正在加载…</span>
        </div>
        <ParseActivityStatus
          v-if="source && (pacedParsing || sourceRequestLoading)"
          class="result-wait"
          :source-id="source.source.id"
          waiting-only
        />
      </div>
      <SourceParseControls
        compact
        :source-id="source?.source.id ?? initialOperationSource"
        :has-more="hasMore"
        :loading="loadingInitial || sourceRequestLoading"
        :parsing-all="pacedParsing"
        :stopping="loadingInitial ? stoppingInitial : pacedStopping"
        @parse-all="parseAll"
        @stop="loadingInitial ? emit('stopInitial') : stopParsing()"
      />
    </header>
    <progress
      v-if="source && (hasMore || pacedParsing) && totalCount > 0 && source.source.total_count != null"
      class="result-progress"
      :value="loaded"
      :max="totalCount"
      aria-label="解析进度"
    />
    <UiDialog v-model="details" title="来源详情"
      ><p>{{ title }}</p>
      <p class="break-all">{{ source?.source.input }}</p></UiDialog
    >
    <slot name="notice" />
    <UiInlineNotice v-if="activeError" tone="danger" :detail="activeErrorDetail ?? undefined">{{
      activeError
    }}</UiInlineNotice>
    <UiButton v-if="!source && !loadingInitial" variant="secondary" class="self-start" @click="emit('retry')"
      >重新加载</UiButton
    >
    <template v-if="source">
      <UiButton
        v-if="!folder && source.source.kind === 'video'"
        variant="secondary"
        size="compact"
        class="self-start"
        :disabled="busy"
        @click="emit('openCollection')"
        >所属合集 <UIcon name="i-tabler-chevron-right"
      /></UiButton>
      <div v-if="folder || totalCount > 1 || hasMore" class="result-selection">
        <UiCheckbox
          :key="selectLabel"
          :model-value="selectionState"
          :label="selectLabel"
          :disabled="busy || !tableRows.length"
          @update:model-value="toggleSelection"
        />
        <UiButton
          v-if="folder && selectedIds.length"
          size="compact"
          variant="secondary"
          aria-label="清空选择"
          :disabled="busy"
          @click="parse.clearSelection(source.source.id)"
          >清空</UiButton
        >
      </div>
      <CollectionTree
        v-if="hasMultipleCollectionSections(source)"
        :source="source"
        :selected-ids="selectedIds"
        :visible-item-ids="[...pageIds]"
        :disabled="busy"
        :can-open-video="canOpenVideo"
        @open-video="emit('parseVideo', $event)"
        @toggle="parse.togglePartIds(source.source.id, $event)"
      />
      <ParseResultListMobile
        v-else-if="tableRows.length"
        :key="currentPage"
        roomy
        managing
        :source="source"
        :rows="tableRows"
        :selected-ids="selectedIds"
        :disabled="busy"
        :can-parse-video="canOpenVideo"
        @toggle="toggleNode"
        @parse-video="emit('parseVideo', $event)"
      />
      <UiEmptyState
        v-else-if="!activeError"
        title="没有可选择内容"
        icon="i-tabler-folder-open"
        compact
        embedded
      />
      <MobilePagination
        v-if="totalPages > 1"
        :page="currentPage"
        :total="totalCount"
        :items-per-page="pageSize"
        :disabled="loadingInitial || !!parse.browsingPageBySource[source.source.id] || (sourceRequestLoading && !pacedParsing)"
        :label="folder ? '集合内容分页' : '解析结果分页'"
        @update:page="goToPage"
      />
    </template>
    <slot name="download" />
  </section>
</template>

<style scoped>
.mobile-result-workspace {
  display: flex;
  flex: 1;
  min-height: 0;
  min-width: 0;
  flex-direction: column;
  gap: var(--space-8);
  overflow: hidden;
}

.result-selection {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.result-selection :deep(.ui-checkbox) {
  min-height: 2.5rem;
}

.result-heading {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.result-heading-copy {
  flex: 1;
  min-width: 0;
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.result-heading-copy h2 {
  margin: 0;
  color: var(--color-text-strong);
  font-size: var(--font-16);
  font-weight: 600;
}

.result-byline {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4) var(--space-8);
}

.result-link-title,
.result-title {
  text-align: start;
  color: var(--color-text-strong);
  font-size: var(--font-16);
  font-weight: 600;
}

.result-link-title {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-title {
  display: -webkit-box;
  overflow: hidden;
  overflow-wrap: anywhere;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.result-wait {
  margin-inline-start: var(--space-4);
}

.result-progress {
  appearance: none;
  width: 100%;
  height: 3px;
  flex-shrink: 0;
  border: 0;
  background: var(--color-inset);
}

.result-progress::-webkit-progress-bar {
  background: var(--color-inset);
}

.result-progress::-webkit-progress-value {
  background: var(--color-accent);
}

@media (orientation: landscape) and (height <= 480px) {
  .mobile-result-workspace {
    --result-list-flex: 0 0 auto;
    --result-list-overflow: visible;

    overflow: hidden auto;
  }
}
</style>
