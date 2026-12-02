<script setup lang="ts">
import { ref, watch } from 'vue';
import MediaActionCard from './MediaActionCard.vue';
import MediaBadges from './MediaBadges.vue';
import AuthorLabel from './AuthorLabel.vue';
import UiCheckbox from './Checkbox.vue';
import { coverUrl } from '../utils/coverUrl';
import { formatDuration } from '../utils/duration';

const props = defineProps<{
  title: string;
  cover?: string | null;
  secondary?: string | null;
  ownerAvatar?: string | null;
  published?: string | null;
  duration?: number | null;
  sizeLabel?: string | null;
  selected?: boolean;
  indeterminate?: boolean;
  index?: string;
  disabled?: boolean;
  playable?: boolean;
  playbackLabel?: string;

  opens?: boolean;
  catalog?: 'video' | 'group' | 'library';
  selectionDisabled?: boolean;
  note?: string;
  detailUrl?: string | null;
  downloaded?: boolean;

}>();
const emit = defineEmits<{ toggle: []; open: []; play: []; parse: [url: string] }>();

const failed = ref(false);
watch(
  () => props.cover,
  () => {
    failed.value = false;
  },
);
</script>

<template>
  <MediaActionCard
    :url="detailUrl"
    :title="title"
    :action="opens ? '进入' : selected ? '取消选择' : '选择'"
    :disabled="disabled"
    @activate="opens ? emit('open') : emit('toggle')"
    @parse="emit('parse', $event)"
    v-slot="{ trigger }"
    class="media-list-row"
    :class="{ 'is-selected': selected, 'catalog-row': catalog }"
    :data-selected="Boolean(selected)"
    role="listitem"
  >
    <div class="media-selection">
      <UiCheckbox
        :model-value="indeterminate ? 'indeterminate' : Boolean(selected)"
        :label="`选择 ${title}`"
        :disabled="disabled || selectionDisabled"
        compact
        @update:model-value="emit('toggle')"
      />
    </div>
    <div class="media-cover">
      <img
        v-if="cover && !failed"
        :src="coverUrl(cover) ?? undefined"
        referrerpolicy="no-referrer"
        alt=""
        loading="lazy"
        @error="failed = true"
      />
      <UIcon v-else name="i-tabler-video" class="cover-placeholder" aria-hidden="true" />
      <UButton
        variant="ghost"
        color="neutral"
        :ui="{ base: 'p-0', label: 'contents' }"
        v-if="playable && !detailUrl"
        class="media-play"
        type="button"
        :aria-label="playbackLabel || `播放 ${title}`"
        :title="playbackLabel || `播放 ${title}`"
        @click.stop="emit('play')"
      >
        <UIcon name="i-tabler-player-play" class="media-play-icon" aria-hidden="true" />
      </UButton>
    </div>
    <span v-if="index" class="media-index">{{ index }}</span>
    <div class="media-copy">
      <UTooltip
        :text="title"
        :delay-duration="350"
        :ui="{
          content: 'h-auto max-w-xl whitespace-normal break-words text-left leading-5',
          text: 'whitespace-normal overflow-visible',
        }"
      >
        <UButton
          variant="ghost"
          color="neutral"
          :ui="{ base: 'p-0', label: 'contents' }"
          class="media-title"
          type="button"
          v-bind="trigger"
          :aria-pressed="opens || detailUrl ? undefined : Boolean(selected)"
          :disabled="disabled"
        >
          {{ title }}
        </UButton>
      </UTooltip>
      <div v-if="secondary || published || downloaded || note" class="media-metadata">
        <span v-if="note">{{ note }}</span>
        <MediaBadges :downloaded="downloaded" />
        <AuthorLabel v-if="secondary" :name="secondary" :avatar="ownerAvatar" />
        <span v-if="published" class="media-date" :title="`发布于 ${published}`">{{ published }}</span>
      </div>
    </div>
    <span v-if="catalog === 'video'" class="catalog-date">
      <time v-if="published" :datetime="published" :aria-label="`发布于 ${published}`">{{ published }}</time>
      <template v-else>—</template>
    </span>
    <div class="media-facts">
      <span v-if="catalog === 'group'" class="catalog-total">{{ note }}</span>
      <span v-if="duration && duration > 0" class="media-duration" aria-label="时长"
        ><UIcon name="i-tabler-clock" aria-hidden="true" />{{ formatDuration(duration) }}</span
      >
      <span v-if="sizeLabel && sizeLabel !== '--'" class="media-size" aria-label="大小"
        ><UIcon name="i-tabler-file" aria-hidden="true" />{{ sizeLabel }}</span
      >
      <slot name="detail" />
      <slot name="facts" />
    </div>
    <UIcon v-if="detailUrl || opens" name="i-tabler-chevron-right" class="media-actions size-4 text-(--color-muted)" aria-hidden="true" />
    <div v-else-if="$slots.actions" class="media-actions" @click.stop @keydown.stop><slot name="actions" /></div>
  </MediaActionCard>
