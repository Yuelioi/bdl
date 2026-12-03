<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import type { TaskActionKind, TransferTaskView } from '../../../shared/stores/transferView';
import MediaArtwork from '../../../shared/ui/MediaArtwork.vue';
import MediaFactBadge from '../../../shared/ui/MediaFactBadge.vue';
import { formatDuration } from '../../../shared/utils/duration';
import MediaListHeading from '../../../shared/ui/MediaListHeading.vue';
import UiCheckbox from '../../../shared/ui/Checkbox.vue';
import SelectionMark from '../../../shared/ui/SelectionMark.vue';
import UiIconButton from '../../../shared/ui/IconButton.vue';
import UiProgressBar from '../../../shared/ui/ProgressBar.vue';
import UiStatusBadge from '../../../shared/ui/StatusBadge.vue';
import CardEnterIcon from '../../../shared/ui/CardEnterIcon.vue';
import { calculateVirtualWindow } from '../../../shared/utils/virtualWindow';
import type { TransferTaskRow } from '../../../shared/features/transfer/useTransferPage';

const props = withDefaults(
  defineProps<{
    rows: TransferTaskRow[];
    selectedTaskIds: string[];
    loading?: boolean;
    mode?: 'transfer' | 'completed';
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
const compact = ref(false);
const rowStride = computed(() => compact.value ? 138 : 116);
const scrollElement = ref<HTMLElement | null>(null);
let resizeObserver: ResizeObserver | undefined;
onMounted(() => {
  if (!scrollElement.value || typeof ResizeObserver === 'undefined') return;
  resizeObserver = new ResizeObserver(() => {
    if (scrollElement.value?.clientWidth) {
      viewportSize.value = scrollElement.value.clientHeight;
      compact.value = scrollElement.value.clientWidth <= 448;
    }
  });
  resizeObserver.observe(scrollElement.value);
});
onBeforeUnmount(() => resizeObserver?.disconnect());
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
</script>

<template>
  <section class="transfer-table" :class="{ 'compact-tasks': compact }" aria-label="传输任务">
    <MediaListHeading title="传输列表">
      <UiCheckbox
        v-if="rows.length"
        select-all
        :model-value="selection"
        label="全选当前列表"
        :disabled="loading"
        @update:model-value="emit('toggleVisibleSelection', visibleIds, selection !== true)"
      />
    </MediaListHeading>
    <div ref="scrollElement" class="transfer-scroll" @scroll="updateViewport">
      <slot v-if="!rows.length" name="empty" />
      <div v-else class="virtual-task-list" role="list" aria-label="传输任务" :style="{ height: `${taskWindow.totalSize}px`, '--task-stride': `${rowStride}px` }">
        <article
          v-for="row in renderedViews"
          :key="row.view.id"
          class="task-table-row catalog-tile"
          :class="{ selected: selected.has(row.view.id) }"
          :style="{ transform: `translateY(${row.index * rowStride}px)` }"
          :aria-posinset="row.index + 1"
          :aria-setsize="rows.length"
          role="listitem"
          @contextmenu.prevent="emit('openContextMenu', row.view.id, $event)"
        >
          <button
            type="button" role="checkbox" class="task-select" :aria-checked="selected.has(row.view.id)"
            :aria-label="'选择 ' + row.view.displayTitle" :title="row.view.displayTitle" :disabled="loading"
            @click="emit('toggleTaskSelection', row.view.id)"
          ></button>
          <SelectionMark v-if="selected.has(row.view.id)" checked corner />
          <div class="task-cover">
            <MediaArtwork :src="row.view.coverUrl" sleeve="corner" illustration="单集" />
            <button
              v-if="!row.view.isCompleted && row.view.sourceUrl" type="button" class="cover-source" :disabled="loading"
              :aria-label="'在 B 站打开 ' + row.view.displayTitle"
              title="在 B 站打开" @click="emit('taskAction', row.view.id, 'open_source')">
              <UIcon name="i-tabler-external-link" aria-hidden="true" />
            </button>
          </div>
          <div class="task-content">
            <h3 class="task-file-title">{{ row.view.displayTitle }}</h3>
            <div class="task-facts">
              <UiStatusBadge v-if="mode !== 'completed'" :status="row.view.statusBadge">{{ row.view.statusLabel }}</UiStatusBadge>
              <MediaFactBadge v-if="row.view.qualityLabel" kind="quality" :value="row.view.qualityLabel" />
              <MediaFactBadge v-if="row.view.durationSeconds && row.view.durationSeconds > 0" kind="duration" :value="formatDuration(row.view.durationSeconds)" />
              <MediaFactBadge v-if="mode === 'completed' && row.view.sizeLabel !== '--'" kind="size" :value="row.view.sizeLabel" />
              <span v-if="!['-', '任务失败', row.view.statusLabel].includes(row.view.issueLabel)" class="task-issue" :title="row.view.issueLabel">{{ row.view.issueLabel }}</span>
            </div>
            <div v-if="hasProgress(row.view)" class="task-progress">
              <UiProgressBar :value="row.view.progressValue" /><span>{{ row.view.progressLabel }}</span>
              <span v-if="row.view.speedLabel !== '--'" class="task-speed"><UIcon name="i-tabler-download" aria-hidden="true" />{{ row.view.speedLabel }}</span>
              <span v-if="row.view.sizeLabel !== '--'">{{ row.view.sizeLabel }}</span>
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
              v-if="row.view.secondaryActions.some(action => action.kind === 'open_dir')"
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
            ><CardEnterIcon /></button>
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
  border-radius: 0.625rem;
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
  display: grid;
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
  margin: 0;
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

.compact-tasks .task-table-row {
  grid-template: minmax(0, 1fr) auto / 5.625rem minmax(0, 1fr);
  align-items: start;
  gap: 0.25rem 0.625rem;
  padding: 0.625rem;
}

.compact-tasks .task-cover {
  height: auto;
  aspect-ratio: 1.25;
}

.compact-tasks .task-file-title {
  padding-inline-end: 1.25rem;
  font-size: var(--font-14);
}

.compact-tasks .task-content {
  grid-area: 1 / 2 / span 2;
  align-self: center;
}

.compact-tasks .task-actions {
  grid-area: 2 / 1;
  justify-self: start;
  gap: 0.1875rem;
}

.compact-tasks .task-actions :deep(.ui-icon-button),
.compact-tasks .task-enter :deep(.enter-icon) {
  width: 1.75rem;
  height: 1.75rem;
}

.compact-tasks .task-facts,
.compact-tasks .task-progress {
  flex-wrap: wrap;
  gap: 0.1875rem 0.375rem;
  font-size: var(--font-11);
}

.compact-tasks .task-progress :deep(.progress-track) {
  flex-basis: 2.5rem;
}
</style>
