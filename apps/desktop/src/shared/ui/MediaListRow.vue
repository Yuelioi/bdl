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
  list?: boolean;
}>();
const emit = defineEmits<{ toggle: [shift: boolean]; open: []; play: [] }>();
const plays = new Intl.NumberFormat('zh-CN', { notation: 'compact', maximumFractionDigits: 1 });
function activate(event: MouseEvent) {
  if (props.disabled || props.selectionDisabled) return;
  if (props.folder) emit('open');
  else emit('toggle', event.shiftKey);
}
</script>

<template>
  <article
    class="media-list-row"
    role="listitem"
    :class="[list ? 'compact-media-row' : 'catalog-tile', { selected }]"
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
        <SelectionMark v-if="list && !folder && !selectionDisabled" :checked="selected ?? false" />
        <span v-if="list && index" class="list-index">{{ index }}</span>
        <MediaArtwork
          v-if="!list"
          class="library-cover"
          :src="cover"
          :duration="duration"
          :expired="expired"
          :illustration="illustration ?? '单集'"
          sleeve="corner"
        >
          <span v-if="index" class="cover-number">{{ index }}<UIcon v-if="downloaded" name="i-tabler-check" aria-label="已下载" role="img" /></span>
          <MediaBadges v-else-if="downloaded" class="cover-downloaded" downloaded />
        </MediaArtwork>
        <span class="library-card-copy">
          <span class="media-title">{{ title }}</span>
          <span v-if="!list && (secondary || note || playCount != null)" class="library-card-meta">
            <AuthorLabel v-if="secondary" :name="secondary" :avatar="ownerAvatar" />
            <MediaFactBadge v-if="note" kind="count" :value="note" />
            <span v-if="playCount != null" class="library-plays" :title="'播放量 ' + playCount.toLocaleString('zh-CN')">
              <UIcon name="i-tabler-player-play" aria-hidden="true" /><span class="sr-only">播放量 </span
              >{{ plays.format(playCount) }}
            </span>
          </span>
          <span v-if="!list && (published || (sizeLabel && sizeLabel !== '--'))" class="library-card-meta">
            <time v-if="published" :datetime="published" :title="'发布于 ' + published">{{ published }}</time>
            <span v-if="sizeLabel && sizeLabel !== '--'">{{ sizeLabel }}</span>
          </span>
          <slot />
        </span>
        <span v-if="list && note" class="list-note">{{ note }}</span>
        <span v-if="list && expired" class="list-note">已失效</span>
        <UIcon
          v-if="list && downloaded"
          name="i-tabler-check"
          class="list-downloaded"
          aria-label="已下载"
          role="img"
        />
        <CardEnterIcon v-if="folder" class="card-enter" />
        <SelectionMark v-else-if="!list && selected" :checked="selected" corner />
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
  grid-template-columns: min(clamp(5.75rem, 29cqi, 10rem), calc((var(--media-row-height) - 1.125rem) * 1.48)) minmax(0, 1fr);
  align-items: center;
  width: 100%;
  min-width: 0;
  gap: clamp(0.65rem, 3cqi, 1.25rem);
  padding: 0.5rem 2.625rem 0.5rem 0.5rem;
  padding-block: clamp(0.25rem, calc((var(--media-row-height) - 4.5rem) / 2), 0.5rem);
  border: 0;
  border-radius: inherit;
  background: transparent;
  text-align: left;
  white-space: normal;
  cursor: pointer;
}

@supports not (width: 1cqi) {
  .library-card {
    grid-template-columns: min(clamp(5.75rem, 29%, 10rem), calc((var(--media-row-height) - 1.125rem) * 1.48)) minmax(0, 1fr);
    gap: 0.65rem;
  }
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
  min-height: 0;
  aspect-ratio: auto;
  height: 100%;
  border-radius: var(--tile-cover-radius);
}

.library-card .library-cover:has(.cover-number) {
  /* Composite the badge and image before antialiasing their shared rounded edge. */
  overflow: visible;
  border-radius: 0;
  mask-image: linear-gradient(white, white);
  mask-clip: no-clip;
  clip-path: inset(0 round var(--tile-cover-radius));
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
  align-self: stretch;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
  padding-block: 0.125rem;
}

