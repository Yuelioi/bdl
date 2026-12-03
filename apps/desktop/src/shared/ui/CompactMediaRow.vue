<script setup lang="ts">
import { formatDuration } from '../utils/duration';
import AuthorLabel from './AuthorLabel.vue';
import UiCheckbox from './Checkbox.vue';
import MediaActionCard from './MediaActionCard.vue';
import MediaArtwork from './MediaArtwork.vue';
import type { CollectionEpisodeInfo, LibraryCategory } from '../api/dto';

const countFormat = new Intl.NumberFormat('zh-CN', { notation: 'compact', maximumFractionDigits: 1 });

defineProps<{
  title: string;
  illustration?: LibraryCategory;
  cover?: string | null;
  expired?: boolean;
  duration?: number | null;
  fallbackIcon?: string;
  owner?: string | null;
  avatar?: string | null;
  note?: string | null;
  episode?: CollectionEpisodeInfo | null;
  index?: string;
  downloaded?: boolean;
  opens?: boolean;
  selectable?: boolean;
  separateSelection?: boolean;
  selected?: boolean | 'indeterminate';
  disabled?: boolean;
  selectionDisabled?: boolean;
  downloadDisabled?: boolean;
  triggerClass?: string;
  downloadLabel?: string;
}>();
const emit = defineEmits<{ activate: []; toggle: []; download: [] }>();
</script>

<template>
  <MediaActionCard
    class="compact-media-row" :class="{ 'episode-row': !!episode, 'detail-row': separateSelection, 'detail-selected': separateSelection && selected }"
    :title="title"
    :action="selectable && !separateSelection ? (selected ? '取消选择' : '选择') : opens ? '进入' : '查看'"
    :disabled="disabled || (selectable && !separateSelection && selectionDisabled)"
    @activate="selectable && !separateSelection ? emit('toggle') : emit('activate')"
    v-slot="{ trigger }"
  >
    <UiCheckbox
      v-if="selectable"
      compact
      :label="'选择 ' + title"
      :model-value="selected ?? false"
      :disabled="disabled || selectionDisabled"
      @update:model-value="emit('toggle')"
    />
    <button
      v-bind="trigger"
      class="media-entry"
      :class="triggerClass"
      type="button"
      :disabled="disabled || (selectable && !separateSelection && selectionDisabled)"
      :aria-pressed="selectable && !separateSelection ? selected === true : undefined"
    >
      <MediaArtwork show-fallback-icon class="row-artwork" :src="cover" :sleeve="illustration ? 'corner' : undefined" :illustration="illustration" :duration="separateSelection || illustration ? null : duration" :fallback-icon="fallbackIcon" :expired="expired">
        <span v-if="downloaded" class="downloaded-mark">已下载</span>
      </MediaArtwork>
      <span class="row-copy">
        <strong :title="title"
          ><span v-if="index" class="row-index">{{ index }} </span>{{ title }}</strong
        >
        <span v-if="owner || note || episode || ((separateSelection || illustration) && duration)" class="row-meta">
          <small v-if="(separateSelection || illustration) && duration" class="counter"><UIcon name="i-tabler-clock" aria-hidden="true" />{{ formatDuration(duration) }}</small>
          <AuthorLabel v-if="owner" :name="owner" :avatar="avatar" />
          <small v-if="note" class="row-note">{{ note }}</small>
          <span v-if="episode?.play_count != null" class="counter" :aria-label="episode.play_count + ' 次播放'">
            <UIcon name="i-tabler-brand-youtube" aria-hidden="true" />{{ countFormat.format(episode.play_count) }}
          </span>
          <span v-if="episode?.danmaku_count != null" class="counter" :aria-label="episode.danmaku_count + ' 条弹幕'">
            <UIcon name="i-tabler-message-2" aria-hidden="true" />{{ countFormat.format(episode.danmaku_count) }}
          </span>
        </span>
      </span>
      <UIcon
        v-if="separateSelection || (opens && !selectable && !downloadLabel)"
        name="i-tabler-chevron-right"
        class="row-chevron"
        aria-hidden="true"
      />
    </button>
    <button
      v-if="downloadLabel && !selectable"
      class="row-download"
      type="button"
      :disabled="disabled || downloadDisabled"
      :aria-label="downloadLabel"
      @click="emit('download')"
    >
      <UIcon name="i-tabler-download" aria-hidden="true" />
    </button>
  </MediaActionCard>