</template>

<style scoped>
.media-list-row {
  --media-row-columns: 1.25rem 4.75rem minmax(0, 1fr) auto;

  min-width: 0;
  display: grid;
  grid-template-columns: var(--catalog-row-columns, var(--media-row-columns));
  align-items: center;
  column-gap: var(--space-10);
  padding: 0.25rem 0.5rem;
  border-radius: var(--radius-6);
  background: var(--color-inset);
}

.media-list-row:has(.media-actions) {
  --media-row-columns: 1.25rem 4.75rem minmax(0, 1fr) auto auto;
}

.media-list-row:hover,
.media-list-row:focus-within {
  background: var(--color-control);
}

.media-selection {
  display: grid;
  place-items: center;
}

.media-cover {
  position: relative;
  width: 100%;
  aspect-ratio: 16 / 9;
  overflow: hidden;
  display: grid;
  place-items: center;
  border-radius: var(--radius-4);
  background: var(--color-inset);
}

.media-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-placeholder {
  width: 1.25rem;
  height: 1.25rem;
  color: var(--color-dimmed);
}

.media-play {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  border: 1px solid transparent;
  background: transparent;
  color: white;
  cursor: pointer;
}

.media-play:hover {
  background: rgb(0 0 0 / 15%);
}

.media-play-icon {
  width: 1.5rem;
  height: 1.5rem;
  padding: 0.375rem;
  border-radius: 50%;
  background: rgb(0 0 0 / 60%);
  opacity: 0;
}

.media-play:hover .media-play-icon,
.media-play:focus-visible .media-play-icon {
  opacity: 1;
}

.media-copy {
  min-width: 0;
  display: grid;
  align-content: center;
  gap: 0;
}

.media-title {
  display: block;
  width: 100%;
  min-width: 0;
  overflow: hidden;
  border: 1px solid transparent;
  padding: 0;
  background: transparent;
  color: var(--color-text-strong);
  font-size: var(--font-13);
  font-weight: 500;
  line-height: 1.25rem;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.media-title:focus-visible,
.media-play:focus-visible {
  outline: none;
  border-color: var(--color-accent);
}

.media-metadata {
  min-width: 0;
  display: flex;
  gap: 0.5rem;
  color: var(--color-muted);
  font-size: var(--font-12);
  line-height: 1.125rem;
}

.media-date {
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}

.media-facts {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.5rem;
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.media-facts > span {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  white-space: nowrap;
}

.media-facts :deep(.iconify) {
  display: none;
}

.media-actions {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.media-index {
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.media-list-row:has(.media-index) {
  --media-row-columns: 1.25rem 4.75rem auto minmax(0, 1fr) auto;
}

.media-list-row:has(.media-index):has(.media-actions) {
  --media-row-columns: 1.25rem 4.75rem auto minmax(0, 1fr) auto auto;
}

@media (width <= 700px) {
  .media-date {
    display: none;
  }
}
</style>
