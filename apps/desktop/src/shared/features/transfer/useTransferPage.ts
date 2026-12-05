import { useParseStore } from '../../stores/parse';
import { computed, ref, type ComputedRef } from 'vue';
import { sourceReference, useQueueStore, type QueueFilter } from '../../stores/queue';
import { createTransferTaskView } from '../../stores/transferView';
import { useUiStore } from '../../stores/ui';
import { matchesTransferSearch, sortTransferTasks, type TransferSortMode } from './transferQueries';
import { useTransferBulkActions } from './useTransferBulkActions';
import { contextIcon, useTransferContextMenu } from './useTransferContextMenu';
import { useTransferPageLifecycle } from './useTransferPageLifecycle';
import { useTransferTaskDetail } from './useTransferTaskDetail';
import { useTransferTaskActions } from './useTransferTaskActions';
import { isAndroidPlatform, isMobilePlatform } from '../../platform/environment';
import { queueDeletePreview } from '../../api/tauri';
import { useFileRemoval } from './useFileRemoval';

export interface TransferTaskRow {
  id: string;
  view: ComputedRef<ReturnType<typeof createTransferTaskView>>;
}

export function useTransferPage() {
  const queue = useQueueStore();
  const ui = useUiStore();
  const removal = useFileRemoval('tasks', queueDeletePreview, (token) => queue.deleteFiles(token));
  const transferCapabilities = { canOpenOutput: !isMobilePlatform() || isAndroidPlatform() };
  const taskSearch = ref('');
  const transferSortByFilter = ref<Partial<Record<QueueFilter, TransferSortMode>>>({});
  const transferSort = computed({
    get: (): TransferSortMode => {
      const filter = queue.activeFilter;
      const current = transferSortByFilter.value[filter];
      if (current) return current;
      const defaultSort = filter === 'completed' ? 'completed_desc' : 'queue';
      try {
        const saved = localStorage.getItem(`bdl.transfer-sort.${filter}`);
        return transferSortOptions.value.find(option => option.value === saved)?.value ?? defaultSort;
      } catch {
        return defaultSort;
      }
    },
    set: (value: TransferSortMode) => {
      transferSortByFilter.value[queue.activeFilter] = value;
      try {
        localStorage.setItem(`bdl.transfer-sort.${queue.activeFilter}`, value);
      } catch {
        ui.pushToast('无法保存排序偏好', 'danger');
      }
    },
  });
  const detail = useTransferTaskDetail(queue);
  const { runTaskAction: handleTaskAction } = useTransferTaskActions(queue, {
    openDeletionDialog: (taskId) => removal.show([taskId]),
  });
  const queueFilter = computed({
    get: () => queue.activeFilter,
    set: (value: QueueFilter) => {
      if (value !== queue.activeFilter) queue.setVisibleTaskSelection(queue.selectedTaskIds, false);
      queue.setFilter(value);
    },
  });
  const tabs = computed<Array<{ label: string; icon: string; value: QueueFilter; count: number }>>(() => [
    { label: '活动', icon: 'i-tabler-activity', value: 'active', count: queue.countByFilter('active') },
    { label: '失败', icon: 'i-tabler-alert-circle', value: 'failed', count: queue.countByFilter('failed') },
    { label: '已完成', icon: 'i-tabler-circle-check', value: 'completed', count: queue.countByFilter('completed') },
  ]);
  const transferSortOptions = computed<Array<{ label: string; value: TransferSortMode }>>(() => [
    ...(queue.activeFilter === 'completed' ? [{ label: '最新完成在前', value: 'completed_desc' as const }] : []),
    { label: '最新添加在前', value: 'queue' },
    { label: '名称（升序）', value: 'name_asc' },
    ...(queue.activeFilter !== 'completed' ? [{ label: '进度（高到低）', value: 'progress_desc' as const }] : []),
    ...(queue.activeFilter === 'active' ? [
      { label: '速度（快到慢）', value: 'speed_desc' as const },
      { label: '暂停在前', value: 'issue_first' as const },
    ] : []),
  ]);
  const searchQuery = computed(() => taskSearch.value.trim().toLowerCase());
  const visibleTasks = computed(() => {
    let tasks = queue.filteredTasks;
    if (searchQuery.value) {
      tasks = tasks.filter((task) =>
        matchesTransferSearch(task, searchQuery.value, sourceReference(task.source_id)),
      );
    }

    return sortTransferTasks(tasks, transferSort.value, {
      progress: (task) => queue.taskProgress(task),
      speed: (taskId) => queue.taskTransferProgress(taskId)?.speedBytesPerSecond ?? 0,
    });
  });
  const parse = useParseStore();
  const covers = computed(() => {
    const byCid = new Map<number, string | null | undefined>();
    for (const source of Object.values(parse.sources)) {
      for (const group of source.groups) {
        for (const item of group.items) {
          for (const part of item.parts) {
            if (part.cid != null) byCid.set(part.cid, item.cover_url);
          }
        }
      }
    }
    return byCid;
  });
  const rowViews = new WeakMap<(typeof queue.tasks)[number], TransferTaskRow>();
  const taskRow = (task: (typeof queue.tasks)[number]) => {
    let row = rowViews.get(task);
    if (!row) {
      row = {
        id: task.id,
        view: computed(() => {
          const view = createTransferTaskView(
            task,
            queue.taskProgress(task),
            queue.logsByTask[task.id] ?? [],
            queue.taskTransferProgress(task.id),
            transferCapabilities,
            queue.taskStageProgress(task),
            queue.outputSizesByTask[task.id]?.path === task.output_path ? queue.outputSizesByTask[task.id]?.bytes ?? null : null,
          );
          view.coverUrl ??= (task.refresh_intent ? covers.value.get(task.refresh_intent.cid) : undefined)
            ?? task.resources.find(resource => resource.intent === 'cover')?.cover_url;
          return view;
        }),
      };
      rowViews.set(task, row);
    }
    return row;
  };
  const taskRows = computed(() => visibleTasks.value.map(taskRow));
  const {
    pausableTaskIds,
    cancellableTaskIds,
    resumableTaskIds,
    retryableTaskIds,
    redownloadTaskIds,
    removableTaskIds,
    runBulkPause,
    runBulkCancel,
    runBulkResume,
    runBulkRetry,
    runBulkRedownload,
    runBulkRefreshRetry,
    runBulkRemove,
    runClearCompleted,
    runClearCancelled,
    completedTaskIds,
    cancelledTaskIds,
  } = useTransferBulkActions(queue);
  const runBulkDeleteFiles = () => removal.show(removableTaskIds.value);
  const batchItems = computed(() => {
    const selected = removableTaskIds.value.length > 0;
    const controls = [
      {
        label: selected ? '暂停所选' : '暂停全部任务',
        icon: 'i-tabler-player-pause',
        available: pausableTaskIds.value.length > 0,
        onSelect: runBulkPause,
      },
      {
        label: selected ? '取消所选任务' : '取消全部任务',
        icon: 'i-tabler-x',
        available: cancellableTaskIds.value.length > 0,
        onSelect: runBulkCancel,
      },
      {
        label: selected ? '继续所选' : '继续全部任务',
        icon: 'i-tabler-download',
        available: resumableTaskIds.value.length > 0,
        onSelect: runBulkResume,
      },
      {
        label: '重试所选',
        icon: 'i-tabler-refresh',
        available: retryableTaskIds.value.length > 0,
        onSelect: runBulkRetry,
      },
      {
        label: '刷新链接并重试',
        icon: 'i-tabler-link',
        available: retryableTaskIds.value.length > 0,
        onSelect: runBulkRefreshRetry,
      },
      {
        label: '重新下载所选',
        icon: 'i-tabler-download',
        available: redownloadTaskIds.value.length > 0,
        onSelect: runBulkRedownload,
      },
    ].filter(item => item.available);
    const cleanup = selected
      ? [
          { label: '删除所选任务（保留文件）', icon: 'i-tabler-file-minus', onSelect: runBulkRemove },
          { label: '删除所选任务及文件', icon: 'i-tabler-trash', color: 'error' as const, onSelect: runBulkDeleteFiles },
        ]
      : [
          {
            label: '删除已完成任务（保留文件）',
            icon: 'i-tabler-file-minus',
            available: completedTaskIds.value.length > 0,
            onSelect: runClearCompleted,
          },
          {
            label: '删除已取消任务（保留文件）',
            icon: 'i-tabler-file-minus',
            available: cancelledTaskIds.value.length > 0,
            onSelect: runClearCancelled,
          },
        ].filter(item => item.available);
    return [controls, cleanup].filter(group => group.length > 0);
  });
  const emptyTitle = computed(() => {
    if (!queue.hasListedTasks) {
      return '还没有传输任务';
    }
    if (searchQuery.value) return '没有匹配的任务';
    if (queue.activeFilter === 'active') {
      return '没有活动任务';
    }
    if (queue.activeFilter === 'failed') {
      return '没有失败任务';
    }
    return '还没有完成任务';
  });
  const emptyDescription = computed(() => (!queue.hasListedTasks ? '在解析页选择视频后，任务会出现在这里。' : ''));
  const {
    contextMenu,
    contextTaskView,
    contextActions,
    openContextMenu,
    closeContextMenu,
    closeContextMenuOnEscape,
    runContextAction,
  } = useTransferContextMenu(
    (id) => taskRows.value.find((row) => row.id === id)?.view.value,
    handleTaskAction,
  );
  useTransferPageLifecycle(queue, { closeContextMenu, closeContextMenuOnEscape });
  return {
    queue,
    ui,
    taskSearch,
    transferSort,
    ...detail,
    handleTaskAction,
    queueFilter,
    tabs,
    transferSortOptions,
    taskRows,
    taskRow,
    batchItems,
    emptyTitle,
    emptyDescription,
    contextMenu,
    contextTaskView,
    contextActions,
    openContextMenu,
    closeContextMenu,
    runContextAction,
    contextIcon,
    removal,
  };
}
