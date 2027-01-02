import { beforeEach, describe, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import { invoke } from '@tauri-apps/api/core'
import AutomationSetup from '../src/components/AutomationSetup.vue'
import { DateTimePicker } from '../src/components/ui/date-time-picker'
import { automationRuns, automationConsent, automationAccount, renderAutomationCover, type AutomationRun } from '../src/services/automation'
import * as automation from '../src/services/automation'
import { readBackground } from '../src/services/covers'
import { coverPng, decodeBackground } from '../src/services/coverRenderer'
import { coverTemplates, newCover } from '../src/types/cover'
import { listProviders } from '../src/services/ai'
import { listMusicAssets, mediaSource } from '../src/services/projects'
import { emptyStaticConfig, videoThemes } from '../src/types/video'
import { douyinCollectionOptions, saveDouyinCollectionOptions } from '../src/services/publishing'
import { mockResizeObserver, openSelect, chooseSelect } from './ui'
import { loadAutomationPresets } from '../src/services/automationPresets'
import { playVoiceReminder } from '../src/services/voiceReminders'

vi.mock('../src/services/voiceReminders', () => ({ playVoiceReminder: vi.fn() }))

vi.mock('../src/services/automationPresets', async importOriginal => ({ ...await importOriginal<typeof import('../src/services/automationPresets')>(), loadAutomationPresets: vi.fn() }))

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('../src/services/projects', () => ({ isDesktop: () => true, listMusicAssets: vi.fn(), mediaSource: vi.fn(), chooseAudio: vi.fn(), linkAsset: vi.fn() }))
vi.mock('../src/services/ai', () => ({ listProviders: vi.fn() }))
vi.mock('../src/services/publishing', () => ({ douyinCollectionOptions: vi.fn(), saveDouyinCollectionOptions: vi.fn() }))
vi.mock('../src/services/covers', () => ({ readBackground: vi.fn() }))
vi.mock('../src/services/coverRenderer', () => ({ renderCover: vi.fn(), coverPng: vi.fn(), decodeBackground: vi.fn() }))

const run = (overrides: Partial<AutomationRun> = {}): AutomationRun => ({
  id: 'run1', projectId: 'book1', input: { workflowVersion: 2, title: '原书', author: '作者', selection: { projectId: 'book1', source: { kind: 'asset', assetId: 'source1' }, textProviderId: 'text1', imageProviderId: 'image1', format: 'deep_dive', requestKey: 'request1' } },
  status: 'running', stage: 'landscape_cover', runId: 2, error: '', audioJobId: 'audio1', videoJobId: 'video1', writingTaskId: 'writing1', writingVersionId: 'version1', finalWritingVersionId: null, actualDurationSeconds: null, widescreenTaskId: null, widescreenCoverId: null, durationTaskId: null, contentCheckWarnings: [], contentCheckTaskId: null, landscapeTaskId: 'background1', portraitTaskId: null, landscapeCoverId: null, portraitCoverId: null, publishTaskId: null, createdAt: '', updatedAt: '', ...overrides,
})

it('announces wrong-notebook intervention once, and again only after the workflow resumes', async () => {
  const snapshot = async (value: AutomationRun) => {
    vi.mocked(invoke).mockResolvedValueOnce([value])
    await automation.refreshAutomation()
  }
  await snapshot(run({ stage: 'audio' }))
  const blocked = run({ stage: 'audio', status: 'waiting_user', error: '[wrong_notebook] 当前标签页不是本任务已记录的笔记本，已停止操作。' })
  await snapshot(blocked)
  await snapshot({ ...blocked, updatedAt: 'later' })
  expect(playVoiceReminder).toHaveBeenCalledExactlyOnceWith('attention')
  await snapshot(run({ stage: 'audio', runId: 3 }))
  await snapshot({ ...blocked, runId: 3 })
  expect(playVoiceReminder).toHaveBeenCalledTimes(2)
})

it('does not announce historical blocks, manual pauses, cancellations or automatic retries', async () => {
  for (const value of [
    run({ status: 'waiting_user', error: '历史错误' }),
    run({ status: 'running', error: '正在自动切换模型' }),
    run({ status: 'paused', error: '' }),
    run({ status: 'cancelled', error: '已停止' }),
  ]) {
    vi.mocked(invoke).mockResolvedValueOnce([value])
    await automation.refreshAutomation()
  }
  expect(playVoiceReminder).not.toHaveBeenCalled()
})

it('announces a workflow paused by an error and ignores repeated snapshots', async () => {
  automation.automationRuns.value = [run()]
  vi.mocked(invoke).mockResolvedValue([run({ status: 'paused', error: '封面导出失败' })])
  await automation.refreshAutomation()
  await automation.refreshAutomation()
  expect(playVoiceReminder).toHaveBeenCalledExactlyOnceWith('attention')
})
beforeEach(() => {
  mockResizeObserver()
  vi.resetAllMocks(); automationRuns.value = []; automationConsent.value = false; automationAccount.value = null
  vi.mocked(loadAutomationPresets).mockResolvedValue({ items: [], defaultId: null })
  vi.spyOn(automation, 'getAutomationAccountReuse').mockResolvedValue(true)
  vi.mocked(douyinCollectionOptions).mockResolvedValue([])
  vi.mocked(listMusicAssets).mockResolvedValue([])
  vi.mocked(mediaSource).mockResolvedValue('')
  vi.mocked(readBackground).mockResolvedValue(new ArrayBuffer(4))
  vi.mocked(decodeBackground).mockResolvedValue({} as globalThis.HTMLImageElement)
  vi.mocked(coverPng).mockResolvedValue([1, 2, 3])
  vi.mocked(listProviders).mockResolvedValue([
    { id: 'text1', name: '文本', modelKind: 'text', baseUrl: 'http://localhost', modelName: 'text', reasoningEffort: null, retryCount: 3, isDefault: true, isEnabled: true, credentialStatus: 'available' },
    { id: 'image1', name: '图片', modelKind: 'image', baseUrl: 'http://localhost', modelName: 'image', reasoningEffort: null, retryCount: 3, isDefault: true, isEnabled: true, credentialStatus: 'available' },
  ])
})

describe('automatic cover execution outside the cover page', () => {
  it('keeps blue gold and an explicitly empty footer when switching to complete covers', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } }) } })
    await flushPromises()
    await chooseSelect(wrapper, '#automation-cover-template', '典藏蓝金 · 系列读书 · 章节解读')
    await wrapper.get('#automation-cover-footer').setValue('')
    await chooseSelect(wrapper, '#automation-cover-mode', 'AI 整图封面')
    expect(wrapper.get('[aria-label="整图使用典藏蓝金"]').attributes('aria-checked')).toBe('true')
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ coverTemplateId: 'blueGold', coverTextMode: 'embedded', coverFooter: '' }) })
    wrapper.unmount()
  })
  it('applies a default across books, keeps authorization separate and rejects unavailable models', async () => {
    const settings = { textProviderId: 'deleted-model', imageProviderId: 'image1', videoMode: 'static' as const, theme: 'classic' as const, coverTextMode: 'overlay' as const, coverTemplateId: 'spotlight' as const, videoSubtitle: { ...emptyStaticConfig().subtitle, fontSize: 96 }, musicVolume: 0.3, collectionName: '读书', allowDownload: false }
    vi.mocked(loadAutomationPresets).mockResolvedValue({ defaultId: 'preset1', items: [{ id: 'preset1', name: '我的常用', settings }] })
    const wrapper = mount(AutomationSetup, { props: { projectId: 'another-book', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-video-mode').text()).toBe('背景图文视频')
    expect(wrapper.get('#automation-cover-template').text()).toBe('黑金焦点')
    expect(wrapper.text()).toContain('模型已删除或停用')
    expect(wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.attributes('disabled')).toBeDefined()
    expect(automationConsent.value).toBe(false); expect(automationAccount.value).toBeNull()
    await wrapper.setProps({ projectId: 'third-book' }); await flushPromises()
    expect(wrapper.get('#automation-cover-template').text()).toBe('黑金焦点')
    wrapper.unmount()
  })
  it.each([
    { kind: 'asset' as const, assetId: 'source1' },
    { kind: 'chapter' as const, chapterId: 'chapter1' },
  ].flatMap(source => (['spotlight', 'signal'] as const).map(templateId => ({ source, templateId }))))('submits $templateId for $source.kind and omits it for embedded images', async ({ source, templateId }) => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue({ projectId: 'book1', source }) } })
    await flushPromises()
    expect(wrapper.get('#automation-cover-template').text()).toBe('AI 推荐排版')
    const template = coverTemplates[templateId]
    await chooseSelect(wrapper, '#automation-cover-template', `${template.label} · ${template.description}`)
    expect(wrapper.get('[aria-label="封面排版样式示意"]').text()).toContain(template.label)
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ source, coverTemplateId: templateId }) })
    await chooseSelect(wrapper, '#automation-cover-mode', 'AI 整图封面')
    expect(wrapper.find('#automation-cover-template').exists()).toBe(false)
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ coverTextMode: 'embedded', coverTemplateId: null }) })
    wrapper.unmount()
  })
  it.each(['spotlight', undefined] as const)('restores and locks frozen cover style %s', async template => {
    const saved = run({ status: 'paused' })
    saved.input.selection.coverTemplateId = template
    automationRuns.value = [saved]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-cover-template').text()).toBe(template ? '黑金焦点' : 'AI 推荐排版')
    expect(wrapper.get('#automation-cover-template').attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })
  it('sends selected music and volume at start and freezes controls on an active task', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '测试账号', key: 'music-account' }
    vi.mocked(listMusicAssets).mockResolvedValue([{ id: 'music1', projectId: 'book1', chapterId: 'other-chapter', assetType: 'audio', originalName: '舒缓古琴.wav', filePath: 'D:/古琴.wav', existsStatus: 'available' } as Awaited<ReturnType<typeof listMusicAssets>>[number]])
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } }) } })
    await flushPromises()
    expect(wrapper.get('#automation-music').text()).toContain('舒缓古琴.wav')
    expect(listMusicAssets).toHaveBeenCalledWith('book1')
    await wrapper.get('#automation-music input[value="music1"]').setValue(true)
    await wrapper.get('#automation-music-volume').setValue('15')
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ backgroundMusic: { assetId: 'music1', sha256: '', volume: 0.15 } }) })
    const active = run()
    active.input.selection.backgroundMusic = { assetId: 'music1', sha256: 'a'.repeat(64), volume: 0.15 }
    automationRuns.value = [active]; await flushPromises()
    expect(wrapper.get('#automation-music').attributes('disabled')).toBeDefined()
    expect(wrapper.get('#automation-music-volume').attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })
  it.each(['landscape_cover', 'portrait_cover', 'widescreen_cover'])('passes embedded text mode to the shared renderer for %s', async stage => {
    const config = { ...newCover('整图标题'), textMode: 'embedded' as const, backgroundAssetId: 'complete-cover' }
    vi.mocked(invoke).mockResolvedValue(config)
    await renderAutomationCover(run({ stage }))
    expect(coverPng).toHaveBeenCalledWith(config, expect.anything())
    expect(invoke).toHaveBeenCalledWith('complete_automation_cover', expect.objectContaining({ stage, png: [1, 2, 3] }))
  })
  it('exports the widescreen cover with the existing renderer and skips an already saved output', async () => {
    vi.mocked(invoke).mockResolvedValue({ ...newCover('宽屏'), width: 1920, height: 1080, backgroundAssetId: 'wide-background' })
    await renderAutomationCover(run({ stage: 'widescreen_cover', widescreenTaskId: 'wide-task' }))
    expect(readBackground).toHaveBeenCalledWith('book1', 'wide-background')
    expect(coverPng).toHaveBeenCalledOnce()
    expect(invoke).toHaveBeenCalledWith('complete_automation_cover', { id: 'run1', runId: 2, stage: 'widescreen_cover', png: [1, 2, 3] })
    await renderAutomationCover(run({ stage: 'widescreen_cover', widescreenCoverId: 'saved' }))
    expect(coverPng).toHaveBeenCalledOnce()
  })
  it('renders the frozen background once and includes run generation and stage', async () => {
    let release!: (value: number[]) => void
    vi.mocked(coverPng).mockImplementation(() => new Promise(resolve => { release = resolve }))
    vi.mocked(invoke).mockResolvedValue({ ...newCover('本次文案'), backgroundAssetId: 'background1' })
    const pending = renderAutomationCover(run()); await flushPromises()
    await renderAutomationCover(run())
    expect(coverPng).toHaveBeenCalledTimes(1)
    release([1, 2, 3]); await pending
    expect(readBackground).toHaveBeenCalledWith('book1', 'background1')
    expect(invoke).toHaveBeenCalledWith('complete_automation_cover', { id: 'run1', runId: 2, stage: 'landscape_cover', png: [1, 2, 3] })
  })
  it('does not render completed, paused or non-cover work', async () => {
    for (const overrides of [{ status: 'paused' as const }, { landscapeCoverId: 'saved' }, { stage: 'render' }]) await renderAutomationCover(run(overrides))
    expect(invoke).not.toHaveBeenCalled(); expect(coverPng).not.toHaveBeenCalled()
  })
  it('records decoding failures without generating another paid image', async () => {
    vi.mocked(invoke).mockResolvedValue({ ...newCover('本次文案'), backgroundAssetId: 'background1' })
    vi.mocked(decodeBackground).mockRejectedValue(new Error('bad image'))
    await renderAutomationCover(run())
    expect(invoke).toHaveBeenCalledWith('fail_automation_cover', { id: 'run1', runId: 2, stage: 'landscape_cover' })
    expect(coverPng).not.toHaveBeenCalled()
    expect(vi.mocked(invoke).mock.calls.map(call => call[0])).toEqual(['automation_cover', 'fail_automation_cover'])
  })
})

