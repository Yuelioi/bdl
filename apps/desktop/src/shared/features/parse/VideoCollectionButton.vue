<script setup lang="ts">
import { computed } from 'vue';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import CardEnterIcon from '../../ui/CardEnterIcon.vue';
import type { NormalizedSourceTree } from '../../api/dto';
import type { VideoRequest } from '../../utils/sourceMedia';

const props = defineProps<{ source?: NormalizedSourceTree | null; url?: string; disabled?: boolean; card?: boolean; mobile?: boolean }>();
const emit = defineEmits<{ open: [request: VideoRequest] }>();
const collection = computed(() =>
  props.source?.source.kind === 'video' ? props.source.groups[0]?.items[0]?.collection : null,
);
const hasParent = computed(
  () => !!collection.value && collection.value.season_id > 0 && (collection.value.episode_count ?? 0) > 1,
);
const parentType = computed(() => ((collection.value?.section_count ?? 0) > 1 ? '系列' : '合集'));
const sectionName = computed(() => props.card && parentType.value === '系列' ? collection.value?.section?.trim() : undefined);
const parents = computed(() => {
  const entry = collection.value;
  if (!entry || !hasParent.value) return [];
  const root = { label: '所属' + parentType.value, title: entry.title || parentType.value, cover: entry.cover_url, count: entry.episode_count, section: undefined };
  return sectionName.value ? [root, {
    label: '所属合集', title: sectionName.value, cover: entry.section_cover_url, count: entry.section_episode_count, section: sectionName.value,
  }] : [root];
});
</script>

<template>
  <template v-if="card">
  <section v-for="parent in parents" :key="parent.label" class="parent-panel" :class="{ 'workspace-surface': !mobile }">
    <h3 class="detail-panel-heading"><UIcon :name="parent.label === '所属系列' ? 'i-tabler-folders' : 'i-tabler-folder'" aria-hidden="true" />{{ parent.label }}</h3>
    <button
      v-if="source"
      class="collection-entry collection-card"
      :aria-label="parent.label + ' ' + parent.title"
      type="button"
      :disabled="disabled"
      @click="emit('open', { url: url ?? source.source.input, action: 'collection', section: parent.section })"
    >
      <MediaArtwork class="entry-cover" :src="parent.cover" fallback-icon="i-tabler-folders" />
      <span class="entry-copy">
        <strong class="entry-title">{{ parent.title }}</strong>
        <small v-if="parent.count != null" class="entry-count">{{ parent.count }} 个视频</small>
      </span>
      <UIcon v-if="mobile" class="shrink-0 text-muted" name="i-tabler-chevron-right" />
      <CardEnterIcon v-else />
    </button>
  </section>
  <p v-if="!parents.length && !mobile" class="empty-parent workspace-surface">
    <UIcon name="i-tabler-folder" aria-hidden="true" />暂无所属合集
  </p>
  <section v-else-if="!parents.length" class="parent-panel"><h3 class="detail-panel-heading"><UIcon name="i-tabler-folder" aria-hidden="true" />所属合集</h3><p>暂无所属合集</p></section>
  </template>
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
  overflow-wrap: anywhere;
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
}

.parent-panel:not(.workspace-surface) {
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-12);
  background: var(--color-surface);
  box-shadow: var(--shadow-panel);
}

.empty-parent {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-16) 1.25rem;
  color: var(--workspace-muted);
  font-size: var(--font-13);
}

.empty-parent .iconify {
  font-size: 1.125rem;
}

.workspace-surface .detail-panel-heading {
  padding: var(--space-16) 1.25rem 0;
  min-height: 0;
  border: 0;
}

.workspace-surface .collection-card {
  display: flex;
  margin: var(--space-12);
  width: calc(100% - 2 * var(--space-12));
  padding: var(--space-8);
  border: 1px solid var(--workspace-edge);
  border-radius: var(--radius-12);
}

.workspace-surface .collection-card:is(:hover, :focus-visible):enabled {
  border-color: var(--color-accent);
}

.parent-panel p {
  color: var(--color-muted);
  padding: var(--space-12) var(--space-16);
  font-size: var(--font-13);
}
</style>
