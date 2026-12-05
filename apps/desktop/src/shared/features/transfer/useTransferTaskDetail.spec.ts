import { nextTick, reactive } from 'vue';
import { describe, expect, it, vi } from 'vitest';

import type { DownloadTask } from '../../api/dto';
import { useTransferTaskDetail } from './useTransferTaskDetail';

const createQueue = () => {
  const task = { id: 'task:one', title: '任务一', status: 'completed' } as DownloadTask;
  return {
    tasksById: reactive(new Map([[task.id, task]])),
    loadLogs: vi.fn(),
    loadOutputSizes: vi.fn(),
  };
};

describe('transfer task detail', () => {
  it('opens the requested task and dismisses a removed task', async () => {
    const queue = createQueue();
    const detail = useTransferTaskDetail(queue);
    detail.inspect('task:one');
    await nextTick();
    expect(detail.task.value?.title).toBe('任务一');
    expect(queue.loadOutputSizes).toHaveBeenCalledWith(['task:one']);
    queue.tasksById.clear();
    await nextTick();
    expect(detail.task.value).toBeUndefined();
  });

  it('loads logs on failure and keeps ordinary inspection lazy', async () => {
    const queue = createQueue();
    const detail = useTransferTaskDetail(queue);
    detail.inspect('task:one');
    await nextTick();
    expect(queue.loadLogs).not.toHaveBeenCalled();
    queue.tasksById.get('task:one')!.status = 'failed';
    await nextTick();
    expect(queue.loadLogs).toHaveBeenCalledWith('task:one');
  });

  it('does not refresh logs without an open task', () => {
    const queue = createQueue();
    useTransferTaskDetail(queue).refreshSelectedLogs();
    expect(queue.loadLogs).not.toHaveBeenCalled();
  });
});
