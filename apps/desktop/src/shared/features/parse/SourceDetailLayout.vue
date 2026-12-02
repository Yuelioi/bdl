<script setup lang="ts">
import { computed } from 'vue';
import type { LibraryContentSource, NormalizedSourceTree } from '../../api/dto';
import { openExternalUrl } from '../../api/tauri';
import { useParseStore } from '../../stores/parse';
import { useUiStore } from '../../stores/ui';
import { extractBilibiliInputs } from '../../utils/bilibiliLinks';
import { formatDuration } from '../../utils/duration';
import { contentType, originalTitle, sourceMediaByPart } from '../../utils/sourceMedia';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import AuthorLabel from '../../ui/AuthorLabel.vue';
import { sourcePartCount } from './parseResultTree';

const props = defineProps<{ source?: NormalizedSourceTree | null; folder?: LibraryContentSource; mobile?: boolean }>();
const parse = useParseStore();
const ui = useUiStore();
const sourceType = computed(() => contentType(props.source));
const section = computed(() =>
  sourceType.value === '系列' && parse.activeSourceId === props.source?.source.id
    ? parse.activeCollectionSection
    : null,
);
const type = computed(() => (section.value ? '合集' : sourceType.value));
const title = computed(() => section.value?.title || originalTitle(props.source?.source.title ?? '', sourceType.value));
const item = computed(
  () => section.value?.items[0] ?? props.source?.groups.find((group) => group.items.length)?.items[0],
);
const cover = computed(
  () =>
    section.value?.section_cover_url ||
    (section.value
      ? item.value?.cover_url
      : props.source?.source.cover_url || props.folder?.cover_url || item.value?.cover_url),
);
const collectionId = computed(() => /^(collection|series):(\d+):(\d+)$/.exec(props.source?.source.id ?? ''));
const owner = computed(() => {
  const mid = collectionId.value?.[2];
  const creator = mid
    ? props.source?.groups
        .flatMap((group) => group.items)
        .find((entry) => String(entry.owner_mid) === mid && entry.owner_name)
    : item.value;
  if (props.folder?.owner_name)
    return {
      name: props.folder.owner_name,
      avatar:
        props.folder.owner_avatar_url ||
        (creator?.owner_name === props.folder.owner_name ? creator.owner_avatar_url : null),
    };
  return creator?.owner_name ? { name: creator.owner_name, avatar: creator.owner_avatar_url } : null;
});
const single = computed(() =>
  props.source && type.value === '单集' ? sourceMediaByPart(props.source).values().next().value : undefined,
);
const url = computed(() => {
  if (single.value?.url) return single.value.url;
  if (collectionId.value) {
    const [, kind, mid, id] = collectionId.value;
    return `https://space.bilibili.com/${mid}/lists/${id}?type=${kind === 'collection' ? 'season' : 'series'}`;
  }
  const [input] = extractBilibiliInputs(props.folder?.source_url || props.source?.source.input || '');
  if (input && /^https?:\/\//i.test(input)) return input;
  if (input && /^(BV|av)/i.test(input)) return `https://www.bilibili.com/video/${input}`;
  return undefined;
});
const metadata = computed(() => {
  const tree = props.source;
  if (!tree) return '';
  if (type.value === '单集') return single.value?.duration ? formatDuration(single.value.duration) : '';
  const count = section.value
    ? (section.value.section_count ?? section.value.items.length)
    : tree.source.kind === 'video'
      ? sourcePartCount(tree)
      : (tree.source.total_count ?? tree.source.loaded_count);
  const prefix =
    type.value === '系列'
      ? `${tree.groups.filter((g) => g.kind === 'collection_section' || g.items.length).length} 个合集 · `
      : '';
  return prefix + count + (tree.source.kind === 'video' ? ' 个分 P' : ' 个视频');
});
async function openSource() {
  if (!url.value) return;
  try {
    await openExternalUrl(url.value);
  } catch (error) {
    ui.pushToast(error instanceof Error ? error.message : String(error), 'danger');
  }
}
</script>
<template>
  <div v-if="source && type" class="source-detail-layout" :class="{ 'phone-detail': mobile }">
    <aside class="detail-source-card">
      <MediaArtwork class="detail-sleeve" :src="cover" sleeve="cover" show-fallback-icon :fallback-icon="type === '单集' ? 'i-tabler-video' : 'i-tabler-folders'">
        <span class="sleeve-type">{{ type }}</span>
      </MediaArtwork>
      <div class="detail-source-copy">
        <h2>
          <a v-if="url" :href="url" title="在 B 站打开" @click.prevent="openSource"
            >{{ title }}<UIcon name="i-tabler-external-link" class="origin-icon" aria-hidden="true" /></a
          ><template v-else>{{ title }}</template>
        </h2>
        <AuthorLabel v-if="owner" :name="owner.name" :avatar="owner.avatar" />
        <small v-if="metadata"><UIcon :name="type === '单集' ? 'i-tabler-clock' : 'i-tabler-stack-2'" aria-hidden="true" />{{ metadata }}</small>
      </div>
    </aside>
    <div class="source-detail-content"><slot /></div>
  </div>
  <slot v-else />
</template>
<style scoped>
.source-detail-layout {
  --color-surface: var(--detail-surface);

  display: grid;
  grid-template-columns: clamp(10.5rem, 29%, 20rem) minmax(0, 1fr);
  align-items: start;
  gap: clamp(0.875rem, 1.75vw, 1.75rem);
  flex: 1;
  min-height: 0;
  min-width: 0;
  overflow: auto;
}

.detail-source-card {
  min-width: 0;
  margin-inline: 2%;
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-12);
  background: var(--color-surface);
  box-shadow: var(--shadow-panel);
}

