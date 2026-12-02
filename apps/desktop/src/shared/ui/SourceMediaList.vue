<script setup lang="ts">
import type { VideoRequest } from '../utils/sourceMedia';
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { calculateVirtualWindow } from '../utils/virtualWindow';
import type { NormalizedSourceTree } from '../api/dto';
import MediaListRow from './MediaListRow.vue';
import UiCheckbox from './Checkbox.vue';
import { useQueueStore } from '../stores/queue';
import { useUiStore } from '../stores/ui';
import { formatBytes } from '../stores/transferView';
import { openExternalUrl } from '../api/tauri';
import { contentType, sourceMediaByPart, completedTaskForMedia } from '../utils/sourceMedia';
import type { ParseResultRow } from '../features/parse/parseResultTree';
import { selectsWholePosts } from '../features/parse/parseResultTree';

const props = defineProps<{
  rows: ParseResultRow[];
  source: NormalizedSourceTree;
  selectedIds: string[];
  selectedRowIds?: string[];
  disabled?: boolean;
  fallbackOwner?: string | null;
  selectionLabel?: string;
  label?: string;
  compact?: boolean;
  hideSelectionCount?: boolean;
  canOpenVideo?: boolean;
}>();
const emit = defineEmits<{ toggle: [id: string]; toggleAll: []; openVideo: [request: VideoRequest] }>();
const queue = useQueueStore();
const ui = useUiStore();
const selected = computed(() => new Set(props.selectedIds));
const selectedRows = computed(() => new Set(props.selectedRowIds));
const allIds = computed(() => props.rows.flatMap((row) => row.partIds));
const selection = computed<boolean | 'indeterminate'>(() => {
  if (props.selectedRowIds) {
    const count = props.rows.filter((row) => selectedRows.value.has(row.id)).length;
    return count === 0 ? false : count === props.rows.length ? true : 'indeterminate';
  }
  const count = allIds.value.filter((id) => selected.value.has(id)).length;
  return count === 0 ? false : count === allIds.value.length ? true : 'indeterminate';
});
const media = computed(() => sourceMediaByPart(props.source, props.fallbackOwner));
const catalog = computed(() => ['collection', 'series'].includes(props.source.source.kind) && !props.compact);

const rowStride = 70;
const scrollElement = ref<HTMLElement | null>(null);
const scrollOffset = ref(0);
const viewportSize = ref(600);
const listWindow = computed(() =>
  calculateVirtualWindow(props.rows.length, scrollOffset.value, viewportSize.value, rowStride),
);
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (!scrollElement.value || typeof ResizeObserver === 'undefined') return;
  observer = new ResizeObserver(() => {
    viewportSize.value = scrollElement.value?.clientHeight || 600;
  });
  observer.observe(scrollElement.value);
});
onBeforeUnmount(() => observer?.disconnect());
function updateViewport() {
  if (!scrollElement.value) return;
  scrollOffset.value = scrollElement.value.scrollTop;
  viewportSize.value = scrollElement.value.clientHeight;
}
watch(
  () => props.source.source.id,
  () => {

    scrollOffset.value = 0;
    if (scrollElement.value) scrollElement.value.scrollTop = 0;
  },
);
const partIndices = computed(
  () =>
    new Map(
      props.source.groups.flatMap((group) =>
        group.items.flatMap((item) => item.parts.map((part, index) => [part.id, `P${index + 1}`] as const)),
      ),
    ),
);
const entries = computed(() =>
  props.rows.slice(listWindow.value.start, listWindow.value.end).map((row, offset) => {
    const details = media.value.get(row.partIds[0] ?? '');
    const completed = details ? completedTaskForMedia(details, queue.tasks) : undefined;
    const progress = completed ? queue.taskTransferProgress(completed.id) : null;
    return {
      ...row,
      index: listWindow.value.start + offset,
      partIndex: props.compact && !selectsWholePosts(props.source.source.kind)
        ? partIndices.value.get(row.partIds[0] ?? '')
        : undefined,
      details,
      completed,
      selected: props.selectedRowIds
        ? selectedRows.value.has(row.id)
        : row.partIds.length > 0 && row.partIds.every((id) => selected.value.has(id)),
      size:
        completed && queue.outputSizesByTask[completed.id]?.bytes != null
          ? formatBytes(queue.outputSizesByTask[completed.id]!.bytes!)
          : progress && progress.downloadedBytes > 0
            ? formatBytes(progress.downloadedBytes)
            : null,
    };
  }),
);
watch(
  () => entries.value.map((entry) => entry.completed?.id ?? '').join('\n'),
  () => {
    void queue.loadOutputSizes(entries.value.flatMap((entry) => (entry.completed ? [entry.completed.id] : [])));
  },
  { immediate: true },
);
async function play(entry: (typeof entries.value)[number]) {
  if (entry.completed) {
    await queue.openFile(entry.completed.id, entry.details?.wholePost ? undefined : entry.details?.part.cid ?? undefined);
  } else if (entry.details?.url) {
    try {
      await openExternalUrl(entry.details.url);
    } catch (error) {
      ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
    }
  }
}
</script>

