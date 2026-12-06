<script setup lang="ts">
import { computed, ref } from 'vue';
import { useShortLandscape } from '../../ui/phoneLayout';
import UiPagination from '../../ui/Pagination.vue';
import DownloadSummaryBar from '../parse/DownloadSummaryBar.vue';
import MediaListHeading from '../../ui/MediaListHeading.vue';
import UiCheckbox from '../../ui/Checkbox.vue';
import MediaListRow from '../../ui/MediaListRow.vue';
import MediaCardGrid from '../../ui/MediaCardGrid.vue';
import MediaListViewSwitch from '../../ui/MediaListViewSwitch.vue';
import ErrorDetails from '../../ui/ErrorDetails.vue';
import UiButton from '../../ui/Button.vue';
import UiEmptyState from '../../ui/EmptyState.vue';
import FilterTabs from '../../ui/FilterTabs.vue';
import FilterRefresh from '../../ui/FilterRefresh.vue';
import FilterSearch from '../../ui/FilterSearch.vue';
import LibraryBatchProgress from './LibraryBatchProgress.vue';
import LibraryFolderDetail from './LibraryFolderDetail.vue';
import DownloadDialog from '../parse/DownloadDialog.vue';
import { useLibraryPage } from './useLibraryPage';
const props = defineProps<{ phone?: boolean }>();
const short = useShortLandscape();
const compactActions = ref<HTMLElement | null>(null);
const {
  libraryBatch,
  toggleBatchPause,
  pendingVideos, downloadWithSettings,
  optionsOpen,
  account,
  library,
  ui,
  query,

  detailFolder,
  detailDepth,
  backLabel,
  detailLoading,
  activeCategory,
  categoryFilter,
  categoryTabs,
  page,
  visibleItems,
  selectedVideos,
  toggleVideo,
  checked,
  togglePage,
  submitting,
  downloadSelectedVideos,
  lookupId,
  listVideos,
  viewedAtFormat,
  load,
  openFolder,
  openLibraryVideo,
  closeFolder,
  ensureFirstPage,
  stopInitial,
  stoppingInitial,
  initialOperationSource,
} = useLibraryPage(() => !!props.phone);
const history = computed(() => library.activeKind === 'history');
const list = computed(() => ui.mediaListViews.library === 'list');
const videoList = computed(() => account.profile.logged_in && (history.value || library.activeKind === 'watch_later'));
const paginated = computed(() => page.value?.total != null && page.value.total > page.value.page_size);
const pagedVideos = computed(() => videoList.value && !history.value && !library.error && visibleItems.value.length > 0 && paginated.value);
const combineActions = computed(() => short.value && pagedVideos.value && !libraryBatch.value);
const search = ref<InstanceType<typeof FilterSearch>>();
function back() {
  if (detailFolder.value) {
    void closeFolder();
    return true;
  }
  if (selectedVideos.value.size) {
    if (!submitting.value) selectedVideos.value.clear();
    return true;
  }
  return search.value?.close() ?? false;
}
defineExpose({ back });
</script>
<template>
  <section
    :class="[phone ? 'mobile-page library-page' : 'page-grid grid-cols-1', { 'phone-library': phone }]"
    aria-label="账号收藏"
  >
    <section class="panel library-panel">
      <FilterTabs
        v-if="!detailFolder && account.profile.logged_in"
        v-model="categoryFilter"
        :tabs="categoryTabs"
        :header-tools="ui.activeTab === 'library'"
        rounded
      >
        <MediaListViewSwitch scope="library" />
        <FilterSearch ref="search" v-model="query" label="搜索当前分类" />
        <FilterRefresh :disabled="library.loading || submitting" @click="library.refresh()" />
      </FilterTabs>

      <small v-if="detailFolder && lookupId" role="status">正在解析…</small>
      <KeepAlive v-if="detailFolder">
        <LibraryFolderDetail
          :key="detailDepth"
          :folder="detailFolder"
          :back-label="backLabel"
          @back="closeFolder"
          :loading-initial="detailLoading"
          @parse-video="openLibraryVideo"
          :stopping-initial="stoppingInitial"
          :initial-operation-source="initialOperationSource"
          :ensure-first-page="ensureFirstPage"
          @stop-initial="stopInitial"
        />
      </KeepAlive>

      <section
        v-else
        class="library-content workspace-scroll"
        :class="{
          'library-video-list': videoList,
          'combined-actions': combineActions,
          'library-shelf workspace-surface': account.profile.logged_in,
        }"
        :aria-label="activeCategory.label"
        :aria-busy="library.loading"
      >
        <div v-if="library.error && page" class="px-3 py-2 text-xs text-(--color-danger)" role="alert">
          {{ library.error }}
          <ErrorDetails v-if="library.errorDetail" :detail="library.errorDetail" />
        </div>
        <MediaListHeading v-if="videoList">
          <UiCheckbox
            select-all
            :label="query.trim() ? '全选搜索结果' : history ? '全选已加载' : '全选本页'"
            :model-value="checked"
            :disabled="library.loading || !visibleItems.length || submitting || !!lookupId"
            @update:model-value="togglePage"
          />
          <div v-if="combineActions" ref="compactActions" class="compact-actions" />
        </MediaListHeading>
        <UiEmptyState
          v-if="!account.profile.logged_in"
          title="登录后查看收藏"
          description="可浏览收藏、订阅、稍后再看和播放历史。"
          icon="i-tabler-lock"
        >
          <template #action><UiButton @click="ui.openLoginDialog()">{{ phone ? '登录 Bilibili' : '登录账号' }}</UiButton></template>
        </UiEmptyState>

        <div
          v-else-if="library.error && !page"
          class="grid min-w-0 gap-3"
        >
          <UiEmptyState
            title="暂时无法读取收藏"
            :description="library.error"
            icon="i-tabler-cloud-off"
            tone="warning"
            role="alert"
          >
            <template #action><UiButton variant="secondary" @click="library.refresh()">重新加载</UiButton></template>
          </UiEmptyState>
          <ErrorDetails v-if="library.errorDetail" :detail="library.errorDetail" />
        </div>

        <MediaCardGrid
          v-else-if="library.loading && !page"
          :compact="phone"
          :list="list"
          role="status"
          label="正在加载内容"
        >
          <div v-for="index in 6" :key="index" class="skeleton" aria-hidden="true">
            <span v-if="!list"></span>
            <div><i></i><i></i><i></i></div>
          </div>
        </MediaCardGrid>

        <MediaCardGrid
          v-else-if="visibleItems.length"
          :compact="phone"
          :extra-line="history"
          :list="list"
          :key="history ? 'history' : library.activeKind + page?.page"
          :label="activeCategory.label"
        >
          <MediaListRow
            v-for="item in visibleItems"
            :key="item.media_id"
            :title="item.title"
            :list="list"
            :cover="item.cover_url"
            :illustration="item.kind"
            :expired="item.expired"
            :duration="item.video ? item.duration_seconds : null"
            :downloaded="item.downloaded"
            :secondary="item.owner_name || (item.kind === 'created_favorite' ? '我的收藏夹' : '')"
            :owner-avatar="item.owner_avatar_url"
            :note="item.video ? undefined : item.media_count + ' 个视频'"
            :play-count="item.video ? item.play_count : null"
            :folder="!item.video"
            :enter="!!item.video"
            :selected="!!item.video && selectedVideos.has(item.media_id)"
            :disabled="!!lookupId || submitting"
            @toggle="toggleVideo(item)"
            @open="item.video ? openLibraryVideo({ url: item.source_url, action: 'video' }) : openFolder(item)"
          >
            <time
              v-if="history && item.viewed_at"
              class="watch-time"
              :datetime="new Date(item.viewed_at * 1000).toISOString()"
            >
              <UIcon name="i-tabler-clock" aria-hidden="true" />{{ viewedAtFormat.format(item.viewed_at * 1000) }} 看过
            </time>
          </MediaListRow>
        </MediaCardGrid>

        <UiEmptyState
          v-else-if="page"
          :title="query ? '没有匹配的内容' : '这里还是空的'"
          :description="query ? '尝试缩短关键词，或清除搜索条件。' : '在 Bilibili 添加内容后，重新进入收藏页即可查看。'"
          icon="i-tabler-folder-open"
        >
          <template v-if="query" #action
            ><UiButton variant="secondary" @click="query = ''">清除搜索</UiButton></template
          >
        </UiEmptyState>

        <footer v-if="history && page?.has_more" class="media-list-footer history-footer">
          <span class="history-count" aria-live="polite">
            {{ query.trim() ? '匹配 ' + visibleItems.length + ' / ' + page.items.length + ' 项' : '已加载 ' + page.items.length + ' 项' }}
          </span>
          <UiButton variant="secondary" :disabled="library.loading" @click="library.loadMoreHistory()">
            {{ library.loading ? '正在加载…' : '加载更多' }}
          </UiButton>
        </footer>
        <footer v-if="paginated && page && page.total != null" class="media-list-footer">
          <UiPagination
            :page="page.page"
            :total="page.total"
            :items-per-page="page.page_size"
            :disabled="library.loading"
            :label="`${activeCategory.label}分页`"
            @update:page="load(library.activeKind, $event)"
          />
        </footer>
      </section>
      <Teleport :to="compactActions ?? 'body'" :disabled="!combineActions || !compactActions">
        <DownloadSummaryBar
          v-if="!detailFolder && videoList && (listVideos.length || selectedVideos.size)"
          class="library-download-bar"
          :mobile="phone"
        >
          <LibraryBatchProgress v-if="libraryBatch" :batch="libraryBatch" @toggle="toggleBatchPause" />
          <div v-else class="download-summary-actions">
            <span v-if="lookupId" role="status">正在解析…</span>
            <UiButton
              v-if="!query.trim() && listVideos.length"
              :variant="selectedVideos.size ? 'secondary' : 'primary'"
              :disabled="submitting || !!lookupId"
              @click="downloadSelectedVideos(true)"
            >
              <UIcon name="i-tabler-folder-down" aria-hidden="true" />{{
                history && page?.has_more ? '下载已加载' : '全部下载'
              }}
            </UiButton>
            <UiButton
              :variant="selectedVideos.size ? 'primary' : 'secondary'"
              :disabled="!selectedVideos.size || submitting || !!lookupId"
              @click="downloadSelectedVideos()"
            >
              <UIcon name="i-tabler-download" aria-hidden="true" />{{
                submitting ? '正在添加…' : selectedVideos.size ? `下载所选 (${selectedVideos.size})` : '下载所选'
              }}
            </UiButton>
          </div>
        </DownloadSummaryBar>
      </Teleport>
    </section>
    <DownloadDialog
      v-model="optionsOpen"
      :description="pendingVideos.length === 1 ? pendingVideos[0]?.title : `${pendingVideos.length} 个视频`"
      :disabled="!pendingVideos.length || submitting"
      @confirm="downloadWithSettings"
    />
  </section>
