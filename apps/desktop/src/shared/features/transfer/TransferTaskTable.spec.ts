import { mount } from '@vue/test-utils';
import { computed } from 'vue';
import { describe, expect, it, vi } from 'vitest';

import type { TransferTaskView } from '../../stores/transferView';
import TransferTaskTable from './TransferTaskTable.vue';

const view = (index: number): TransferTaskView => ({
  id: `task:${index}`,
  isCompleted: false,
  displayTitle: `任务 ${index}`,
  subtitle: '',
  statusLabel: '等待中',
  statusBadge: 'queued',
  progressValue: 0,
  progressLabel: '0%',
  speedLabel: '--',
  etaLabel: '--',
  sizeLabel: '--',
  issueLabel: '-',
  shortLocation: 'downloads',
  fullLocation: 'downloads',
  outputPath: 'downloads',
  sourceId: `video:${index}`,
  primaryAction: 'cancel',
  primaryActionLabel: '取消',
  primaryActionIcon: 'x',
  secondaryActions: [],
});

describe('TransferTaskTable virtualization', () => {
  it('keeps selection scope complete while rendering a bounded large-list window', async () => {
    const views = Array.from({ length: 250 }, (_, index) => view(index));
    const project = vi.fn((item: TransferTaskView) => item);
    const rows = views.map((item) => ({ id: item.id, view: computed(() => project(item)) }));
    const wrapper = mount(TransferTaskTable, {
      props: { rows, selectedTaskIds: [] },
      global: {
        stubs: {
          SelectionMark: true,
          UiIconButton: true,
          UiProgressBar: true,
          UiStatusBadge: true,
          UIcon: true,
          UButton: { template: '<button><slot /></button>' },
        },
      },
    });

    const scroll = wrapper.get('[role="list"]');
    const visible = () => scroll.findAll('[role="checkbox"]');
    expect(visible().length).toBeLessThan(views.length);
    expect(project).toHaveBeenCalledTimes(visible().length);
    await visible()[0].trigger('click');
    Object.defineProperty(scroll.element, 'scrollTop', { value: Number.MAX_SAFE_INTEGER, configurable: true });
    Object.defineProperty(scroll.element, 'clientHeight', { value: 600, configurable: true });
    await scroll.trigger('scroll');
    await visible().at(-1)!.trigger('click');
    expect(wrapper.emitted('toggleTaskSelection')).toEqual([['task:0'], ['task:249']]);
    const selectAll = wrapper.findAll('[role="checkbox"]').find(button => button.text() === '全选当前列表')!;
    await selectAll.trigger('click');
    expect(wrapper.emitted('toggleVisibleSelection')).toEqual([[views.map(view => view.id), true]]);
    await wrapper.setProps({ selectedTaskIds: views.map(view => view.id) });
    await selectAll.trigger('click');
    expect(wrapper.emitted('toggleVisibleSelection')?.at(-1)).toEqual([views.map(view => view.id), false]);
  });
});
