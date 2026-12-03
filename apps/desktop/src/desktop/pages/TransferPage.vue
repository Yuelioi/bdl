<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import UiButton from '../../shared/ui/Button.vue';
import DetailToolbar from '../../shared/features/parse/DetailToolbar.vue';
import MediaArtwork from '../../shared/ui/MediaArtwork.vue';
import TaskActionMenu from '../../shared/ui/TaskActionMenu.vue';
import UiProgressBar from '../../shared/ui/ProgressBar.vue';
import UiStatusBadge from '../../shared/ui/StatusBadge.vue';
import UiEmptyState from '../../shared/ui/EmptyState.vue';
import FilterTabs from '../../shared/ui/FilterTabs.vue';
import FilterSearch from '../../shared/ui/FilterSearch.vue';
import BulkActionBar from '../../shared/ui/BulkActionBar.vue';
import TaskInspector from '../../shared/ui/TaskInspector.vue';
import TransferTaskTable from '../components/transfer/TransferTaskTable.vue';
import { useTransferPage } from '../../shared/features/transfer/useTransferPage';
import { formatBytes } from '../../shared/stores/transferView';
import FileRemovalDialog from '../../shared/features/transfer/FileRemovalDialog.vue';
const {
  queue,
  ui,
  taskSearch,
  transferSort,
  taskRow,
  handleTaskAction,
  queueFilter,
  tabs,
  transferSortOptions,
  taskRows,
  batchItems,
  removal,
  emptyTitle,
  emptyDescription,
  contextMenu,
  contextTaskView,
  contextActions,
  openContextMenu,
  closeContextMenu,
  runContextAction,
  contextIcon,
} = useTransferPage();

const sortItems = computed(() => transferSortOptions.value.map(option => ({
  label: option.label,
  type: 'checkbox' as const,
  checked: transferSort.value === option.value,
  onSelect: () => { transferSort.value = option.value; },
})));

const detailId = ref<string | null>(null);
const task = computed(() => detailId.value ? queue.tasksById.get(detailId.value) : undefined);
const view = computed(() => task.value && taskRow(task.value).view.value);
const detailPage = ref<HTMLElement>();
let opener: HTMLElement | null = null;

