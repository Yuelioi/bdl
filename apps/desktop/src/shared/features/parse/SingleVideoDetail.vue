<script setup lang="ts">
import { computed, defineAsyncComponent, ref } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import { useQueueStore } from '../../stores/queue';
import { useSettingsStore } from '../../stores/settings';
import { bilibiliVideoUrl } from '../../utils/bilibiliLinks';
import { workflowOutputs } from '../../utils/downloadWorkflow';
import { completedTaskForMedia, sourceMediaByPart, type VideoRequest } from '../../utils/sourceMedia';
import UiButton from '../../ui/Button.vue';
import VideoCollectionButton from './VideoCollectionButton.vue';
import DetailArtwork from './DetailArtwork.vue';
import DetailSourceHeading, { type DetailHeading } from './DetailSourceHeading.vue';

const MediaStreamsDialog = defineAsyncComponent(() => import('./MediaStreamsDialog.vue'));
const showStreams = ref(false);
const props = defineProps<{ source: NormalizedSourceTree; heading?: DetailHeading; url?: string; disabled?: boolean; mobile?: boolean }>();
const emit = defineEmits<{ open: [request: VideoRequest] }>();
const queue = useQueueStore();
const settings = useSettingsStore();
const media = computed(() => sourceMediaByPart(props.source).values().next().value);
const localFile = computed(() => media.value && completedTaskForMedia(media.value, queue.tasks));
const preset = computed(() =>
  settings.saved.download_presets.find((p) => p.id === settings.saved.selected_download_preset),
);
const url = computed(() => media.value && (bilibiliVideoUrl(media.value.item) || media.value.url || props.url));
const countFormat = new Intl.NumberFormat('zh-CN', { notation: 'compact', maximumFractionDigits: 1 });
const metrics = computed(() => {
  const stats = media.value?.item.statistics;
  return [
    { label: '播放量', icon: 'i-tabler-player-play', value: stats?.view },
    { label: '弹幕', icon: 'i-tabler-message-2', value: stats?.danmaku },
    { label: '收藏', icon: 'i-tabler-star', value: stats?.favorite },
  ].flatMap(({ label, icon, value }) =>
    typeof value === 'number' && value >= 0
      ? [{ label, icon, count: countFormat.format(value), exact: value.toLocaleString('zh-CN') }]
      : [],
  );
});
const description = computed(() => {
  const text = media.value?.item.nfo_metadata?.description?.trim();
  return text === '-' || text === props.source.source.title.trim() ? undefined : text;
});
</script>

<template>
  <article v-if="media" class="video-detail" :class="{ mobile }">
    <section class="video-info workspace-surface" :class="{ 'detail-card': !mobile }" aria-label="视频信息">
      <DetailArtwork class="detail-cover" :src="heading?.cover" type="单集" sleeve="corner" />
      <div class="video-copy">
        <DetailSourceHeading v-if="heading" :heading="heading" :compact="mobile">
          <span v-if="media.published" class="publish-date">
            <UIcon name="i-tabler-calendar" aria-hidden="true" />发布于 <time :datetime="media.published">{{ media.published }}</time>
          </span>
        </DetailSourceHeading>
        <h3 v-else class="detail-panel-heading"><UIcon name="i-tabler-chart-bar" aria-hidden="true" />视频信息</h3>
        <div class="info-body">
          <dl v-if="metrics.length" class="metrics">
            <div v-for="metric in metrics" :key="metric.label" :title="metric.label + ' ' + metric.exact">
              <dt><UIcon :name="metric.icon" aria-hidden="true" />{{ metric.label }}</dt>
              <dd>{{ metric.count }}</dd>
            </div>
          </dl>
          <div v-if="(!heading && media.published) || description" class="info-notes">
            <p v-if="!heading && media.published" class="publish-date">发布于 <time :datetime="media.published">{{ media.published }}</time></p>
            <p v-if="description" class="description" :key="media.item.id">{{ description }}</p>
          </div>
          <div class="links">
            <UiButton variant="ghost" size="compact" :disabled="disabled" @click="showStreams = true">
              <UIcon name="i-tabler-list-details" class="size-4" aria-hidden="true" />媒体流详情
            </UiButton>
            <UiButton
              v-if="localFile"
              variant="secondary"
              size="compact"
              @click="queue.openFile(localFile.id, media.part.cid ?? undefined)"
              >播放本地文件</UiButton
            >
          </div>
          <div v-if="mobile && preset" class="output">
            <UIcon name="i-tabler-movie" />
            <div>
              <strong>{{ workflowOutputs(preset.workflow).join('、') }}</strong
              ><small
                >{{ preset.name }} · {{ settings.saved.document_tree_output?.display_name || '尚未选择保存位置' }}</small
              >
            </div>
          </div>
        </div>
      </div>
    </section>
    <MediaStreamsDialog v-if="showStreams" v-model="showStreams" :source="source" :media="media" />
    <VideoCollectionButton
      card
      :mobile="mobile"
      :source="source"
      :url="url ?? undefined"
      :disabled="disabled"
      @open="emit('open', $event)"
    />
  </article>
