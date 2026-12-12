<script setup lang="ts">
import { computed, nextTick, ref } from 'vue';
import UiButton from '../../ui/Button.vue';
import DetailToolbar from '../../features/parse/DetailToolbar.vue';
import MediaArtwork from '../../ui/MediaArtwork.vue';
import MediaListViewSwitch from '../../ui/MediaListViewSwitch.vue';
import TaskActionMenu from '../../ui/TaskActionMenu.vue';
import UiProgressBar from '../../ui/ProgressBar.vue';
import UiStatusBadge from '../../ui/StatusBadge.vue';
import UiEmptyState from '../../ui/EmptyState.vue';
import TransferFilters from './TransferFilters.vue';
import BulkActionBar from '../../ui/BulkActionBar.vue';
import TaskInspector from '../../ui/TaskInspector.vue';
import TransferTaskTable from './TransferTaskTable.vue';
import { useTransferPage } from './useTransferPage';
import { formatBytes } from '../../stores/transferView';
import FileRemovalDialog from './FileRemovalDialog.vue';
defineProps<{ phone?: boolean }>();
const filters = ref<InstanceType<typeof TransferFilters>>();
const transfer = useTransferPage();
const {
  queue,
  ui,
  taskRow,
  task,
  inspect,
  dismiss,
  refreshSelectedLogs,
  handleTaskAction,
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
} = transfer;

const view = computed(() => task.value && taskRow(task.value).view.value);
const detailPage = ref<HTMLElement>();
let opener: HTMLElement | null = null;

const openTaskDetail = async (id: string) => {
  opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  inspect(id);
  await nextTick();
  detailPage.value?.focus();
};
const closeDetail = async () => {
  dismiss();
  await nextTick();
  opener?.focus({ preventScroll: true });
  opener = null;
};
function back() {
  if (contextMenu.value) closeContextMenu();
  else if (task.value) void closeDetail();
  else if (queue.selectedTaskIds.length) queue.setVisibleTaskSelection(queue.selectedTaskIds, false);
  else return filters.value?.closeSearch() ?? false;
  return true;
}
defineExpose({ back });
</script>
<template>
  <section class="page-grid transfer-page" :class="{ phone }" aria-label="传输">
    <section v-show="!task" class="panel transfer-main">
      <TransferFilters ref="filters" :model="transfer" :hidden="!!task" />

      <section class="transfer-list-card workspace-surface">
        <TransferTaskTable
          :rows="taskRows"
          :list="ui.mediaListViews.transfer === 'list'"
          :phone="phone"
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
          <template #tools><MediaListViewSwitch scope="transfer" /></template>
          <template #empty>
            <UiEmptyState
              :title="emptyTitle"
              :description="emptyDescription || undefined"
              icon="i-tabler-transfer"
              layout="stacked"
              compact
              embedded
            >
              <template v-if="!queue.hasListedTasks" #action>
                <UiButton variant="secondary" @click="ui.setTab('parse')">去解析</UiButton>
              </template>
            </UiEmptyState>
          </template>
        </TransferTaskTable>
      </section>
      <footer
        v-if="queue.activeFilter === 'active' || batchItems.length || queue.selectedTaskIds.length"
        class="transfer-footer workspace-surface"
      >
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

    <section v-if="task && view" ref="detailPage" class="panel transfer-detail" tabindex="-1" aria-label="任务详情">
      <DetailToolbar back-label="返回传输" @back="closeDetail" />
      <div class="task-detail-body workspace-scroll">
        <article class="detail-card workspace-surface">
          <MediaArtwork class="detail-cover" :src="view.coverUrl" sleeve="corner" illustration="单集" />
          <div class="task-summary">
            <h2>
              <a
                v-if="view.sourceUrl"
                :href="view.sourceUrl"
                title="打开来源页面"
                @click.prevent="queue.openSource(view.id)"
              >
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
          </div>
          <TaskActionMenu
            :view="view"
            :disabled="queue.loading || queue.bulkBusy"
            @action="handleTaskAction(view.id, $event)"
          />
        </article>
        <TaskInspector
          :key="task.id"
          :task="task"
          :logs="queue.logsByTask[task.id] ?? []"
          :logs-loading="queue.logsLoadingByTask[task.id]"
          @refresh-logs="refreshSelectedLogs"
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
          :style="{
            left: `${contextMenu.x}px`,
            top: `${contextMenu.y}px`,
            maxHeight: `calc(var(--bdl-viewport-height) - ${contextMenu.y}px - 8px)`,
          }"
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

<style scoped src="./TransferWorkspace.css"></style>
