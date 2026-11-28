<script setup lang="ts">
import AuthorLabel from '../../shared/ui/AuthorLabel.vue';
import { computed, ref } from 'vue';
import ErrorDetails from '../../shared/ui/ErrorDetails.vue';
import { coverUrl } from '../../shared/utils/coverUrl';
import UiButton from '../../shared/ui/Button.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import MobileListCard from '../components/MobileListCard.vue';
import MobileListActions from '../components/MobileListActions.vue';
import MobileListHeader from '../components/MobileListHeader.vue';
import MobileListSearch from '../components/MobileListSearch.vue';
import UiPagination from '../components/MobilePagination.vue';
import UiTabs from '../components/MobileTabs.vue';
import LibraryFolderDetail from '../components/library/LibraryFolderDetail.vue';
import { useLibraryPage } from '../../shared/features/library/useLibraryPage';
import { useMobileBack } from '../app/useMobileBack';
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
  viewedAtFormat,
  load,
  openFolder,
  openLibraryVideo,
  closeFolder,
  ensureFirstPage,
  stopInitial,
  stoppingInitial,
  initialOperationSource,
} = useLibraryPage();
const searching = ref(false);
const searchOpen = computed({
  get: () => searching.value,
  set: (open: boolean) => {
    searching.value = open;
    if (!open) query.value = '';
  },
});
useMobileBack('library', () => {
  if (detailFolder.value) {
    closeFolder();
    return true;
  }
  if (!searchOpen.value) return false;
  searchOpen.value = false;
  return true;
});
</script>
<template>
  <section class="mobile-page" aria-label="账号内容库">
    <section class="library-panel">
      <MobileListHeader v-if="!detailFolder" class="library-header">
        <h2>内容库</h2>
        <template #actions>
          <MobileListActions
            v-if="account.profile.logged_in"
            v-model:search-open="searchOpen"
            search-label="搜索当前分类"
          />
        </template>
      </MobileListHeader>
      <UiTabs v-if="!detailFolder && account.profile.logged_in" v-model="categoryFilter" class="library-tabs" :tabs="categoryTabs" />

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

        <MobileListSearch
          v-if="account.profile.logged_in"
          v-model="query"
          v-model:open="searchOpen"
          label="搜索当前分类"
          placeholder="搜索标题或创建者"
        />

        <UiEmptyState
          v-if="!account.profile.logged_in"
          title="登录后查看内容库"
          description="可浏览收藏、订阅、稍后再看和播放历史。"
          icon="i-tabler-lock"
        >
          <template #action><UiButton @click="ui.openLoginDialog()">登录 Bilibili</UiButton></template>
        </UiEmptyState>

        <div v-else-if="library.error && !(library.activeKind === 'history' && page?.items.length)" class="grid min-w-0 gap-3">
          <UiEmptyState
            title="暂时无法读取内容库"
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
            <div><i></i><i></i></div>
          </div>
        </div>

        <MobileListCard v-else-if="visibleItems.length" aria-label="内容集合"
          ><div class="library-grid">
            <UButton
              variant="ghost"
              color="neutral"
              :ui="{ label: 'contents' }"
              v-for="item in visibleItems"
              :key="item.media_id"
              class="library-card"
              :aria-label="`进入 ${item.title}`"
              @click="openFolder(item)"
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
                <div v-if="item.owner_name || item.kind !== 'watch_later'" class="library-card-meta" :class="{ 'history-meta': item.kind === 'history' }">
                  <AuthorLabel v-if="item.owner_name" :name="item.owner_name" :avatar="item.owner_avatar_url" />
                  <span v-if="item.viewed_at" class="library-count">{{ viewedAtFormat.format(item.viewed_at * 1000) }} 看过</span>
                  <span v-else-if="item.kind === 'created_favorite' || item.kind === 'collected_favorite'" class="library-count">{{ item.media_count }} 个视频</span>
                </div>
              </div>
              <UIcon name="i-tabler-chevron-right" class="library-entry-chevron" aria-hidden="true" />
            </UButton></div
        ></MobileListCard>

        <UiEmptyState
          v-else-if="page"
          :title="query ? '未找到匹配内容' : '当前分类暂无内容'"
          :description="query ? '换个关键词试试。' : '在 Bilibili 添加内容后，重新进入内容库即可查看。'"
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
        <footer v-if="account.profile.logged_in && page && page.total != null && page.total > page.page_size" class="library-pagination">
          <UiPagination
            :page="page.page"
            :total="page.total"
            :items-per-page="page.page_size"
            :disabled="library.loading || detailLoading"
            :label="`${activeCategory.label}分页`"
            @update:page="load(library.activeKind, $event)"
          />
        </footer>
      </section>
    </section>
  </section>
</template>

<style scoped src="./LibraryPage.css"></style>
