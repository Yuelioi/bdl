<script setup lang="ts">
import SourceDetailLayout from '../../../shared/features/parse/SourceDetailLayout.vue';
import SingleVideoDetail from '../../../shared/features/parse/SingleVideoDetail.vue';
import { contentType, isSingleVideo } from '../../../shared/utils/sourceMedia';
import VideoCollectionButton from '../../../shared/features/parse/VideoCollectionButton.vue';
import { computed } from 'vue';
import CollectionSections from '../../../shared/ui/CollectionSections.vue';
import { hasMultipleCollectionSections } from '../../../shared/features/parse/collectionSections';
import UiEmptyState from '../../../shared/ui/EmptyState.vue';
import UiInlineNotice from '../../../shared/ui/InlineNotice.vue';
import SourceMediaList from '../../../shared/ui/SourceMediaList.vue';

import DetailToolbar from '../../../shared/features/parse/DetailToolbar.vue';
import SourceLoadStatus from './SourceLoadStatus.vue';
import ParseSourceSummary from '../../../shared/features/parse/ParseSourceSummary.vue';
import SourceParseControls from '../../../shared/features/parse/SourceParseControls.vue';
import { useParseResultWorkspace } from '../../../shared/features/parse/useParseResultWorkspace';
import type { VideoRequest } from '../../../shared/utils/sourceMedia';
defineProps<{ backLabel: string }>();
const emit = defineEmits<{ parseVideo: [request: VideoRequest]; back: [] }>();
const {
  parse,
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
const showLoadToolbar = computed(() => !isSingleVideo(activeSource.value) &&
  !hasMultipleCollectionSections(activeSource.value) && (hasMore.value || activeLoading.value));
</script>
<template>
  <section v-if="activeSource" class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
    <SourceDetailLayout :source="activeSource">
      <DetailToolbar :back-label="backLabel" status-label="解析进度与操作" clearable :busy="activeLoading" @back="emit('back')" @clear="parse.clearWorkspace()">
        <template v-if="showLoadToolbar" #default>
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
        </template>
      </DetailToolbar>
      <ParseSourceSummary v-if="!contentType(activeSource)" :source="activeSource" :hide-count="showLoadToolbar" />

      <VideoCollectionButton v-if="activeSource.source.kind === 'video' && !isSingleVideo(activeSource)" :source="activeSource" @open="emit('parseVideo', $event)" />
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
    </SourceDetailLayout>
  </section>

  <template v-else>
    <DetailToolbar :back-label="backLabel" @back="emit('back')" />
    <UiEmptyState
      title="从一个来源开始"
      description="输入视频、合集、收藏夹、UP 主空间、番剧或课程链接。"
      icon="i-tabler-link"
      layout="stacked"
    >
      <template #detail>解析结果只保留在当前会话；确认选择后才会创建下载任务。</template>
    </UiEmptyState>
  </template>
</template>
