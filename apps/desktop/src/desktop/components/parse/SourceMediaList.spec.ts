import { mount } from '@vue/test-utils';
import { createPinia } from 'pinia';
import { describe, expect, it, vi } from 'vitest';
import SourceMediaList from '../../../shared/ui/SourceMediaList.vue';
import type { NormalizedSourceTree } from '../../../shared/api/dto';

vi.mock('../../../shared/stores/queue', () => ({
  useQueueStore: () => ({ tasks: [], outputSizesByTask: {}, loadOutputSizes: vi.fn() }),
}));
const source: NormalizedSourceTree = {
  source: {
    id: 'test',
    kind: 'collection',
    title: '万条合集',
    input: '',
    loaded_count: 10000,
    total_count: 10000,
    has_more: false,
  },
  groups: [],
};

describe('source list virtualization', () => {
  it('bounds 10k rows, reaches the final row and preserves offscreen selection', async () => {
    const rows = Array.from({ length: 10000 }, (_, index) => ({
      id: `row:${index}`,
      title: `视频 ${index}`,
      partIds: [`part:${index}`],
    }));
    const wrapper = mount(SourceMediaList, {
      props: { source, rows, selectedIds: rows.map((row) => row.partIds[0]) },
      global: {
        plugins: [createPinia()],
        stubs: {
          UTooltip: { template: '<slot />' },
          UButton: { template: '<button><slot /></button>' },
          UIcon: true, MediaArtwork: true, SelectionMark: true,
        },
      },
    });
    const scroll = wrapper.get('[role="list"]');
    const visible = () => scroll.findAll('[role="checkbox"]');
    expect(visible().length).toBeLessThan(30);
    expect(visible()[0].attributes('aria-checked')).toBe('true');
    Object.defineProperty(scroll.element, 'scrollTop', { value: Number.MAX_SAFE_INTEGER, configurable: true });
    Object.defineProperty(scroll.element, 'clientHeight', { value: 600, configurable: true });
    await scroll.trigger('scroll');
    const last = visible().at(-1)!;
    expect(last.attributes('aria-checked')).toBe('true');
    await last.trigger('click', { shiftKey: true });
    expect(wrapper.emitted('toggle')).toEqual([['row:9999', true]]);

    await wrapper.setProps({ selectedIds: [], selectedRowIds: rows.map(row => row.id) });
    expect(visible().at(-1)!.attributes('aria-checked')).toBe('true');
    const all = wrapper.findAll('[role="checkbox"]').find(button => button.text() === '全选全部')!;
    expect(all.attributes('aria-checked')).toBe('true');
    await all.trigger('click');
    expect(wrapper.emitted('toggleAll')).toHaveLength(1);

    await wrapper.setProps({ rows: rows.slice(0, 5) });
    await visible()[0].trigger('click');
    expect(wrapper.emitted('toggle')?.at(-1)).toEqual(['row:0', false]);
    wrapper.unmount();
  });
});
