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
const singleCard = computed(() => isSingleVideo(props.source));
const hasSummary = computed(() => !singleCard.value && Boolean(props.source || props.folder));
</script>
<template>
  <div class="source-detail-layout" :class="{ 'single-card-layout': singleCard, 'has-summary': hasSummary }">
    <slot name="toolbar" />
    <section
      v-if="hasSummary"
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
  --detail-edge: var(--workspace-edge);
  --detail-rule: var(--workspace-edge);
  --detail-tint: transparent;
  --color-muted: var(--workspace-muted);

  container: detail-page / inline-size;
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

.source-detail-layout
  .source-detail-content
  > :deep(:is(.sections-view, .media-results-card, .source-media-list)) {
  min-height: clamp(7.5rem, var(--bdl-viewport-height) * 0.3, 12rem);
}


@container detail-page (width < 34rem) {
  .workspace-canvas .detail-card.collection-summary {
    grid-template-columns: clamp(5rem, 26cqi, 7rem) minmax(0, 1fr);
    gap: var(--space-10);
    padding: var(--space-8);
  }

  .workspace-canvas .detail-card.collection-summary > .detail-cover {
    aspect-ratio: 4 / 3;
  }

  .collection-info {
    gap: var(--space-4);
  }

  .parse-progress {
    gap: var(--space-4);
  }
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

:is(.source-detail-layout .source-media-list, .batch-media-list) {
  flex: 0 1 auto;
  max-height: 100%;
  overflow: hidden;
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
