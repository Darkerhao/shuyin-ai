import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import VideoMusicSettings from '../src/components/VideoMusicSettings.vue'
import * as projects from '../src/services/projects'
import type { Asset } from '../src/types/project'
import { mockResizeObserver } from './ui'

vi.mock('../src/services/projects', () => ({ chooseAudio: vi.fn(), linkAsset: vi.fn(), linkMusicAsset: vi.fn(), mediaSource: vi.fn() }))

const music: Asset = { id: 'music1', projectId: 'book1', assetType: 'audio', filePath: 'D:/古琴.wav', originalName: '舒缓古琴.wav', existsStatus: 'available', fileSize: 10, modifiedAt: 0, createdAt: '' }
beforeEach(() => {
  vi.resetAllMocks()
  mockResizeObserver()
  vi.mocked(projects.mediaSource).mockResolvedValue('')
})

it('shows linked music without opening a dropdown and lets the user select it', async () => {
  const wrapper = mount(VideoMusicSettings, { props: { projectId: 'book1', assets: [music], modelValue: null, disabled: false, prefix: 'test' } })
  expect(wrapper.text()).toContain(music.originalName)
  await wrapper.get('input[value="music1"]').setValue(true)
  expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([{ assetId: 'music1', sha256: '', volume: 0.12 }])
  wrapper.unmount()
})

it('reuses a linked file from the picker and preserves the current volume', async () => {
  vi.mocked(projects.chooseAudio).mockResolvedValue(music.filePath)
  vi.mocked(projects.linkAsset).mockRejectedValue('该项目已关联此文件。')
  vi.mocked(projects.linkMusicAsset).mockResolvedValue(music.id)
  const wrapper = mount(VideoMusicSettings, { props: { projectId: 'book1', assets: [music], modelValue: { assetId: 'other', sha256: '', volume: 0.2 }, disabled: false, prefix: 'test' } })
  await wrapper.findAll('button').find(button => button.text() === '选择本地音乐')!.trigger('click')
  await flushPromises()
  expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([{ assetId: music.id, sha256: '', volume: 0.2 }])
  expect(projects.linkAsset).not.toHaveBeenCalled()
  expect(wrapper.emitted('refresh-assets')).toHaveLength(1)
  wrapper.unmount()
})

it('keeps missing tracks visible but disabled, and locks selection during a task', async () => {
  const wrapper = mount(VideoMusicSettings, { props: { projectId: 'book1', assets: [{ ...music, existsStatus: 'missing' }], modelValue: { assetId: music.id, sha256: '', volume: 0.12 }, disabled: false, prefix: 'test' } })
  expect(wrapper.text()).toContain(music.originalName)
  expect(wrapper.text()).toContain('文件不可用')
  expect(wrapper.get('input[value="music1"]').attributes('disabled')).toBeDefined()
  await wrapper.setProps({ disabled: true })
  expect(wrapper.get('fieldset').attributes('disabled')).toBeDefined()
  expect(wrapper.get('#test-music-volume').attributes('disabled')).toBeDefined()
  wrapper.unmount()
})

it('preserves selection when the file picker is cancelled', async () => {
  vi.mocked(projects.chooseAudio).mockResolvedValue(null)
  const wrapper = mount(VideoMusicSettings, { props: { projectId: 'book1', assets: [music], modelValue: { assetId: music.id, sha256: '', volume: 0.12 }, disabled: false, prefix: 'test' } })
  await wrapper.findAll('button').find(button => button.text() === '选择本地音乐')!.trigger('click')
  await flushPromises()
  expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  expect(projects.linkMusicAsset).not.toHaveBeenCalled()
  wrapper.unmount()
})
