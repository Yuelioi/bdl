<script setup lang="ts">
import { computed } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import { useQueueStore } from '../../stores/queue';
import { useSettingsStore } from '../../stores/settings';
import { bilibiliVideoUrl } from '../../utils/bilibiliLinks';
import { workflowOutputs } from '../../utils/downloadWorkflow';
import { completedTaskForMedia, sourceMediaByPart, type VideoRequest } from '../../utils/sourceMedia';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import UiButton from '../../ui/Button.vue';
import ContentTypeBadge from '../../ui/ContentTypeBadge.vue';
import { openExternalUrl } from '../../api/tauri';
import { useUiStore } from '../../stores/ui';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import VideoCollectionButton from './VideoCollectionButton.vue';

const props = defineProps<{ source: NormalizedSourceTree; url?: string; disabled?: boolean; mobile?: boolean }>();
const emit = defineEmits<{ open: [request: VideoRequest] }>();
const queue = useQueueStore();
const settings = useSettingsStore();
const media = computed(() => sourceMediaByPart(props.source).values().next().value);
const localFile = computed(() => media.value && completedTaskForMedia(media.value, queue.tasks));
const preset = computed(() => settings.saved.download_presets.find(p => p.id === settings.saved.selected_download_preset));
const ui = useUiStore();
const url = computed(() => media.value && (bilibiliVideoUrl(media.value.item) || media.value.url || props.url));
async function openVideoLink() {
  if (!url.value) return;
  try {
    await openExternalUrl(url.value);
  } catch (error) {
    ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
  }
}
const countFormat = new Intl.NumberFormat('zh-CN', { notation: 'compact', maximumFractionDigits: 1 });
const metrics = computed(() => {
  const stats = media.value?.item.statistics;
  return [
    { label: '播放', icon: 'i-tabler-player-play', value: stats?.view },
    { label: '弹幕', icon: 'i-tabler-message-2', value: stats?.danmaku },
    { label: '收藏', icon: 'i-tabler-star', value: stats?.favorite },
  ].flatMap(({ label, icon, value }) => typeof value === 'number' && value >= 0
    ? [{ label, icon, count: countFormat.format(value), exact: value.toLocaleString('zh-CN') }]
    : []);
});
const description = computed(() => {
  const text = media.value?.item.nfo_metadata?.description?.trim();
  return text === props.source.source.title.trim() ? undefined : text;
});
</script>

<template>
  <article v-if="media" class="video-detail" :class="{ mobile }">
    <div class="overview">
      <MediaArtwork class="art" :src="media.cover || source.source.cover_url" :duration="media.duration" />
      <div class="copy">
        <h2>
          <a v-if="url" :href="url" title="在 B 站打开" @click.prevent="openVideoLink">{{ source.source.title }}</a>
          <template v-else>{{ source.source.title }}</template>
        </h2>
        <div class="byline">
          <ContentTypeBadge type="单集" />
          <AuthorLabel v-if="media.item.owner_name" :name="media.item.owner_name" :avatar="media.item.owner_avatar_url" />
          <time v-if="media.published">{{ media.published }}</time>
        </div>
        <dl v-if="metrics.length" class="metrics">
          <div v-for="metric in metrics" :key="metric.label" :title="metric.label + ' ' + metric.exact">
            <dt><UIcon :name="metric.icon" aria-hidden="true" />{{ metric.label }}</dt>
            <dd>{{ metric.count }}</dd>
          </div>
        </dl>
        <div v-if="localFile" class="links">
          <UiButton variant="secondary" size="compact" @click="queue.openFile(localFile.id, media.part.cid ?? undefined)">播放本地文件</UiButton>
        </div>
        <div v-if="mobile && preset" class="output">
          <UIcon name="i-tabler-movie" />
          <div><strong>{{ workflowOutputs(preset.workflow).join('、') }}</strong><small>{{ preset.name }} · {{ settings.saved.document_tree_output?.display_name || '尚未选择保存位置' }}</small></div>
        </div>
      </div>
    </div>
    <VideoCollectionButton card :source="source" :url="url ?? undefined" :disabled="disabled" @open="emit('open', $event)" />
    <div v-if="description" class="description">
      <h3>简介</h3>
      <p>{{ description }}</p>
    </div>
  </article>
</template>

<style scoped>
.video-detail {
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: var(--space-16);
  padding: var(--space-4);
}

.overview {
  display: grid;
  flex-shrink: 0;
  grid-template-columns: minmax(0, min(36%, 19rem)) minmax(0, 1fr);
  align-items: center;
  max-width: 56rem;
  gap: clamp(1rem, 2.4vw, 1.75rem);
}

.art {
  width: 100%;
  aspect-ratio: 16/9;
  border-radius: var(--radius-8);
}

.metrics {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-16);
}

.metrics dt, .description h3 {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-12);
  color: var(--color-muted);
}

.metrics > div {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  color: var(--color-muted);
  font-size: var(--font-12);
}

.metrics dd {
  color: var(--color-text-strong);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.description {
  max-width: 56rem;
}

.description p {
  margin-top: var(--space-4);
  white-space: pre-line;
  overflow-wrap: anywhere;
  font-size: var(--font-13);
  line-height: 1.6;
}

.copy {
  min-width: 0;
  display: grid;
  align-content: start;
  gap: var(--space-8);
}

.copy h2 {
  font-size: var(--font-18);
  line-height: 1.45;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.copy h2 a {
  text-decoration: underline;
  text-decoration-color: var(--color-border-strong);
  text-decoration-thickness: 1px;
  text-underline-offset: .2em;
}

.copy h2 a:hover, .copy h2 a:focus-visible {
  color: var(--color-accent-strong);
  text-decoration-color: currentcolor;
}

.byline, .links, .output {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.byline, .links {
  flex-wrap: wrap;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.mobile {
  flex: 1;
  border: 0;
  padding: 0;
}

.mobile .overview {
  grid-template-columns: minmax(0, 1fr);
}

.mobile .art {
  width: 100%;
  max-height: min(23dvh, 13rem);
}

.mobile .art :deep(img) {
  object-fit: contain;
}

.mobile .copy {
  width: 100%;
}

.output {
  background: var(--color-inset);
  padding: var(--space-12);
  border-radius: var(--radius-8);
  font-size: var(--font-13);
}

.output small {
  display: block;
  color: var(--color-muted);
  overflow-wrap: anywhere;
}
</style>