.library-card-copy .media-title {
  display: -webkit-box;
  margin: 0 0 auto;
  overflow: hidden;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow-wrap: anywhere;
  color: var(--color-text-strong);
  font-size: clamp(0.9375rem, 3.7cqi, 1rem);
  font-weight: 600;
  line-height: 1.3;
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
  flex: none;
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

.cover-number {
  /* Paint past fractional device pixels without moving the number. */
  position: absolute;
  top: -1px;
  left: -1px;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.1875rem;
  min-width: calc(1.875rem + 1px);
  padding: 0.1875rem 0.5rem;
  border: solid transparent;
  border-width: 1px 0 0 1px;
  border-bottom-right-radius: 0.75rem;
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
  box-shadow: 0 1px 3px rgb(30 16 24 / 16%);
  font-size: var(--font-16);
  line-height: 1.25rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.selected .cover-number {
  background: var(--brand-pink);
  color: var(--color-on-accent);
}

.media-actions {
  position: absolute;
  bottom: 0.5rem;
  right: 0.625rem;
  display: flex;
  gap: var(--space-4);
}

.media-play {
  position: relative;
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

.compact-media-row .library-card {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: 0 var(--space-8);
}

.compact-media-row .media-title {
  margin: 0;
  font-size: var(--media-list-title-size, var(--font-14));
  line-height: 1.25;
  font-weight: 500;
}

.compact-grid .library-card {
  --compact-cover-width: clamp(4.5rem, 25cqi, 7rem);

  grid-template-columns: var(--compact-cover-width) minmax(0, 1fr);
  gap: 0.5rem;
  padding: 0.1875rem 2.5rem 0.1875rem 0.25rem;
  border-radius: inherit;
  min-height: 0;
}

@supports not (width: 1cqi) {
  .compact-grid .library-card {
    --compact-cover-width: clamp(4.5rem, 25%, 7rem);
  }
}

.compact-grid .library-card :deep(.selection-mark.corner) {
  top: 0.25rem;
  right: 0.75rem;
  width: 1rem;
  height: 1rem;
  font-size: 0.8125rem;
}

.compact-grid .library-cover :deep(.artwork-status:has(~ .artwork-duration) > span:last-child) {
  display: none;
}

.compact-grid .library-card-copy {
  padding-block: 0.0625rem;
  gap: 0.0625rem;
}

.compact-grid .library-card-copy .media-title {
  font-size: var(--font-13);
  line-height: 1.17;
}

.compact-grid .library-card-meta,
.compact-grid .library-plays,
.compact-grid :slotted(.watch-time) {
  gap: 0.25rem;
  font-size: var(--font-11);
  line-height: 1.2;
}

.compact-grid .library-card-meta {
  gap: 0.5rem;
}

.compact-grid .library-card-meta :deep(.media-fact-badge) {
  height: 1rem;
}

.compact-grid .library-card-meta :deep(.author-label > :first-child) {
  width: 0.875rem;
  height: 0.875rem;
}

.compact-grid .card-enter,
.compact-grid .media-actions {
  right: 0.375rem;
  bottom: 0.25rem;
}

.compact-grid .card-enter.enter-icon,
.compact-grid .card-enter :deep(.enter-icon),
.compact-grid .media-play {
  width: 1.75rem;
  height: 1.75rem;
}

.compact-grid .media-play::before,
.compact-grid button.card-enter::before {
  content: '';
  position: absolute;
  inset: -0.25rem 0;
}

@container media-list-row (width < 17rem) {
  .compact-grid .library-card {
    --compact-cover-width: 28cqi;

    gap: 0.375rem;
    padding-right: 2.125rem;
  }

  .compact-grid .library-card-copy .media-title {
    font-size: var(--font-12);
    line-height: 1.25;
  }

  .compact-grid .library-card-meta {
    gap: 0.25rem;
  }

  .compact-grid .card-enter,
  .compact-grid .media-actions {
    right: 0.1875rem;
  }

  .compact-grid .library-card :deep(.selection-mark.corner) {
    right: 0.5625rem;
  }
}

.catalog-tile:has(.media-actions > :nth-child(2)) .library-card {
  padding-right: 5.25rem;
}

.compact-media-row .library-card-copy {
  flex: 1;
  align-self: auto;
  padding: 0;
}

.compact-media-row .list-index,
.compact-media-row .list-note {
  flex: none;
  color: var(--workspace-muted);
  font-size: var(--font-11);
  font-variant-numeric: tabular-nums;
}

.compact-media-row .list-index {
  min-width: 1.5rem;
  color: var(--color-accent-strong);
}

.compact-media-row .list-downloaded {
  flex: none;
  color: var(--color-accent-strong);
}

.compact-media-row .card-enter,
.compact-media-row .media-actions {
  position: static;
  flex: none;
  align-self: center;
}

.compact-media-row .media-actions {
  padding-right: var(--space-4);
}

.compact-media-row .card-enter.enter-icon,
.compact-media-row .card-enter :deep(.enter-icon),
.compact-media-row .media-play {
  width: 1.75rem;
  height: 1.75rem;
}

.compact-media-row .media-play {
  border-color: transparent;
  background: transparent;
}
</style>
