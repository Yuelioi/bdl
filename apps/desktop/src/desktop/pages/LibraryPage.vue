<script setup lang="ts">
import { contentType } from '../../shared/utils/sourceMedia';
import { useParseStore } from '../../shared/stores/parse';
import UiCheckbox from '../../shared/ui/Checkbox.vue';
import MediaActionCard from '../../shared/ui/MediaActionCard.vue';
import MediaBadges from '../../shared/ui/MediaBadges.vue';
import AuthorLabel from '../../shared/ui/AuthorLabel.vue';
import ErrorDetails from '../../shared/ui/ErrorDetails.vue';
import { coverUrl } from '../../shared/utils/coverUrl';
import UiButton from '../../shared/ui/Button.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import UiPagination from '../../shared/ui/Pagination.vue';
import UiTabs from '../../shared/ui/Tabs.vue';
import LibraryFolderDetail from '../components/library/LibraryFolderDetail.vue';
import { useLibraryPage } from '../../shared/features/library/useLibraryPage';
const {
  account,
  library,
  ui,
  query,
  failedCoverIds,

  detailFolder,
  detailDepth,
  backLabel,
  detailLoading,
  activeCategory,
  categoryFilter,
  categoryTabs,
  page,
  visibleItems,
  selectedVideos, toggleVideo, submitting, downloadSelectedVideos, lookupId, listVideos,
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
const parse = useParseStore();
</script>
<template>
  <section class="page-grid grid-cols-1" aria-label="账号收藏">
    <Teleport v-if="ui.activeTab === 'library' && detailFolder && (detailDepth || contentType(parse.activeSource))" to="#desktop-detail-navigation">
      <UiButton size="compact" variant="ghost" @click="closeFolder">
        <UIcon name="i-tabler-arrow-left" class="size-4" aria-hidden="true" />{{ backLabel }}
      </UiButton>
    </Teleport>
    <section class="panel library-panel">
      <div v-if="!detailFolder && account.profile.logged_in" class="library-toolbar">
        <UiTabs v-model="categoryFilter" :tabs="categoryTabs" />
        <UInput
          v-model="query"
          class="library-search"
          type="search"
          aria-label="搜索当前分类"
          icon="i-tabler-search"
          placeholder="搜索标题或创建者"
          color="neutral"
          variant="outline"
          size="sm"
        />
      </div>

      <small v-if="detailFolder && lookupId" role="status">正在解析…</small>
      <KeepAlive v-if="detailFolder">
        <LibraryFolderDetail
          :key="detailDepth"
          :folder="detailFolder"
          :loading-initial="detailLoading"
          @parse-video="openLibraryVideo"
          :stopping-initial="stoppingInitial"
          :initial-operation-source="initialOperationSource"
          :ensure-first-page="ensureFirstPage"
          @stop-initial="stopInitial"
        />
      </KeepAlive>

      <section v-else class="library-content" :aria-label="activeCategory.label" :aria-busy="library.loading">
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

        <div v-else-if="library.loading && !(library.activeKind === 'history' && page?.items.length)" class="library-grid" role="status" aria-label="正在加载内容">
          <div v-for="index in 6" :key="index" class="library-card skeleton" aria-hidden="true">
            <span></span>
            <div><i></i><i></i><i></i></div>
          </div>
        </div>

        <div v-else-if="visibleItems.length" class="library-grid" role="list">
          <MediaActionCard
            v-for="item in visibleItems"
            :key="item.media_id"
            class="library-tile"
            role="listitem"
            :title="item.title"
            :class="{ 'video-tile': item.video, 'is-selected': item.video && selectedVideos.has(item.media_id) }"
            action="进入"
            :disabled="!!lookupId || submitting"
            @activate="item.video ? openLibraryVideo({ url: item.source_url, action: 'video' }) : openFolder(item)"
            v-slot="{ trigger }"
          >
            <UiCheckbox v-if="item.video" compact :label="'选择 ' + item.title" :model-value="selectedVideos.has(item.media_id)" :disabled="submitting" @update:model-value="toggleVideo(item)" />
            <UButton
              class="library-card"
              variant="ghost"
              color="neutral"
              :ui="{ label: 'contents' }"
              v-bind="trigger"
            >
              <div class="library-cover">
                <img
                  referrerpolicy="no-referrer"
                  v-if="item.cover_url && !failedCoverIds.includes(item.media_id)"
                  :src="coverUrl(item.cover_url) ?? undefined"
                  alt=""
                  loading="lazy"
                  @error="failedCoverIds = [...failedCoverIds, item.media_id]"
                />
                <div v-else class="cover-fallback" aria-hidden="true">
                  <UIcon :name="item.kind === 'history' ? 'i-tabler-history' : item.kind === 'watch_later' ? 'i-tabler-clock' : 'i-tabler-bookmark'" />
                </div>
              </div>
              <div class="library-card-copy">
                <h3 :title="item.title">{{ item.title }}</h3>
                <div class="library-card-meta">
                  <MediaBadges :downloaded="item.downloaded" />
                  <AuthorLabel v-if="item.owner_name" :name="item.owner_name" :avatar="item.owner_avatar_url" />
                  <span v-else-if="item.kind === 'created_favorite'">我的收藏夹</span>
                  <span v-if="item.viewed_at" class="library-count">{{ viewedAtFormat.format(item.viewed_at * 1000) }} 看过</span>
                  <span v-else-if="item.kind === 'created_favorite' || item.kind === 'collected_favorite'" class="library-count">{{ item.media_count }} 个视频</span>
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

        <div v-if="lookupId || listVideos.length" class="flex shrink-0 items-center justify-end gap-2 py-2">
          <span v-if="lookupId" role="status">正在解析…</span>
          <UiButton v-if="listVideos.length && !query.trim()" size="compact" variant="secondary" :disabled="submitting || !!lookupId" @click="downloadSelectedVideos(true)">
            {{ library.activeKind === 'history' && page?.has_more ? '下载已加载' : '全部下载' }}
          </UiButton>
          <UiButton size="compact" :disabled="!selectedVideos.size || submitting || !!lookupId" @click="downloadSelectedVideos()">
            {{ submitting ? '正在添加…' : selectedVideos.size ? '下载所选（' + selectedVideos.size + '）' : '下载所选' }}
          </UiButton>
        </div>
        <footer v-if="library.activeKind === 'history' && page?.has_more && !detailFolder" class="library-pagination">
          <span v-if="library.error" role="alert">{{ library.error }}</span>
          <UiButton variant="secondary" :disabled="library.loading" @click="library.loadMoreHistory()">
            {{ library.loading ? '正在加载…' : library.error ? '重试' : '加载更早记录' }}
          </UiButton>
        </footer>
        <footer v-if="page && page.total != null && page.total > page.page_size" class="library-pagination">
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
    </section>
  </section>
</template>

<style scoped src="./LibraryPage.css"></style>
