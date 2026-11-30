<script setup lang="ts">
import { computed } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import type { VideoRequest } from '../../utils/sourceMedia';

const props = defineProps<{ source?: NormalizedSourceTree | null; url?: string; disabled?: boolean; card?: boolean }>();
const emit = defineEmits<{ open: [request: VideoRequest] }>();
const collection = computed(() => props.source?.source.kind === 'video' ? props.source.groups[0]?.items[0]?.collection : null);
const parentType = computed(() => (collection.value?.section_count ?? 0) > 1 ? '系列' : '合集');
</script>

<template>
  <button
    v-if="source && collection && collection.season_id > 0 && (collection.episode_count ?? 0) > 1"
    type="button"
    class="collection-entry"
    :class="{ 'collection-card': card }"
    :title="collection.title || undefined"
    :disabled="disabled"
    @click="emit('open', { url: url ?? source.source.input, action: 'collection' })"
  >
    <span class="entry-icon" aria-hidden="true"><UIcon name="i-tabler-folders" /></span>
    <span class="entry-copy">
      <span class="entry-label">{{ collection.title ? '所属' : '查看所属' }}{{ parentType }}</span>
      <strong v-if="collection.title" class="entry-title truncate">{{ collection.title }}</strong>
    </span>
    <span v-if="card && collection.episode_count" class="entry-count">{{ collection.episode_count }} 个视频</span>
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
  width: min(100%, 32rem);
  flex-shrink: 0;
  align-self: flex-start;
  gap: var(--space-12);
  padding: var(--space-12);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-8);
  background: var(--color-inset);
}

.collection-card .entry-icon {
  width: 2.5rem;
  height: 2.5rem;
  border-radius: var(--radius-8);
  font-size: var(--font-18);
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
  flex: none;
  color: var(--color-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
}

.entry-label {
  flex: none;
  color: var(--color-muted);
  font-size: var(--font-12);
}
</style>
