import { computed, ref, watch } from 'vue';
import type { DownloadTask } from '../../api/dto';

export interface TransferTaskDetailQueue {
  tasksById: ReadonlyMap<string, DownloadTask>;
  loadLogs(taskId: string): unknown;
  loadOutputSizes(taskIds: string[]): unknown;
}

// The inspected task stays independent of the list's filter and batch selection.
export function useTransferTaskDetail(queue: TransferTaskDetailQueue) {
  const id = ref<string | null>(null);
  const task = computed(() => id.value ? queue.tasksById.get(id.value) : undefined);
  const dismiss = () => { id.value = null; };
  const inspect = (taskId: string) => { id.value = taskId; };
  const refreshSelectedLogs = () => {
    if (task.value) void queue.loadLogs(task.value.id);
  };
  watch([id, () => task.value?.status], ([current, status]) => {
    if (!current) return;
    if (!status || status === 'cancelled') dismiss();
    else if (status === 'failed') refreshSelectedLogs();
    else if (status === 'completed') void queue.loadOutputSizes([current]);
  });
  return { task, inspect, dismiss, refreshSelectedLogs };
}