</template>
<style scoped>
.video-detail {
  display: grid;
  align-content: start;
  grid-auto-rows: max-content;
  gap: var(--space-16);
  min-width: 0;
  overflow: auto;
}

.video-detail:not(.mobile) {
  overflow: visible;
}

.video-info {
  overflow: hidden;
}

.video-copy {
  min-width: 0;
}

.workspace-surface .video-copy :deep(.detail-source-copy) {
  padding: 0;
}

.mobile .video-info {
  display: grid;
  grid-template-columns: clamp(6rem, 30vw, 10rem) minmax(0, 1fr);
  gap: var(--space-12);
  align-items: center;
  padding: var(--space-12);
}

.mobile .detail-cover {
  width: 100%;
  aspect-ratio: 4 / 3;
  border-radius: var(--radius-12);
  align-self: start;
}

.mobile .video-copy {
  display: contents;
}

.publish-date,
.metrics dt,
.output small,
.no-info {
  color: var(--color-muted);
  font-size: var(--font-12);
}

.info-body {
  display: grid;
  gap: var(--space-16);
  padding: var(--space-16) 0 0;
}

.mobile .info-body {
  grid-column: 1 / -1;
  padding: 0;
  gap: var(--space-12);
}

.workspace-surface .publish-date {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-13);
}

.info-body:empty {
  display: none;
}

.metrics {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-12) 0;
  background: var(--workspace-highlight);
  border-radius: var(--radius-12);
  padding-block: var(--space-12);
}

.metrics > div {
  flex: 1;
  padding-inline: var(--space-12);
  border-inline-start: 1px solid var(--detail-rule);
}

.metrics > div:first-child {
  border: 0;
}

.video-detail:not(.mobile) .metrics > div {
  padding-inline: var(--space-16);
}

.metrics dt .iconify {
  color: var(--color-accent-strong);
}

.metrics dt,
.output {
  display: flex;
  align-items: center;
  gap: var(--space-6);
}

.workspace-surface .metrics dt {
  font-size: var(--font-13);
}

.metrics dd {
  margin-top: var(--space-4);
  font-size: clamp(var(--font-18), 2.1vw, 1.75rem);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--color-text-strong);
}

.links {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
}

.info-notes {
  display: grid;
  gap: var(--space-8);
}

.mobile .metrics + .info-notes {
  padding-top: var(--space-12);
  border-top: 1px solid var(--detail-edge);
}

.publish-date time {
  font-variant-numeric: tabular-nums;
}

.mobile .publish-date time {
  margin-inline-start: var(--space-4);
  color: var(--color-text);
}

.description {
  white-space: pre-line;
  overflow-wrap: anywhere;
  line-height: 1.65;
  font-size: var(--font-13);
}

:where(.video-detail:not(.mobile)) .description {
  max-block-size: 6lh;
  overflow-y: auto;
  padding-inline-end: var(--space-8);
}

.workspace-surface .description {
  font-size: var(--font-14);
}

.description:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: 2px;
}

.output {
  font-size: var(--font-12);
  gap: var(--space-8);
}

.output strong,
.output small {
  display: block;
}
</style>
