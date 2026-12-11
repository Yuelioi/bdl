import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UiDisclosure from './Disclosure.vue'

describe('UiDisclosure', () => {
  it('opens and closes without losing edits in the disclosed form', async () => {
    const wrapper = mount(UiDisclosure, {
      props: { title: '更多选项', description: '编码与附加内容', variant: 'panel' },
      slots: { default: '<input>' },
      global: { stubs: { UIcon: true } },
    })

    const toggle = wrapper.get('summary')
    const disclosure = wrapper.element as HTMLDetailsElement
    expect(disclosure.open).toBe(false)
    await toggle.trigger('click')
    expect(disclosure.open).toBe(true)
    await wrapper.get('input').setValue('draft')
    await toggle.trigger('click')
    expect(disclosure.open).toBe(false)
    await toggle.trigger('click')
    expect(wrapper.get('input').element.value).toBe('draft')
  })
})
