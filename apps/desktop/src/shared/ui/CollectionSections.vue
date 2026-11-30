<script setup lang="ts">
import ContentTypeBadge from './ContentTypeBadge.vue';
import { originalTitle } from '../utils/sourceMedia';
import type { VideoRequest } from '../utils/sourceMedia';
import { computed, type Component, onDeactivated, onUnmounted, ref, watch } from 'vue';
import type { LibraryContentSource, NormalizedGroup, NormalizedItem, NormalizedSourceTree } from '../api/dto';
import { groupPartIds } from '../features/parse/collectionSections';
import { selectableParts } from '../features/parse/parseResultTree';
import { useParseStore } from '../stores/parse';
import { coverUrl } from '../utils/coverUrl';
import AuthorLabel from './AuthorLabel.vue';
import CompactMediaRow from './CompactMediaRow.vue';
import SourceParseControls from '../features/parse/SourceParseControls.vue';
import UiCheckbox from './Checkbox.vue';
import SourceMediaList from './SourceMediaList.vue';
import UiPagination from './Pagination.vue';

const props = defineProps<{
  source: NormalizedSourceTree;
  folder?: LibraryContentSource;
  mobile?: boolean;
  managing?: boolean;
  pagination?: Component;
  backLabel?: string;
  canOpenVideo?: boolean;
  disabled?: boolean;
}>();
const emit = defineEmits<{ back: []; openVideo: [request: VideoRequest] }>();
const parse = useParseStore();
const section = computed(() => parse.activeCollectionSection);
const selected = computed(() => new Set(parse.activeSelection));
const failedCovers = ref<string[]>([]);
const failedHeaderCover = ref<string | null>(null);
const pending = ref<string | null>(null);
const busy = computed(() => !!pending.value || props.disabled);
const groups = computed(() => props.source.groups.filter((g) => g.kind === 'collection_section' || g.items.length));
const page = computed({
  get: () => parse.sectionViews[props.source.source.id]?.page ?? 1,
  set: (value: number) => {
    const view = parse.sectionViews[props.source.source.id];
    if (view) view.page = value;
  },
});
const pageSize = 20;
const pageItems = computed(() => section.value?.items.slice((page.value - 1) * pageSize, page.value * pageSize) ?? []);
const partIds = (item: NormalizedItem) => selectableParts(item, 'collection').map((part) => part.id);
const rows = computed(() => pageItems.value.map(item => ({
  id: item.id, title: item.collection?.episode?.title || item.title, meta: item.owner_name ?? props.folder?.owner_name ?? undefined, partIds: partIds(item),
})));
function toggleItem(id: string) {
  const row = rows.value.find(item => item.id === id);
  if (row) parse.togglePartIds(props.source.source.id, row.partIds);
}
function checked(ids: string[]): boolean | 'indeterminate' {
  const count = ids.filter((id) => selected.value.has(id)).length;
  return count === 0 ? false : count === ids.length ? true : 'indeterminate';
}
const visibleIds = computed(() => pageItems.value.flatMap(partIds));
let revision = 0;
function resetView() {
  revision++;
  pending.value = null;
}
watch(
  () => props.source.source.id,
  () => {
    resetView();
    failedCovers.value = [];
  },
);
onDeactivated(resetView);
onUnmounted(resetView);

async function activate(group: NormalizedGroup, select: boolean) {
  if (busy.value) return;
  const id = props.source.source.id;
  const request = ++revision;
  pending.value = group.id;
  try {
    if (
      group.kind === 'collection_section' &&
      group.section_count != null &&
      group.items.length < group.section_count
    ) {
      if (!(await parse.loadSection(id, group.id))) return;
    } else if (group.kind !== 'collection_section' && props.source.source.has_more) {
      if ((await parse.parseAllPages(id)) !== 'completed') return;
    }
    if (request !== revision || parse.activeSourceId !== id) return;
    const resolved = parse.sources[id]?.groups.find((g) => g.id === group.id);
    if (!resolved) return;
    if (select) parse.togglePartIds(id, groupPartIds(resolved));
    else parse.enterCollectionSection(id, group.id);
  } finally {
    if (request === revision) pending.value = null;
  }
}
function groupNote(group: NormalizedGroup) {
  if (pending.value === group.id) return '正在加载…';
  if (group.section_count == null && props.source.source.has_more) return '已加载 ' + group.items.length + ' 个视频';
  return (group.section_count ?? group.items.length) + ' 个视频';
}
const selectableGroups = computed(() => groups.value.filter(group => (group.section_count ?? group.items.length) > 0));
const groupChecked = (group: NormalizedGroup) => group.section_count != null && group.items.length < group.section_count
  ? groupPartIds(group).some(id => selected.value.has(id)) && 'indeterminate' as const
  : checked(groupPartIds(group));
