import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import type { EnvironmentHealthSnapshot } from '../api/dto'
import EnvironmentHealthPanel from './EnvironmentHealthPanel.vue'

const { openExternalUrl } = vi.hoisted(() => ({ openExternalUrl: vi.fn().mockResolvedValue(undefined) }))
vi.mock('../api/tauri', () => ({ openExternalUrl }))

const global = {
  stubs: {
    UButton: {
      props: ['disabled'],
      template: '<button type="button" :disabled="disabled"><slot /></button>',
    },
    UIcon: true,
  },
}

const unhealthyEnvironment: EnvironmentHealthSnapshot = {
  ready: false,
  download_directory: {
    status: 'missing',
    path: 'C:\\downloads',
    message: '保存目录尚未创建。',
  },
  ffmpeg: {
    status: 'invalid',
    source: 'configured',
    path: 'C:\\tools\\ffmpeg.exe',
    version: null,
    message: 'FFmpeg 配置无效。',
  },
}

describe('EnvironmentHealthPanel', () => {
  it('opens the software site when FFmpeg is missing', async () => {
    const wrapper = mount(EnvironmentHealthPanel, {
      props: {
        health: {
          ...unhealthyEnvironment,
          ffmpeg: { ...unhealthyEnvironment.ffmpeg, status: 'missing' },
        },
      },
      global,
    })

    await wrapper.findAll('button').find((button) => button.text() === '下载 FFmpeg')?.trigger('click')
    expect(openExternalUrl).toHaveBeenCalledWith('https://apps.yuelili.com/software/ffmpeg')

    await wrapper.setProps({ health: unhealthyEnvironment })
    for (const button of wrapper.findAll('button')) await button.trigger('click')
    expect(openExternalUrl).toHaveBeenCalledTimes(1)
  })

  it('announces checking state and marks the region busy', async () => {
    const wrapper = mount(EnvironmentHealthPanel, {
      props: { health: null, checking: true },
      global,
    })

    expect(wrapper.get('section').attributes('aria-busy')).toBe('true')
    expect(wrapper.get('[role="status"]').attributes('aria-live')).toBe('polite')
    await wrapper.setProps({ checking: false, health: unhealthyEnvironment })
    expect(wrapper.get('section').attributes('aria-busy')).not.toBe('true')
  })

  it('leaves missing directories for download time and offers FFmpeg repairs', async () => {
    const wrapper = mount(EnvironmentHealthPanel, {
      props: { health: unhealthyEnvironment },
      global,
    })
    const buttons = wrapper.findAll('button')

    await buttons.find((button) => button.text() === '重新选择')?.trigger('click')
    await buttons.find((button) => button.text() === '选择 FFmpeg')?.trigger('click')
    await buttons.find((button) => button.text() === '使用系统版本')?.trigger('click')

    expect(wrapper.emitted()).toMatchObject({
      chooseDirectory: [[]],
      chooseFfmpeg: [[]],
      useSystemFfmpeg: [[]],
    })
  })
})