.detail-sleeve {
  width: 100%;
  max-height: min(42dvh, max(9rem, calc(100dvh - 23rem)));
  aspect-ratio: 1 / 1.12;
  border-radius: calc(var(--radius-12) - 1px) calc(var(--radius-12) - 1px) 0 0;
  border-bottom: 1px solid var(--detail-edge);
}

.sleeve-type {
  position: absolute;
  z-index: 2;
  top: 5%;
  left: 5%;
  background: rgb(18 20 26 / 90%);
  color: white;
  padding: 1px 5px;
  border-radius: 3px;
  font-size: var(--font-11);
}

.detail-source-copy {
  display: grid;
  align-content: center;
  justify-items: start;
  gap: var(--space-8);
  padding: clamp(0.875rem, 1.6vw, 1.5rem);
  min-width: 0;
}

.detail-source-copy h2 {
  font-size: clamp(var(--font-18), 1.65vw, var(--font-22));
  line-height: 1.35;
  font-weight: 600;
  margin: 0;
  overflow-wrap: anywhere;
}

.detail-source-copy a {
  color: var(--color-text-strong);
  text-decoration: underline;
  text-decoration-color: var(--color-dimmed);
  text-decoration-thickness: 1px;
  text-underline-offset: 0.18em;
}

.detail-source-copy a:is(:hover, :focus-visible) {
  text-decoration-color: var(--color-accent-strong);
}

.detail-source-copy a:focus-visible {
  outline: 2px solid var(--color-accent-strong);
  outline-offset: 3px;
}

.origin-icon {
  display: inline-block;
  vertical-align: -0.08em;
  width: 0.8em;
  height: 0.8em;
  margin-inline-start: 0.25em;
  color: var(--color-muted);
}

.detail-source-copy small {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-12);
  color: var(--color-muted);
}

.source-detail-content {
  display: flex;
  flex-direction: column;
  gap: var(--space-12);
  min-width: 0;
  min-height: 0;
  max-height: 100%;
  align-self: stretch;
}

.phone-detail {
  --media-list-title-size: var(--font-13);
  --media-list-meta-size: var(--font-12);
  --media-list-secondary: var(--color-muted);

  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: var(--space-12);
  overflow: auto;
}

.phone-detail .detail-source-card {
  margin-inline: var(--space-4);
  display: grid;
  grid-template-columns: clamp(5.5rem, 28vw, 7.5rem) minmax(0, 1fr);
  align-items: stretch;
  flex: none;
}

.phone-detail .detail-sleeve {
  align-self: stretch;
  max-height: none;
  aspect-ratio: 416 / 559;
  border-radius: calc(var(--radius-12) - 1px) 0 0 calc(var(--radius-12) - 1px);
  border: 0;
  border-inline-end: 1px solid var(--detail-edge);
}

.phone-detail .detail-source-copy {
  padding: var(--space-12);
}

.phone-detail h2 {
  font-size: var(--font-16);
}

.phone-detail .source-detail-content {
  flex: 0 0 auto;
  max-height: none;
}
</style>

<style>
.detail-panel-heading {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 2.75rem;
  padding: var(--space-10) var(--space-16);
  background: var(--detail-tint);
  border-bottom: 1px solid var(--detail-edge);
  color: var(--color-text-strong);
  font-size: var(--font-14);
  font-weight: 600;
}