<template>
  <section class="source-media-list" :class="{ 'catalog-panel': catalog }" :style="{ '--media-row-stride': rowStride + 'px' }" :aria-label="label || '解析结果'">
    <div class="source-list-toolbar" :class="{ 'detail-list-heading': contentType(source) }">
      <h3 v-if="contentType(source)"><UIcon name="i-tabler-list-details" aria-hidden="true" />视频列表</h3>
      <UiCheckbox
        :model-value="selection"
        :label="selectionLabel || '全选已加载'"
        :disabled="disabled || !rows.length"
        @update:model-value="emit('toggleAll')"
      />
      <span v-if="!hideSelectionCount && selectedIds.length" class="selected-count">已选 {{ selectedIds.length }} 项</span>
    </div>
    <div v-if="catalog && rows.length" class="catalog-labels" aria-hidden="true">
      <span class="catalog-name">视频 / 作者</span>
      <span><UIcon name="i-tabler-calendar-event" aria-hidden="true" />发布日期</span>
      <span class="catalog-quantity"><UIcon name="i-tabler-clock" aria-hidden="true" />时长</span>
    </div>
    <div
      ref="scrollElement"
      class="source-list-body"
      role="list"
      :aria-label="label || '解析结果'"
      @scroll="updateViewport"
    >
      <div
        v-if="listWindow.virtualized"
        class="source-list-spacer"
        aria-hidden="true"
        :style="{ height: `${listWindow.offset}px` }"
      />
      <MediaListRow
        v-for="entry in entries"
        :key="entry.id"
        class="source-media-row"
        :class="{ 'is-virtual': listWindow.virtualized }"
        :aria-posinset="entry.index + 1"
        :aria-setsize="rows.length"
        :title="entry.title"
        :index="entry.partIndex"
        :cover="entry.details?.cover"
        :downloaded="Boolean(entry.completed)"
        :secondary="entry.details?.secondary || entry.meta"
        :owner-avatar="entry.details?.item.owner_avatar_url"
        :published="entry.details?.published"
        :catalog="catalog ? 'video' : undefined"
        :duration="entry.details?.duration"
        :size-label="compact ? null : entry.size"
        :selected="entry.selected"
        :disabled="disabled"
        :detail-url="canOpenVideo && entry.details?.wholePost ? entry.details.url : null"
        @parse="emit('openVideo', { url: $event, action: 'video' })"
        :playable="!entry.details?.wholePost && Boolean(entry.completed || entry.details?.url)"
        :playback-label="entry.completed ? `播放本地文件 ${entry.title}` : `播放 ${entry.title}`"
        @toggle="!disabled && emit('toggle', entry.id)"
        @play="play(entry)"
      >
        <template v-if="$slots.actions" #actions><slot name="actions" :row="entry" /></template>
      </MediaListRow>
      <div
        v-if="listWindow.virtualized"
        class="source-list-spacer"
        aria-hidden="true"
        :style="{ height: `${(rows.length - listWindow.end) * rowStride}px` }"
      />
    </div>
  </section>
</template>

<style scoped>
.source-media-list {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.source-list-toolbar {
  min-height: 2rem;
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 1rem;
  padding: 0.125rem var(--space-8) 0.375rem;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.selected-count {
  color: var(--color-accent-strong);
}

.source-list-body {
  min-height: 0;
  flex: 1;
  overflow: auto;
  display: flex;
  flex-direction: column;
  scrollbar-gutter: stable;
  padding-inline-end: var(--space-8);
}

.source-media-row {
  flex-shrink: 0;
  min-height: calc(var(--media-row-stride) - 4px);
  margin-block: 2px;
}

.source-media-row.is-virtual {
  height: calc(var(--media-row-stride) - 4px);
}

.source-list-spacer {
  flex-shrink: 0;
}
</style>
