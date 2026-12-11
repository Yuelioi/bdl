import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UiButton from './Button.vue'

describe('Button', () => {
  it('forwards activation and prevents repeated actions when disabled', async () => {
    const wrapper = mount(UiButton, {
      props: { variant: 'danger', size: 'compact' },
      global: { stubs: { UButton: { template: '<button><slot /></button>' } } },
    })
    const button = wrapper.get('button')
    await button.trigger('click')
    await wrapper.setProps({ disabled: true })
    await button.trigger('click')
    expect(wrapper.emitted('click')).toHaveLength(1)
  })
})
