import { mount } from '@vue/test-utils';
import { defineComponent, h, ref, type SetupContext } from 'vue';
import { describe, expect, it } from 'vitest';

import UiPagination from './Pagination.vue';

const PaginationStub = defineComponent({
  name: 'UPagination',
  props: {
    page: Number,
    total: Number,
    itemsPerPage: Number,
    disabled: Boolean,
  },
  emits: ['update:page'],
  template: '<button type="button" :disabled="disabled" @click="$emit(\'update:page\', 3)">第 3 页</button>',
});

const InputStub = {
  props: { modelValue: String },
  emits: ['update:modelValue'],
  setup(props: { modelValue?: string }, { emit, expose }: SetupContext) {
    const inputRef = ref<HTMLInputElement | null>(null);
    expose({ inputRef });
    return () =>
      h('input', {
        ref: inputRef,
        value: props.modelValue,
        onInput: (event: Event) => emit('update:modelValue', (event.target as HTMLInputElement).value),
      });
  },
};

describe('Pagination', () => {
  it('forwards pagination state and page changes through one shared component', async () => {
    const wrapper = mount(UiPagination, {
      props: {
        page: 2,
        total: 200,
        itemsPerPage: 20,
        label: '视频分页',
      },
      global: {
        components: { UPagination: PaginationStub },
        stubs: { UiButton: true, UInput: InputStub },
      },
    });

    expect(wrapper.getComponent(PaginationStub).props()).toMatchObject({
      page: 2,
      total: 200,
      itemsPerPage: 20,
    });

    await wrapper.get('button').trigger('click');

    await wrapper.setProps({ disabled: true });
    await wrapper.get('button').trigger('click');
    expect(wrapper.emitted('update:page')).toEqual([[3]]);
  });

  it('jumps to valid pages, rejects invalid input, and follows page changes', async () => {
    const wrapper = mount(UiPagination, {
      props: { page: 1, total: 200 },
      global: { components: { UPagination: PaginationStub }, stubs: { UiButton: true, UInput: InputStub } },
    });
    const input = wrapper.get('input');
    for (const value of ['', '0', '-1', '11', '1.5', 'abc']) {
      await input.setValue(value);
      await wrapper.get('form').trigger('submit');
    }
    expect(wrapper.emitted('update:page')).toBeUndefined();
    await input.setValue('8');
    await wrapper.get('form').trigger('submit');
    expect(wrapper.emitted('update:page')).toEqual([[8]]);
    await wrapper.setProps({ page: 8 });
    expect((input.element as HTMLInputElement).value).toBe('8');
    await wrapper.setProps({ disabled: true });
    await input.setValue('2');
    await wrapper.get('form').trigger('submit');
    expect(wrapper.emitted('update:page')).toEqual([[8]]);
  });
});
