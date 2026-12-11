import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, type PropType } from 'vue'

import { useThemeStore } from '../stores/theme'
import AppearanceMenu from './AppearanceMenu.vue'

describe('AppearanceMenu', () => {
  it('exposes the current preference as a checked menu item', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    useThemeStore().setPreference('dark')
    const wrapper = mount(AppearanceMenu, {
      global: {
        plugins: [pinia],
        stubs: {
          UDropdownMenu: defineComponent({
            props: {
              items: {
                type: Array as PropType<Array<Array<{ label: string; type: string; checked: boolean; onUpdateChecked: (checked: boolean) => void }>>>,
                required: true,
              },
            },
            setup(props, { slots }) {
              return () => h('div', [
                slots.default?.(),
                ...props.items.flat().map((item) => h('div', {
                  role: item.type === 'checkbox' ? 'menuitemcheckbox' : 'menuitem',
                  'aria-checked': String(item.checked),
                  onClick: () => item.onUpdateChecked(!item.checked),
                }, item.label)),
              ])
            },
          }),
        },
      },
    })

    const selected = wrapper.get('[aria-checked="true"]')
    await selected.trigger('click')
    expect(useThemeStore().preference).toBe('dark')
    const next = wrapper.findAll('[aria-checked="false"]')[0]
    await next.trigger('click')
    expect(useThemeStore().preference).not.toBe('dark')
    expect(next.attributes('aria-checked')).toBe('true')
    expect(selected.attributes('aria-checked')).toBe('false')
  })
})
