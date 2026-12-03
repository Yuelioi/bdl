<script setup lang="ts">
import { computed } from 'vue';
import type { LibraryContentSource, NormalizedSourceTree } from '../../api/dto';
import { useParseStore } from '../../stores/parse';
import { extractBilibiliInputs } from '../../utils/bilibiliLinks';
import { formatDuration } from '../../utils/duration';
import { contentType, isSingleVideo, originalTitle, sourceMediaByPart } from '../../utils/sourceMedia';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import LibrarySourceSummary from '../library/LibrarySourceSummary.vue';
import ParseSourceSummary from './ParseSourceSummary.vue';
import { hasMultipleCollectionSections } from './collectionSections';
import SourceParseControls from './SourceParseControls.vue';
import DetailArtwork from './DetailArtwork.vue';
import DetailSourceHeading from './DetailSourceHeading.vue';
import { sourcePartCount } from './parseResultTree';

const props = defineProps<{
  source?: NormalizedSourceTree | null;
  folder?: LibraryContentSource;
  folderTotal?: number | null;
  mobile?: boolean;
}>();
const parse = useParseStore();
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
const heading = computed(() => ({
  title: title.value,
  cover: cover.value,
  url: url.value,
  owner: owner.value,
  metadata: metadata.value,
  type: type.value,
}));
const parsingDirectory = computed(
  () =>
    props.source && hasMultipleCollectionSections(props.source) && parse.pacedParsingBySource[props.source.source.id],
);
const singleCard = computed(() => !props.mobile && isSingleVideo(props.source));
</script>
<template>
  <div
    :class="{
      'source-detail-layout': !mobile || !!type,
      'source-detail-stack': mobile && !type,
      'phone-detail': mobile && type,
      'single-card-layout': singleCard,
    }"
  >
    <slot name="toolbar" />
    <div v-if="mobile && source && type" class="detail-overview">
      <div class="detail-source-card">
        <DetailArtwork class="detail-sleeve" :src="cover" sleeve="cover" :type="type" />
      </div>
      <DetailSourceHeading class="detail-heading" :heading="heading" compact />
    </div>
    <section
      v-if="!mobile && !singleCard && (source || folder)"
      class="detail-card collection-summary workspace-surface"
    >
      <DetailArtwork v-if="type" class="detail-cover" :src="cover" sleeve="corner" :type="type" />
      <MediaArtwork
        v-else
        class="detail-cover"
        :src="folder ? folder.cover_url : cover"
        :illustration="folder?.kind"
        sleeve="corner"
      />
      <div class="collection-info">
        <DetailSourceHeading v-if="type" class="detail-heading" :heading="heading" />
        <LibrarySourceSummary v-else-if="folder" :folder="folder" :total="$slots.progress ? null : folderTotal" />
        <ParseSourceSummary v-else-if="source" :source="source" :hide-count="!!$slots.progress" />
        <div v-if="$slots.progress || parsingDirectory" class="parse-progress" role="group" aria-label="解析进度与操作">
          <SourceParseControls
            v-if="source && parsingDirectory"
            :has-more="false"
            parsing-all
            :source-id="source.source.id"
            :stopping="parse.pacedParsingStopRequestedBySource[source.source.id]"
            @stop="parse.stopPacedParsing(source.source.id)"
          />
          <slot v-else name="progress" />
        </div>
      </div>
    </section>
    <div class="source-detail-content">
      <slot :heading="heading" />
    </div>
  </div>
</template>
<style scoped>
.source-detail-layout {
  --color-surface: var(--detail-surface);

  display: flex;
  flex-direction: column;
  gap: var(--space-12);
  flex: 1;
  min-height: 0;
  min-width: 0;
  overflow: auto;
}

.collection-info {
  min-width: 0;
  display: grid;
  align-items: center;
  gap: var(--space-8);
  container: collection-info / inline-size;
}

.parse-progress {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  color: var(--workspace-muted);
}

@container collection-info (min-width: 32rem) {
  .collection-info > .parse-progress {
    grid-column: 2;
    grid-row: 1;
    place-self: center end;
  }
}

.detail-heading {
  min-width: 0;
  flex: none;
  overflow: hidden;
}

.collection-summary .detail-heading {
  padding: 0;
}

.source-detail-content {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: var(--space-12);
  min-width: 0;
  min-height: 0;
}

.single-card-layout .source-detail-content {
  flex: none;
}

.source-detail-layout:not(.phone-detail)
  .source-detail-content
  > :deep(:is(.sections-view, .media-results-card, .source-media-list)) {
  min-height: 12rem;
}

.source-detail-layout:not(.phone-detail) {
  container: detail-page / inline-size;

  --detail-edge: var(--workspace-edge);
  --detail-rule: var(--workspace-edge);
  --detail-tint: transparent;
  --color-muted: var(--workspace-muted);
}

.source-detail-stack,
.source-detail-stack > .source-detail-content {
  display: contents;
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

.phone-detail .detail-overview {
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-12);
  background: var(--color-surface);
  box-shadow: var(--shadow-panel);
  gap: 0;
  margin-inline: var(--space-4);
  display: grid;
  grid-template-columns: clamp(5.5rem, 28vw, 7.5rem) minmax(0, 1fr);
  align-items: stretch;
  flex: none;
}

.phone-detail .detail-source-card,
.phone-detail .detail-heading {
  grid-area: auto;
  margin: 0;
}

.phone-detail .detail-heading {
  display: grid;
  border: 0;
  box-shadow: none;
}

.phone-detail .detail-sleeve {
  width: 100%;
  align-self: stretch;
  max-height: none;
  aspect-ratio: 416 / 559;
  border-radius: calc(var(--radius-12) - 1px) 0 0 calc(var(--radius-12) - 1px);
  border: 0;
  border-inline-end: 1px solid var(--detail-edge);
  box-shadow: none;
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

.mobile.media-results-card,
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
  overflow: hidden;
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