describe('automatic workflow setup', () => {
  it.each([
    { kind: 'asset' as const, assetId: 'source1' },
    { kind: 'chapter' as const, chapterId: 'chapter1' },
  ])('starts $kind creation as a background subtitle video', async source => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue({ projectId: 'book1', source }) } })
    await flushPromises()
    expect(wrapper.get('#automation-video-mode').text()).toBe('动画视频')
    const options = await openSelect(wrapper, '#automation-video-mode')
    await options.findAll('[role="option"]').find(option => option.text() === '背景图文视频')!.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(wrapper.find('#automation-theme').exists()).toBe(false)
    expect(wrapper.get('#automation-video-mode-hint').text()).toContain('16:9')
    expect(wrapper.get('#automation-video-mode-hint').text()).toContain('图片内的文字')
    expect(wrapper.find('.static-preview canvas.reading-layout').exists()).toBe(true)
    expect(wrapper.get('#automation-subtitle-text-color').element).toHaveProperty('value', '#f5f3ee')
    expect(wrapper.get('#automation-subtitle-subtitle-style').text()).toBe('投影')
    await chooseSelect(wrapper, '#automation-cover-mode', 'AI 整图封面')
    expect(wrapper.find('.static-preview canvas.reading-layout').exists()).toBe(false)
    await chooseSelect(wrapper, '#automation-cover-mode', 'AI 背景 + 本地排字')
    await wrapper.get('#automation-subtitle-font-size').setValue('96')
    await chooseSelect(wrapper, '#automation-subtitle-position', '居中')
    await chooseSelect(wrapper, '#automation-subtitle-subtitle-style', '底板')
    await wrapper.get('button[aria-label="字幕文字：暖黄"]').trigger('click')
    await wrapper.get('#automation-subtitle-effect-color').setValue('#123456')
    await wrapper.get('#automation-subtitle-bold').trigger('click')
    await flushPromises()
    expect(wrapper.get('.static-caption').classes()).toContain('centered')
    expect(wrapper.get('.static-caption-text').attributes('style')).toContain('font-weight: 700')
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ source, videoMode: 'static', videoSubtitle: { fontSize: 96, position: 'center', textColor: '#ffd166', effectColor: '#123456', style: 'box', bold: true } }) })
    wrapper.unmount()
  })

  it.each([undefined, { fontSize: 96, position: 'center' as const, textColor: '#ffd166', effectColor: '#123456', style: 'box' as const, bold: true }])('restores frozen subtitle settings with old defaults: %j', async videoSubtitle => {
    const saved = run({ status: 'paused' })
    saved.input.selection.videoMode = 'static'
    saved.input.selection.videoSubtitle = videoSubtitle
    automationRuns.value = [saved]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-subtitle-font-size').element).toHaveProperty('value', String(videoSubtitle?.fontSize ?? 72))
    expect(wrapper.get('#automation-subtitle-text-color').element).toHaveProperty('value', videoSubtitle?.textColor ?? '#ffffff')
    expect(wrapper.get('#automation-subtitle-position').text()).toBe(videoSubtitle ? '居中' : '靠下')
    expect(wrapper.get('#automation-subtitle-subtitle-style').text()).toBe(videoSubtitle ? '底板' : '描边')
    expect(wrapper.get('#automation-subtitle-bold').attributes('aria-pressed')).toBe(String(videoSubtitle?.bold ?? false))
    for (const control of wrapper.get('.static-settings').findAll('input,button')) expect(control.attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })

  it('blocks invalid subtitle sizes before saving the source and retains settings when switching modes', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    const saveSource = vi.fn()
    const wrapper = mount(AutomationSetup, { props: { saveSource } })
    await flushPromises()
    await chooseSelect(wrapper, '#automation-video-mode', '背景图文视频')
    const start = () => wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
    for (const size of ['', '47', '121', '72.5']) {
      await wrapper.get('#automation-subtitle-font-size').setValue(size)
      expect(start().attributes('disabled')).toBeDefined()
      await start().trigger('click')
    }
    expect(saveSource).not.toHaveBeenCalled()
    await wrapper.get('#automation-subtitle-font-size').setValue('100')
    expect(start().attributes('disabled')).toBeUndefined()
    await chooseSelect(wrapper, '#automation-video-mode', '动画视频')
    expect(wrapper.find('#automation-subtitle-font-size').exists()).toBe(false)
    await chooseSelect(wrapper, '#automation-video-mode', '背景图文视频')
    expect(wrapper.get('#automation-subtitle-font-size').element).toHaveProperty('value', '100')
    wrapper.unmount()
  })

  it.each(['static', undefined] as const)('restores and locks video mode %s', async videoMode => {
    const saved = run({ status: 'paused' })
    saved.input.selection.videoMode = videoMode
    automationRuns.value = [saved]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-video-mode').text()).toBe(videoMode === 'static' ? '背景图文视频' : '动画视频')
    expect(wrapper.get('#automation-video-mode').attributes('disabled')).toBeDefined()
    expect(wrapper.find('#automation-theme').exists()).toBe(videoMode !== 'static')
    wrapper.unmount()
  })

  it.each([
    { kind: 'asset' as const, assetId: 'source1' },
    { kind: 'chapter' as const, chapterId: 'chapter1' },
  ])('starts $kind creation using the selected complete-cover mode', async source => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue({ projectId: 'book1', source }) } })
    await flushPromises()
    expect(wrapper.get('#automation-cover-mode').text()).toBe('AI 背景 + 本地排字')
    const options = await openSelect(wrapper, '#automation-cover-mode')
    await options.findAll('[role="option"]').find(option => option.text() === 'AI 整图封面')!.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(wrapper.get('#automation-cover-mode-hint').text()).toContain('自动采用并导出，不再叠字')
    expect(wrapper.text()).toContain('4:3、3:4与16:9各一张AI 整图封面')
    expect(wrapper.text()).toContain('AI 中文可能有误')
    await wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ source, coverTextMode: 'embedded' }) })
    wrapper.unmount()
  })

  it.each(['embedded', undefined] as const)('restores and locks the frozen cover mode %s for an unfinished run', async mode => {
    const saved = run({ status: 'paused' })
    saved.input.selection.coverTextMode = mode
    automationRuns.value = [saved]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-cover-mode').text()).toBe(mode === 'embedded' ? 'AI 整图封面' : 'AI 背景 + 本地排字')
    expect(wrapper.get('#automation-cover-mode').attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })

  it('waits for account reuse settings to finish saving before starting a new automatic task', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '已确认账号', key: 'identity' }
    let finish!: () => void
    vi.spyOn(automation, 'setAutomationAccountReuse').mockImplementation(() => new Promise(resolve => { finish = resolve }))
    const saveSource = vi.fn()
    const wrapper = mount(AutomationSetup, { props: { saveSource } }); await flushPromises()
    const preference = wrapper.get('label[for] [role="checkbox"]')
    await preference.trigger('click'); await flushPromises()
    const start = () => wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
    expect(start().attributes('disabled')).toBeDefined()
    expect(wrapper.emitted('busy')?.at(-1)).toEqual([true])
    await start().trigger('click'); await flushPromises()
    expect(saveSource).not.toHaveBeenCalled()
    finish(); await flushPromises()
    expect(start().attributes('disabled')).toBeUndefined()
    expect(wrapper.emitted('busy')?.at(-1)).toEqual([false])
    wrapper.unmount()
  })

  it('saves collections with Enter and supports choosing, renaming, deleting and reopening without starting work', async () => {
    let saved = ['甲子读书 | 读懂一本书', '三国风云录']
    vi.mocked(douyinCollectionOptions).mockImplementation(async () => [...saved])
    vi.mocked(saveDouyinCollectionOptions).mockImplementation(async values => {
      saved = [...new Set(values.map(value => value.trim()))]
      return [...saved]
    })
    const saveSource = vi.fn()
    const wrapper = mount(AutomationSetup, { attachTo: document.body, props: { saveSource } })
    const popup = () => new DOMWrapper(document.querySelector<HTMLElement>('[data-saved-options="automation-collection-name"]')!)
    await flushPromises()
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    const input = wrapper.get('#automation-collection-name')
    expect(input.attributes('autocomplete')).toBe('off')
    await wrapper.get('[aria-label="展开合集选项"]').trigger('click'); await flushPromises()
    expect(popup().findAll('[data-option-select]')).toHaveLength(2)
    await popup().get('[aria-label="选择 三国风云录"]').trigger('click'); await flushPromises()
    expect(input.element).toHaveProperty('value', '三国风云录')
    expect(saveDouyinCollectionOptions).not.toHaveBeenCalled()
    await input.setValue('  历史精讲  ')
    await input.trigger('keydown', { key: 'Enter', isComposing: true }); await flushPromises()
    expect(saveDouyinCollectionOptions).not.toHaveBeenCalled()
    await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(input.element).toHaveProperty('value', '历史精讲')
    expect(saveDouyinCollectionOptions).toHaveBeenCalledWith(['历史精讲', '甲子读书 | 读懂一本书', '三国风云录'])
    await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(saveDouyinCollectionOptions).toHaveBeenCalledOnce()
    await wrapper.get('[aria-label="展开合集选项"]').trigger('click'); await flushPromises()
    await popup().get('[aria-label="编辑选项 历史精讲"]').trigger('click'); await flushPromises()
    await popup().get('input').setValue(' 历史人物精讲 ')
    await popup().get('input').trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(input.element).toHaveProperty('value', '历史人物精讲')
    await popup().get('[aria-label="删除选项 历史人物精讲"]').trigger('click'); await flushPromises()
    expect(saved).toEqual(['甲子读书 | 读懂一本书', '三国风云录'])
    expect(input.element).toHaveProperty('value', '历史人物精讲')
    expect(popup().text()).toContain('不会创建、重命名或删除抖音上的合集')
    wrapper.unmount()
    const reopened = mount(AutomationSetup, { attachTo: document.body, props: { saveSource } }); await flushPromises()
    reopened.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    await reopened.get('[aria-label="展开合集选项"]').trigger('click'); await flushPromises()
    expect(popup().findAll('[data-option-select]').map(option => option.text())).toEqual(saved)
    expect(saveSource).not.toHaveBeenCalled()
    expect(invoke).not.toHaveBeenCalled()
    reopened.unmount()
  })

  it('retries collection loading and keeps the input and saved options when a write fails', async () => {
    vi.mocked(douyinCollectionOptions).mockRejectedValueOnce('数据库读取失败').mockResolvedValue(['读书'])
    const wrapper = mount(AutomationSetup, { attachTo: document.body, props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    const input = wrapper.get('#automation-collection-name')
    expect(input.attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('合集选项读取失败')
    await wrapper.findAll('button').find(button => button.text() === '重新读取合集选项')!.trigger('click'); await flushPromises()
    expect(input.attributes('disabled')).toBeUndefined()
    vi.mocked(saveDouyinCollectionOptions).mockRejectedValueOnce('保存失败').mockResolvedValue(['新合集', '读书'])
    await input.setValue('新合集'); await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(input.element).toHaveProperty('value', '新合集')
    expect(wrapper.get('[role="alert"]').text()).toBe('保存失败')
    await wrapper.get('[aria-label="展开合集选项"]').trigger('click'); await flushPromises()
    const popup = new DOMWrapper(document.querySelector<HTMLElement>('[data-saved-options="automation-collection-name"]')!)
    expect(popup.findAll('[data-option-select]')).toHaveLength(1)
    expect(popup.text()).toContain('读书')
    await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(wrapper.text()).toContain('选项已保存')
    expect(saveDouyinCollectionOptions).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })

  it('blocks starting or repeating a collection save while persistence is pending', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '本次账号', key: 'identity' }
    let finish!: (values: string[]) => void
    vi.mocked(saveDouyinCollectionOptions).mockImplementation(() => new Promise(resolve => { finish = resolve }))
    const saveSource = vi.fn()
    const wrapper = mount(AutomationSetup, { attachTo: document.body, props: { saveSource } }); await flushPromises()
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    const input = wrapper.get('#automation-collection-name')
    await input.setValue('读书合集'); await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(input.attributes('disabled')).toBeDefined()
    const start = wrapper.findAll('button').find(button => button.text().includes('正在准备'))!
    expect(start.attributes('disabled')).toBeDefined()
    await start.trigger('click'); await input.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(saveSource).not.toHaveBeenCalled()
    expect(saveDouyinCollectionOptions).toHaveBeenCalledOnce()
    finish(['读书合集']); await flushPromises()
    expect(input.attributes('disabled')).toBeUndefined()
    expect(wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.attributes('disabled')).toBeUndefined()
    wrapper.unmount()
  })

  it('starts a chapter with the same image, account and complete publishing setup as a whole book', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '精讲账号', key: 'chapter-account' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const source = { projectId: 'book1', source: { kind: 'chapter' as const, chapterId: 'chapter-one' } }
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue(source) } })
    await flushPromises()
    expect(wrapper.get('#automation-image').text()).toContain('图片')
    expect(wrapper.text()).toContain('三尺寸封面和视频')
    expect(wrapper.text()).toContain('本次发布账号（选填）与合集')
    expect(wrapper.get('#automation-publish-mode').text()).toContain('定时发布')
    expect(wrapper.findComponent(DateTimePicker).exists()).toBe(true)
    const start = wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
    expect(start.attributes('disabled')).toBeUndefined()
    await start.trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ ...source, imageProviderId: 'image1', textProviderId: 'text1', theme: 'classic', collectionName: null, allowDownload: false, publishMode: 'scheduled', scheduledAt: expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:00\+08:00$/) }) })
    wrapper.unmount()
  })

  it('offers all 42 styles and freezes engine ink wash without requesting per-scene paintings', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '精讲账号', key: 'classic-account' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const source = { projectId: 'book1', source: { kind: 'asset' as const, assetId: 'source1' } }
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn().mockResolvedValue(source) } })
    await flushPromises()
    expect(wrapper.get('#automation-theme').text()).toBe('书卷手绘')
    const options = await openSelect(wrapper, '#automation-theme')
    expect(options.findAll('[role="option"]').map(option => option.text())).toEqual(Object.values(videoThemes))
    expect(options.findAll('[role="option"]')).toHaveLength(42)
    await options.findAll('[role="option"]').find(option => option.text() === '水墨宣纸')!.trigger('keydown', { key: 'Enter' }); await flushPromises()
    expect(wrapper.text()).not.toContain('逐镜生成一张精细水墨画作')
    const start = wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
    await start.trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ ...source, theme: 'ink-wash' }) })
    const input = vi.mocked(invoke).mock.calls.find(call => call[0] === 'start_automation')![1] as { input: automation.AutomationInput }
    expect(input.input.detailedInk).toBeUndefined()
  })

  it('labels a saved ink automation as historical and resets new creation to classic when it ends', async () => {
    const active = run()
    active.input.selection.theme = 'ink'
    active.input.selection.detailedInk = true
    automationRuns.value = [active]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-theme').text()).toBe('水墨宣纸（历史主题）')
    expect(wrapper.get('#automation-theme').attributes('disabled')).toBeDefined()
    automationRuns.value = []
    await flushPromises()
    expect(wrapper.get('#automation-theme').text()).toBe('书卷手绘')
    expect(active.input.selection.theme).toBe('ink')
    wrapper.unmount()
  })

  it('shows the active task models after reopening and after an automatic switch', async () => {
    const providers = await listProviders()
    vi.mocked(listProviders).mockResolvedValue([...providers,
      { ...providers[0]!, id: 'chosen-text', name: '本次文本', isDefault: false },
      { ...providers[1]!, id: 'chosen-image', name: '本次图片', isDefault: false },
    ])
    const active = run()
    active.input.selection.textProviderId = 'chosen-text'
    active.input.selection.imageProviderId = 'chosen-image'
    automationRuns.value = [active]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
    await flushPromises()
    expect(wrapper.get('#automation-text').text()).toContain('本次文本')
    expect(wrapper.get('#automation-image').text()).toContain('本次图片')
    automationRuns.value = [run()]
    await flushPromises()
    expect(wrapper.get('#automation-text').text()).toContain('文本')
    expect(wrapper.get('#automation-text').text()).not.toContain('本次文本')
    expect(invoke).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('requires fresh per-task authorization for automatic submission even when upload consent was remembered', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '本次账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [] : run())
    const saveSource = vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } })
    const wrapper = mount(AutomationSetup, { props: { saveSource } })
    await flushPromises()
    const select = () => chooseSelect(wrapper, '#automation-publish-delivery', '全自动提交抖音')
    const start = () => wrapper.findAll('button').find(button => button.text() === '自动制作并提交抖音')!
    const consent = () => wrapper.get('[aria-label="授权本次自动制作并提交抖音"]').trigger('click')
    await select()
    expect(start().attributes('disabled')).toBeDefined()
    await consent()
    expect(start().attributes('disabled')).toBeUndefined()
    await chooseSelect(wrapper, '#automation-publish-delivery', '制作后自动上传抖音')
    await select()
    expect(start().attributes('disabled')).toBeDefined()
    await consent()
    await start().trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ publishDelivery: 'submit', bindAccount: true }) })
    expect(start().attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })
  it('requires explicit consent and the confirmed visible account before starting in upload mode', async () => {
    const account = { id: null, name: '本次账号', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async command => ['prepare_automation_account', 'confirm_automation_account'].includes(command) ? account : command === 'automation_snapshot' ? [run()] : run())
    const saveSource = vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } })
    const wrapper = mount(AutomationSetup, { props: { saveSource } })
    await flushPromises()
    await chooseSelect(wrapper, '#automation-publish-delivery', '制作后自动上传抖音')
    const button = (label: string) => wrapper.findAll('button').find(button => button.text() === label)!
    expect(button('自动制作并准备发布').attributes('disabled')).toBeDefined()
    await button('打开抖音并读取账号').trigger('click'); await flushPromises()
    expect(wrapper.get('#automation-account-name').element).toHaveProperty('value', '本次账号')
    await button('确认使用此账号').trigger('click'); await flushPromises()
    expect(button('自动制作并准备发布').attributes('disabled')).toBeDefined()
    await wrapper.get('[aria-label="允许自动制作和上传"]').trigger('click'); await flushPromises()
    expect(button('自动制作并准备发布').attributes('disabled')).toBeUndefined()
    await button('自动制作并准备发布').trigger('click'); await flushPromises()
    expect(saveSource).toHaveBeenCalledTimes(1)
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' }, textProviderId: 'text1', imageProviderId: 'image1', format: 'deep_dive', collectionName: null, publishDelivery: 'upload' }) })
    expect(wrapper.emitted('busy')?.at(-1)).toEqual([false])
    wrapper.unmount()
  })
  it('saves the chosen collection at startup and does not ask for the same account after remounting', async () => {
    const account = { id: null, name: '本次账号', key: 'identity' }
    automationConsent.value = true
    vi.mocked(invoke).mockImplementation(async command => ['prepare_automation_account', 'confirm_automation_account'].includes(command) ? account : command === 'automation_snapshot' ? [] : run())
    const saveSource = vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } })
    const wrapper = mount(AutomationSetup, { props: { saveSource } })
    await flushPromises()
    const button = (label: string) => wrapper.findAll('button').find(button => button.text() === label)!
    await button('打开抖音并读取账号').trigger('click'); await flushPromises()
    await button('确认使用此账号').trigger('click'); await flushPromises()
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named')
    await flushPromises()
    expect(button('自动制作并准备发布').attributes('disabled')).toBeDefined()
    await wrapper.get('#automation-collection-name').setValue('  甲子读书 | 读懂一本书  ')
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    expect(wrapper.get('#automation-collection-name').element).toHaveProperty('value', '  甲子读书 | 读懂一本书  ')
    await button('自动制作并准备发布').trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ collectionName: '甲子读书 | 读懂一本书' }) })
    expect(vi.mocked(invoke).mock.calls.filter(call => call[0] === 'confirm_automation_account')).toHaveLength(1)
    wrapper.unmount()
    const reopened = mount(AutomationSetup, { props: { saveSource } }); await flushPromises()
    expect(reopened.text()).toContain('账号已确认，后续步骤自动沿用')
    expect(reopened.findAll('button').find(button => button.text() === '确认使用此账号')).toBeUndefined()
    expect(vi.mocked(invoke).mock.calls.filter(call => call[0] === 'confirm_automation_account')).toHaveLength(1)
    reopened.unmount()
  })
  it('lets the user confirm the nickname at the start when the upload page cannot display it', async () => {
    const account = { id: null, name: '', key: 'identity' }
    vi.mocked(invoke).mockImplementation(async (command, args) => command === 'prepare_automation_account' ? account : command === 'confirm_automation_account' ? (args as { expected: typeof account }).expected : undefined)
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } }); await flushPromises()
    const button = (label: string) => wrapper.findAll('button').find(button => button.text() === label)!
    await button('打开抖音并读取账号').trigger('click'); await flushPromises()
    expect(button('确认使用此账号').attributes('disabled')).toBeDefined()
    await wrapper.get('#automation-account-name').setValue('已核对的昵称')
    await button('确认使用此账号').trigger('click'); await flushPromises()
    expect(automationAccount.value).toEqual({ ...account, name: '已核对的昵称' })
    expect(invoke).toHaveBeenCalledWith('confirm_automation_account', { expected: { ...account, name: '已核对的昵称' } })
    wrapper.unmount()
  })
  it('clears stale account confirmation on a failed reread without discarding the collection', async () => {
    automationConsent.value = true
    automationAccount.value = { id: null, name: '原账号', key: 'old' }
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } }); await flushPromises()
    await chooseSelect(wrapper, '#automation-publish-delivery', '制作后自动上传抖音')
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    await wrapper.get('#automation-collection-name').setValue('本次合集')
    vi.mocked(invoke).mockRejectedValue('请先登录')
    await wrapper.findAll('button').find(button => button.text() === '打开抖音并读取账号')!.trigger('click'); await flushPromises()
    expect(automationAccount.value).toBeNull()
    expect(wrapper.get('#automation-collection-name').element).toHaveProperty('value', '本次合集')
    expect(wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!.attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })
  it('recovers a failed account confirmation by rereading the account while retaining the chosen collection', async () => {
    automationConsent.value = true
    let observed = { id: null, name: '原账号', key: 'old' }
    let confirmationFails = true
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      if (command === 'prepare_automation_account') return { ...observed }
      if (command === 'confirm_automation_account') {
        if (confirmationFails) throw '账号已变化，请重新读取并核对。'
        return (args as { expected: typeof observed }).expected
      }
      if (command === 'automation_snapshot') return []
      return run()
    })
    const saveSource = vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } })
    const wrapper = mount(AutomationSetup, { props: { saveSource } }); await flushPromises()
    await chooseSelect(wrapper, '#automation-publish-delivery', '制作后自动上传抖音')
    const button = (label: string) => wrapper.findAll('button').find(button => button.text() === label)!
    wrapper.findAllComponents({ name: 'UiSelect' }).find(component => component.find('#automation-collection').exists())!.vm.$emit('update:modelValue', 'named'); await flushPromises()
    await wrapper.get('#automation-collection-name').setValue('本次合集')
    await button('打开抖音并读取账号').trigger('click'); await flushPromises()
    await button('确认使用此账号').trigger('click'); await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toContain('账号已变化')
    expect(automationAccount.value).toBeNull()
    expect(button('自动制作并准备发布').attributes('disabled')).toBeDefined()
    expect(saveSource).not.toHaveBeenCalled()
    observed = { id: null, name: '新账号', key: 'new' }; confirmationFails = false
    await button('打开抖音并读取账号').trigger('click'); await flushPromises()
    await button('确认使用此账号').trigger('click'); await flushPromises()
    expect(automationAccount.value).toEqual(observed)
    expect(wrapper.get('#automation-collection-name').element).toHaveProperty('value', '本次合集')
    await button('自动制作并准备发布').trigger('click'); await flushPromises()
    expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ collectionName: '本次合集' }) })
    wrapper.unmount()
  })
  it('restores a paused task account and collection without treating the saved nickname as a new confirmation', async () => {
    const active = run({ status: 'paused' })
    active.input.account = { id: null, name: '已保存账号', key: 'saved' }
    active.input.selection.collectionName = '已保存合集'
    automationRuns.value = [active]
    const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } }); await flushPromises()
    expect(wrapper.get('#automation-account-name').element).toHaveProperty('value', '已保存账号')
    expect(wrapper.get('#automation-collection-name').element).toHaveProperty('value', '已保存合集')
    expect(wrapper.get('#automation-collection').attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('已保存本次任务的账号与合集')
    expect(wrapper.text()).not.toContain('账号已确认，后续步骤自动沿用')
    expect(automationAccount.value).toBeNull()
    expect(invoke).not.toHaveBeenCalled()
    wrapper.unmount()
  })
  it('keeps the request identity on failed start and exposes the error without starting from partial input', async () => {
    automationConsent.value = true; automationAccount.value = { id: null, name: '账号', key: 'one' }
    vi.mocked(invoke).mockRejectedValue('运行环境缺失')
    const saveSource = vi.fn().mockResolvedValue({ projectId: 'book1', source: { kind: 'asset', assetId: 'source1' } })
    const wrapper = mount(AutomationSetup, { props: { saveSource } }); await flushPromises()
    const start = () => wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
    await start().trigger('click'); await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toContain('运行环境缺失')
    await start().trigger('click'); await flushPromises()
    const inputs = vi.mocked(invoke).mock.calls.filter(call => call[0] === 'start_automation').map(call => call[1])
    expect(inputs).toHaveLength(2); expect(inputs[0]).toEqual(inputs[1])
    wrapper.unmount()
  })
})