const visibleSelection = computed(() => {
  if (section.value) return checked(visibleIds.value);
  const states = selectableGroups.value.map(groupChecked);
  return states.length > 0 && (states.every(state => state === true) || (states.some(Boolean) && 'indeterminate' as const));
});
const selectingGroups = ref(false);
async function toggleVisible() {
  if (busy.value || selectingGroups.value) return;
  const id = props.source.source.id;
  if (section.value) return parse.togglePartIds(id, visibleIds.value);
  if (visibleSelection.value === true) return parse.clearSelection(id);
  selectingGroups.value = true;
  try {
    for (const group of selectableGroups.value) {
      if (parse.activeSourceId !== id || !props.managing) break;
      if (groupChecked(group) !== true) await activate(group, true);
    }
  } finally {
    selectingGroups.value = false;
  }
}
defineExpose({ visibleSelection, toggleVisible, selectionBusy: computed(() => !!pending.value || selectingGroups.value) });
const title = computed(() => section.value?.title ?? originalTitle(props.source.source.title, '系列'));
const headerCover = computed(() =>
  coverUrl(
    section.value ? section.value.section_cover_url : (props.source.source.cover_url ?? props.folder?.cover_url),
  ),
);
</script>
<template>
  <section class="sections-view" :class="{ mobile }" :aria-label="section ? '分组视频' : '合集分组'">
    <header v-if="!mobile" class="sections-heading">
      <UButton
        v-if="backLabel"
        variant="ghost"
        color="neutral"
        icon="i-tabler-arrow-left"
        size="xs"
        :title="backLabel"
        :aria-label="section ? '返回系列' : backLabel"
        @click="emit('back')"
      />
      <span v-if="!mobile" class="sections-cover">
        <img
          v-if="headerCover && headerCover !== failedHeaderCover"
          :src="headerCover"
          alt=""
          referrerpolicy="no-referrer"
          @error="failedHeaderCover = headerCover"
        />
        <UIcon v-else name="i-tabler-folders" aria-hidden="true" />
      </span>
      <div class="min-w-0 flex-1">
        <div class="flex min-w-0 items-center gap-2">
          <h2 class="truncate" :title="title">{{ title }}</h2>
          <ContentTypeBadge :type="section ? '合集' : '系列'" />
        </div>
        <div class="sections-meta">
          <AuthorLabel
            v-if="!section && folder?.owner_name"
            :name="folder.owner_name"
            :avatar="folder.owner_avatar_url"
          />
          <span v-if="!section">{{ groups.length }} 个合集</span>
          <span v-if="section || source.source.total_count != null"
            >共 {{ section ? section.items.length : source.source.total_count }} 个视频</span
          >
        </div>
      </div>
      <SourceParseControls
v-if="parse.pacedParsingBySource[source.source.id]" :has-more="false" parsing-all
        :source-id="source.source.id" :stopping="parse.pacedParsingStopRequestedBySource[source.source.id]"
        @stop="parse.stopPacedParsing(source.source.id)" />
    </header>
    <div v-if="!section" class="section-directory">
      <template v-if="mobile">
        <CompactMediaRow
