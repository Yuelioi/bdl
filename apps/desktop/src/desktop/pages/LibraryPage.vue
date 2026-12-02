<script setup lang="ts">
import { computed } from 'vue';
import MediaListRow from '../../shared/ui/MediaListRow.vue';
import DownloadSummaryBar from '../../shared/features/parse/DownloadSummaryBar.vue';
import UiCheckbox from '../../shared/ui/Checkbox.vue';
import MediaActionCard from '../../shared/ui/MediaActionCard.vue';
import AuthorLabel from '../../shared/ui/AuthorLabel.vue';
import ErrorDetails from '../../shared/ui/ErrorDetails.vue';
import MediaArtwork from '../../shared/ui/MediaArtwork.vue';
import UiButton from '../../shared/ui/Button.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import UiPagination from '../../shared/ui/Pagination.vue';
import FilterTabs from '../../shared/ui/FilterTabs.vue';
import LibraryFolderDetail from '../components/library/LibraryFolderDetail.vue';
import LibraryBatchProgress from '../../shared/features/library/LibraryBatchProgress.vue';
import LibraryDownloadSettings from '../../shared/features/library/LibraryDownloadSettings.vue';
import { useLibraryPage } from '../../shared/features/library/useLibraryPage';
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
  selectedVideos, toggleVideo, checked, togglePage, submitting, downloadSelectedVideos, lookupId, listVideos,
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
      <FilterTabs v-if="!detailFolder && account.profile.logged_in" v-model="categoryFilter" :tabs="categoryTabs">
        <UInput
          v-model="query"
          class="filter-search"
          type="search"
          aria-label="搜索当前分类"
          icon="i-tabler-search"
          placeholder="搜索标题或创建者"
          color="neutral"
          variant="soft"
          size="sm"
        />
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
        class="library-content"
        :class="{
          'library-video-list catalog-panel media-results-card': videoList,
          'paged-library': !videoList && page?.total != null && page.total > page.page_size,
        }"
        :aria-label="activeCategory.label" :aria-busy="library.loading"
      >
        <header v-if="videoList" class="detail-list-heading">
          <h3><UIcon name="i-tabler-list-details" aria-hidden="true" />视频列表</h3>
          <UiCheckbox
            :label="query.trim() ? '全选搜索结果' : history ? '全选已加载' : '全选本页'"
            :model-value="checked" :disabled="library.loading || !visibleItems.length || submitting || !!lookupId"
            @update:model-value="togglePage"
          />
        </header>
        <UiEmptyState
          v-if="!account.profile.logged_in"
          title="登录后查看收藏"
          description="账号凭据会加密持久化；macOS 使用本地加密凭据文件，收藏页不会显示或导出 Cookie。"
          icon="i-tabler-lock"
        >
          <template #action><UiButton @click="ui.openLoginDialog()">登录账号</UiButton></template>
        </UiEmptyState>

        <div v-else-if="library.error && !(library.activeKind === 'history' && page?.items.length)" class="grid min-w-0 gap-3">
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

        <div v-else-if="library.loading && !(history && page?.items.length)" :class="videoList ? 'video-loading' : 'library-grid'" role="status" aria-label="正在加载内容">
          <div v-for="index in 6" :key="index" :class="videoList ? 'video-loading-row' : 'library-card'" class="skeleton" aria-hidden="true">
            <span></span>
            <div><i></i><i></i><i></i></div>
          </div>
        </div>

        <template v-else-if="videoList && visibleItems.length">
          <div class="catalog-labels" aria-hidden="true">
            <span class="catalog-name">视频 / 作者</span>
            <span class="catalog-quantity">
              <UIcon :name="history ? 'i-tabler-history' : 'i-tabler-clock'" aria-hidden="true" />{{ history ? '观看时间' : '时长' }}
            </span>
          </div>
          <div :key="history ? 'history' : page?.page" class="source-list-body" role="list" :aria-label="activeCategory.label">
            <MediaListRow
              v-for="item in visibleItems" :key="item.media_id"
              catalog="library" opens
              :title="item.title" :cover="item.cover_url" :secondary="item.owner_name" :owner-avatar="item.owner_avatar_url"
              :downloaded="item.downloaded" :duration="history ? null : item.duration_seconds"
              :selected="selectedVideos.has(item.media_id)" :disabled="!!lookupId || submitting"
              @toggle="toggleVideo(item)" @open="openLibraryVideo({ url: item.source_url, action: 'video' })"
            >
              <template #facts>
                <time v-if="history && item.viewed_at" :datetime="new Date(item.viewed_at * 1000).toISOString()">{{ viewedAtFormat.format(item.viewed_at * 1000) }}</time>
                <span v-else-if="history || !item.duration_seconds">—</span>
              </template>
            </MediaListRow>
          </div>
        </template>

        <div v-else-if="visibleItems.length" class="library-grid" role="list">
          <MediaActionCard
            v-for="item in visibleItems"
            :key="item.media_id"
            class="library-tile"
            role="listitem"
            :title="item.title"
            action="进入"
            :disabled="!!lookupId || submitting"
            @activate="openFolder(item)"
            v-slot="{ trigger }"
          >
            <UButton
              class="library-card"
              variant="ghost"
              color="neutral"
              :ui="{ label: 'contents' }"
              v-bind="trigger"
            >
              <MediaArtwork
                class="library-cover"
                show-fallback-icon
                :src="item.cover_url"
                :expired="item.expired"
                sleeve="corner"
                fallback-icon="i-tabler-bookmark"
              />
              <div class="library-card-copy">
                <h3 :title="item.title">{{ item.title }}</h3>
                <div class="library-card-meta">
                  <AuthorLabel v-if="item.owner_name" :name="item.owner_name" :avatar="item.owner_avatar_url" />
                  <span v-else-if="item.kind === 'created_favorite'">我的收藏夹</span>
                  <span class="library-count">{{ item.media_count }} 个视频</span>
                </div>
              </div>
              <UIcon name="i-tabler-chevron-right" class="library-chevron" aria-hidden="true" />
            </UButton>
          </MediaActionCard>
        </div>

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
        <footer v-if="page && page.total != null && page.total > page.page_size" :class="videoList ? 'media-list-footer' : 'library-pagination'">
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
      <DownloadSummaryBar v-if="!detailFolder && videoList && (listVideos.length || selectedVideos.size)" class="library-download-bar" :options="runOptions">
        <LibraryBatchProgress v-if="libraryBatch" :batch="libraryBatch" @toggle="toggleBatchPause" />
        <div v-else class="library-download-actions">
          <span v-if="lookupId" role="status">正在解析…</span>
          <UiButton variant="secondary" size="compact" aria-label="下载设置" title="下载设置" :disabled="submitting || !!lookupId" @click="openDownloadSettings">
            <UIcon name="i-tabler-settings" aria-hidden="true" /><span class="settings-label">下载设置</span>
          </UiButton>
          <UiButton v-if="!query.trim() && listVideos.length" :variant="selectedVideos.size ? 'secondary' : 'primary'" :disabled="submitting || !!lookupId" @click="downloadSelectedVideos(true)">
            <UIcon name="i-tabler-folder-down" aria-hidden="true" />{{ history && page?.has_more ? '下载已加载' : '全部下载' }}
          </UiButton>
          <UiButton :variant="selectedVideos.size ? 'primary' : 'secondary'" :disabled="!selectedVideos.size || submitting || !!lookupId" @click="downloadSelectedVideos()">
            <UIcon name="i-tabler-download" aria-hidden="true" />{{ submitting ? '正在添加…' : selectedVideos.size ? '下载所选（' + selectedVideos.size + '）' : '下载所选' }}
          </UiButton>
        </div>
      </DownloadSummaryBar>
    </section>
    <LibraryDownloadSettings v-if="optionsOpen" v-model:open="optionsOpen" v-model:options="runOptions" />
  </section>
</template>

<style scoped src="./LibraryPage.css"></style>
