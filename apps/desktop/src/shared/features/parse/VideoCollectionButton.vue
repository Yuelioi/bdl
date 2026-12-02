<script setup lang="ts">
import { computed } from 'vue';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import type { NormalizedSourceTree } from '../../api/dto';
import type { VideoRequest } from '../../utils/sourceMedia';

const props = defineProps<{ source?: NormalizedSourceTree | null; url?: string; disabled?: boolean; card?: boolean }>();
const emit = defineEmits<{ open: [request: VideoRequest] }>();
const collection = computed(() =>
  props.source?.source.kind === 'video' ? props.source.groups[0]?.items[0]?.collection : null,
);
const hasParent = computed(
  () => !!collection.value && collection.value.season_id > 0 && (collection.value.episode_count ?? 0) > 1,
);
const parentType = computed(() => ((collection.value?.section_count ?? 0) > 1 ? '系列' : '合集'));
const sectionName = computed(() => props.card && parentType.value === '系列' ? collection.value?.section?.trim() : undefined);
const relationLabel = computed(() => '所属' + (sectionName.value ? '合集' : parentType.value));
const parentCover = computed(() => sectionName.value ? collection.value?.section_cover_url : collection.value?.cover_url);
const videoCount = computed(() => sectionName.value ? collection.value?.section_episode_count : collection.value?.episode_count);
</script>

<template>
  <section v-if="card" class="parent-panel">
    <h3 class="detail-panel-heading"><UIcon name="i-tabler-folder" aria-hidden="true" />{{ hasParent ? relationLabel : '所属合集' }}</h3>
    <button
      v-if="source && collection && hasParent"
      class="collection-entry collection-card"
      :aria-label="relationLabel + ' ' + (sectionName || collection.title || '')"
      type="button"
      :disabled="disabled"
      @click="emit('open', { url: url ?? source.source.input, action: 'collection', section: sectionName })"
    >
      <MediaArtwork class="entry-cover" :src="parentCover" fallback-icon="i-tabler-folders" />
      <span class="entry-copy">
        <strong class="entry-title">{{ sectionName || collection.title || parentType }}</strong>
        <small v-if="videoCount != null || (sectionName && collection.title)" class="entry-count">
          <span v-if="videoCount != null">{{ videoCount }} 个视频</span>
          <span v-if="sectionName && collection.title">{{ collection.title }}</span>
        </small>
      </span>
      <UIcon class="shrink-0 text-muted" name="i-tabler-chevron-right" />
    </button>
    <p v-else>暂无所属合集</p>
  </section>
  <button
    v-else-if="source && collection && hasParent"
    type="button"
    class="collection-entry"
    :title="collection.title || undefined"
    :disabled="disabled"
    @click="emit('open', { url: url ?? source.source.input, action: 'collection' })"
  >
    <span class="entry-icon" aria-hidden="true"><UIcon name="i-tabler-folders" /></span>
    <span class="entry-copy">
      <span class="entry-label">{{ collection.title ? '所属' : '查看所属' }}{{ parentType }}</span>
      <strong v-if="collection.title" class="entry-title truncate">{{ collection.title }}</strong>
    </span>
    <UIcon name="i-tabler-chevron-right" class="ms-auto size-3.5 shrink-0 text-muted" aria-hidden="true" />
  </button>
</template>

<style scoped>
.collection-entry {
  display: inline-flex;
  align-items: center;
  justify-self: start;
  gap: var(--space-8);
  width: min(100%, 21rem);
  min-height: 2.25rem;
  padding: var(--space-4) var(--space-8);
  border-radius: var(--radius-6);
  background: var(--color-inset);
  color: var(--color-text-strong);
  text-align: start;
  font-size: var(--font-13);
  cursor: pointer;
}

.collection-entry:hover:where(:not(:disabled)),
.collection-entry:focus-visible {
  background: var(--color-hover-surface);
}

.collection-entry:focus-visible {
  outline: 2px solid var(--color-accent);
}

.entry-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 1.5rem;
  height: 1.5rem;
  border-radius: var(--radius-4);
  background: var(--color-accent-faint);
  color: var(--color-accent-strong);
}

.entry-copy {
  display: flex;
  min-width: 0;
  align-items: baseline;
  gap: var(--space-8);
}

.entry-title {
  font-weight: 500;
}

.collection-card {
  width: 100%;
  flex-shrink: 0;
  align-self: flex-start;
  gap: var(--space-12);
  padding: var(--space-12) var(--space-16);
  background: var(--color-surface);
}

.entry-cover {
  width: clamp(4.25rem, 7.5vw, 5.5rem);
  aspect-ratio: 16 / 10;
}

.collection-card .entry-copy {
  flex: 1;
  flex-direction: column;
  align-items: stretch;
  gap: var(--space-2xs);
}

.collection-card .entry-title {
  font-size: var(--font-14);
  font-weight: 600;
}

.entry-count {
  display: flex;
  flex-wrap: wrap;
  column-gap: var(--space-8);
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.entry-label {
  flex: none;
  color: var(--color-muted);
  font-size: var(--font-12);
}

.parent-panel {
  overflow: hidden;
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-12);
  background: var(--color-surface);
  box-shadow: var(--shadow-panel);
}

.parent-panel p {
  color: var(--color-muted);
  padding: var(--space-12) var(--space-16);
  font-size: var(--font-13);
}
</style>
