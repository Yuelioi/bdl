<script setup lang="ts">
import { computed, nextTick, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import type { TaskActionKind, TransferTaskView } from '../../stores/transferView';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import MediaFactBadge from '../../ui/MediaFactBadge.vue';
import { formatDuration } from '../../utils/duration';
import { useShortLandscape } from '../../ui/phoneLayout';
import MediaListHeading from '../../ui/MediaListHeading.vue';
import UiCheckbox from '../../ui/Checkbox.vue';
import SelectionMark from '../../ui/SelectionMark.vue';
import UiIconButton from '../../ui/IconButton.vue';
import UiProgressBar from '../../ui/ProgressBar.vue';
import UiStatusBadge from '../../ui/StatusBadge.vue';
import CardEnterIcon from '../../ui/CardEnterIcon.vue';
import { calculateVirtualWindow } from '../../utils/virtualWindow';
import type { TransferTaskRow } from './useTransferPage';

const props = withDefaults(
  defineProps<{
    rows: TransferTaskRow[];
    selectedTaskIds: string[];
    phone?: boolean;
    loading?: boolean;
    mode?: 'transfer' | 'completed';
    list?: boolean;
  }>(),
  { loading: false, mode: 'transfer' },
);
const emit = defineEmits<{
  inspectTask: [taskId: string];
  toggleTaskSelection: [taskId: string];
  toggleVisibleSelection: [taskIds: string[], selected: boolean];
  taskAction: [taskId: string, action: Exclude<TaskActionKind, 'none'>];
  openContextMenu: [taskId: string, event: MouseEvent];
  visibleTasks: [taskIds: string[]];
}>();
const visibleIds = computed(() => props.rows.map((row) => row.id));
const selected = computed(() => new Set(props.selectedTaskIds));
const selection = computed<boolean | 'indeterminate'>(() => {
  const count = visibleIds.value.filter((id) => selected.value.has(id)).length;
  return count === 0 ? false : count === visibleIds.value.length ? true : 'indeterminate';
});
const scrollOffset = ref(0);
const viewportSize = ref(600);
const shortLandscape = useShortLandscape();
const narrow = ref(false);
const compact = computed(() => narrow.value || shortLandscape.value);
// Use the same rem measurement for virtual offsets and CSS row sizes.
const rem = ref(16);
const rowStride = computed(() => {
  if (props.list) return 3 * rem.value;
  if (!compact.value) return 7.25 * rem.value;
  return Math.max(3.75 * rem.value, Math.min(4.125 * rem.value, Math.floor(viewportSize.value / 6)));
});
const scrollElement = ref<HTMLElement | null>(null);
watch([() => props.list, rowStride], async ([list, stride], [previousList, previousStride]) => {
  if (list === previousList || !scrollElement.value) return;
  const first = Math.floor(scrollElement.value.scrollTop / previousStride);
  await nextTick();
  if (!scrollElement.value) return;
  scrollElement.value.scrollTop = first * stride;
  scrollOffset.value = scrollElement.value.scrollTop;
});
let resizeObserver: ResizeObserver | undefined;
onMounted(() => {
  if (!scrollElement.value || typeof ResizeObserver === 'undefined') return;
  resizeObserver = new ResizeObserver(() => {
    if (scrollElement.value?.clientWidth) {
      viewportSize.value = scrollElement.value.clientHeight;
      rem.value = parseFloat(getComputedStyle(document.documentElement).fontSize);
      narrow.value = scrollElement.value.clientWidth <= 28 * rem.value;
    }
  });
  resizeObserver.observe(scrollElement.value);
});
onBeforeUnmount(() => {
  resizeObserver?.disconnect();
});
const taskWindow = computed(() =>
  calculateVirtualWindow(props.rows.length, scrollOffset.value, viewportSize.value, rowStride.value),
);
const renderedViews = computed(() =>
  props.rows.slice(taskWindow.value.start, taskWindow.value.end).map((row, offset) => ({
    view: row.view.value,
    index: taskWindow.value.start + offset,
  })),
);
const updateViewport = (event: Event) => {
  const element = event.currentTarget as HTMLElement;
  scrollOffset.value = element.scrollTop;
  viewportSize.value = element.clientHeight;
};
watch(
  () => renderedViews.value.map(({ view }) => `${view.id}:${view.isCompleted}`).join('\n'),
  () =>
    emit(
      'visibleTasks',
      renderedViews.value.map(({ view }) => view.id),
    ),
  { immediate: true },
);
const hasProgress = (view: TransferTaskView) =>
  ['downloading', 'paused'].includes(view.statusBadge) && view.stageProgressLabel !== '';
const showStatus = (view: TransferTaskView) => props.mode !== 'completed' || view.statusBadge !== 'done';
</script>

<template>
  <section class="transfer-table" :class="{ 'compact-tasks': compact && !list, 'text-tasks': list }" aria-label="传输任务">
    <MediaListHeading title="传输列表">
      <slot name="tools" />
      <UiCheckbox
        v-if="rows.length"
        select-all
        :model-value="selection"
        :label="phone ? '全选' : '全选当前列表'"
        :disabled="loading"
        @update:model-value="emit('toggleVisibleSelection', visibleIds, selection !== true)"
      />
    </MediaListHeading>
    <div
      ref="scrollElement"
      class="transfer-scroll"
      :role="rows.length ? 'list' : undefined"
      aria-label="传输任务"
      @scroll="updateViewport"
    >
      <slot v-if="!rows.length" name="empty" />
      <div
        v-else
        class="virtual-task-list"
        :style="{ height: `${taskWindow.totalSize}px`, '--task-stride': `${rowStride}px` }"
      >
        <article
          v-for="row in renderedViews"
          :key="row.view.id"
          class="task-table-row"
          :class="[list ? 'compact-media-row' : 'catalog-tile', { selected: selected.has(row.view.id) }]"
          :style="{ transform: `translateY(${row.index * rowStride}px)` }"
          :aria-posinset="row.index + 1"
          :aria-setsize="rows.length"
          role="listitem"
          @contextmenu.prevent="!phone && emit('openContextMenu', row.view.id, $event)"
        >
          <button
            type="button"
            class="task-select"
            role="checkbox"
            :aria-checked="selected.has(row.view.id)"
            :aria-label="'选择 ' + row.view.displayTitle"
            :title="row.view.displayTitle"
            :disabled="loading"
            @click="emit('toggleTaskSelection', row.view.id)"
          ></button>
          <SelectionMark v-if="list || selected.has(row.view.id)" :checked="selected.has(row.view.id)" :corner="!list" />
          <div v-if="!list" class="task-cover">
            <MediaArtwork show-fallback-icon :src="row.view.coverUrl" sleeve="corner" illustration="单集" />
            <button
              v-if="!compact && !row.view.isCompleted && row.view.sourceUrl"
              type="button"
              class="cover-source"
              :disabled="loading"
              :aria-label="'在 B 站打开 ' + row.view.displayTitle"
              title="在 B 站打开"
              @click="emit('taskAction', row.view.id, 'open_source')"
            >
              <UIcon name="i-tabler-external-link" aria-hidden="true" />
            </button>
          </div>
          <div class="task-content" :class="{ 'has-progress': !list && hasProgress(row.view) }">
            <h3 class="task-file-title">{{ row.view.displayTitle }}</h3>
            <div v-if="compact || list" class="task-meta">
              <span v-if="showStatus(row.view)">{{ row.view.statusLabel }}</span>
              <span v-if="hasProgress(row.view)">{{ row.view.progressLabel }}</span>
              <span v-if="row.view.speedLabel !== '--'">{{ row.view.speedLabel }}</span>
              <span v-else-if="row.view.statusBadge === 'error' && row.view.issueLabel !== '-'" class="task-issue">{{ row.view.issueLabel }}</span>
              <span v-else-if="!list && row.view.qualityLabel">{{ row.view.qualityLabel }}</span>
              <span v-if="row.view.isCompleted && row.view.sizeLabel !== '--'">{{ row.view.sizeLabel }}</span>
            </div>
            <div v-else class="task-facts">
              <UiStatusBadge
                v-if="showStatus(row.view)"
                :status="row.view.statusBadge"
                >{{ row.view.statusLabel }}</UiStatusBadge
              >
              <MediaFactBadge v-if="row.view.qualityLabel" kind="quality" :value="row.view.qualityLabel" />
              <MediaFactBadge
                v-if="row.view.durationSeconds && row.view.durationSeconds > 0"
                kind="duration"
                :value="formatDuration(row.view.durationSeconds)"
              />
              <MediaFactBadge
                v-if="mode === 'completed' && row.view.sizeLabel !== '--'"
                kind="size"
                :value="row.view.sizeLabel"
              />
              <span
                v-if="!['-', '任务失败', row.view.statusLabel].includes(row.view.issueLabel)"
                class="task-issue"
                :title="row.view.issueLabel"
                >{{ row.view.issueLabel }}</span
              >
            </div>
            <div v-if="!list && hasProgress(row.view)" class="task-progress">
              <UiProgressBar :value="row.view.progressValue" /><span v-if="!compact">{{ row.view.progressLabel }}</span>
              <span v-if="!compact && row.view.speedLabel !== '--'" class="task-speed"
                ><UIcon name="i-tabler-download" aria-hidden="true" />{{ row.view.speedLabel }}</span
              >
              <span v-if="!compact && row.view.sizeLabel !== '--'">{{ row.view.sizeLabel }}</span>
            </div>
          </div>
          <div class="task-actions">
            <UiIconButton
              v-if="row.view.primaryAction !== 'none'"
              :icon="row.view.primaryActionIcon"
              :label="row.view.primaryActionLabel"
              variant="ghost"
              size="compact"
              :disabled="loading"
              @click="emit('taskAction', row.view.id, row.view.primaryAction)"
            />
            <UiIconButton
              v-if="row.view.secondaryActions.some((action) => action.kind === 'open_dir')"
              icon="folder"
              label="打开文件夹"
              variant="ghost"
              size="compact"
              :disabled="loading"
              @click="emit('taskAction', row.view.id, 'open_dir')"
            />
            <button
              type="button"
              class="task-enter"
              :aria-label="'进入 ' + row.view.displayTitle"
              title="任务详情"
              :disabled="loading"
              @click="emit('inspectTask', row.view.id)"
            >
              <CardEnterIcon />
            </button>
          </div>
        </article>
      </div>
    </div>
  </section>
</template>
<style scoped>
.transfer-table {
  min-width: 0;
  min-height: 0;
  flex: 1;
  container: transfer-table / inline-size;
  display: flex;
  flex-direction: column;
}

.transfer-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 var(--space-12) var(--space-12);
  scrollbar-gutter: stable;
}

