import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UiIconButton from './IconButton.vue'

describe('IconButton', () => {
  it('forwards activation and prevents repeated actions when disabled', async () => {
    const wrapper = mount(UiIconButton, {
      props: { icon: 'refresh', label: '刷新内容', size: 'compact' },
      global: { stubs: { UButton: { template: '<button><slot /></button>' } } },
    })
    const button = wrapper.get('button')
    expect(button.attributes('aria-label')).toBe(wrapper.props('label'))
    await button.trigger('click')
    await wrapper.setProps({ disabled: true })
    await button.trigger('click')
    expect(wrapper.emitted('click')).toHaveLength(1)
  })
})
