<script setup lang="ts">
import { computed } from 'vue';
import DownloadSummaryBar from '../../shared/features/parse/DownloadSummaryBar.vue';
import MediaListHeading from '../../shared/ui/MediaListHeading.vue';
import UiCheckbox from '../../shared/ui/Checkbox.vue';
import MediaListRow from '../../shared/ui/MediaListRow.vue';
import MediaCardGrid from '../../shared/ui/MediaCardGrid.vue';
import ErrorDetails from '../../shared/ui/ErrorDetails.vue';
import UiButton from '../../shared/ui/Button.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import UiPagination from '../../shared/ui/Pagination.vue';
import FilterTabs from '../../shared/ui/FilterTabs.vue';
import FilterSearch from '../../shared/ui/FilterSearch.vue';
import LibraryFolderDetail from '../components/library/LibraryFolderDetail.vue';
import LibraryBatchProgress from '../../shared/features/library/LibraryBatchProgress.vue';
import LibraryDownloadSettings from '../../shared/features/library/LibraryDownloadSettings.vue';
import { useLibraryPage } from '../../shared/features/library/useLibraryPage';
const {
  libraryBatch,
  toggleBatchPause,
  runOptions,
  optionsOpen,
  openDownloadSettings,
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
} = useLibraryPage('desktop');
const history = computed(() => library.activeKind === 'history');
const videoList = computed(() => account.profile.logged_in && (history.value || library.activeKind === 'watch_later'));
</script>
<template>
  <section class="page-grid grid-cols-1" aria-label="账号收藏">
    <section class="panel library-panel">
      <FilterTabs
        v-if="!detailFolder && account.profile.logged_in"
        v-model="categoryFilter"
        :tabs="categoryTabs"
        rounded
      >
        <FilterSearch v-model="query" label="搜索当前分类" />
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
          'library-shelf workspace-surface': account.profile.logged_in,
        }"
        :aria-label="activeCategory.label"
        :aria-busy="library.loading"
      >
        <MediaListHeading v-if="videoList">
          <UiCheckbox
            select-all
            :label="query.trim() ? '全选搜索结果' : history ? '全选已加载' : '全选本页'"
            :model-value="checked"
            :disabled="library.loading || !visibleItems.length || submitting || !!lookupId"
            @update:model-value="togglePage"
          />
        </MediaListHeading>
        <UiEmptyState
          v-if="!account.profile.logged_in"
          title="登录后查看收藏"
          description="账号凭据会加密持久化；macOS 使用本地加密凭据文件，收藏页不会显示或导出 Cookie。"
          icon="i-tabler-lock"
        >
          <template #action><UiButton @click="ui.openLoginDialog()">登录账号</UiButton></template>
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

        <MediaCardGrid
          v-else-if="library.loading && !(history && page?.items.length)"
          role="status"
          label="正在加载内容"
        >
          <div v-for="index in 6" :key="index" class="skeleton" aria-hidden="true">
            <span></span>
            <div><i></i><i></i><i></i></div>
          </div>
        </MediaCardGrid>

        <MediaCardGrid
          v-else-if="visibleItems.length"
          :key="history ? 'history' : library.activeKind + page?.page"
          :label="activeCategory.label"
        >
          <MediaListRow
            v-for="item in visibleItems"
            :key="item.media_id"
            :title="item.title"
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

        <footer v-if="history && page?.has_more" class="media-list-footer">
          <span class="history-count">已加载 {{ listVideos.length }} 项</span>
          <span v-if="library.error" role="alert">{{ library.error }}</span>
          <UiButton variant="secondary" :disabled="library.loading" @click="library.loadMoreHistory()">
            {{ library.loading ? '正在加载…' : library.error ? '重试' : '加载更早记录' }}
          </UiButton>
        </footer>
        <footer v-if="page && page.total != null && page.total > page.page_size" class="media-list-footer">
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
      <DownloadSummaryBar
        v-if="!detailFolder && videoList && (listVideos.length || selectedVideos.size)"
        class="library-download-bar"
        :options="runOptions"
      >
        <LibraryBatchProgress v-if="libraryBatch" :batch="libraryBatch" @toggle="toggleBatchPause" />
        <div v-else class="download-summary-actions">
          <span v-if="lookupId" role="status">正在解析…</span>
          <UiButton
            variant="secondary"
            :disabled="submitting || !!lookupId"
            @click="openDownloadSettings"
          >
            <UIcon name="i-tabler-settings" aria-hidden="true" />下载设置
          </UiButton>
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
              submitting ? '正在添加…' : selectedVideos.size ? '下载所选（' + selectedVideos.size + '）' : '下载所选'
            }}
          </UiButton>
        </div>
      </DownloadSummaryBar>
    </section>
    <LibraryDownloadSettings
      v-if="optionsOpen"
      v-model:open="optionsOpen"
      v-model:options="runOptions"
      :download-label="
        selectedVideos.size
          ? `下载所选（${selectedVideos.size}）`
          : history && page?.has_more
            ? '下载已加载'
            : '全部下载'
      "
      :disabled="!selectedVideos.size && (!!query.trim() || !listVideos.length)"
      @download="downloadSelectedVideos(!selectedVideos.size)"
    />
  </section>
</template>

<style scoped src="./LibraryPage.css"></style>
