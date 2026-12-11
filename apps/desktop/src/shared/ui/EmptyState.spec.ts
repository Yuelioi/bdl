import { mount } from '@vue/test-utils'
import { h } from 'vue'
import { describe, expect, it, vi } from 'vitest'

import UiEmptyState from './EmptyState.vue'

describe('EmptyState', () => {
  it('renders accessible error content and its action', async () => {
    const retry = vi.fn()
    const wrapper = mount(UiEmptyState, {
      props: {
        title: '读取失败',
        description: '暂时无法读取内容。',
        icon: 'i-tabler-cloud-off',
        tone: 'danger',
        role: 'alert',
      },
      slots: {
        action: () => h('button', { onClick: retry }),
      },
    })

    expect(wrapper.attributes('role')).toBe('alert')
    await wrapper.get('button').trigger('click')
    expect(retry).toHaveBeenCalledOnce()
  })
})
