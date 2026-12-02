<script setup lang="ts">
import CompactMediaRow from '../../../shared/ui/CompactMediaRow.vue';
import type { VideoRequest } from '../../../shared/utils/sourceMedia';
import { useQueueStore } from '../../../shared/stores/queue';
import { completedTaskForMedia, sourceMediaByPart } from '../../../shared/utils/sourceMedia';
import MobileListCard from '../MobileListCard.vue';
import MobileSheet from '../MobileSheet.vue';
import UiButton from '../../../shared/ui/Button.vue';
import ExternalLinkButton from '../../../shared/ui/ExternalLinkButton.vue';
import { bilibiliVideoUrl } from '../../../shared/utils/bilibiliLinks';
import { displayPartDuration } from '../../../shared/utils/duration';
import { computed, ref } from 'vue';
import type { NormalizedSourceTree } from '../../../shared/api/dto';

import type { ParseResultRow } from '../../../shared/features/parse/parseResultTree';
import { selectsWholePosts } from '../../../shared/features/parse/parseResultTree';

const props = defineProps<{
  rows: ParseResultRow[];
  source: NormalizedSourceTree;
  selectedIds: string[];
  disabled?: boolean;
  managing?: boolean;
  separateSelection?: boolean;
  downloadDisabled?: boolean;
  canParseVideo?: boolean;
}>();
const emit = defineEmits<{ toggle: [id: string]; parseVideo: [request: VideoRequest]; download: [ids: string[]] }>();
const queue = useQueueStore();
const menuEntry = ref<Entry | null>(null);
const menuOpen = ref(false);

const selected = computed(() => new Set(props.selectedIds));
const entries = computed(() => {
  const wholePosts = selectsWholePosts(props.source.source.kind);
  const media = sourceMediaByPart(props.source);
  const metadata = new Map(
    props.source.groups.flatMap((group) =>
      group.items.flatMap((item) =>
        item.parts.map(
          (part, index) =>
            [
              part.id,
              {
                url: bilibiliVideoUrl(item),
                cover: item.cover_url,
                episode: props.source.source.kind === 'collection' ? item.collection?.episode : undefined,

                published: wholePosts ? item.publish_date : null,
                avatar: item.owner_avatar_url,
                duration: wholePosts
                  ? item.duration_seconds
                  : displayPartDuration(part.duration_seconds, item.duration_seconds, item.parts.length),
                index: !wholePosts && item.parts.length > 1 ? `P${index + 1}` : '',
              },
            ] as const,
        ),
      ),
    ),
  );
  return props.rows.map((row) => {
    const info = media.get(row.partIds[0] ?? '');
    const completed = info && completedTaskForMedia(info, queue.tasks);
    return {
      canEnter: wholePosts && !!info?.url,
      completed,
      ...row,
      ...metadata.get(row.partIds[0] ?? ''),
      selected: row.partIds.length > 0 && row.partIds.every((id) => selected.value.has(id)),
    };
  });
});
type Entry = (typeof entries.value)[number];
function showEntry(entry: Entry) {
  menuEntry.value = entry;
  menuOpen.value = true;
}
const localPlayback = computed(() => {
  const entry = menuEntry.value;
  if (!menuOpen.value || !entry?.completed) return;
  const media = sourceMediaByPart(props.source).get(entry.partIds[0] ?? '');
  if (!media) return;
  const task = entry.completed;
  return { taskId: task.id, cid: media.wholePost ? undefined : (media.part.cid ?? undefined) };
});
async function playLocalFile() {
  if (!localPlayback.value) return;
  const { taskId, cid } = localPlayback.value;
  menuOpen.value = false;
  await queue.openFile(taskId, cid);
}
</script>

<template>
  <MobileListCard class="mobile-results" role="list" aria-label="解析结果">
    <CompactMediaRow
      v-for="entry in entries"
      :key="entry.id"
      class="mobile-result"
      trigger-class="mobile-result-content"
      role="listitem"
      :title="entry.title"
      :cover="entry.cover"
      :duration="entry.duration"
      :owner="separateSelection || entry.index || entry.episode ? null : entry.meta"
      :episode="entry.episode"
      :avatar="entry.avatar"
      :note="separateSelection ? null : entry.published"
      :index="entry.index"
      :downloaded="!!entry.completed"
      :selectable="managing"
      :separate-selection="separateSelection"
      :selected="entry.selected"
      :disabled="disabled"
      :opens="!!(canParseVideo && entry.canEnter && entry.url)"
      :download-disabled="downloadDisabled"
      :download-label="'下载 ' + entry.title"
      @toggle="emit('toggle', entry.id)"
      @activate="
        canParseVideo && entry.canEnter && entry.url
          ? emit('parseVideo', { url: entry.url, action: 'video' })
          : showEntry(entry)
      "
      @download="emit('download', entry.partIds)"
    />
    <slot />
  </MobileListCard>
  <MobileSheet v-model="menuOpen" title="视频操作" :description="menuEntry?.title">
    <template v-if="menuEntry">
      <UiButton v-if="localPlayback" variant="secondary" @click="playLocalFile"> 播放本地文件 </UiButton>
      <UiButton
        :disabled="disabled || downloadDisabled"
        variant="secondary"
        @click="
          emit('download', menuEntry.partIds);
          menuOpen = false;
        "
        >下载视频</UiButton
      ><ExternalLinkButton v-if="menuEntry.url" :href="menuEntry.url" label="在 Bilibili 打开视频"
        >在 Bilibili 打开视频</ExternalLinkButton
      ></template
    >
  </MobileSheet>
</template>

<style scoped>
.mobile-results {
  flex: var(--result-list-flex, 1);
  overflow: var(--result-list-overflow, hidden auto);
  padding: 0;
  border-radius: 0;
  box-shadow: none;
}
</style>