it('allows a different chapter to queue with its own settings and keeps the queued scope locked', async () => {
  const current = run({ chapterId: 'chapter-first' });
  current.input.account = { id: null, name: '队列账号', key: 'queue-account' };
  automationRuns.value = [current];
  automationConsent.value = true;
  const source = { projectId: 'book1', source: { kind: 'chapter' as const, chapterId: 'chapter-second' } };
  const saveSource = vi.fn().mockResolvedValue(source);
  vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? automationRuns.value : run());
  const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', chapterId: 'chapter-second', saveSource } });
  await flushPromises();
  await chooseSelect(wrapper, '#automation-video-mode', '背景图文视频');
  const button = wrapper.findAll('button').find(item => item.text() === '加入自动制作队列')!;
  expect(button.attributes('disabled')).toBeUndefined();
  await button.trigger('click'); await flushPromises();
  expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ ...source, videoMode: 'static', scheduleFromRunId: current.id }) });
  automationRuns.value = [current, run({ id: 'second', chapterId: 'chapter-second', status: 'queued' })];
  await flushPromises();
  expect(wrapper.text()).toContain('当前内容已加入队列');
  expect(wrapper.get('#automation-video-mode').attributes('disabled')).toBeDefined();
  expect(wrapper.find('#automation-publish-mode').exists()).toBe(false);
  wrapper.unmount();
});

