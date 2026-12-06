<script setup lang="ts">
import type { VideoRequest } from '../utils/sourceMedia';
import { computed, ref, watch } from 'vue';
import { usePhoneLayout } from './phoneLayout';
import MediaCardGrid from './MediaCardGrid.vue';
import type { NormalizedSourceTree } from '../api/dto';
import MediaListRow from './MediaListRow.vue';
import MediaListHeading from './MediaListHeading.vue';
import UiCheckbox from './Checkbox.vue';
import { useQueueStore } from '../stores/queue';
import { useUiStore, type MediaListScope } from '../stores/ui';
import { formatBytes } from '../stores/transferView';
import { openExternalUrl } from '../api/tauri';
import { contentType, sourceMediaByPart, completedTaskForMedia } from '../utils/sourceMedia';
import type { ParseResultRow } from '../features/parse/parseResultTree';


const props = defineProps<{
  rows: (ParseResultRow & { number?: number })[];
  viewKey?: string;
  source: NormalizedSourceTree;
  selectedIds: string[];
  selectedRowIds?: string[];
  disabled?: boolean;
  fallbackOwner?: string | null;
  selectionLabel?: string;
  label?: string;
  compact?: boolean;
  canOpenVideo?: boolean;
  viewScope?: MediaListScope;
}>();
const emit = defineEmits<{ toggle: [id: string, shift: boolean]; toggleAll: []; openVideo: [request: VideoRequest] }>();
const phone = usePhoneLayout();
const queue = useQueueStore();
const ui = useUiStore();
const list = computed(() => ui.mediaListViews[props.viewScope ?? 'parse'] === 'list');
const selected = computed(() => new Set(props.selectedIds));
const selectedRows = computed(() => new Set(props.selectedRowIds));
const selection = computed<boolean | 'indeterminate'>(() => {
  const count = props.rows.filter(row => selectedRows.value.has(row.id)).length;
  return count === 0 ? false : count === props.rows.length ? true : 'indeterminate';
});
const media = computed(() => sourceMediaByPart(props.source, props.fallbackOwner));
const listWindow = ref({ start: 0, end: 0 });
function setRange(start: number, end: number) {
  listWindow.value = { start, end };
}
const entries = computed(() =>
  props.rows.slice(listWindow.value.start, listWindow.value.end).map((row, offset) => {
    const details = media.value.get(row.partIds[0] ?? '');
    const completed = details ? completedTaskForMedia(details, queue.tasks) : undefined;
    const progress = completed ? queue.taskTransferProgress(completed.id) : null;
    return {
      ...row,
      index: listWindow.value.start + offset,
      partIndex: row.number == null ? undefined : (props.source.source.kind === 'video' ? 'P' : '') + row.number,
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
    await queue.openFile(
      entry.completed.id,
      entry.details?.wholePost ? undefined : (entry.details?.part.cid ?? undefined),
    );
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
  <section class="source-media-list" :aria-label="label || '解析结果'">
    <MediaListHeading :view-scope="viewScope ?? 'parse'">
      <slot name="tools">
        <UiCheckbox
          v-if="selectedRowIds"
          select-all
          :model-value="selection"
          :label="selectionLabel || '全选全部'"
          :disabled="disabled || !rows.length"
          @update:model-value="emit('toggleAll')"
        />
      </slot>
    </MediaListHeading>
    <MediaCardGrid
      :key="viewKey ?? source.source.id"
      class="source-list-body"
      :compact="phone"
      :extra-line="!list"
      :list="list"
      :label="label || '解析结果'"
      :count="rows.length"
      @range="setRange"
    >
      <MediaListRow
        v-for="entry in entries"
        :key="entry.id"
        class="source-media-row"
        :aria-posinset="entry.index + 1"
        :aria-setsize="rows.length"
        :title="entry.title"
        :list="list"
        :index="entry.partIndex"
        :cover="entry.details?.cover"
        :downloaded="Boolean(entry.completed)"
        :secondary="entry.details?.secondary || entry.meta"
        :owner-avatar="entry.details?.item.owner_avatar_url"
        :published="entry.details?.published"
        :illustration="contentType(source)"
        :play-count="entry.details?.item.statistics?.view"
        :duration="entry.details?.duration"
        :size-label="compact ? null : entry.size"
        :selected="entry.selected"
        :disabled="disabled"
        :enter="!!(canOpenVideo && entry.details?.wholePost && entry.details.url)"
        @open="entry.details?.url && emit('openVideo', { url: entry.details.url, action: 'video' })"
        :playable="!entry.details?.wholePost && Boolean(entry.completed || entry.details?.url)"
        :playback-label="entry.completed ? `播放本地文件 ${entry.title}` : `播放 ${entry.title}`"
        @toggle="!disabled && emit('toggle', entry.id, $event)"
        @play="play(entry)"
      >
        <template v-if="$slots.actions" #actions><slot name="actions" :row="entry" /></template>
      </MediaListRow>
    </MediaCardGrid>
  </section>
</template>

<style scoped>
.source-media-list {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
</style>
