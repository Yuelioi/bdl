<script setup lang="ts">
import CompactMediaRow from '../../shared/ui/CompactMediaRow.vue';
import MediaListHeading from '../components/MediaListHeading.vue';
import MediaSelectionBar from '../components/MediaSelectionBar.vue';
import MediaDownloadBar from '../components/MediaDownloadBar.vue';
import type { LibraryBrowseItem } from '../../shared/api/dto';
import { computed, ref, watch } from 'vue';
import ErrorDetails from '../../shared/ui/ErrorDetails.vue';
import UiButton from '../../shared/ui/Button.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import MobileListActions from '../components/MobileListActions.vue';
import MobileListSearch from '../components/MobileListSearch.vue';
import UiPagination from '../components/MobilePagination.vue';
import FilterTabs from '../../shared/ui/FilterTabs.vue';
import LibraryFolderDetail from '../components/library/LibraryFolderDetail.vue';
import LibraryBatchProgress from '../../shared/features/library/LibraryBatchProgress.vue';
import LibraryDownloadSettings from '../../shared/features/library/LibraryDownloadSettings.vue';
import { useLibraryPage } from '../../shared/features/library/useLibraryPage';
import { useMobileBack } from '../app/useMobileBack';
const {
  libraryBatch, toggleBatchPause, runOptions, optionsOpen, openDownloadSettings,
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
  downloadVideos,
  lookupId,
  listVideos,

  load,
  openFolder,
  openLibraryVideo,
  closeFolder,
  ensureFirstPage,
  stopInitial,
  stoppingInitial,
  initialOperationSource,
} = useLibraryPage('mobile');
const videoItem = (item: LibraryBrowseItem) => item.kind === 'history' || item.kind === 'watch_later';
function enterItem(item: LibraryBrowseItem) {
  if (videoItem(item)) void openLibraryVideo({ url: item.source_url, action: 'video' });
  else openFolder(item);
}
const watchTime = new Intl.DateTimeFormat('zh-CN', { hour: '2-digit', minute: '2-digit' });
const historyHeadings = computed(() => {
  const headings = new Map<string, string>();
  if (library.activeKind !== 'history') return headings;
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  const dayFormat = new Intl.DateTimeFormat('zh-CN', { month: 'long', day: 'numeric', year: 'numeric' });
  let previous = '';
  for (const item of visibleItems.value) {
    if (!item.viewed_at) continue;
    const day = dayFormat.format(item.viewed_at * 1000);
    if (day === previous) continue;
    previous = day;
    const label = day === dayFormat.format(today) ? '今天' : day === dayFormat.format(yesterday) ? '昨天' : day;
    headings.set(item.media_id, label);
  }
  return headings;
});
const searching = ref(false);
const searchOpen = computed({
  get: () => searching.value,
  set: (open: boolean) => {
    searching.value = open;
    if (!open) query.value = '';
  },
});
const batchRequested = ref(false);
const batchOpen = batchRequested;
const pageTitle = computed(
  () =>
    ({ watch_later: '稍后再看', history: '播放历史', created_favorite: '我的收藏', collected_favorite: '订阅合集' })[
      library.activeKind
    ],
);
watch(
  () => submitting.value,
  (active) => {
    if (!active && selectedVideos.value.size) batchRequested.value = true;
  },
);
function leaveBatch() {
  if (submitting.value) return;
  batchRequested.value = false;
  selectedVideos.value.clear();
}
watch([categoryFilter, () => account.profile.mid], () => {
  batchRequested.value = false;
});
useMobileBack('library', () => {
  if (detailFolder.value) {
    closeFolder();
    return true;
  }
  if (batchOpen.value) {
    leaveBatch();
    return true;
  }
  if (!searchOpen.value) return false;
  searchOpen.value = false;
  return true;
});
</script>
<template>
  <section
    class="mobile-page library-page"
    :class="{ 'is-managing': batchOpen && !detailFolder }"
    aria-label="账号收藏"
  >
    <section class="library-panel">
      <template v-if="!detailFolder">
        <MediaListHeading
          :title="account.profile.logged_in ? pageTitle : '收藏'"
          :managing="batchOpen"
          :can-manage="!!listVideos.length"
          :disabled="submitting"
          @manage="batchOpen ? leaveBatch() : (batchRequested = true)"
        />
        <FilterTabs v-if="account.profile.logged_in" v-model="categoryFilter" class="library-tabs" :tabs="categoryTabs" mobile>
          <template v-if="!batchOpen" #default>
            <MobileListActions v-model:search-open="searchOpen" search-label="搜索当前分类" />
          </template>
          <template v-if="searchOpen" #expanded>
            <MobileListSearch v-model="query" v-model:open="searchOpen" label="搜索当前分类" placeholder="搜索标题或创建者" />
          </template>
        </FilterTabs>
      </template>
      <small v-if="detailFolder && lookupId" role="status">正在解析…</small>
      <KeepAlive v-if="detailFolder">
        <LibraryFolderDetail
          :key="detailDepth"
          :back-label="backLabel"
          :folder="detailFolder"
          :loading-initial="detailLoading"
          @back="closeFolder"
          @parse-video="openLibraryVideo"
          :stopping-initial="stoppingInitial"
          :initial-operation-source="initialOperationSource"
          :ensure-first-page="ensureFirstPage"
          @stop-initial="stopInitial"
        />
      </KeepAlive>

      <section v-else class="library-content" aria-labelledby="library-heading" :aria-busy="library.loading">
        <h1 id="library-heading" class="sr-only">{{ activeCategory.label }}</h1>


        <div class="library-scroll">
          <UiEmptyState
            v-if="!account.profile.logged_in"
            title="登录后查看收藏"
            description="可浏览收藏、订阅、稍后再看和播放历史。"
            icon="i-tabler-lock"
          >
            <template #action><UiButton @click="ui.openLoginDialog()">登录 Bilibili</UiButton></template>
          </UiEmptyState>

          <div
            v-else-if="library.error && !(library.activeKind === 'history' && page?.items.length)"
            class="grid min-w-0 gap-3"
          >
            <UiEmptyState
              title="暂时无法读取收藏"
              :description="library.error"
              icon="i-tabler-cloud-off"
              tone="warning"
              role="alert"
            >
              <template #action><UiButton variant="secondary" @click="load()">重新加载</UiButton></template>
            </UiEmptyState>
            <ErrorDetails v-if="library.errorDetail" :detail="library.errorDetail" />
          </div>

          <div
            v-else-if="library.loading && !(library.activeKind === 'history' && page?.items.length)"
            class="library-grid"
            role="status"
            aria-label="正在加载内容"
          >
            <div v-for="index in 6" :key="index" class="library-card skeleton" aria-hidden="true">
              <span></span>
              <div><i></i><i></i></div>
            </div>
          </div>

          <div v-else-if="visibleItems.length" class="library-grid" role="list" aria-label="内容集合">
            <template v-for="item in visibleItems" :key="item.media_id">
              <h2 v-if="historyHeadings.has(item.media_id)" class="history-day">
                {{ historyHeadings.get(item.media_id) }}
              </h2>
              <CompactMediaRow
                class="library-tile"
                role="listitem"
                trigger-class="library-card"
                opens
                :title="item.title"
                :cover="item.cover_url"
                :expired="item.expired"
                :illustration="item.kind"
                :duration="item.duration_seconds"
                :owner="item.video ? item.owner_name : null"
                :avatar="item.owner_avatar_url"
                :note="
                  item.viewed_at
                    ? watchTime.format(item.viewed_at * 1000)
                    : !videoItem(item)
                      ? item.media_count + ' 个视频'
                      : null
                "
                :fallback-icon="videoItem(item) ? 'i-tabler-video' : 'i-tabler-folder'"
                :downloaded="item.downloaded"
                :selectable="batchOpen && item.video"
                :selected="selectedVideos.has(item.media_id)"
                :disabled="!!lookupId || submitting"
                :download-label="item.video ? '下载 ' + item.title : undefined"
                @toggle="toggleVideo(item)"
                @activate="enterItem(item)"
                @download="downloadVideos([item])"
              />
            </template>
          </div>

          <UiEmptyState
            v-else-if="page"
            :title="query ? '未找到匹配内容' : '当前分类暂无内容'"
            :description="query ? '换个关键词试试。' : '在 Bilibili 添加内容后，重新进入收藏页即可查看。'"
            icon="i-tabler-folder-open"
          >
            <template v-if="query" #action
              ><UiButton variant="secondary" @click="query = ''">清除搜索</UiButton></template
            >
          </UiEmptyState>

          <footer v-if="library.activeKind === 'history' && page?.has_more && !detailFolder" class="library-pagination">
            <span v-if="library.error" role="alert">{{ library.error }}</span>
            <UiButton variant="secondary" :disabled="library.loading" @click="library.loadMoreHistory()">
              {{ library.loading ? '正在加载…' : library.error ? '重试' : '加载更早记录' }}
            </UiButton>
          </footer>
        </div>
        <footer
          v-if="account.profile.logged_in && page && page.total != null && page.total > page.page_size"
          class="library-pagination"
        >
          <UiPagination
            :page="page.page"
            :total="page.total"
            :items-per-page="page.page_size"
            :disabled="library.loading || detailLoading"
            :label="`${activeCategory.label}分页`"
            @update:page="load(library.activeKind, $event)"
          />
        </footer>
        <LibraryBatchProgress v-if="libraryBatch" :batch="libraryBatch" @toggle="toggleBatchPause" />
        <MediaSelectionBar
          settings :settings-disabled="submitting" @settings="openDownloadSettings"
          v-else-if="batchOpen"
          :checked="checked"
          :count="selectedVideos.size"
          :submitting="submitting"
          :disabled="!!lookupId"
          @toggle="togglePage"
          @download="downloadSelectedVideos()"
        />
        <MediaDownloadBar
          settings :settings-disabled="submitting" @settings="openDownloadSettings"
          v-else-if="listVideos.length && !query.trim()"
          :label="submitting ? '正在添加…' : library.activeKind === 'history' && page?.has_more ? '下载已加载' : '全部下载'"
          :disabled="submitting || !!lookupId"
          @download="downloadSelectedVideos(true)"
        />
        <small v-if="lookupId" role="status">正在解析…</small>
      </section>
    </section>
    <LibraryDownloadSettings v-if="optionsOpen" v-model:open="optionsOpen" v-model:options="runOptions" />
  </section>
</template>

<style scoped src="./LibraryPage.css"></style>
