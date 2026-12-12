<script setup lang="ts">
import { computed, nextTick, onDeactivated, onBeforeUnmount, ref, watch } from 'vue';
import type { NormalizedSourceTree } from '../../api/dto';
import type { VideoRequest } from '../../utils/sourceMedia';
import { useParseStore } from '../../stores/parse';
import type { MediaListScope } from '../../stores/ui';
import SourceMediaList from '../../ui/SourceMediaList.vue';
import UiButton from '../../ui/Button.vue';
import UiDialog from '../../ui/Dialog.vue';
import VideoSelectionDialog from './VideoSelectionDialog.vue';
import { orderedRows, sorts, videoRows, type VideoSort } from './videoList';

defineOptions({ inheritAttrs: false });
const props = defineProps<{
  source: NormalizedSourceTree;
  section?: string;
  page?: number;
  pageSize?: number;
  total?: number;
  label?: string;
  fallbackOwner?: string | null;
  disabled?: boolean;
  canOpenVideo?: boolean;
  viewScope?: MediaListScope;
}>();
const emit = defineEmits<{ openVideo: [request: VideoRequest]; page: [page: number] }>();
const parse = useParseStore();
const id = computed(() => props.source.source.id);
const scope = computed(() => props.section ?? '');
const remote = computed(() => !props.section && props.source.groups.find((g) => g.page)?.page);
watch(
  [id, () => parse.sourceEpochById[id.value]],
  () => {
    if (!remote.value) return;
    const size = remote.value.page_size;
    const cache = (parse.pageItemsBySource[id.value] ??= {});
    if (Object.keys(cache).length) return;
    const ids = props.source.groups.flatMap((group) => group.items.map((item) => item.id));
    for (let start = 0; start < ids.length; start += size) cache[1 + start / size] = ids.slice(start, start + size);
  },
  { immediate: true },
);
const pages = computed(() => parse.pageItemsBySource[id.value] ?? {});
const sort = computed(() => parse.videoSorts[id.value]?.[scope.value] ?? 'original');
const rows = computed(() => orderedRows(videoRows(props.source, pages.value, props.section), sort.value));
const byNumber = computed(() => new Map(rows.value.map((row) => [row.number, row])));
const available = computed(() => new Set(byNumber.value.keys()));
const total = computed(() =>
  Math.max(
    props.total ?? (remote.value ? (props.source.source.total_count ?? 0) : 0),
    rows.value.reduce((max, row) => Math.max(max, row.number), 0),
  ),
);
const partial = computed(
  () => !props.section && props.source.source.has_more && (!remote.value || !props.source.source.total_count),
);
const visible = computed(() => {
  if (!props.page || !props.pageSize) return rows.value;
  const start = (props.page - 1) * props.pageSize;
  const end = start + props.pageSize;
  if (sort.value === 'original') return rows.value.filter((row) => row.number > start && row.number <= end);
  return rows.value.slice(start, end);
});
const selected = computed(() => new Set(parse.selectionBySource[id.value] ?? []));
const checked = computed(() =>
  rows.value.filter((row) => row.partIds.every((part) => selected.value.has(part))).map((row) => row.number),
);
const choosing = ref(false);
const pendingSort = ref<VideoSort | null>(null);
const busy = ref(false);
const error = ref('');
const status = ref('');
let revision = 0;
let loadingSource: string | undefined;
let anchor: number | undefined;

function cancel() {
  revision++;
  if (busy.value && loadingSource) void parse.stopPacedParsing(loadingSource);
  loadingSource = undefined;
  busy.value = false;
  status.value = error.value = '';
  choosing.value = false;
  pendingSort.value = null;
}
watch([id, scope], () => {
  cancel();
  anchor = undefined;
});
onDeactivated(cancel);
onBeforeUnmount(cancel);