</template>

<style scoped>
.compact-media-row {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
  gap: 0.375rem;
  background: var(--color-surface);
  padding: clamp(0.25rem, calc(2vh - 0.625rem), 0.5rem) 0.375rem;
}

.compact-media-row :deep(.ui-checkbox-box) {
  border-radius: 50%;
  width: 0.875rem;
  height: 0.875rem;
}

.compact-media-row > .ui-checkbox {
  flex: 0 0 1.5rem;
  align-self: stretch;
  justify-content: center;
  margin-inline-end: 0.125rem;
}

.compact-media-row :deep(.ui-checkbox [data-slot='container']) {
  align-items: center;
}

.media-entry {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  text-align: start;
  gap: 0.625rem;
  color: var(--color-text);
}

.row-artwork {
  /* A short portrait window needs room for the list controls as well as the covers. */
  width: clamp(4rem, min(13.25vh, 30.6vw), 7.25rem);
  aspect-ratio: 16 / 9;
}

.row-artwork :deep(.artwork-duration) {
  font:
    500 0.6rem/1.25 system-ui,
    sans-serif;
  font-variant-numeric: tabular-nums;
}

.row-copy {
  min-width: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
}

.row-copy strong {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--media-list-title-size, var(--font-14));
  line-height: 1.35;
  font-weight: 400;
}

.row-meta {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 0.35rem;
  color: var(--media-list-secondary, var(--color-muted));
  line-height: 1.25;
  font-size: var(--media-list-meta-size, var(--font-11));
}

.row-meta :deep(.author-label) {
  font-size: inherit;
  max-width: 100%;
}

.row-meta :deep(.author-label > :first-child) {
  width: 1.15em;
  height: 1.15em;
}

.row-meta small {
  flex: none;
}

.row-meta small,
.row-index {
  font-size: inherit;
}

.row-chevron,
.row-download {
  color: var(--color-muted);
  flex: none;
}

.row-chevron {
  width: 0.85rem;
}

.row-download {
  display: grid;
  place-items: center;
  width: 2rem;
  align-self: stretch;
}

.downloaded-mark {
  position: absolute;
  inset: 0.125rem auto auto 0.125rem;
  padding: 0.0625rem 0.2rem;
  border-radius: 0.1875rem;
  background: rgb(0 0 0 / 70%);
  color: white;
  font-size: 0.5625rem;
  line-height: 1.25;
}

.episode-row .row-artwork {
  width: clamp(4rem, min(15.7vh, 32.5vw), 7.5rem);
}

.counter {
  display: inline-flex;
  align-items: center;
  gap: 0.18rem;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.episode-row .row-meta {
  flex-wrap: wrap;
  gap: 0.1rem 0.6rem;
}

.episode-row .row-note {
  flex-basis: 100%;
}

@media (height <= 40rem) {
  .row-copy strong {
    font-size: var(--media-list-title-size, var(--font-13));
    line-height: 1.2;
  }
}

.detail-row {
  min-height: 4.375rem;
  border-bottom: 1px solid var(--detail-rule);
  padding: 0.5rem 0.625rem;
}

.detail-row:last-child {
  border-bottom: 0;
}

.detail-row :deep(.ui-checkbox-box) {
  border-radius: 4px;
}

.detail-row > .ui-checkbox {
  flex-basis: 2rem;
}

.detail-selected {
  background: var(--color-selected-surface);
  box-shadow: inset 2px 0 var(--color-accent);
}

.detail-row .row-artwork {
  width: clamp(4.5rem, 21vw, 6rem);
}

.detail-row .row-copy strong {
  font-weight: 550;
}
</style>
