<script setup lang="ts">
import SingleVideoDetail from '../../../shared/features/parse/SingleVideoDetail.vue';
import { isSingleVideo } from '../../../shared/utils/sourceMedia';
import VideoCollectionButton from '../../../shared/features/parse/VideoCollectionButton.vue';
import { computed } from 'vue';
import CollectionSections from '../../../shared/ui/CollectionSections.vue';
import { hasMultipleCollectionSections } from '../../../shared/features/parse/collectionSections';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';
import SourceMediaList from '../../../shared/ui/SourceMediaList.vue';

import SourceLoadStatus from './SourceLoadStatus.vue';
import ParseSourceSummary from '../../../shared/features/parse/ParseSourceSummary.vue';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';
import { useParseResultWorkspace } from '../../../shared/features/parse/useParseResultWorkspace';
import type { VideoRequest } from '../../../shared/utils/sourceMedia';
const emit = defineEmits<{ parseVideo: [request: VideoRequest] }>();
const {
  activeSource,
  selectedIds,
  tableRows,
  sourceRequestLoading,
  pacedParsing,
  pacedStopping,
  activeLoading,
  activeError,
  activeErrorDetail,
  hasMore,
  toggleAllResults,
  parseAll,
  stopParsing,
  toggleNode,
} = useParseResultWorkspace();
const showLoadToolbar = computed(() => hasMore.value || activeLoading.value);
</script>
<template>
  <section v-if="activeSource" class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
    <header v-if="!isSingleVideo(activeSource) && !hasMultipleCollectionSections(activeSource)" class="source-result-header flex min-w-0 flex-wrap items-center justify-between gap-3 border-b border-(--color-border) pb-4">
      <div class="source-result-summary">
        <ParseSourceSummary :source="activeSource" :hide-count="showLoadToolbar">
          <template #collection>
            <VideoCollectionButton :source="activeSource" @open="emit('parseVideo', $event)" />
          </template>
        </ParseSourceSummary>
      </div>
      <div v-if="showLoadToolbar" class="source-function-toolbar" role="group" aria-label="解析进度与操作">
        <SourceLoadStatus
          :loaded="activeSource.source.loaded_count"
          :total="activeSource.source.total_count"
          :has-more="hasMore"
        />
        <SourceParseControls
          :source-id="activeSource.source.id"
          :has-more="hasMore"
          :loading="sourceRequestLoading"
          :parsing-all="pacedParsing"
          :stopping="pacedStopping"
          @parse-all="parseAll"
          @stop="stopParsing"
        />
      </div>
    </header>

    <CollectionSections v-if="hasMultipleCollectionSections(activeSource)" :source="activeSource" can-open-video @open-video="emit('parseVideo', $event)" :disabled="activeLoading" />
    <SingleVideoDetail v-else-if="activeSource && isSingleVideo(activeSource)" :source="activeSource" :disabled="activeLoading" @open="emit('parseVideo', $event)" />
    <SourceMediaList
      v-else-if="tableRows.length"
      :compact="activeSource.source.kind === 'video'"
      class="min-h-0 flex-1"
      can-open-video
      @open-video="emit('parseVideo', $event)"
      :rows="tableRows"
      :source="activeSource"
      :selected-ids="selectedIds"
      :disabled="activeLoading"
      @toggle="toggleNode"
      @toggle-all="toggleAllResults"
      hide-selection-count
    />
    <UiEmptyState
      v-else
      title="没有可选择内容"
      description="当前来源没有可下载的视频或分集。"
      icon="i-tabler-folder-open"
      layout="stacked"
      compact
      embedded
    />
    <UiInlineNotice v-if="activeError" tone="danger" :detail="activeErrorDetail ?? undefined">{{
      activeError
    }}</UiInlineNotice>
  </section>

  <UiEmptyState
    v-else
    title="从一个来源开始"
    description="输入视频、合集、收藏夹、UP 主空间、番剧或课程链接。"
    icon="i-tabler-link"
    layout="stacked"
  >
    <template #detail>解析结果只保留在当前会话；确认选择后才会创建下载任务。</template>
  </UiEmptyState>
</template>

<style scoped>
.source-result-summary {
  min-width: 0;
  flex: 1 1 15rem;
}

.source-function-toolbar {
  min-width: 0;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
}

@media (width <= 700px) {
  .source-result-header {
    gap: var(--space-8);
    padding-bottom: var(--space-10);
  }
}
</style>
