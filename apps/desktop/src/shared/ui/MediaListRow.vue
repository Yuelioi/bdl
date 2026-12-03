<script setup lang="ts">
import type { LibraryCategory } from '../api/dto';
import type { ContentType } from '../utils/sourceMedia';
import MediaArtwork from './MediaArtwork.vue';
import MediaFactBadge from './MediaFactBadge.vue';
import CardEnterIcon from './CardEnterIcon.vue';
import SelectionMark from './SelectionMark.vue';
import MediaBadges from './MediaBadges.vue';
import AuthorLabel from './AuthorLabel.vue';

const props = defineProps<{
  title: string;
  cover?: string | null;
  secondary?: string | null;
  ownerAvatar?: string | null;
  published?: string | null;
  duration?: number | null;
  sizeLabel?: string | null;
  selected?: boolean | 'indeterminate';
  index?: string;
  disabled?: boolean;
  playable?: boolean;
  playbackLabel?: string;

  illustration?: LibraryCategory | ContentType;
  expired?: boolean;
  folder?: boolean;
  enter?: boolean;
  selectionDisabled?: boolean;
  note?: string;
  downloaded?: boolean;
  playCount?: number | null;
}>();
const emit = defineEmits<{ toggle: []; open: []; play: [] }>();
const plays = new Intl.NumberFormat('zh-CN', { notation: 'compact', maximumFractionDigits: 1 });
function activate() {
  if (props.disabled || props.selectionDisabled) return;
  if (props.folder) emit('open');
  else emit('toggle');
}
</script>

<template>
  <article
    class="media-list-row catalog-tile"
    role="listitem"
    :class="{ selected }"
    :data-selected="Boolean(selected)"
    @click.self="activate"
  >
    <UTooltip
      :text="title"
      :delay-duration="350"
      :ui="{
        content: 'h-auto max-w-xl whitespace-normal break-words text-left leading-5',
        text: 'whitespace-normal overflow-visible',
      }"
    >
      <button
        type="button"
        class="library-card"
        :role="folder ? undefined : 'checkbox'"
        :aria-checked="folder ? undefined : selected === 'indeterminate' ? 'mixed' : !!selected"
        :aria-label="(folder ? '进入 ' : '选择 ') + title"
        :disabled="disabled || selectionDisabled"
        @click="activate"
      >
        <MediaArtwork
          class="library-cover"
          :src="cover"
          :duration="duration"
          :expired="expired"
          :illustration="illustration ?? '单集'"
          sleeve="corner"
        >
          <MediaBadges v-if="downloaded" class="cover-downloaded" downloaded />
        </MediaArtwork>
        <span class="library-card-copy">
          <span class="media-title"
            ><span v-if="index" class="media-index">{{ index }} · </span>{{ title }}</span
          >
          <span v-if="secondary || note || playCount != null" class="library-card-meta">
            <AuthorLabel v-if="secondary" :name="secondary" :avatar="ownerAvatar" />
            <MediaFactBadge v-if="note" kind="count" :value="note" />
            <span v-if="playCount != null" class="library-plays" :title="'播放量 ' + playCount.toLocaleString('zh-CN')">
              <UIcon name="i-tabler-player-play" aria-hidden="true" /><span class="sr-only">播放量 </span
              >{{ plays.format(playCount) }}
            </span>
          </span>
          <span v-if="published || (sizeLabel && sizeLabel !== '--')" class="library-card-meta">
            <time v-if="published" :datetime="published" :title="'发布于 ' + published">{{ published }}</time>
            <span v-if="sizeLabel && sizeLabel !== '--'">{{ sizeLabel }}</span>
          </span>
          <slot />
        </span>
        <CardEnterIcon v-if="folder" class="card-enter" />
        <SelectionMark v-else-if="selected" :checked="selected" corner />
      </button>
    </UTooltip>
    <button
      v-if="enter"
      class="card-enter"
      type="button"
      :aria-label="'进入 ' + title"
      title="进入解析"
      :disabled="disabled"
      @click="emit('open')"
    >
      <CardEnterIcon />
    </button>
    <div v-if="playable || $slots.actions" class="media-actions">
      <button
        v-if="playable"
        type="button"
        class="media-play"
        :aria-label="playbackLabel || '播放 ' + title"
        :title="playbackLabel || '播放 ' + title"
        :disabled="disabled"
        @click="emit('play')"
      >
        <UIcon name="i-tabler-player-play" aria-hidden="true" />
      </button>
      <slot name="actions" />
    </div>
  </article>