.detail-panel-heading .iconify {
  flex: none;
  font-size: 1.125rem;
  color: var(--color-muted);
}

:is(.source-detail-layout, .batch-media-list, .library-video-list) .detail-list-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex: none;
  gap: var(--space-8);
  min-height: 3.125rem;
  padding: 0.25rem var(--space-12);
  background: var(--detail-tint);
  border-bottom: 1px solid var(--detail-edge);
}

.detail-list-heading h3 {
  display: inline-flex;
  align-items: center;
  gap: var(--space-8);
  color: var(--color-text-strong);
  font-size: var(--font-14);
  font-weight: 600;
}

.detail-list-heading h3 .iconify {
  font-size: 1.125rem;
  color: var(--color-muted);
}

:is(.source-detail-layout .source-media-list, .batch-media-list),
.mobile-detail-list,
.phone-detail .sections-view:has(> .detail-list-heading) {
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--color-surface);
  overflow: hidden;
}

:is(.source-detail-layout .source-media-list, .batch-media-list) {
  flex: 0 1 auto;
  max-height: 100%;
}

:is(.source-detail-layout, .source-media-list.batch-media-list) .source-list-body {
  flex: 0 1 auto;
  padding: 0;
}

.source-media-list:not(.catalog-panel) > .source-list-body {
  scrollbar-gutter: auto;
}

:is(.source-detail-layout, .batch-media-list, .library-video-list) .media-list-row {
  margin: 0;
  min-height: var(--media-row-stride, 4.375rem);
  padding-inline: var(--space-12);
  border-radius: 0;
  background: var(--color-surface);
  border-bottom: 1px solid var(--detail-rule);
}

:is(.source-detail-layout, .batch-media-list, .library-video-list) .media-list-row:last-child {
  border-bottom: 0;
}

:is(.source-detail-layout, .batch-media-list, .library-video-list) .media-list-row:hover {
  background: var(--color-hover-surface);
}

:is(.source-detail-layout, .batch-media-list, .library-video-list) .media-list-row.is-selected,
:is(.source-detail-layout, .batch-media-list, .library-video-list) .media-list-row:has([data-state='indeterminate']) {
  background: var(--color-selected-surface);
  box-shadow: inset 2px 0 var(--color-accent);
}

.catalog-panel {
  container: catalog / inline-size;

  --catalog-columns: 1.25rem 5rem minmax(0, 1fr) 5.75rem 3.5rem 1rem;
}

.catalog-groups {
  --catalog-columns: 1.25rem 5rem minmax(0, 1fr) 6.25rem 1rem;
}

.catalog-labels,
.catalog-row .catalog-date,
.catalog-row .media-facts > .catalog-total {
  display: none;
}

@container catalog (min-width: 32rem) {
  .catalog-row {
    --catalog-row-columns: var(--catalog-columns);
  }

  .catalog-panel .source-list-body,
  .catalog-panel .directory-rows,
  .catalog-labels {
    scrollbar-gutter: stable;
  }

  .catalog-labels {
    display: grid;
    grid-template-columns: var(--catalog-columns);
    align-items: center;
    column-gap: var(--space-10);
    padding-inline: var(--space-12);
    overflow-y: hidden;
    flex: none;
    min-height: 1.875rem;
    background: var(--detail-canvas);
    border-bottom: 1px solid var(--detail-rule);
    color: var(--color-muted);
    font-size: var(--font-12);
  }

  .catalog-name {
    grid-column: 2 / 4;
  }

  .catalog-labels > span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  .catalog-quantity {
    justify-self: end;
  }

  .catalog-panel .catalog-date,
  .catalog-row .media-facts > .catalog-total {
    display: block;
    color: var(--color-muted);
    font-size: var(--font-12);
    font-variant-numeric: tabular-nums;
  }

  .catalog-row .media-date,
  .catalog-groups .catalog-row .media-metadata {
    display: none;
  }

  .catalog-panel .catalog-row .media-facts {
    flex-direction: column;
    align-items: flex-end;
    gap: 0;
  }
}

.source-detail-layout .mobile-results {
  border: 0;
  border-radius: 0;
}

.media-results-card {
  container: media-results / inline-size;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  max-height: 100%;
  overflow: hidden;
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--detail-surface);
}

.media-results-card > .source-media-list {
  border: 0;
  border-radius: 0;
}

.media-list-footer {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-8) var(--space-12);
  padding: var(--space-8) var(--space-12);
  border-block-start: 1px solid var(--detail-rule);
  background: var(--detail-tint);
}

.media-list-footer > .selection-tools {
  margin-inline-end: auto;
}
</style>