it('defaults to pool delivery without requiring Douyin account confirmation and ignores awaiting_publish runs when queueing', async () => {
  automationConsent.value = true
  automationAccount.value = null
  const awaiting = run({ id: 'awaiting-1', projectId: 'other-book', status: 'awaiting_publish', stage: 'publishing', publishTaskId: 'pub1' })
  automationRuns.value = [awaiting]
  const source = { projectId: 'book1', source: { kind: 'chapter' as const, chapterId: 'chapter-fresh' } }
  const saveSource = vi.fn().mockResolvedValue(source)
  vi.mocked(invoke).mockImplementation(async command => command === 'automation_snapshot' ? [awaiting] : run())
  const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', chapterId: 'chapter-fresh', saveSource } })
  await flushPromises()
  expect(wrapper.get('#automation-publish-delivery').text()).toContain('放入待发布池')
  expect(wrapper.text()).toContain('未绑定账号 · 制作完成后放入待发布池')
  const start = wrapper.findAll('button').find(item => item.text() === '自动制作并准备发布')!
  expect(start.attributes('disabled')).toBeUndefined()
  await start.trigger('click'); await flushPromises()
  expect(invoke).toHaveBeenCalledWith('start_automation', { input: expect.objectContaining({ ...source, publishDelivery: 'pool', bindAccount: false, scheduleFromRunId: null }) })
  // If user opens Douyin and cancels binding in pool mode, starting remains allowed.
  vi.mocked(invoke).mockImplementationOnce(async () => ({ id: null, name: '未确认昵称', key: 'k' }))
  await wrapper.findAll('button').find(item => item.text() === '打开抖音并读取账号')!.trigger('click')
  await flushPromises()
  expect(start.attributes('disabled')).toBeDefined()
  await wrapper.findAll('button').find(item => item.text() === '暂不绑定账号')!.trigger('click')
  await flushPromises()
  expect(start.attributes('disabled')).toBeUndefined()
  // Confirming an account explicitly sends bindAccount: true in pool mode.
  const confirmed = { id: 'acc1', name: '绑定账号', key: 'k1' }
  vi.mocked(invoke).mockImplementationOnce(async () => confirmed).mockImplementationOnce(async () => confirmed).mockImplementationOnce(async () => run())
  await wrapper.findAll('button').find(item => item.text() === '打开抖音并读取账号')!.trigger('click')
  await flushPromises()
  await wrapper.findAll('button').find(item => item.text() === '确认使用此账号')!.trigger('click')
  await flushPromises()
  await start.trigger('click'); await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('automation_snapshot')
  expect(vi.mocked(invoke).mock.calls.filter(c => c[0] === 'start_automation').at(-1)?.[1]).toEqual({ input: expect.objectContaining({ publishDelivery: 'pool', bindAccount: true }) })
  // Queueing an upload task behind an unbound pool run keeps account reading enabled (P2-02).
  automationAccount.value = null
  const unboundPool = run({ id: 'pool-1', projectId: 'other-book', chapterId: 'ch-1', status: 'running', stage: 'audio' })
  unboundPool.input.account = null
  unboundPool.input.selection.publishDelivery = 'pool'
  automationRuns.value = [unboundPool]
  await flushPromises()
  await chooseSelect(wrapper, '#automation-publish-delivery', '制作后自动上传抖音')
  expect(wrapper.findAll('button').find(item => item.text() === '打开抖音并读取账号')!.attributes('disabled')).toBeUndefined()
  // Frozen legacy run without publishDelivery displays upload mode and locks the selector.
  const legacy = run({ status: 'paused', chapterId: 'chapter-fresh' })
  automationRuns.value = [legacy]
  await flushPromises()
  expect(wrapper.get('#automation-publish-delivery').text()).toContain('制作后自动上传抖音')
  expect(wrapper.get('#automation-publish-delivery').attributes('disabled')).toBeDefined()
  wrapper.unmount()
})

