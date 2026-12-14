import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import { defineComponent, ref } from 'vue'
import AutomationPresets from '../src/components/AutomationPresets.vue'
import { loadAutomationPresets, saveAutomationPresets, type AutomationPresets as Presets, type AutomationPresetSettings } from '../src/services/automationPresets'
import { emptyStaticConfig } from '../src/types/video'
import { mockResizeObserver, chooseSelect } from './ui'

vi.mock('../src/services/automationPresets', async importOriginal => ({ ...await importOriginal<typeof import('../src/services/automationPresets')>(), loadAutomationPresets: vi.fn(), saveAutomationPresets: vi.fn() }))
const settings = (): AutomationPresetSettings => ({ textProviderId: 'text', imageProviderId: 'image', videoMode: 'static', theme: 'classic', coverTextMode: 'overlay', coverTemplateId: 'spotlight', videoSubtitle: emptyStaticConfig().subtitle, musicVolume: 0.15, collectionName: null, allowDownload: false })
const initial = (): Presets => ({ items: [{ id: 'one', name: '黑金图文', settings: settings() }, { id: 'two', name: '日常动画', settings: { ...settings(), videoMode: 'animation', musicVolume: 0.2 } }], defaultId: 'one' })
const body = () => new DOMWrapper(document.body)
async function click(text: string, root = body()) {
  const button = root.findAll('button').find(button => button.text() === text)
  expect(button, text).toBeDefined()
  await button!.trigger('click'); await flushPromises()
}
function setup(disabled = false) {
  return mount(defineComponent({ components: { AutomationPresets }, setup: () => ({ settings: ref(settings()), disabled }), template: '<AutomationPresets :settings="settings" :disabled="disabled" @apply="settings = $event" />' }), { attachTo: document.body })
}
beforeEach(() => {
  vi.resetAllMocks(); mockResizeObserver()
  vi.mocked(loadAutomationPresets).mockResolvedValue(initial())
  vi.mocked(saveAutomationPresets).mockImplementation(async value => JSON.parse(JSON.stringify(value)))
})
describe('multiple automation presets', () => {
  it('loads the default and applies independent settings without writing', async () => {
    const wrapper = setup(); await flushPromises()
    expect(wrapper.get('#automation-preset').text()).toContain('黑金图文')
    await chooseSelect(wrapper, '#automation-preset', '日常动画')
    expect(wrapper.findComponent(AutomationPresets).props('settings').musicVolume).toBe(0.2)
    expect(saveAutomationPresets).not.toHaveBeenCalled()
    wrapper.unmount()
  })
  it('creates another preset and rejects duplicate names without replacing originals', async () => {
    const wrapper = setup(); await flushPromises()
    await click('保存为新配置'); await body().get('#automation-preset-name').setValue('黑金图文'); await click('保存')
    expect(body().text()).toContain('已有同名配置'); expect(saveAutomationPresets).not.toHaveBeenCalled()
    await body().get('#automation-preset-name').setValue('大字幕'); await click('保存')
    expect(saveAutomationPresets).toHaveBeenCalledWith(expect.objectContaining({ defaultId: 'one', items: expect.arrayContaining([expect.objectContaining({ name: '黑金图文' }), expect.objectContaining({ name: '日常动画' }), expect.objectContaining({ name: '大字幕' })]) }))
    expect(wrapper.get('#automation-preset').text()).toContain('大字幕')
    wrapper.unmount()
  })
  it('protects unsaved edits and retains them after failed save, then saves before switching', async () => {
    const wrapper = setup(); await flushPromises()
    const component = wrapper.findComponent(AutomationPresets)
    component.props('settings').musicVolume = 0.3; await flushPromises()
    await chooseSelect(wrapper, '#automation-preset', '日常动画')
    expect(body().text()).toContain('当前配置有未保存的修改')
    await click('取消'); expect(component.props('settings').musicVolume).toBe(0.3)
    await chooseSelect(wrapper, '#automation-preset', '日常动画')
    vi.mocked(saveAutomationPresets).mockRejectedValueOnce(new Error('磁盘已满'))
    await click('保存并切换'); expect(body().text()).toContain('磁盘已满')
    expect(component.props('settings').musicVolume).toBe(0.3)
    await click('保存并切换')
    expect(vi.mocked(saveAutomationPresets).mock.lastCall![0].items[0]!.settings.musicVolume).toBe(0.3)
    expect(component.props('settings').musicVolume).toBe(0.2)
    wrapper.unmount()
  })
  it('discards changes only when explicitly chosen', async () => {
    const wrapper = setup(); await flushPromises()
    wrapper.findComponent(AutomationPresets).props('settings').musicVolume = 0.4
    await chooseSelect(wrapper, '#automation-preset', '日常动画'); await click('放弃修改并切换')
    expect(wrapper.findComponent(AutomationPresets).props('settings').musicVolume).toBe(0.2)
    expect(saveAutomationPresets).not.toHaveBeenCalled(); wrapper.unmount()
  })
  it('searches, changes default, renames and deletes without changing current form', async () => {
    const wrapper = setup(); await flushPromises()
    await click('管理配置'); await body().get('[aria-label="搜索配置名称"]').setValue('动画')
    await click('设为默认')
    expect(vi.mocked(saveAutomationPresets).mock.lastCall![0].defaultId).toBe('two')
    await click('重命名'); await body().get('#automation-preset-name').setValue('新的动画'); await click('保存')
    await click('管理配置'); await body().get('[aria-label="搜索配置名称"]').setValue('新的动画'); await click('删除'); await click('确认删除')
    expect(vi.mocked(saveAutomationPresets).mock.lastCall![0]).toEqual({ items: [initial().items[0]], defaultId: null })
    expect(wrapper.get('#automation-preset').text()).toContain('黑金图文'); wrapper.unmount()
  })
  it('does not apply defaults or allow changes during an active task', async () => {
    const wrapper = setup(true); await flushPromises()
    expect(wrapper.get('#automation-preset').attributes('disabled')).toBeDefined()
    expect(wrapper.findComponent(AutomationPresets).emitted('apply')).toBeUndefined()
    wrapper.unmount()
  })
  it('keeps configuration writes disabled on read failure and allows retry', async () => {
    vi.mocked(loadAutomationPresets).mockRejectedValueOnce(new Error('读取失败'))
    const wrapper = setup(); await flushPromises()
    expect(wrapper.findAll('button').find(button => button.text() === '保存为新配置')!.attributes('disabled')).toBeDefined()
    await click('重新读取配置'); expect(wrapper.get('#automation-preset').text()).toContain('黑金图文')
    wrapper.unmount()
  })
  it('waits for startup to become ready before applying the default exactly once', async () => {
    const wrapper = mount(AutomationPresets, { props: { settings: settings(), disabled: true } })
    await flushPromises()
    expect(wrapper.emitted('apply')).toBeUndefined()
    await wrapper.setProps({ disabled: false }); await flushPromises()
    expect(wrapper.emitted('apply')).toHaveLength(1)
    await wrapper.setProps({ disabled: true }); await wrapper.setProps({ disabled: false })
    expect(wrapper.emitted('apply')).toHaveLength(1)
    wrapper.unmount()
  })
})
