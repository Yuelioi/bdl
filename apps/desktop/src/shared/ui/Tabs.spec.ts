import { mount } from '@vue/test-utils'
import { defineComponent } from 'vue'
import { describe, expect, it } from 'vitest'

import UiTabs from './Tabs.vue'

const TabsStub = defineComponent({
  name: 'UTabs',
  props: { modelValue: [String, Number], items: Array },
  emits: ['update:modelValue'],
  template: `
    <div role="tablist">
      <button
        v-for="item in items"
        :key="item.value"
        role="tab"
        :aria-selected="item.value === modelValue"
        @click="$emit('update:modelValue', item.value)"
      >{{ item.label }}</button>
    </div>
  `,
})

describe('Tabs', () => {
  it('forwards active state and changes through the shared wrapper', async () => {
    const wrapper = mount(UiTabs, {
      props: {
        modelValue: 'active',
        tabs: [
          { label: '活动', value: 'active', count: 2 },
          { label: '完成', value: 'completed', count: 8 },
        ],
        'onUpdate:modelValue': (value: string) => wrapper.setProps({ modelValue: value }),
      },
      global: { components: { UTabs: TabsStub } },
    })

    const tabs = wrapper.findAll('[role="tab"]')
    await tabs[1].trigger('click')
    expect(tabs[0].attributes('aria-selected')).toBe('false')
    expect(tabs[1].attributes('aria-selected')).toBe('true')
    expect(wrapper.emitted('update:modelValue')).toEqual([['completed']])
  })
})