</template>
<style scoped>
.media-list-row {
  position: relative;
  container: media-list-row / inline-size;
  display: flex;
}

.library-card {
  position: relative;
  flex: 1;
  display: grid;
  grid-template-columns: clamp(5.75rem, 29cqi, 10rem) minmax(0, 1fr);
  align-items: center;
  width: 100%;
  min-width: 0;
  gap: clamp(0.65rem, 3cqi, 1.25rem);
  padding: 0.5rem 2.625rem 0.5rem 0.5rem;
  border: 0;
  border-radius: inherit;
  background: transparent;
  text-align: left;
  white-space: normal;
  cursor: pointer;
}

.library-card:hover {
  background: transparent;
}

.card-enter {
  position: absolute;
  right: 0.625rem;
  bottom: 0.5rem;
  border-radius: 50%;
}

.library-card:focus-visible,
.card-enter:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: -2px;
}

.library-card .library-cover {
  align-self: stretch;
  width: 100%;
  min-height: 5rem;
  aspect-ratio: auto;
  height: 100%;
  border-radius: 0.625rem;
}

.library-cover :deep(.artwork-duration) {
  inset: auto auto 0.3125rem 0.3125rem;
  padding: 0.125rem 0.3125rem;
  border-radius: 0.3125rem;
  background: rgb(12 13 21 / 75%);
  font-size: var(--font-11);
}

.library-card-copy {
  min-width: 0;
  display: grid;
  align-content: center;
  gap: 0.25rem;
}

.library-card-copy .media-title {
  display: -webkit-box;
  margin: 0 0 0.125rem;
  overflow: hidden;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow-wrap: anywhere;
  color: var(--color-text-strong);
  font-size: clamp(0.9375rem, 3.7cqi, 1.125rem);
  font-weight: 600;
  line-height: 1.4;
}

.library-card-meta,
:slotted(.watch-time),
.library-plays {
  display: flex;
  align-items: center;
  min-width: 0;
  gap: 0.375rem;
  white-space: nowrap;
  color: var(--workspace-muted);
  font-size: var(--font-13);
  font-weight: 400;
  line-height: 1.35;
  font-variant-numeric: tabular-nums;
}

.library-card-meta {
  overflow: hidden;
  gap: 0.75rem;
}

.library-plays,
.library-card-meta .media-fact-badge {
  flex-shrink: 0;
}

.library-plays .iconify {
  color: var(--color-accent-strong);
}

.cover-downloaded {
  position: absolute;
  top: var(--space-4);
  left: var(--space-4);
  z-index: 1;
}

.media-index {
  color: var(--color-accent-strong);
}

.media-actions {
  position: absolute;
  bottom: 0.5rem;
  right: 0.625rem;
  display: flex;
  gap: var(--space-4);
}

.media-list-row:has(.media-actions > :nth-child(2)) .library-card {
  padding-right: 5.25rem;
}

.media-play {
  display: grid;
  place-items: center;
  width: 2rem;
  height: 2rem;
  border: 1px solid var(--workspace-edge);
  border-radius: 50%;
  color: var(--workspace-muted);
  background: var(--detail-surface);
}

.media-play:hover {
  color: var(--color-accent-strong);
  border-color: var(--color-accent);
}
</style>