const openTaskDetail = async (id: string) => {
  opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  detailId.value = id;
  await nextTick();
  detailPage.value?.focus();
};
const closeDetail = async () => {
  detailId.value = null;
  await nextTick();
  opener?.focus({ preventScroll: true });
  opener = null;
};
watch(() => task.value?.status, (status) => {
  if (!detailId.value) return;
  if (!status || status === 'cancelled') void closeDetail();
  else if (status === 'failed') void queue.loadLogs(detailId.value);
  else if (status === 'completed') void queue.loadOutputSizes([detailId.value]);
});
</script>
<template>
  <section class="page-grid transfer-page" aria-label="传输">
    <section v-show="!task" class="panel transfer-main">

      <FilterTabs v-model="queueFilter" :tabs="tabs" rounded>
        <FilterSearch v-model="taskSearch" label="搜索任务" />
        <UDropdownMenu :items="sortItems" :content="{ align: 'end' }">
          <button type="button" class="filter-tool-button" aria-label="排序" title="排序">
            <UIcon name="i-tabler-arrows-sort" aria-hidden="true" /><span class="filter-tool-label">排序</span>
          </button>
        </UDropdownMenu>
        <button
          type="button" class="filter-tool-button refresh-tasks" aria-label="刷新" title="刷新"
          :disabled="queue.loading || queue.bulkBusy" @click="queue.list()"
        >
          <UIcon name="i-tabler-refresh" aria-hidden="true" />
        </button>
      </FilterTabs>

      <section class="transfer-list-card workspace-surface">
        <TransferTaskTable
          :rows="taskRows"
          :mode="queue.activeFilter === 'completed' ? 'completed' : 'transfer'"
          :selected-task-ids="queue.selectedTaskIds"
          :loading="queue.loading"
          @inspect-task="openTaskDetail"
          @toggle-task-selection="queue.toggleTaskSelection"
          @toggle-visible-selection="queue.setVisibleTaskSelection"
          @task-action="handleTaskAction"
          @open-context-menu="openContextMenu"
          @visible-tasks="queue.loadOutputSizes"
        >
          <template #empty>
            <UiEmptyState :title="emptyTitle" :description="emptyDescription || undefined" icon="i-tabler-transfer" layout="stacked" compact embedded>
              <template v-if="!queue.hasListedTasks" #action>
                <UiButton variant="secondary" @click="ui.setTab('parse')">去解析</UiButton>
              </template>
            </UiEmptyState>
          </template>
        </TransferTaskTable>
      </section>
      <footer v-if="queue.activeFilter === 'active' || batchItems.length || queue.selectedTaskIds.length" class="transfer-footer workspace-surface">
          <div v-if="queue.activeFilter === 'active'" class="aggregate-speed">
            <UIcon name="i-tabler-download" aria-hidden="true" />
            <span>总下载速度</span><strong>{{ formatBytes(queue.downloadSpeed) }}/s</strong>
          </div>
          <BulkActionBar
            :selected-count="queue.selectedTaskIds.length"
            :items="batchItems"
            :loading="queue.loading || queue.bulkBusy"
          />
      </footer>
    </section>

    <section
      v-if="task && view" ref="detailPage" class="panel transfer-detail" tabindex="-1"
      aria-label="任务详情"
    >
      <DetailToolbar back-label="返回传输" @back="closeDetail" />
      <div class="task-detail-body workspace-scroll">
        <article class="detail-card workspace-surface">
          <MediaArtwork class="detail-cover" :src="view.coverUrl" sleeve="corner" illustration="单集" />
          <div class="task-summary">
            <h2>
              <a v-if="view.sourceUrl" :href="view.sourceUrl" title="打开来源页面" @click.prevent="queue.openSource(view.id)">
                {{ task.title }} <UIcon name="i-tabler-external-link" aria-hidden="true" />
              </a>
              <template v-else>{{ task.title }}</template>
            </h2>
            <div class="task-metadata">
              <UiStatusBadge :status="view.statusBadge">{{ view.statusLabel }}</UiStatusBadge>
              <span v-if="view.mediaLabel">{{ view.mediaLabel }}</span>
              <span v-if="view.sizeLabel !== '--'">{{ view.sizeLabel }}</span>
              <span v-if="view.etaLabel !== '--'">{{ view.etaLabel }}</span>
            </div>
            <div v-if="view.statusBadge === 'downloading' || view.statusBadge === 'paused'" class="task-progress">
              <UiProgressBar :value="view.progressValue" />
              <strong>{{ view.progressLabel }}</strong>
              <span v-if="view.speedLabel !== '--'">{{ view.speedLabel }}</span>
            </div>
            <TaskActionMenu :view="view" :disabled="queue.loading || queue.bulkBusy" @action="handleTaskAction(view.id, $event)" />
          </div>
        </article>
        <TaskInspector
          :key="task.id"
          :task="task"
          :progress="view.progressValue"
          :logs="queue.logsByTask[task.id] ?? []"
          :logs-loading="queue.logsLoadingByTask[task.id]"
          @refresh-logs="queue.loadLogs(view.id)"
          @open-settings="closeDetail"
        />
      </div>
    </section>
    <FileRemovalDialog :controller="removal" />

    <Teleport to="body">
      <div v-if="contextMenu" class="context-menu-scrim" @pointerdown="closeContextMenu">
        <div
          class="task-context-menu"
          role="menu"
          :aria-label="`${contextTaskView?.displayTitle ?? '任务'}操作`"
          :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px`, maxHeight: `calc(100dvh - ${contextMenu.y}px - 8px)` }"
          @pointerdown.stop
        >
          <div class="context-menu-heading">
            <span>任务操作</span>
            <strong>{{ contextTaskView?.displayTitle }}</strong>
          </div>
          <button
            v-for="action in contextActions"
            :key="action.kind"
            type="button"
            role="menuitem"
            :class="{ danger: action.tone === 'danger' }"
            @click="runContextAction(action.kind)"
          >
            <UIcon :name="contextIcon(action.icon)" aria-hidden="true" />
            {{ action.label }}
          </button>
        </div>
      </div>
    </Teleport>
  </section>
</template>

<style scoped src="./TransferPage.css"></style>