.transfer-scroll:has(> .ui-empty-state) {
  display: grid;
  place-items: center;
}

.virtual-task-list {
  position: relative;
  min-width: 0;
}

.task-table-row {
  position: absolute;
  inset: 0 0 auto;
  height: calc(var(--task-stride) - 0.625rem);
  display: grid;
  grid-template-columns: clamp(5.5rem, 15cqi, 8rem) minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-12);
  padding: 0.5rem 0.875rem 0.5rem 0.5rem;
}

.task-enter {
  border-radius: 50%;
  cursor: pointer;
}

.task-enter:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: 2px;
}

.task-select {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  border-radius: inherit;
  cursor: pointer;
}

.task-select:focus-visible {
  outline: 2px solid var(--color-focus-outline);
  outline-offset: -1px;
}

.task-cover {
  position: relative;
  width: 100%;
  height: 100%;
  display: grid;
  min-width: 0;
  border-radius: var(--tile-cover-radius);
  overflow: hidden;
  pointer-events: none;
}

.task-cover .media-artwork {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.cover-source {
  position: absolute;
  left: 0.25rem;
  bottom: 0.25rem;
  display: grid;
  place-items: center;
  width: 1.625rem;
  height: 1.625rem;
  border: 1px solid rgb(255 255 255 / 48%);
  border-radius: 50%;
  background: rgb(23 19 29 / 66%);
  color: white;
  font-size: 0.8125rem;
  cursor: pointer;
  pointer-events: auto;
}

.cover-source:is(:hover, :focus-visible) {
  background: var(--color-accent-strong);
}

.task-content {
  align-self: stretch;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  min-width: 0;
  pointer-events: none;
}

.task-file-title,
.task-issue {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.task-file-title {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  margin: 0 0 auto;
  max-width: 100%;
  white-space: normal;
  overflow-wrap: anywhere;
  font-weight: 600;
  font-size: var(--font-16);
  line-height: 1.35;
  color: var(--color-text-strong);
}

.task-facts,
.task-progress,
.task-actions,
.task-speed {
  display: flex;
  align-items: center;
}

.task-facts,
.task-progress {
  min-width: 0;
  gap: var(--space-8);
  color: var(--workspace-muted);
  font-size: var(--font-12);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.task-facts :deep(.status-badge) {
  flex: none;
  height: 1.25rem;
  padding-inline: var(--space-6);
  border-radius: 999px;
  font-weight: 500;
}

.task-facts :deep(.status-paused) {
  background: var(--color-inset);
  color: var(--color-muted);
}

.task-issue {
  color: var(--color-danger);
}

.task-speed {
  gap: var(--space-4);
  color: var(--color-text);
}

.task-progress :deep(.progress-track) {
  flex: 0 1 10rem;
  min-width: 1.5rem;
  height: 0.3125rem;
}

.task-actions {
  position: relative;
  gap: 0.375rem;
  align-self: end;
}

.task-actions :deep(.ui-icon-button) {
  position: relative;
  width: 2rem;
  height: 2rem;
  border: 1px solid var(--workspace-edge);
  border-radius: 50%;
  color: var(--workspace-muted);
  background: var(--detail-surface);
}

.task-actions :deep(.ui-icon-button:is(:hover, :focus-visible)) {
  color: var(--color-accent-strong);
  border-color: var(--color-accent);
}

.text-tasks .task-content {
  align-self: center;
  gap: 0.125rem;
}

.text-tasks .task-file-title {
  margin: 0;
  font-size: var(--media-list-title-size, var(--font-14));
  font-weight: 500;
  line-height: 1.15;
}

.compact-tasks :deep(.detail-list-heading) {
  min-height: 2.5rem;
  padding-inline: 0.75rem;
}

.compact-tasks .transfer-scroll {
  padding: 0 0.4375rem 0.4375rem;
}

.compact-tasks .task-table-row {
  height: calc(var(--task-stride) - 0.3125rem);
  grid-template-columns: clamp(4.375rem, 26cqi, 5.5rem) minmax(0, 1fr) auto;
  gap: 0.5rem;
  padding: 0.3125rem 0.5rem 0.3125rem 0.3125rem;
}

/* Separate the two declarations so CSS minification keeps the percentage tracks. */
@supports not (width: 1cqi) {
  .task-table-row {
    grid-template-columns: clamp(5.5rem, 15%, 8rem) minmax(0, 1fr) auto;
  }

  .compact-tasks .task-table-row {
    grid-template-columns: clamp(4.375rem, 26%, 5.5rem) minmax(0, 1fr) auto;
  }
}

.compact-tasks .task-content {
  gap: 0.0625rem;
}

.compact-tasks .task-content.has-progress {
  position: relative;
  padding-bottom: 0.25rem;
}

.compact-tasks .task-progress {
  position: absolute;
  inset: auto 0 0;
}

.compact-tasks .task-file-title {
  font-size: var(--media-list-title-size, var(--font-13));
  line-height: 1.25;
  font-weight: 500;
}

.compact-tasks .task-table-row :deep(.selection-mark.corner) {
  top: 0.1875rem;
  right: 0.4375rem;
  width: 1rem;
  height: 1rem;
  font-size: 0.75rem;
}

.compact-tasks .task-content.has-progress .task-file-title {
  line-height: 1.12;
}

.task-meta {
  display: flex;
  min-width: 0;
  gap: 0.375rem;
  color: var(--workspace-muted);
  font-size: var(--media-list-meta-size, var(--font-11));
  line-height: 1.25;
  white-space: nowrap;
}

.task-meta span {
  overflow: hidden;
  text-overflow: ellipsis;
}

.task-meta:empty,
.task-facts:empty {
  display: none;
}

.compact-tasks .task-actions {
  align-self: end;
  gap: 0.25rem;
}

.compact-tasks .task-actions :deep(.ui-icon-button),
.compact-tasks .task-enter :deep(.enter-icon) {
  width: 1.625rem;
  height: 1.625rem;
  min-width: 0;
  min-height: 0;
}

.compact-tasks .task-actions :deep(.ui-icon-button)::after {
  position: absolute;
  inset: -0.25rem 0;
  content: '';
}

.compact-tasks .task-progress :deep(.progress-track) {
  flex: 1;
  height: 0.1875rem;
}

.text-tasks .task-table-row {
  height: var(--task-stride);
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: var(--space-8);
  padding: 0 var(--space-8);
}

.text-tasks .task-actions {
  align-self: center;
  gap: var(--space-4);
}

.text-tasks .task-actions :deep(.ui-icon-button),
.text-tasks .task-enter :deep(.enter-icon) {
  width: 1.75rem;
  height: 1.75rem;
  min-width: 1.75rem;
  min-height: 1.75rem;
  border-color: transparent;
  background: transparent;
}
</style>
