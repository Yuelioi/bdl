import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UiCheckbox from './Checkbox.vue'

describe('UiCheckbox', () => {
  it('toggles a mixed selection and rejects changes while disabled', async () => {
    const wrapper = mount(UiCheckbox, {
      props: { label: '选择任务', compact: true, mark: true, modelValue: 'indeterminate' },
    })
    const control = wrapper.get('[role="checkbox"]')
    expect(control.attributes('aria-checked')).toBe('mixed')
    await control.trigger('click')
    await wrapper.setProps({ modelValue: true })
    await control.trigger('click')
    await wrapper.setProps({ disabled: true })
    await control.trigger('click')
    expect(wrapper.emitted('update:modelValue')).toEqual([[true], [false]])
  })
})
