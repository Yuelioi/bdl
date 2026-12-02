<script setup lang="ts">
import type { VideoRequest } from '../utils/sourceMedia';
import { computed, type Component, onDeactivated, onUnmounted, ref, watch } from 'vue';
import type { LibraryContentSource, NormalizedGroup, NormalizedItem, NormalizedSourceTree } from '../api/dto';
import { groupPartIds } from '../features/parse/collectionSections';
import { selectableParts } from '../features/parse/parseResultTree';
import { useParseStore } from '../stores/parse';
import MediaListRow from './MediaListRow.vue';
import CompactMediaRow from './CompactMediaRow.vue';
import SourceParseControls from '../features/parse/SourceParseControls.vue';
import UiCheckbox from './Checkbox.vue';
import SourceMediaList from './SourceMediaList.vue';
import UiPagination from './Pagination.vue';

const props = defineProps<{
  source: NormalizedSourceTree;
  folder?: LibraryContentSource;
  mobile?: boolean;
  pagination?: Component;
  canOpenVideo?: boolean;
  disabled?: boolean;
}>();
const emit = defineEmits<{ openVideo: [request: VideoRequest] }>();
const parse = useParseStore();
const section = computed(() => parse.activeCollectionSection);
const selected = computed(() => new Set(parse.activeSelection));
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
const rows = computed(() =>
  pageItems.value.map((item) => ({
    id: item.id,
    title: item.collection?.episode?.title || item.title,
    meta: item.owner_name ?? props.folder?.owner_name ?? undefined,
    partIds: partIds(item),
  })),
);
function toggleItem(id: string) {
  const row = rows.value.find((item) => item.id === id);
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
watch(() => props.source.source.id, resetView);
onDeactivated(resetView);
onUnmounted(resetView);

async function activate(group: NormalizedGroup, select: boolean) {
  if (busy.value) return;
  const id = props.source.source.id;
  const request = revision;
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
const selectableGroups = computed(() =>
  groups.value.filter((group) => (group.section_count ?? group.items.length) > 0),
);
const groupChecked = (group: NormalizedGroup) =>
  group.section_count != null && group.items.length < group.section_count
    ? groupPartIds(group).some((id) => selected.value.has(id)) && ('indeterminate' as const)
    : checked(groupPartIds(group));
const visibleSelection = computed(() => {
  if (section.value) return checked(visibleIds.value);
  const states = selectableGroups.value.map(groupChecked);
  return (
    states.length > 0 &&
    (states.every((state) => state === true) || (states.some(Boolean) && ('indeterminate' as const)))
  );
});
const selectingGroups = ref(false);
async function toggleVisible() {
  if (busy.value || selectingGroups.value) return;
  const id = props.source.source.id;
  if (section.value) return parse.togglePartIds(id, visibleIds.value);
  if (visibleSelection.value === true) return parse.clearSelection(id);
  const request = revision;
  selectingGroups.value = true;
  try {
    for (const group of selectableGroups.value) {
      if (request !== revision || parse.activeSourceId !== id) break;
      if (groupChecked(group) !== true) await activate(group, true);
    }
  } finally {
    selectingGroups.value = false;
  }
}
defineExpose({
  visibleSelection,
  toggleVisible,
  selectionBusy: computed(() => !!pending.value || selectingGroups.value),
});
</script>
<template>
  <section class="sections-view" :class="{ mobile, 'media-results-card': !!section }" :aria-label="section ? '分组视频' : '合集分组'">
    <SourceParseControls
      v-if="!mobile && parse.pacedParsingBySource[source.source.id]"
      :has-more="false"
      parsing-all
      :source-id="source.source.id"
      :stopping="parse.pacedParsingStopRequestedBySource[source.source.id]"
      @stop="parse.stopPacedParsing(source.source.id)"
    />
    <div v-if="!section" class="directory-panel" :class="{ 'catalog-panel catalog-groups': !mobile }">
      <div class="detail-list-heading">
        <h3><UIcon name="i-tabler-folders" aria-hidden="true" />合集目录</h3>
        <UiCheckbox
          label="全选"
          :model-value="visibleSelection"
          :disabled="busy || selectingGroups || !selectableGroups.length"
          @update:model-value="toggleVisible"
        />
      </div>
      <div v-if="!mobile && groups.length" class="catalog-labels" aria-hidden="true">
        <span class="catalog-name">合集名称</span><span class="catalog-quantity"><UIcon name="i-tabler-movie" aria-hidden="true" />视频数</span>
      </div>
      <div class="directory-rows" role="list" aria-label="合集目录">
        <template v-if="mobile">
          <CompactMediaRow
            v-for="group in groups"
            :key="group.id"
            :title="group.title"
            :cover="group.section_cover_url"
            role="listitem"
            fallback-icon="i-tabler-folders"
            :note="groupNote(group)"
            selectable
            separate-selection
            opens
            :selected="groupChecked(group)"
            :disabled="busy || selectingGroups"
            :selection-disabled="group.section_count === 0"
            @toggle="activate(group, true)"
            @activate="activate(group, false)"
          />
        </template>
        <template v-else>
          <MediaListRow
            v-for="group in groups"
            :key="group.id"
            catalog="group"
            :title="group.title"
            :cover="group.section_cover_url"
            :note="groupNote(group)"
            opens
            :selected="groupChecked(group) === true"
            :indeterminate="groupChecked(group) === 'indeterminate'"
            :disabled="busy || selectingGroups"
            :selection-disabled="group.section_count === 0"
            @toggle="activate(group, true)"
            @open="activate(group, false)"
          />
        </template>
      </div>
    </div>
    <template v-else>
      <div v-if="mobile" class="detail-list-heading">
        <h3><UIcon name="i-tabler-list-details" aria-hidden="true" />视频列表</h3>
        <UiCheckbox
          label="全选本页"
          :model-value="visibleSelection"
          :disabled="busy || !rows.length"
          @update:model-value="toggleVisible"
        />
      </div>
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
      <footer v-if="section.items.length > pageSize" class="media-list-footer">
        <component
          :is="pagination ?? UiPagination"
          v-model:page="page"
          :total="section.items.length"
          :items-per-page="pageSize"
          label="分组视频分页"
        />
      </footer>
    </template>
  </section>
</template>
<style scoped>
.sections-view,
.directory-panel {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.sections-view {
  max-height: 100%;
}

.directory-panel {
  overflow: hidden;
  border: 1px solid var(--detail-edge);
  border-radius: var(--radius-8);
  background: var(--color-surface);
}

.directory-rows {
  overflow: auto;
  min-height: 0;
}

.mobile.sections-view {
  overflow: hidden;
  border-radius: var(--radius-8);
}
</style>
