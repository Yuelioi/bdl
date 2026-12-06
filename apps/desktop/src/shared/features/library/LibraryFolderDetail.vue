<script setup lang="ts">
import { computed } from 'vue';
import SourceDetailLayout from '../parse/SourceDetailLayout.vue';
import SingleVideoDetail from '../parse/SingleVideoDetail.vue';
import { isSingleVideo } from '../../utils/sourceMedia';
import VideoCollectionButton from '../parse/VideoCollectionButton.vue';
import type { VideoRequest } from '../../utils/sourceMedia';
import CollectionSections from '../../ui/CollectionSections.vue';
import { hasMultipleCollectionSections } from '../parse/collectionSections';
import VideoList from '../parse/VideoList.vue';
import UiButton from '../../ui/Button.vue';
import UiEmptyState from '../../ui/EmptyState.vue';
import UiInlineNotice from '../../ui/InlineNotice.vue';
import { usePhoneLayout } from '../../ui/phoneLayout';
import UiPagination from '../../ui/Pagination.vue';
import DetailToolbar from '../parse/DetailToolbar.vue';
import ParseDownloadPlanner from '../parse/ParseDownloadPlanner.vue';
import SourceParseControls from '../parse/SourceParseControls.vue';
import SourceLoadStatus from '../parse/SourceLoadStatus.vue';
import { useLibraryFolderDetail } from '../library/useLibraryFolderDetail';
import type { LibraryContentSource } from '../../api/dto';
const phone = usePhoneLayout();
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
  selectedCount,
  sourceRequestLoading,
  pacedParsing,
  pacedStopping,
  loading,
  activeError,
  activeErrorDetail,
  hasMore,
  clearSelection,
  parseAll,
  stopParsing,
  goToPage,
} = useLibraryFolderDetail(props);
const showSelectionCount = computed(() => !phone.value || selectedCount.value > 0);
</script>
<template>
  <section class="flex min-h-0 flex-1 flex-col gap-4" :aria-busy="loading">
    <SourceDetailLayout :source="source" :folder="folder" :folder-total="source || folder.media_count ? totalCount : null">
      <template #toolbar>
        <DetailToolbar :back-label="backLabel" @back="emit('back')" />
      </template>
      <template v-if="!isSingleVideo(source) && !hasMultipleCollectionSections(source) && (!source || loadingInitial || sourceRequestLoading || hasMore || pacedParsing)" #progress>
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
      <template #default="{ heading }">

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
          view-scope="library"
          :source="source"
          :folder="folder"
          :can-open-video="canOpenVideo"
          :disabled="loading"
          @open-video="emit('parseVideo', $event)"
        />
        <SingleVideoDetail :heading="heading" v-else-if="source && isSingleVideo(source)" :source="source" :url="folder.source_url" :disabled="loading" @open="emit('parseVideo', $event)" />
        <section v-else-if="source" class="media-results-card workspace-surface">
          <VideoList
            v-if="items.length"
            class="min-h-0 flex-1"
            label="集合内容"
            view-scope="library"
            :source="source"
            :page="currentPage"
            :page-size="pageSize"
            :total="totalCount"
            :can-open-video="canOpenVideo"
            :fallback-owner="folder.owner_name"
            :disabled="loading"
            @page="goToPage"
            @open-video="emit('parseVideo', $event)"
          />

          <UiEmptyState
            v-else-if="!parse.notice && !activeError"
            title="这个集合暂时没有内容"
            icon="i-tabler-folder-open"
            layout="stacked"
            compact
            embedded
          />

          <footer
            v-if="showSelectionCount || totalPages > 1"
            class="media-list-footer"
            :class="{ 'phone-footer': phone }"
          >
            <div v-if="showSelectionCount" class="selection-tools">
              <output class="library-selection-count" aria-label="已选视频数">已选 {{ selectedCount }}<template v-if="!phone"> / {{ totalCount }}</template></output>
              <UiButton v-if="selectedCount" size="compact" variant="ghost" :disabled="loading" @click="clearSelection" aria-label="取消选择"><UIcon v-if="phone" name="i-tabler-x" /><template v-else>取消选择</template></UiButton>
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
      </template>
    </SourceDetailLayout>
    <div class="mt-auto shrink-0"><ParseDownloadPlanner inline :pending="!source" :ensure-first-page="ensureFirstPage" /></div>
  </section>
</template>

<style scoped>
.media-list-footer :deep(.mobile-pagination) {
  flex: 1 1 11rem;
  width: auto;
}

.phone-footer {
  justify-content: center;
}

.selection-tools {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-12);
  white-space: nowrap;
}

.phone-footer > .selection-tools:only-child {
  margin-inline-end: 0;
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
