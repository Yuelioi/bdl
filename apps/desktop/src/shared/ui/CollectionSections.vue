<script setup lang="ts">
import type { VideoRequest } from '../utils/sourceMedia';
import { computed, onDeactivated, onUnmounted, ref, watch } from 'vue';
import type { LibraryContentSource, NormalizedGroup, NormalizedSourceTree } from '../api/dto';
import { groupPartIds } from '../features/parse/collectionSections';
import { useParseStore } from '../stores/parse';
import { useUiStore, type MediaListScope } from '../stores/ui';
import MediaCardGrid from './MediaCardGrid.vue';
import MediaListRow from './MediaListRow.vue';
import { usePhoneLayout } from './phoneLayout';
import MediaListHeading from './MediaListHeading.vue';
import UiCheckbox from './Checkbox.vue';
import VideoList from '../features/parse/VideoList.vue';
import UiPagination from './Pagination.vue';

const phone = usePhoneLayout();
const props = defineProps<{
  source: NormalizedSourceTree;
  folder?: LibraryContentSource;
  canOpenVideo?: boolean;
  disabled?: boolean;
  viewScope?: MediaListScope;
}>();
const emit = defineEmits<{ openVideo: [request: VideoRequest] }>();
const parse = useParseStore();
const ui = useUiStore();
const list = computed(() => ui.mediaListViews[props.viewScope ?? 'parse'] === 'list');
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
function checked(ids: string[]): boolean | 'indeterminate' {
  const count = ids.filter((id) => selected.value.has(id)).length;
  return count === 0 ? false : count === ids.length ? true : 'indeterminate';
}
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
</script>
<template>
  <section
    class="sections-view"
    :class="{ 'media-results-card': !!section, 'workspace-surface': !!section }"
    :aria-label="section ? '分组视频' : '合集分组'"
  >
    <div v-if="!section" class="directory-panel workspace-surface">
      <MediaListHeading title="合集目录" icon="i-tabler-folders" :view-scope="viewScope ?? 'parse'">
        <UiCheckbox
          select-all
          label="全选"
          :model-value="visibleSelection"
          :disabled="busy || selectingGroups || !selectableGroups.length"
          @update:model-value="toggleVisible"
        />
      </MediaListHeading>
      <MediaCardGrid label="合集目录" :compact="phone" :list="list">
        <MediaListRow
          v-for="group in groups"
          :key="group.id"
          illustration="合集"
          :title="group.title"
          :list="list"
          :cover="group.section_cover_url"
          :note="groupNote(group)"
          enter
          :selected="groupChecked(group)"
          :disabled="busy || selectingGroups"
          :selection-disabled="group.section_count === 0"
          @toggle="activate(group, true)"
          @open="activate(group, false)"
        />
      </MediaCardGrid>
    </div>
    <template v-else>
      <VideoList
        v-if="section.items.length"
        :key="section.id"
        class="min-h-0 flex-1"
        label="分组内容"
        :view-scope="viewScope"
        :source="source"
        :section="section.id"
        :page="page"
        :page-size="pageSize"
        :fallback-owner="folder?.owner_name"
        :disabled="busy"
        :can-open-video="canOpenVideo"
        @page="page = $event"
        @open-video="emit('openVideo', $event)"
      />
      <p v-else class="text-muted">这个分组暂无视频</p>
      <footer v-if="section.items.length > pageSize" class="media-list-footer">
        <UiPagination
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
}

</style>