it('explains why starting is blocked and disables start when schedule is invalid', async () => {
  automationConsent.value = false
  const wrapper = mount(AutomationSetup, { props: { projectId: 'book1', saveSource: vi.fn() } })
  await flushPromises()
  const start = () => wrapper.findAll('button').find(button => button.text() === '自动制作并准备发布')!
  expect(start().attributes('disabled')).toBeDefined()
  expect(wrapper.get('#automation-start-reason').text()).toContain('请先勾选上方的自动制作授权')

  await wrapper.get('[aria-label="允许自动制作和上传"]').trigger('click')
  await flushPromises()
  expect(start().attributes('disabled')).toBeUndefined()
  expect(wrapper.find('#automation-start-reason').exists()).toBe(false)

  // Setting an expired/too-soon schedule disables start with an explicit reason instead of failing silently.
  wrapper.findComponent(DateTimePicker).vm.$emit('update:modelValue', '2020-01-01T01:11')
  await flushPromises()
  expect(start().attributes('disabled')).toBeDefined()
  expect(wrapper.get('#automation-start-reason').text()).toContain('两小时')
  wrapper.unmount()
})

it('reuses existing automationRuns array and item references when snapshot is unchanged', async () => {
  const first = run({ id: 'run-stable', stage: 'audio', status: 'running' })
  vi.mocked(invoke).mockResolvedValueOnce([first])
  await automation.refreshAutomation()
  const refAfterFirst = automationRuns.value
  const itemAfterFirst = automationRuns.value[0]
  vi.mocked(invoke).mockResolvedValueOnce([{ ...first, input: { ...first.input, selection: { ...first.input.selection } } }])
  await automation.refreshAutomation()
  expect(automationRuns.value).toBe(refAfterFirst)
  expect(automationRuns.value[0]).toBe(itemAfterFirst)
})
