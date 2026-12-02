<script setup lang="ts">
import SourceDetailLayout from '../../../shared/features/parse/SourceDetailLayout.vue';
import SingleVideoDetail from '../../../shared/features/parse/SingleVideoDetail.vue';
import { isSingleVideo } from '../../../shared/utils/sourceMedia';
import VideoCollectionButton from '../../../shared/features/parse/VideoCollectionButton.vue';
import { contentType } from '../../../shared/utils/sourceMedia';
import type { VideoRequest } from '../../../shared/utils/sourceMedia';
import CollectionSections from '../../../shared/ui/CollectionSections.vue';
import { hasMultipleCollectionSections } from '../../../shared/features/parse/collectionSections';
import SourceMediaList from '../../../shared/ui/SourceMediaList.vue';
import UiButton from '../../../shared/ui/Button.vue';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';
import UiPagination from '../../../shared/ui/Pagination.vue';
import DetailToolbar from '../../../shared/features/parse/DetailToolbar.vue';
import LibrarySourceSummary from '../../../shared/features/library/LibrarySourceSummary.vue';
import ParseDownloadPlanner from '../../../shared/features/parse/ParseDownloadPlanner.vue';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';
import SourceLoadStatus from '../parse/SourceLoadStatus.vue';
import { useLibraryFolderDetail } from '../../../shared/features/library/useLibraryFolderDetail';
import type { LibraryContentSource } from '../../../shared/api/dto';
const props = defineProps<{
  folder: LibraryContentSource;
  backLabel: string;
  loadingInitial?: boolean;
  stoppingInitial: boolean;
  initialOperationSource: string;
  ensureFirstPage: () => Promise<string | undefined>;
}>();
const emit = defineEmits<{ parseVideo: [request: VideoRequest]; stopInitial: []; back: [] }>();
const {
  parse,
  pageSize,
  currentPage,
  source,
  canOpenVideo,
  sourceId,
  items,
  totalCount,
  totalPages,
  pageItems,
  selectedCount,
  sourceRequestLoading,
  pacedParsing,
  pacedStopping,
  loading,
  activeError,
  activeErrorDetail,
  hasMore,
  rows,
  toggleItem,
  toggleCurrentPageSelection,
  clearSelection,
  parseAll,
  stopParsing,
  goToPage,
} = useLibraryFolderDetail(props);
</script>
<template>
  <section class="flex min-h-0 flex-1 flex-col gap-4" :aria-busy="loading">
    <SourceDetailLayout :source="source" :folder="folder">
      <DetailToolbar :back-label="backLabel" status-label="解析进度与操作" @back="emit('back')">
        <template v-if="!isSingleVideo(source) && !hasMultipleCollectionSections(source) && (!contentType(source) || loadingInitial || hasMore || pacedParsing)" #default>
          <SourceLoadStatus
            v-if="source"
            :loaded="source?.source.kind === 'video' ? items.length : (source?.source.loaded_count ?? items.length)"
            :total="totalCount"
          />
          <SourceParseControls
            v-if="loadingInitial || hasMore || pacedParsing"
            :source-id="sourceId ?? initialOperationSource"
            :has-more="hasMore"
            :loading="loadingInitial || sourceRequestLoading"
            :parsing-all="pacedParsing"
            :stopping="loadingInitial ? stoppingInitial : pacedStopping"
            @parse-all="parseAll"
            @stop="loadingInitial ? emit('stopInitial') : stopParsing()"
          />
          <UiButton v-if="!source && !loadingInitial" variant="secondary" @click="ensureFirstPage()">重新加载</UiButton>
        </template>
      </DetailToolbar>
      <LibrarySourceSummary v-if="!contentType(source)" :folder="folder" :total="source || folder.media_count ? totalCount : null" :loading="loadingInitial" />

      <UiInlineNotice v-if="parse.notice" :tone="parse.notice.tone" :detail="parse.notice.detail">{{
        parse.notice.message
      }}</UiInlineNotice>
      <UiInlineNotice v-if="activeError" tone="danger" :detail="activeErrorDetail ?? undefined">{{
        activeError
      }}</UiInlineNotice>

      <div v-if="loadingInitial" class="library-detail-skeleton" role="status" aria-label="正在加载合集内容">
        <div v-for="index in 6" :key="index" class="library-detail-skeleton-row" aria-hidden="true">
          <span></span><i></i>
        </div>
      </div>
      <CollectionSections
        v-else-if="source && hasMultipleCollectionSections(source)"
        :source="source"
        :folder="folder"
        :can-open-video="canOpenVideo"
        :disabled="loading"
        @open-video="emit('parseVideo', $event)"
      />
      <SingleVideoDetail v-else-if="source && isSingleVideo(source)" :source="source" :url="folder.source_url" :disabled="loading" @open="emit('parseVideo', $event)" />
      <section v-else-if="source" class="media-results-card">
        <SourceMediaList
          v-if="pageItems.length"
          class="min-h-0 flex-1"
          label="集合内容"
          selection-label="全选本页"
          :source="source"
          :rows="rows"
          :can-open-video="canOpenVideo"
          @open-video="emit('parseVideo', $event)"
          :fallback-owner="folder.owner_name"
          :selected-ids="parse.activeSelection"
          hide-selection-count
          :disabled="loading"
          @toggle="
            (id) => {
              const item = pageItems.find((item) => item.id === id);
              if (item) toggleItem(item);
            }
          "
          @toggle-all="toggleCurrentPageSelection"
        />

        <UiEmptyState
          v-else-if="!parse.notice && !activeError"
          title="这个集合暂时没有内容"
          icon="i-tabler-folder-open"
          layout="stacked"
          compact
          embedded
        />

        <footer class="media-list-footer">
          <div class="selection-tools">
            <output class="library-selection-count" aria-label="已选视频数">已选 {{ selectedCount }} / {{ totalCount }}</output>
            <UiButton v-if="selectedCount" size="compact" variant="ghost" :disabled="loading" @click="clearSelection">取消选择</UiButton>
          </div>
          <UiPagination
            v-if="totalPages > 1"
            :page="currentPage"
            :total="totalCount"
            :items-per-page="pageSize"
            :disabled="loading"
            label="集合内容分页"
            @update:page="goToPage"
          />
        </footer>
      </section>
      <VideoCollectionButton v-if="source?.source.kind === 'video' && !isSingleVideo(source)" :source="source" :url="folder.source_url" @open="emit('parseVideo', $event)" />
    </SourceDetailLayout>
    <div class="mt-auto shrink-0"><ParseDownloadPlanner inline :pending="!source" :ensure-first-page="ensureFirstPage" /></div>
  </section>
</template>

<style scoped>
.selection-tools {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-12);
  white-space: nowrap;
}

.library-selection-count {
  color: var(--color-text);
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}

.library-detail-skeleton {
  min-height: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: hidden;
}

.library-detail-skeleton-row {
  height: 72px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 12px 48px;
  border-bottom: 1px solid var(--color-border);
  border-radius: 0;
}

.library-detail-skeleton-row span {
  width: 124px;
  height: 70px;
  border-radius: var(--radius-6);
  background: var(--color-panel);
}

.library-detail-skeleton-row i {
  width: 40%;
  height: 14px;
  border-radius: var(--radius-4);
  background: var(--color-panel);
}

</style>