</template>

<style scoped>

.library-panel {
  min-height: 0;
  overflow: hidden;
  gap: 1rem;
}

.library-content {
  position: relative;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 1rem;
  flex: 1;
}

.library-content.library-shelf {
  gap: 0;
  padding: 0;
  overflow: hidden;
  scrollbar-gutter: auto;
}

.skeleton {
  display: grid;
  grid-template-columns: 30% 1fr;
  align-items: center;
  gap: var(--space-12);
  padding: var(--space-8);
  pointer-events: none;
}

.text-list .skeleton {
  grid-template-columns: 1fr;
}

.skeleton > span,
.skeleton i {
  display: block;
  border-radius: var(--radius-4);
  background: var(--color-panel);
  animation: library-pulse 1.4s ease-in-out infinite alternate;
}

.skeleton > span {
  aspect-ratio: 16 / 9;
}

.skeleton > div {
  display: grid;
  gap: 0.5rem;
}

.skeleton i {
  width: 60%;
  height: 0.625rem;
}

.skeleton i:first-child {
  width: 82%;
  height: 0.875rem;
}

@keyframes library-pulse {
  to {
    opacity: 0.48;
  }
}

@media (prefers-reduced-motion: reduce) {
  .skeleton > span,
  .skeleton i {
    animation: none;
  }
}

.library-content .media-list-footer.history-footer {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: var(--space-8);
  padding: 0.625rem clamp(0.875rem, 2vw, 1.25rem);
  background: var(--workspace-panel);
}

.history-footer .ui-button {
  grid-column: 2;
  grid-row: 1;
}

.library-video-list .history-count {
  grid-column: 1;
  grid-row: 1;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.library-download-bar {
  margin-block-start: auto;
}

.download-summary-actions .iconify {
  width: 1rem;
  height: 1rem;
}

.workspace-canvas .library-panel {
  background: transparent;
}

.library-page {
  flex: 1;
  padding: 1rem 1.25rem;
}

.library-page .library-panel {
  flex: 1;
}

.phone-library {
  padding: 0.5rem 0.5rem 0.375rem;
}

.phone-library .library-panel {
  gap: 0.375rem;
}

.phone-library .media-list-footer {
  padding: 0.125rem 0.375rem;
  background: var(--workspace-panel);
}

.phone-library .library-download-bar {
  padding-block: 0.1875rem;
}

.phone-library .download-summary-actions {
  justify-content: flex-end;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 0.375rem;
}

</style>