v-for="group in groups" :key="group.id" :title="group.title" :cover="group.section_cover_url"
          fallback-icon="i-tabler-folders" :note="groupNote(group)" :selectable="managing" opens
          :selected="groupChecked(group)" :disabled="busy || selectingGroups" :selection-disabled="group.section_count === 0"
          @toggle="activate(group, true)" @activate="activate(group, false)" />
      </template>
      <template v-else>
      <article v-for="group in groups" :key="group.id" class="section-card">
        <UiCheckbox
          compact
          on-cover
          :label="'选择 ' + group.title"
          :model-value="checked(groupPartIds(group))"
          :disabled="busy || group.section_count === 0"
          @update:model-value="activate(group, true)"
        />
        <button
          type="button"
          class="section-enter"
          :disabled="busy"
          :aria-label="'进入 ' + group.title"
          @click="activate(group, false)"
        >
          <span class="section-thumb">
            <ContentTypeBadge v-if="!mobile" type="合集" cover />
            <img
              v-if="coverUrl(group.section_cover_url) && !failedCovers.includes(group.id)"
              :src="coverUrl(group.section_cover_url)!"
              referrerpolicy="no-referrer"
              alt=""
              loading="lazy"
              @error="failedCovers.push(group.id)"
            />
            <UIcon v-else name="i-tabler-folders" />
          </span>
          <span class="section-copy">
            <strong class="truncate">{{ group.title }}</strong>
            <small>{{ groupNote(group) }}</small>
          </span>
          <UIcon name="i-tabler-chevron-right" class="section-arrow" />
        </button>
      </article>
      </template>
    </div>
    <template v-else>
      <slot
        v-if="rows.length"
        name="videos"
        :rows="rows"
        :toggle="toggleItem"
        :page="page"
        :selection="checked(visibleIds)"
        :toggle-all="() => parse.togglePartIds(source.source.id, visibleIds)"
      >
        <SourceMediaList
          :key="page"
          class="min-h-0 flex-1"
          label="分组内容"
          selection-label="全选本页"
          hide-selection-count
          :source="source"
          :rows="rows"
          :selected-ids="parse.activeSelection"
          :fallback-owner="folder?.owner_name"
          :disabled="busy"
          :can-open-video="canOpenVideo"
          @toggle="toggleItem"
          @toggle-all="parse.togglePartIds(source.source.id, visibleIds)"
          @open-video="emit('openVideo', $event)"
        />
      </slot>
      <p v-else class="text-muted">这个分组暂无视频</p>
      <component
        :is="pagination ?? UiPagination"
        v-if="section.items.length > pageSize"
        v-model:page="page"
        :total="section.items.length"
        :items-per-page="pageSize"
        label="分组视频分页"
      />
    </template>
  </section>
</template>
<style scoped>
.sections-view {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  gap: var(--space-12);
  overflow: hidden;
}

.sections-heading {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  padding-block: var(--space-8) var(--space-16);
  border-bottom: 1px solid var(--color-border);
}

.sections-heading > .mobile-icon-button {
  align-self: flex-start;
}

.sections-heading h2 {
  font-size: var(--font-16);
  font-weight: 600;
}

.sections-cover {
  display: grid;
  flex: none;
  place-items: center;
  overflow: hidden;
  background: var(--color-inset);
  color: var(--color-muted);
  width: 6rem;
  aspect-ratio: 16/9;
  object-fit: cover;
  border-radius: var(--radius-6);
}

.sections-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-8);
  margin-top: 0.25rem;
  font-size: var(--font-12);
  color: var(--color-muted);
}

.section-directory {
  flex: 1;
  min-height: 0;
  overflow: auto;
  scrollbar-gutter: stable;
  padding-inline-end: var(--space-8);
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 21rem), 1fr));
  grid-auto-rows: max-content;
  align-content: start;
  gap: var(--space-8) var(--space-16);
}

.section-card,
.section-enter {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  min-width: 0;
}

.section-card {
  position: relative;
  padding: var(--space-8);

  --check-inset: calc(var(--space-8) + 0.375rem);

  background: var(--color-inset);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-8);
}

.section-card:focus-within,
.section-card:hover {
  background: var(--color-hover-surface);
}

.section-enter {
  flex: 1;
  padding: 0;
  text-align: start;
}

.section-enter:focus-visible {
  outline: 1px solid var(--color-accent);
  outline-offset: -1px;
  border-radius: var(--radius-6);
}

.section-thumb {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  width: clamp(4.5rem, 14vw, 6.5rem);
  aspect-ratio: 16/9;
  overflow: hidden;
  border-radius: var(--radius-6);
  background: var(--color-inset);
  color: var(--color-muted);
}

.sections-cover img,
.section-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.section-copy {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
  flex: 1;
  font-size: var(--font-14);
}

.section-copy small,
.section-arrow {
  color: var(--color-muted);
}

.section-copy small {
  font-size: var(--font-12);
}

.section-arrow {
  flex: none;
}

.mobile.sections-view {
  gap: var(--space-4);
}

.mobile .sections-heading {
  padding-block: var(--space-4);
}

.mobile .section-directory {
  grid-template-columns: repeat(auto-fit, minmax(min(15rem, 100%), 1fr));
  gap: 0 var(--space-8);
  scrollbar-gutter: auto;
  padding: var(--space-4) 0;
}

.section-thumb :deep(.content-type.on-cover) {
  inset: auto var(--space-4) var(--space-4) auto;
}

.section-card > .on-cover {
  min-height: 1rem;
}
</style>