async function load(numbers: Iterable<number> | null, done: () => void) {
  if (busy.value) return;
  const request = ++revision;
  const source = id.value;
  const epoch = parse.sourceEpochById[source];
  const current = () => request === revision && id.value === source && parse.sourceEpochById[source] === epoch;
  busy.value = true;
  error.value = '';
  try {
    if (!numbers && partial.value) {
      loadingSource = source;
      status.value = '正在加载剩余视频…';
      if ((await parse.parseAllPages(source)) !== 'completed') throw new Error('未能加载全部视频，请重试。');
    } else if (remote.value) {
      const size = remote.value.page_size;
      const needed = new Set<number>();
      if (numbers) {
        for (const n of numbers) if (!available.value.has(n)) needed.add(Math.ceil(n / size));
      } else {
        for (let page = 1; page <= Math.ceil(total.value / size); page++) if (!pages.value[page]) needed.add(page);
      }
      for (const page of needed) {
        loadingSource = source;
        status.value = '正在加载第 ' + page + ' 页…';
        if ((await parse.loadPage(source, page)) === null) throw new Error('第 ' + page + ' 页加载失败，请重试。');
        if (!current()) return;
      }
    }
    await nextTick();
    if (current()) done();
  } catch (reason) {
    if (current()) error.value = reason instanceof Error ? reason.message : String(reason);
  } finally {
    if (request === revision) {
      loadingSource = undefined;
      busy.value = false;
      status.value = '';
    }
  }
}
function changeSort(value: VideoSort) {
  (parse.videoSorts[id.value] ??= {})[scope.value] = value;
  anchor = undefined;
  pendingSort.value = null;
  emit('page', 1);
}
function requestSort(value: VideoSort) {
  error.value = '';
  if (value !== 'original' && (partial.value || rows.value.length < total.value)) pendingSort.value = value;
  else changeSort(value);
}
const menu = computed(() => {
  const items = (Object.keys(sorts) as VideoSort[]).map((value) => ({
    label: sorts[value],
    type: 'checkbox' as const,
    checked: sort.value === value,
    onSelect: () => requestSort(value),
  }));
  return [items.slice(0, 2), items.slice(2, 4), items.slice(4, 6), items.slice(6)];
});
function replace(numbers: Set<number>) {
  const next = new Set(selected.value);
  for (const row of rows.value) for (const part of row.partIds) next.delete(part);
  for (const n of numbers) {
    const row = byNumber.value.get(n);
    if (!row) throw new Error('未找到序号 ' + n + '，请检查列表后重试。');
    for (const part of row.partIds) next.add(part);
  }
  parse.selectPartIds(id.value, [...next], 'replace');
}
function toggle(rowId: string, shift: boolean) {
  if (props.disabled || busy.value) return;
  const row = visible.value.find((item) => item.id === rowId);
  if (!row) return;
  if (shift && anchor != null && byNumber.value.has(anchor)) {
    const next = new Set(checked.value);
    const first = anchor;
    if (sort.value === 'original') {
      for (let n = Math.min(first, row.number); n <= Math.max(first, row.number); n++) next.add(n);
    } else {
      const start = rows.value.findIndex((item) => item.number === first),
        end = rows.value.indexOf(row);
      for (const item of rows.value.slice(Math.min(start, end), Math.max(start, end) + 1)) next.add(item.number);
    }
    void load(next, () => replace(next));
  } else {
    anchor = row.number;
    parse.togglePartIds(id.value, row.partIds);
  }
}
function apply(numbers: Set<number>) {
  void load(numbers, () => {
    replace(numbers);
    anchor = undefined;
    choosing.value = false;
  });
}
function finishSort() {
  const value = pendingSort.value;
  if (value)
    void load(null, () => {
      if (partial.value || rows.value.length < total.value) throw new Error('列表尚未加载完整，已保留原顺序。');
      changeSort(value);
    });
}
</script>

<template>
  <SourceMediaList
    v-bind="$attrs"
    :source="source"
    :rows="visible"
    :view-key="JSON.stringify([id, scope, page, sort])"
    :view-scope="viewScope"
    :compact="source.source.kind === 'video'"
    :label="label"
    :fallback-owner="fallbackOwner"
    :selected-ids="parse.selectionBySource[id] ?? []"
    :can-open-video="canOpenVideo"
    :disabled="disabled || busy"
    @open-video="emit('openVideo', $event)"
    @toggle="toggle"
  >
    <template #tools>
      <UDropdownMenu :items="menu" :content="{ align: 'end' }">
        <UiButton size="compact" variant="ghost" class="sort-trigger" :class="{ 'sort-active': sort !== 'original' }" :disabled="disabled || busy" aria-label="排序" :title="sorts[sort]">
          <UIcon name="i-tabler-arrows-sort" />
          <span class="sort-label">{{ sort === 'original' ? '排序' : sorts[sort] }}<UIcon name="i-tabler-chevron-down" /></span>
        </UiButton>
      </UDropdownMenu>
      <UiButton
        size="compact"
        variant="secondary"
        :class="{ 'has-selection': checked.length }"
        :disabled="disabled || busy"
        @click="
          error = '';
          choosing = true;
        "
      >
        <UIcon name="i-tabler-list-check" />选择{{ checked.length ? ' (' + checked.length + ')' : '' }}
      </UiButton>
      <span v-if="!choosing && !pendingSort && (status || error)" role="status" class="text-xs">{{
        error || status
      }}</span>
    </template>
  </SourceMediaList>
  <VideoSelectionDialog
    v-model="choosing"
    :total="total"
    :selected="checked"
    :page="visible.map((row) => row.number)"
    :paged="!!page && !!pageSize && total > pageSize"
    :available="available"
    :partial="partial"
    :busy="busy"
    :status="status"
    :error="error"
    @edit="error = ''"
    @cancel="cancel"
    @apply="apply"
    @load-all="(fill) => load(null, () => fill(available))"
  />
  <UiDialog
    :model-value="!!pendingSort"
    title="加载后排序"
    size="compact"
    workspace-icon="i-tabler-arrows-sort"
    :dismissible="!busy"
    :show-close="!busy"
    @update:model-value="cancel"
  >
    <p class="text-sm" role="status">
      {{
        error ||
        status ||
        '按「' + (pendingSort && sorts[pendingSort]) + '」排列需要先加载剩余视频。已选视频和封面序号会保留。'
      }}
    </p>
    <template #footer>
      <UiButton variant="secondary" @click="cancel">{{ busy ? '停止' : '取消' }}</UiButton>
      <UiButton :disabled="busy" @click="finishSort">加载并排序</UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.sort-label {
  display: inline-flex;
  align-items: center;
  gap: inherit;
}

@container media-heading (max-width: 21rem) {
  .ui-button.sort-trigger {
    padding-inline: 0;
    width: 2rem;
    font-size: 1rem;
  }

  .sort-trigger.sort-active {
    color: var(--color-accent-strong);
    background: var(--color-accent-faint);
  }

  .sort-label {
    display: none;
  }
}

.ui-button.has-selection {
  color: var(--color-accent-strong);
  background: var(--color-accent-faint);
  border-color: var(--color-accent);
}
</style>
