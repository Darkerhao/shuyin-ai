import * as drafts from '../src/services/drafts'
vi.mock('../src/services/drafts', () => ({ readDraft: vi.fn(), saveDraft: vi.fn() }))
import { chooseSelect, button, dialog, answerConfirmation } from './ui'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import App from '../src/App.vue'
import PublishingPage from '../src/modules/publishing/PublishingPage.vue'
import * as api from '../src/services/publishing'
import * as projects from '../src/services/projects'
import * as ai from '../src/services/ai'
import * as covers from '../src/services/covers'
import * as douyin from '../src/services/douyin'
import * as automation from '../src/services/automation'
import * as video from '../src/services/video'
import type { VideoJob } from '../src/types/video'
import { emptyPublishing } from '../src/types/ai'
import { emptyProject, type Asset } from '../src/types/project'
import { newCover } from '../src/types/cover'
import { DateTimePicker } from '../src/components/ui/date-time-picker'
import { nextKuaishouScheduledAt, publishScheduleDateRange, publishScheduleError, type PublishTask } from '../src/types/publishing'
vi.mock('../src/services/publishing', () => ({ listPublishTasks: vi.fn(), listPublishQueue: vi.fn(), savePublishTask: vi.fn(), preparePublishTask: vi.fn(), recordPublishSuccess: vi.fn(), openPublishItem: vi.fn(), openKuaishouWindow: vi.fn(), startKuaishouTask: vi.fn(), douyinCollectionOptions: vi.fn(), saveDouyinCollectionOptions: vi.fn(), kuaishouPublishDefaults: vi.fn(), saveKuaishouPublishPreset: vi.fn() }))
vi.mock('../src/services/projects', () => ({ isDesktop: vi.fn(), getChapter: vi.fn(), listChapters: vi.fn(), getProject: vi.fn(), listAssets: vi.fn(), videoAssetMetadata: vi.fn(), linkAsset: vi.fn(), chooseAsset: vi.fn(), unlinkAsset: vi.fn(), openAsset: vi.fn() }))
vi.mock('../src/services/ai', () => ({ listVersions: vi.fn() }))
vi.mock('../src/services/covers', () => ({ listCovers: vi.fn(), readCoverExport: vi.fn() }))
vi.mock('../src/services/douyin', () => ({ openDouyinWindow: vi.fn(), getDouyinSession: vi.fn(), startDouyinTask: vi.fn(), continueDouyinTask: vi.fn(), stopDouyinTask: vi.fn(), onDouyinProgress: vi.fn() }))
vi.mock('../src/services/video', () => ({ listJobs: vi.fn() }))
vi.mock('../src/services/coverRenderer', () => ({ decodeBackground: vi.fn(async () => ({ src: 'data:image/png;base64,thumbnail' })) }))
const task: PublishTask = { id: 't1', projectId: 'p1', writingVersionId: null, title: '中文标题', description: '第一行\n第二行', tags: '#读书', videoAssetId: 'a1', audioAssetId: 'a2', landscapeCoverId: 'c1', portraitCoverId: 'c2', titleConfirmed: true, coversConfirmed: true, allowDownload: true, scheduledAt: null, status: 'ready', taskDirectory: 'D:/任务包', createdAt: '2026-10-24T00:00:00Z', updatedAt: '2026-10-24T00:00:00Z', checklist: [{ key: 'video', label: '视频已关联且文件可用', passed: true }], record: null }
const asset: Asset = { id: 'a1', projectId: 'p1', assetType: 'video', originalName: '视频.mp4', filePath: 'D:/视频.mp4', fileSize: 100, modifiedAt: 0, existsStatus: 'available', createdAt: '' }
const audio: Asset = { id: 'a2', projectId: 'p1', assetType: 'audio', originalName: '本期音频.m4a', filePath: 'D:/本期音频.m4a', fileSize: 100, modifiedAt: 0, existsStatus: 'available', createdAt: '' }
const wrappers: ReturnType<typeof mount>[] = []

it.each(['accepted', 'unknown'] as const)('keeps a %s submission read-only while allowing actual result recording', async douyinSubmission => {
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, douyinSubmission }])
  const { wrapper } = await render()
  expect(wrapper.text()).toContain(douyinSubmission === 'accepted' ? '抖音已受理本次投稿' : '自动提交结果未确认')
  expect(wrapper.find('#publish-confirm').exists()).toBe(false)
  expect(button(wrapper, '记录发布成功').attributes('disabled')).toBeUndefined()
  expect(douyin.startDouyinTask).not.toHaveBeenCalled()
  expect(api.recordPublishSuccess).not.toHaveBeenCalled()
})

it('opens Kuaishou with independent visibility and manual publication guidance', async () => {
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, platform: 'kuaishou', visibility: 'private' }])
  const { wrapper } = await render()
  expect(wrapper.text()).toContain('快手发布设置')
  expect(wrapper.get('#publish-visibility').text()).toContain('私密')
  expect(wrapper.text()).toContain('审核中请等待，不要重复上传')
  await button(wrapper, '打开快手创作者服务平台').trigger('click')
  await flushPromises()
  expect(api.openPublishItem).toHaveBeenCalledWith('t1', 'portal')
  expect(douyin.startDouyinTask).not.toHaveBeenCalled()
  expect(api.recordPublishSuccess).not.toHaveBeenCalled()
})

it('shows audio content check warnings on the selected task', async () => {
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, contentCheckWarnings: ['01:20 处引用待试听确认'] }])
  const { wrapper } = await render()
  expect(wrapper.get('[aria-label="音频内容提醒"]').text()).toContain('01:20 处引用待试听确认')
})

it('shows saved Douyin collection intent before starting assisted upload', async () => {
  vi.mocked(api.listPublishTasks).mockResolvedValue([
    { ...task, id: 'named', douyinCollection: { accountId: null, accountName: '', id: null, name: '三国精讲' } },
  ])
  const { wrapper } = await render()
  expect(wrapper.text()).toContain('目标合集：三国精讲')
  vi.mocked(api.listPublishTasks).mockResolvedValue([
    { ...task, id: 'none', douyinCollection: { accountId: null, accountName: '', id: null, name: null } },
  ])
  const second = await render()
  expect(second.wrapper.text()).toContain('目标合集：明确不加入合集')
})

it('uploads only after verifying the Kuaishou account and supports a video frame without audio or cover files', async () => {
  const account = { name: '创作者', id: 'ks-test' }
  vi.mocked(api.openKuaishouWindow).mockResolvedValueOnce(null).mockResolvedValue(account)
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, platform: 'kuaishou', audioAssetId: null, portraitCoverId: null, landscapeCoverId: null, title: '' }])
  const { wrapper } = await render()
  await wrapper.get('#publish-confirm').trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('扫码登录')
  expect(wrapper.find('#kuaishou-upload').exists()).toBe(false)
  await wrapper.get('#publish-confirm').trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('创作者')
  expect(api.startKuaishouTask).not.toHaveBeenCalled()
  await wrapper.get('#kuaishou-upload').trigger('click')
  await flushPromises()
  expect(api.startKuaishouTask).toHaveBeenCalledWith('t1', account, 'frame')
  expect(wrapper.find('#kuaishou-upload').exists()).toBe(false)
  expect(api.recordPublishSuccess).not.toHaveBeenCalled()
})

it('creates a separate Kuaishou task from current materials without changing the Douyin task', async () => {
  const { wrapper, router } = await render()
  await button(wrapper, '用当前素材新建快手任务').trigger('click')
  await flushPromises()
  expect(router.currentRoute.value.query.task).toBe('new')
  expect(wrapper.get('#publish-platform').text()).toContain('快手')
  await button(wrapper, '保存发布草稿').trigger('click')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({ platform: 'kuaishou', visibility: 'public', videoAssetId: 'a1', audioAssetId: 'a2', description: task.description, scheduledAt: null }))
})

it('validates Kuaishou future scheduling within 1 hour to the end of day +12 without inheriting Douyin two-hour restriction', () => {
  const now = Date.parse('2026-12-27T01:38:00+08:00')
  expect(publishScheduleError('2026-12-27T02:38:00+08:00', now, 'kuaishou')).toBe('')
  expect(publishScheduleError('2026-12-27T03:00:00+08:00', now, 'kuaishou')).toBe('')
  expect(publishScheduleError('2026-12-27T03:00:00+08:00', now, 'douyin')).toContain('两小时')
  expect(publishScheduleError('2026-12-27T02:37:00+08:00', now, 'kuaishou')).toContain('1 小时后')
  expect(publishScheduleError('2027-01-08T20:30:00+08:00', now, 'kuaishou')).toBe('')
  expect(publishScheduleError('2027-01-08T23:59:00+08:00', now, 'kuaishou')).toBe('')
  expect(publishScheduleError('2027-01-09T00:00:00+08:00', now, 'kuaishou')).toContain('12 天')
  expect(publishScheduleDateRange('kuaishou', now)).toEqual({ minDate: '2026-12-27', maxDate: '2027-01-08' })
  expect(publishScheduleDateRange('douyin', now)).toEqual({ minDate: '2026-12-27' })
})

it('computes next Kuaishou scheduled time across days, years, lead-time shifts, max-day clamps, and default fallback', () => {
  const now = Date.parse('2026-12-27T01:38:00+08:00')
  expect(nextKuaishouScheduledAt({ scheduledTime: '20:30', lastScheduledAt: '2026-12-29T20:30:00+08:00' }, now)).toBe('2026-12-30T20:30:00+08:00')
  expect(nextKuaishouScheduledAt({ scheduledTime: '20:30', lastScheduledAt: '2026-12-31T18:00:00+08:00' }, now)).toBe('2027-01-01T20:30:00+08:00')
  expect(nextKuaishouScheduledAt({ scheduledTime: '20:30', lastScheduledAt: '2027-01-08T20:30:00+08:00' }, now)).toBe('2027-01-08T20:30:00+08:00')
  expect(nextKuaishouScheduledAt({ scheduledTime: '20:30', lastScheduledAt: null }, Date.parse('2026-12-27T20:00:00+08:00'))).toBe('2026-12-28T20:30:00+08:00')
  expect(nextKuaishouScheduledAt({ scheduledTime: '00:10', lastScheduledAt: null }, Date.parse('2026-12-27T23:50:00+08:00'))).toBe('2026-12-29T00:10:00+08:00')
  expect(nextKuaishouScheduledAt({}, now)).toBe('2026-12-27T02:48:00+08:00')
})

it('saves a Kuaishou preset and applies it with next-day scheduling when creating a new Kuaishou task', async () => {
  const preset = {
    visibility: 'friends' as const,
    allowDownload: false,
    kuaishouAllowDuet: true,
    kuaishouShowNearby: false,
    kuaishouCollection: '三国演义',
    publishMode: 'scheduled' as const,
    scheduledTime: '20:30',
  }
  vi.mocked(api.kuaishouPublishDefaults).mockResolvedValue({ preset: null, lastScheduledAt: null })
  vi.mocked(api.saveKuaishouPublishPreset).mockImplementation(async next => next)
  const day = (days: number) => new Date(Date.now() + days * 24 * 3600000 + 8 * 3600000).toISOString().slice(0, 10)
  const lastScheduledAt = `${day(2)}T20:30:00+08:00`
  const expectedNext = `${day(3)}T20:30:00+08:00`
  vi.mocked(api.listPublishTasks).mockResolvedValue([{
    ...task,
    platform: 'kuaishou',
    visibility: 'friends',
    allowDownload: false,
    kuaishouAllowDuet: true,
    kuaishouShowNearby: false,
    kuaishouCollection: '三国演义',
    scheduledAt: lastScheduledAt,
  }])
  const { wrapper } = await render()
  await wrapper.get('#publish-kuaishou-save-preset').trigger('click')
  await flushPromises()
  expect(api.saveKuaishouPublishPreset).toHaveBeenCalledWith(preset)
  expect(wrapper.find('#publish-kuaishou-clear-preset').exists()).toBe(true)

  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task }])
  vi.mocked(api.kuaishouPublishDefaults).mockResolvedValue({ preset, lastScheduledAt })
  const fromDouyin = await render()
  await button(fromDouyin.wrapper, '用当前素材新建快手任务').trigger('click')
  await flushPromises()
  expect(fromDouyin.wrapper.get('#publish-visibility').text()).toContain('好友可见')
  expect((fromDouyin.wrapper.get('#publish-collection').element as HTMLInputElement).value).toBe('三国演义')
  expect(fromDouyin.wrapper.get('#publish-kuaishou-duet').attributes('data-state')).toBe('checked')
  expect(fromDouyin.wrapper.get('#publish-kuaishou-download').attributes('data-state')).toBe('unchecked')
  expect(fromDouyin.wrapper.get('#publish-kuaishou-nearby').attributes('data-state')).toBe('unchecked')
  expect(fromDouyin.wrapper.get('#publish-scheduled-at').text()).toContain(expectedNext.slice(0, 16).replace('T', ' '))

  await button(fromDouyin.wrapper, '保存发布草稿').trigger('click')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({
    platform: 'kuaishou',
    visibility: 'friends',
    allowDownload: false,
    kuaishouAllowDuet: true,
    kuaishouShowNearby: false,
    kuaishouCollection: '三国演义',
    scheduledAt: expectedNext,
  }))
})

it('defaults scheduled time ahead of platform lead time with no immediate validation error', async () => {
  const { wrapper } = await render()
  await chooseSelect(wrapper, '#publish-mode', '定时发布')
  await flushPromises()
  expect(wrapper.find('input[type="datetime-local"]').exists()).toBe(false)
  const douyinPicker = wrapper.findAllComponents(DateTimePicker).find(component => component.props('id') === 'publish-scheduled-at')!
  expect(douyinPicker.exists()).toBe(true)
  expect(douyinPicker.props('minDate')).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  expect(douyinPicker.props('maxDate')).toBeUndefined()
  const douyinValue = douyinPicker.props('modelValue') as string
  expect(douyinValue).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/)
  const nowBeijing = new Date(Date.now() + 8 * 3600000).toISOString().slice(0, 16)
  const douyinLead = Date.parse(`${douyinValue}Z`) - Date.parse(`${nowBeijing}Z`)
  expect(douyinLead).toBeGreaterThanOrEqual(2 * 3600000)
  expect(douyinLead).toBeLessThanOrEqual((2 * 60 + 10) * 60000)
  expect(wrapper.get('#publish-schedule-error').text()).toBe('')

  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, platform: 'kuaishou' }])
  const ks = await render()
  await chooseSelect(ks.wrapper, '#publish-mode', '定时发布')
  await flushPromises()
  expect(ks.wrapper.find('input[type="datetime-local"]').exists()).toBe(false)
  const ksPicker = ks.wrapper.findAllComponents(DateTimePicker).find(component => component.props('id') === 'publish-scheduled-at')!
  expect(ksPicker.props('minDate')).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  expect(ksPicker.props('maxDate')).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  const ksValue = ksPicker.props('modelValue') as string
  const ksNowBeijing = new Date(Date.now() + 8 * 3600000).toISOString().slice(0, 16)
  const ksLead = Date.parse(`${ksValue}Z`) - Date.parse(`${ksNowBeijing}Z`)
  expect(ksLead).toBeGreaterThanOrEqual(60 * 60000)
  expect(ksLead).toBeLessThanOrEqual(80 * 60000)
  expect(ks.wrapper.get('#publish-schedule-error').text()).toBe('')
})

it('saves the selected Kuaishou collection name with the task', async () => {
  vi.mocked(api.douyinCollectionOptions).mockResolvedValue(['读书合集', '经典精讲'])
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, platform: 'kuaishou' }])
  const { wrapper } = await render()
  expect(api.douyinCollectionOptions).toHaveBeenCalledOnce()
  expect(wrapper.findAll('#publish-collection-options option').map(option => option.attributes('value'))).toEqual(['读书合集', '经典精讲'])
  const input = wrapper.get('#publish-collection')
  await input.setValue('读书 合集 ')
  await flushPromises()
  expect((input.element as HTMLInputElement).value).toBe('读书 合集 ')
  await input.trigger('blur')
  await flushPromises()
  expect((input.element as HTMLInputElement).value).toBe('读书 合集')
  await input.setValue('  读书合集  ')
  await button(wrapper, '保存发布草稿').trigger('click')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ platform: 'kuaishou', kuaishouCollection: '读书合集' }))
})

it('saves Kuaishou interaction settings, shows them in preflight, resets across platforms, and displays non-fatal upload notices', async () => {
  const account = { name: '创作者', id: 'ks-test' }
  vi.mocked(api.openKuaishouWindow).mockResolvedValue(account)
  vi.mocked(api.startKuaishouTask).mockResolvedValue('填写完成，但快手当前不允许修改「允许别人跟我拍同框」，其余设置已填入；请核对预览和作者声明后亲自发布。')
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, platform: 'kuaishou', kuaishouAllowDuet: true, allowDownload: true, kuaishouShowNearby: true }])
  const { wrapper } = await render()
  expect(wrapper.get('#publish-kuaishou-duet').attributes('data-state')).toBe('checked')
  expect(wrapper.get('#publish-kuaishou-download').attributes('data-state')).toBe('checked')
  expect(wrapper.get('#publish-kuaishou-nearby').attributes('data-state')).toBe('checked')
  expect(wrapper.get('#publish-preflight').text()).toContain('允许拍同框 · 允许下载 · 展示在同城页')

  await wrapper.get('#publish-kuaishou-duet').trigger('click')
  await wrapper.get('#publish-kuaishou-download').trigger('click')
  await wrapper.get('#publish-kuaishou-nearby').trigger('click')
  await flushPromises()
  expect(wrapper.get('#publish-preflight').text()).toContain('不允许拍同框 · 不允许下载 · 不展示同城页')

  await button(wrapper, '保存发布草稿').trigger('click')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({
    platform: 'kuaishou',
    kuaishouAllowDuet: false,
    allowDownload: false,
    kuaishouShowNearby: false,
  }))

  const ksSaved = { ...task, platform: 'kuaishou' as const, kuaishouAllowDuet: false, allowDownload: false, kuaishouShowNearby: false }
  vi.mocked(api.preparePublishTask).mockResolvedValue(ksSaved)
  await wrapper.get('#publish-confirm').trigger('click')
  await flushPromises()
  await wrapper.get('#kuaishou-upload').trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('快手当前不允许修改「允许别人跟我拍同框」')
  expect(wrapper.text()).not.toContain('请在快手窗口检查当前作品。')

  await button(wrapper, '用当前素材新建抖音任务').trigger('click')
  await flushPromises()
  expect(wrapper.get('#publish-allow-download').attributes('data-state')).toBe('checked')
  await button(wrapper, '保存发布草稿').trigger('click')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenLastCalledWith(null, expect.objectContaining({
    platform: 'douyin',
    allowDownload: true,
    kuaishouAllowDuet: true,
    kuaishouShowNearby: true,
  }))
})

it('validates tag format before saving or starting assistance and resets title confirmation when editing description or tags', async () => {
  const { wrapper } = await render()
  await wrapper.get('#publish-description').setValue('修改后的正文')
  await flushPromises()
  expect(wrapper.get('#publish-preflight').text()).toContain('待核对')

  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, titleConfirmed: true }])
  const second = await render()
  for (const invalid of ['#《三体》', '#AI-读书', '读书']) {
    await second.wrapper.get('#publish-tags').setValue(invalid)
    await flushPromises()
    expect(second.wrapper.get('#publish-tags-error').text()).toContain(invalid)
    expect(button(second.wrapper, '确认并开始辅助发布').element.disabled).toBe(true)
    await second.wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(api.savePublishTask).not.toHaveBeenCalled()
  }
  expect(second.wrapper.get('#publish-preflight').text()).toContain('待核对')

  await second.wrapper.get('#publish-tags').setValue('#读书 #AI_阅读')
  await flushPromises()
  expect(second.wrapper.get('#publish-tags-error').isVisible()).toBe(false)
  expect(button(second.wrapper, '确认并开始辅助发布').element.disabled).toBe(false)
  await second.wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ tags: '#读书 #AI_阅读', titleConfirmed: false }))
})

it('uses the explicitly selected MG result and its original audio only in a new publishing draft', async () => {
  const result: VideoJob = { id: 'mg1', projectId: 'p1', audioAssetId: 'mg-audio', sourceSubtitleId: null, providerId: 'm1', status: 'succeeded', stage: 'complete', runId: 1, plan: { title: '测试书', audioSha256: 'hash', duration: 10, cues: [], scenes: [] }, error: '', subtitleAssetId: 'mg-srt', videoAssetId: 'mg-video', createdAt: '', updatedAt: '' }
  vi.mocked(video.listJobs).mockResolvedValue([result])
  vi.mocked(projects.listAssets).mockResolvedValue([asset, audio, { ...asset, id: 'mg-video', originalName: 'MG成片.mp4' }, { ...audio, id: 'mg-audio', originalName: '所用原声.m4a' }])
  const { wrapper } = await render('/projects/p1/publishing?task=new&videoJob=mg1')
  expect(wrapper.get('#publish-video').text()).toContain('MG成片.mp4')
  expect(wrapper.get('#publish-audio').text()).toContain('所用原声.m4a')
  expect(api.savePublishTask).not.toHaveBeenCalled()
  const existing = await render('/projects/p1/publishing?task=t1&videoJob=mg1')
  expect(existing.wrapper.get('#publish-video').text()).toContain('视频.mp4')
  expect(existing.wrapper.get('#publish-audio').text()).toContain('本期音频.m4a')
})
async function render(path = '/projects/p1/publishing') {
  const router = createRouter({ history: createMemoryHistory(), routes: [
    { path: '/projects/:id/publishing', component: PublishingPage, props: route => ({ id: route.params.id, taskId: route.query.task }) },
    ...['/settings', '/projects', '/projects/:id/writing', '/projects/:id/covers', '/settings/models'].map(path => ({ path, component: { template: '<p>other page</p>' } })),
  ] })
  await router.push(path); await router.isReady()
  const wrapper = mount(App, { attachTo: document.body, global: { plugins: [router] } }); wrappers.push(wrapper); await flushPromises()
  return { wrapper, router }
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.spyOn(automation, 'getAutomationAccountReuse').mockResolvedValue(true)
  vi.mocked(drafts.readDraft).mockResolvedValue(null)
  vi.mocked(drafts.saveDraft).mockResolvedValue(undefined)
  vi.mocked(douyin.onDouyinProgress).mockResolvedValue(vi.fn())
  vi.mocked(api.listPublishQueue).mockResolvedValue([])
  vi.mocked(covers.readCoverExport).mockResolvedValue(new ArrayBuffer(0))
  vi.mocked(projects.isDesktop).mockReturnValue(true)
  vi.mocked(projects.getProject).mockResolvedValue({ ...emptyProject(), id: 'p1', title: '测试书', workspacePath: 'D:/书籍', createdAt: '', updatedAt: '', archivedAt: null })
  vi.mocked(projects.listAssets).mockResolvedValue([asset, audio])
  vi.mocked(projects.videoAssetMetadata).mockResolvedValue({ width: 1920, height: 1080, durationSeconds: 8, hasAudio: true })
  vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task }])
  vi.mocked(ai.listVersions).mockResolvedValue([])
  vi.mocked(covers.listCovers).mockResolvedValue([
    { id: 'c1', projectId: 'p1', config: newCover('横版'), versionNo: 1, exportedPath: 'D:/横.png', createdAt: '' },
    { id: 'c2', projectId: 'p1', config: { ...newCover('竖版'), width: 1080, height: 1440 }, versionNo: 2, exportedPath: 'D:/竖.png', createdAt: '' },
  ])
  vi.mocked(api.savePublishTask).mockImplementation(async (_, input) => ({ ...task, ...input, status: 'draft', taskDirectory: null }))
  vi.mocked(api.preparePublishTask).mockResolvedValue({ ...task })
})
afterEach(() => { wrappers.splice(0).forEach(w => w.unmount()); vi.unstubAllGlobals() })

describe('M4 publish preparation', () => {
  it('keeps new publishing drafts and saved tasks within the selected chapter', async () => {
    vi.mocked(projects.getChapter).mockImplementation(async (_project, id) => ({ id, projectId: 'p1', title: `${id}章精讲`, content: `${id}章正文`, targetDurationSeconds: 600, audioDurationSource: 'manual', createdAt: '', updatedAt: '' }))
    vi.mocked(api.listPublishTasks).mockResolvedValue([])
    const { wrapper, router } = await render('/projects/p1/publishing?chapter=one&task=new')
    expect(wrapper.text()).toContain('测试书 · one章精讲')
    expect(api.listPublishTasks).toHaveBeenCalledWith('p1', 'one')
    expect(drafts.readDraft).toHaveBeenCalledWith('p1:chapter:one:new', 'publishing')
    await wrapper.get('#publish-title').setValue('第一章独立标题')
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({ chapterId: 'one', title: '第一章独立标题' }))
    await router.push('/projects/p1/publishing?chapter=two&task=new'); await flushPromises()
    expect(drafts.readDraft).toHaveBeenCalledWith('p1:chapter:two:new', 'publishing')
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '')
    expect(wrapper.text()).toContain('测试书 · two章精讲')
  })

  it('saves save permission and Beijing schedule with the selected task, restores them, and clears schedule for immediate publication', async () => {
    const { wrapper } = await render()
    expect(wrapper.get('#publish-allow-download').attributes('data-state')).toBe('checked')
    expect(wrapper.find('#publish-scheduled-at').exists()).toBe(false)
    await wrapper.get('#publish-allow-download').trigger('click')
    await chooseSelect(wrapper, '#publish-mode', '定时发布')
    expect(wrapper.get('#publish-schedule-error').text()).toBe('')
    expect(button(wrapper, '确认并开始辅助发布').element.disabled).toBe(false)
    await wrapper.findAllComponents(DateTimePicker).find(component => component.props('id') === 'publish-scheduled-at')!.vm.$emit('update:modelValue', '2099-01-05T18:30'); await flushPromises()
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ allowDownload: false, scheduledAt: '2099-01-05T18:30:00+08:00' }))
    expect(wrapper.get('#publish-scheduled-at').text()).toContain('2099-01-05 18:30')
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, allowDownload: false, scheduledAt: '2099-01-05T18:30:00+08:00' }])
    const restored = await render()
    expect(restored.wrapper.get('#publish-allow-download').attributes('data-state')).toBe('unchecked')
    expect(restored.wrapper.get('#publish-scheduled-at').text()).toContain('2099-01-05 18:30')
    await chooseSelect(wrapper, '#publish-mode', '立即发布')
    expect(wrapper.find('#publish-scheduled-at').exists()).toBe(false)
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenLastCalledWith('t1', expect.objectContaining({ allowDownload: false, scheduledAt: null }))
  })
  it('rejects expired schedule before saving or starting and preserves the current text', async () => {
    const { wrapper } = await render()
    await chooseSelect(wrapper, '#publish-mode', '定时发布')
    await wrapper.findAllComponents(DateTimePicker).find(component => component.props('id') === 'publish-scheduled-at')!.vm.$emit('update:modelValue', '2020-01-01T12:00'); await flushPromises()
    expect(wrapper.get('#publish-schedule-error').text()).toContain('两小时')
    expect(button(wrapper, '确认并开始辅助发布').element.disabled).toBe(true)
    expect(button(wrapper, '确认并导出任务包').element.disabled).toBe(true)
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', task.title)
  })
  it('keeps published settings read-only and permits a historical publication time', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, status: 'published', allowDownload: false, scheduledAt: '2020-01-01T12:00:00+08:00' }])
    const { wrapper } = await render()
    expect(wrapper.get('#publish-allow-download').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-mode').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-scheduled-at').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-schedule-error').text()).toBe('')
  })
  it('allows recording an already published scheduled work after its time without starting it again', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, scheduledAt: '2020-01-01T12:00:00+08:00' }])
    const { wrapper } = await render()
    expect(button(wrapper, '确认并开始辅助发布').element.disabled).toBe(true)
    expect(button(wrapper, '记录发布成功').element.disabled).toBe(false)
    await button(wrapper, '记录发布成功').trigger('click'); await flushPromises()
    expect(dialog().text()).toContain('实际发布时间')
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
  })
  it('requires a time before recording publication', async () => {
    const { wrapper } = await render()
    await button(wrapper, '记录发布成功').trigger('click'); await flushPromises()
    const picker = wrapper.findAllComponents(DateTimePicker).find(component => component.props('id') === 'published-at')!
    expect(picker.exists()).toBe(true)
    expect(document.querySelector('input[type="datetime-local"]')).toBeNull()
    picker.vm.$emit('update:modelValue', ''); await flushPromises()
    expect(button(wrapper, '确认已发布并保存').element.disabled).toBe(true)
    await dialog().get('form').trigger('submit'); await flushPromises()
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    picker.vm.$emit('update:modelValue', '2026-11-06T18:30'); await flushPromises()
    expect(button(wrapper, '确认已发布并保存').element.disabled).toBe(false)
  })
  it('validates real calendar dates and the exact instant independently of device timezone', () => {
    const instant = Date.parse('2026-11-06T12:00:00+08:00')
    expect(publishScheduleError(null, instant)).toBe('')
    expect(publishScheduleError('2026-11-06T14:00:00+08:00', instant)).toBe('')
    for (const value of ['', '2026-02-30T12:00:00+08:00', '2026-11-06T12:01:00Z', '2026-11-06T12:01:30+08:00']) expect(publishScheduleError(value, instant)).not.toBe('')
    expect(publishScheduleError('2026-11-06T13:59:00+08:00', instant)).toContain('两小时')
  })
  it('counts the current text and distinguishes unsaved edits from saved checks', async () => {
    const { wrapper } = await render()
    expect(wrapper.get('.preflight-status').text()).toBe('已保存检查全部通过')
    await wrapper.get('#publish-title').setValue('阅读📖')
    await wrapper.get('#publish-description').setValue('第一行\n第二行')
    expect(wrapper.get('#publish-title-count').text()).toBe('3 / 30')
    expect(wrapper.get('#publish-description-count').text()).toBe('7 / 1000')
    expect(wrapper.get('.preflight-status').text()).toBe('当前修改待保存')
    expect(wrapper.get('.publish-assistant').isVisible()).toBe(false)
    expect(api.savePublishTask).not.toHaveBeenCalled()
  })
  it('does not claim that an empty saved checklist passed', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, checklist: [] }])
    const { wrapper } = await render()
    expect(wrapper.get('.preflight-status').text()).toBe('素材已选齐，待确认')
    expect(wrapper.get('.preflight-details').text()).not.toContain('已通过')
  })
  it.each(['title', 'covers'])('takes pending confirmation (%s) to an actionable confirmation button', async key => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, titleConfirmed: false, coversConfirmed: false, status: 'draft', taskDirectory: null, checklist: [{ key, label: '待确认', passed: false }] }])
    const { wrapper } = await render()
    wrapper.get('#publish-preflight').element.scrollIntoView = vi.fn()
    expect(wrapper.get('.publish-checklist button').text()).toBe('去确认')
    await wrapper.get('.publish-checklist button').trigger('click'); await flushPromises()
    const confirm = button(wrapper, '确认并开始辅助发布')
    expect(document.activeElement).toBe(confirm.element)
    expect(api.savePublishTask).not.toHaveBeenCalled()
    await button(wrapper, '确认并导出任务包').trigger('click'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ titleConfirmed: true, coversConfirmed: true }))
    expect(api.preparePublishTask).toHaveBeenCalledWith('t1')
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
  })
  it.each(['title', 'covers', 'package'])('shows confirmation guidance when missing materials prevent completing %s', async key => {
    vi.mocked(projects.listAssets).mockResolvedValue([])
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, titleConfirmed: false, coversConfirmed: false, status: 'draft', taskDirectory: null, checklist: [{ key, label: '待处理', passed: false }] }])
    const { wrapper } = await render()
    wrapper.get('#publish-preflight').element.scrollIntoView = vi.fn()
    await wrapper.get('.publish-checklist button').trigger('click'); await flushPromises()
    expect(document.activeElement).toBe(wrapper.get('#publish-confirmation-help').element)
    expect(wrapper.get('#publish-confirmation-help').text()).toContain('确认发布标题和两张封面')
    expect(button(wrapper, '确认并开始辅助发布').element.disabled).toBe(true)
    expect(button(wrapper, '确认并导出任务包').element.disabled).toBe(true)
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
  })
  it('confirms the displayed combination once, validates cover files and never records publication automatically', async () => {
    const { wrapper } = await render()
    await wrapper.get('#publish-title').setValue('本次核对标题')
    vi.mocked(covers.readCoverExport).mockRejectedValueOnce(new Error('封面文件缺失'))
    await button(wrapper, '确认并导出任务包').trigger('click'); await flushPromises()
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
    await button(wrapper, '确认并导出任务包').trigger('click'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ title: '本次核对标题', titleConfirmed: true, coversConfirmed: true }))
    expect(api.preparePublishTask).toHaveBeenCalledWith('t1')
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
  })
  it('shows actual video dimensions and blocks review when the chosen video has no audio', async () => {
    vi.mocked(projects.videoAssetMetadata).mockResolvedValue({ width: 1080, height: 1920, durationSeconds: 12, hasAudio: false })
    const { wrapper } = await render()
    expect(wrapper.get('#publish-preflight').text()).toContain('1080 × 1920 · 12 秒 · 缺少音轨')
    expect(button(wrapper, '确认并开始辅助发布').element.disabled).toBe(true)
    expect(button(wrapper, '确认并导出任务包').element.disabled).toBe(true)
    expect(api.preparePublishTask).not.toHaveBeenCalled()
  })
  it('keeps task selection and new-task state in the URL without overwriting edits on save', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([task, { ...task, id: 't2', title: '另一篇任务' }])
    const { wrapper, router } = await render('/projects/p1/publishing?task=t1')
    await chooseSelect(wrapper, '#publish-task', /^另一篇任务 ·/)
    expect(router.currentRoute.value.query.task).toBe('t2')
    await router.push('/projects'); router.back(); await flushPromises()
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '另一篇任务')
    await button(wrapper, '新建发布任务').trigger('click'); await flushPromises()
    expect(router.currentRoute.value.query.task).toBe('new')
    await router.push('/projects'); router.back(); await flushPromises()
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '')
    await wrapper.get('#publish-title').setValue('本次新任务')
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({ title: '本次新任务' }))
    expect(router.currentRoute.value.query.task).toBe('t1')
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '本次新任务')
  })
  it('links directly to audio production and focuses the field for a missing check', async () => {
    vi.mocked(projects.listAssets).mockResolvedValue([])
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, title: '', titleConfirmed: false, checklist: [{ key: 'title', label: '标题待填写', passed: false }] }])
    const { wrapper } = await render()
    expect(wrapper.findAll('a').find(link => link.text() === '音频制作')!.attributes('href')).toBe('/projects/p1/writing?tab=audio')
    await button(wrapper, '去补齐').trigger('click')
    expect(document.activeElement).toBe(wrapper.get('#publish-title').element)
    wrapper.get('#publish-assets').element.scrollIntoView = vi.fn()
    await button(wrapper, '关联或重新定位素材').trigger('click'); await flushPromises()
    expect(wrapper.get('#publish-assets').attributes('data-state')).toBe('open')
  })
  it('starts assistance only after saving changes and preparing the resulting task', async () => {
    const { wrapper } = await render()
    await wrapper.get('#publish-description').setValue('保留当前修改')
    await button(wrapper, '确认并开始辅助发布').trigger('click'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ description: '保留当前修改' }))
    expect(api.preparePublishTask).toHaveBeenCalledWith('t1')
    expect(douyin.startDouyinTask).toHaveBeenCalledWith('t1')
    expect(vi.mocked(api.savePublishTask).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(api.preparePublishTask).mock.invocationCallOrder[0]!)
    expect(vi.mocked(api.preparePublishTask).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(douyin.startDouyinTask).mock.invocationCallOrder[0]!)
  })
  it('resumes a ready automatic task without changing its frozen confirmation fields or rebuilding its package', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, titleConfirmed: false, coversConfirmed: false }])
    const { wrapper } = await render('/projects/p1/publishing?task=t1')
    await button(wrapper, '确认并开始辅助发布').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).toHaveBeenCalledExactlyOnceWith('t1')
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
  })
  it('does not ask to reconfirm materials that already passed the automatic workflow', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, titleConfirmed: false, coversConfirmed: false, checklist: [
      { key: 'title', label: '标题已通过自动流程校验', passed: true },
      { key: 'covers', label: '封面已通过自动流程校验', passed: true },
    ] }])
    const { wrapper } = await render('/projects/p1/publishing?task=t1')
    expect(wrapper.get('#publish-confirmation-help').text()).not.toContain('确认发布标题和两张封面')
    await button(wrapper, '继续辅助发布').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).toHaveBeenCalledExactlyOnceWith('t1')
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    await wrapper.get('#publish-title').setValue('手动修改后的标题')
    expect(wrapper.get('#publish-confirmation-help').text()).toContain('确认发布标题和两张封面')
  })
  it('prepares an automatic task package without fabricating a manual materials confirmation', async () => {
    const automatic = { ...task, status: 'draft' as const, titleConfirmed: false, coversConfirmed: false, checklist: [
      { key: 'title', label: '标题已通过自动流程校验', passed: true },
      { key: 'covers', label: '封面已通过自动流程校验', passed: true },
    ] }
    vi.mocked(api.listPublishTasks).mockResolvedValue([automatic])
    vi.mocked(api.preparePublishTask).mockResolvedValue({ ...automatic, status: 'ready' })
    const { wrapper } = await render('/projects/p1/publishing?task=t1')
    await wrapper.get('#publish-export').trigger('click'); await flushPromises()
    expect(api.preparePublishTask).toHaveBeenCalledExactlyOnceWith('t1')
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    await button(wrapper, '继续辅助发布').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).toHaveBeenCalledExactlyOnceWith('t1')
    expect(api.preparePublishTask).toHaveBeenCalledOnce()
  })
  it('records successfully before starting the explicitly selected next task and consumes the action', async () => {
    const nextTask = { ...task, id: 't2', title: '下一篇', projectTitle: '测试书' }
    vi.mocked(api.listPublishQueue).mockResolvedValue([nextTask])
    vi.mocked(api.listPublishTasks).mockResolvedValue([task, nextTask])
    vi.mocked(douyin.startDouyinTask).mockResolvedValue({ runId: 2, taskId: 't2', status: 'review', step: 'review', message: '检查并发布', waitingFor: null, account: null, completed: [], manual: [], collection: null, options: [] })
    const { wrapper, router } = await render('/projects/p1/publishing?task=t1')
    await button(wrapper, '记录发布成功').trigger('click'); await flushPromises()
    expect(button(wrapper, '确认记录并准备下一篇').attributes()).toHaveProperty('disabled')
    await chooseSelect(wrapper, '#publish-next-task', '测试书 · 下一篇')
    vi.mocked(api.recordPublishSuccess).mockRejectedValueOnce('记录写入失败')
    await button(wrapper, '确认记录并准备下一篇').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
    expect(router.currentRoute.value.query.task).toBe('t1')
    vi.mocked(api.recordPublishSuccess).mockResolvedValue({ ...task, status: 'published' })
    await button(wrapper, '确认记录并准备下一篇').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).toHaveBeenCalledWith('t2')
    expect(router.currentRoute.value.query).toEqual({ task: 't2' })
    expect(vi.mocked(api.recordPublishSuccess).mock.invocationCallOrder.at(-1)).toBeLessThan(vi.mocked(douyin.startDouyinTask).mock.invocationCallOrder[0]!)
  })
  it.each(['available', 'no-audio', 'unreadable'])('waits for delayed video metadata before checking an explicit next-task continuation (%s)', async status => {
    let metadataReady!: (info: projects.VideoMetadata) => void
    let metadataFailed!: (cause: Error) => void
    vi.mocked(projects.videoAssetMetadata).mockImplementation(() => new Promise((resolve, reject) => { metadataReady = resolve; metadataFailed = reject }))
    vi.mocked(douyin.startDouyinTask).mockResolvedValue({ runId: 2, taskId: 't1', status: 'review', step: 'review', message: '检查并发布', waitingFor: null, account: null, completed: [], manual: [], collection: null, options: [] })
    const { wrapper, router } = await render('/projects/p1/publishing?task=t1&assist=1')
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
    expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(true)
    if (status === 'unreadable') metadataFailed(new Error('成片不可读'))
    else metadataReady({ width: 1920, height: 1080, durationSeconds: 8, hasAudio: status === 'available' })
    await flushPromises()
    expect(router.currentRoute.value.query.assist).toBeUndefined()
    if (status === 'available') {
      expect(douyin.startDouyinTask).toHaveBeenCalledExactlyOnceWith('t1')
      await router.replace({ query: { ...router.currentRoute.value.query, marker: 'no-replay' } }); await flushPromises()
      expect(douyin.startDouyinTask).toHaveBeenCalledOnce()
    } else {
      expect(douyin.startDouyinTask).not.toHaveBeenCalled()
      expect(api.savePublishTask).not.toHaveBeenCalled()
      expect(api.preparePublishTask).not.toHaveBeenCalled()
      expect(wrapper.get('#publish-title').element).toHaveProperty('value', task.title)
      expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(false)
      if (status === 'unreadable') expect(wrapper.get('#publish-preflight').text()).toContain('成片无法读取')
    }
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
  })
  it('loads the exact older task from the queue and keeps its saved writing source', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, id: 'newer', title: '新任务' }, { ...task, writingVersionId: 'saved-source' }])
    vi.mocked(ai.listVersions).mockResolvedValue([{ id: 'saved-source', projectId: 'p1', kind: 'publishing', content: { ...emptyPublishing(), title: '来源标题', description: '来源正文' }, versionNo: 1, sourceType: 'manual', modelName: '', promptVersion: '', isConfirmed: false, createdAt: '' }])
    const { wrapper, router } = await render('/projects/p1/publishing?task=t1')
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe(task.title)
    expect(wrapper.get('#publish-writing-version').text()).toContain('来源标题')
    await router.push('/projects/p1/publishing?task=newer'); await flushPromises()
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe('新任务')
  })
  it('refuses an unknown or foreign task from the queue instead of selecting a different task', async () => {
    const { wrapper } = await render('/projects/p1/publishing?task=foreign')
    expect(wrapper.text()).toContain('此任务不属于当前书籍或已不存在')
    expect(wrapper.find('#publish-title').exists()).toBe(false)
    expect(api.savePublishTask).not.toHaveBeenCalled()
  })
  it('keeps the task, material selection and route fixed during assisted publishing', async () => {
    let finish!: (value: douyin.DouyinSession) => void
    vi.mocked(douyin.startDouyinTask).mockImplementation(() => new Promise(resolve => { finish = resolve }))
    const { wrapper, router } = await render()
    await button(wrapper, '确认并开始辅助发布').trigger('click'); await flushPromises()
    expect(douyin.startDouyinTask).toHaveBeenCalledWith('t1')
    expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-video').element.matches(':disabled')).toBe(true)
    expect(button(wrapper, '新建发布任务').attributes()).toHaveProperty('disabled')
    expect(button(wrapper, '显示抖音窗口').attributes('disabled')).toBeUndefined()
    await router.push('/projects')
    expect(router.currentRoute.value.path).toBe('/projects/p1/publishing')
    finish({ runId: 1, taskId: 't1', status: 'review', step: 'review', message: '检查并发布', waitingFor: null, account: null, completed: [], manual: [], collection: null, options: [] }); await flushPromises()
    expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(false)
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
  })
  it('updates the selected task label after saving the same task with a new title and status', async () => {
    const { wrapper } = await render()
    await wrapper.get('#publish-title').setValue('重新编辑的发布标题')
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(wrapper.get('#publish-task').text()).toContain('重新编辑的发布标题 · 草稿')
  })
  it('clears cover confirmation when a selection changes and saves nullable selections', async () => {
    const { wrapper } = await render()
    expect(wrapper.get('#publish-preflight').text()).toContain('2 / 2 · 已核对')
    await chooseSelect(wrapper, '#publish-landscape', '请选择已导出封面')
    expect(wrapper.get('#publish-preflight').text()).toContain('待核对横竖两张图')
    await chooseSelect(wrapper, '#publish-video', '请选择最终成片')
    expect(wrapper.get('#publish-preflight').text()).toContain('待核对')
    expect(api.savePublishTask).not.toHaveBeenCalled()
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ videoAssetId: null, audioAssetId: 'a2', landscapeCoverId: null, titleConfirmed: false, coversConfirmed: false }))
  })

  it('isolates incomplete schedule edits per task, blocks switching on draft failure and restores on return', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([task, { ...task, id: 't2', title: '另一个任务' }])
    const stored = new Map<string, Awaited<ReturnType<typeof drafts.readDraft<PublishTask>>>>()
    vi.mocked(drafts.saveDraft).mockImplementation(async (owner, _kind, value) => { stored.set(owner, structuredClone(value) as never) })
    vi.mocked(drafts.readDraft).mockImplementation(async owner => stored.get(owner) ?? null)
    const { wrapper } = await render()
    await wrapper.get('#publish-title').setValue('未保存的任务标题')
    await chooseSelect(wrapper, '#publish-mode', '定时发布')
    vi.mocked(drafts.saveDraft).mockRejectedValueOnce(new Error('磁盘不可写'))
    await chooseSelect(wrapper, '#publish-task', /^另一个任务 ·/)
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '未保存的任务标题')
    await chooseSelect(wrapper, '#publish-task', /^另一个任务 ·/)
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '另一个任务')
    expect(wrapper.find('#publish-scheduled-at').exists()).toBe(false)
    await chooseSelect(wrapper, '#publish-task', /^中文标题 ·/)
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '未保存的任务标题')
    expect(wrapper.find('#publish-scheduled-at').exists()).toBe(true)
    const saved = stored.get('p1:t1') as unknown as { content: { title: string; scheduledAt: string } }
    expect(saved.content.title).toBe('未保存的任务标题')
    expect(saved.content.scheduledAt).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:00\+08:00$/)
    expect(api.savePublishTask).not.toHaveBeenCalled()
    expect(api.preparePublishTask).not.toHaveBeenCalled()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
  })
  it('does not access local data in browser preview', async () => {
    vi.mocked(projects.isDesktop).mockReturnValue(false)
    const { wrapper } = await render(); expect(api.listPublishTasks).not.toHaveBeenCalled(); expect(wrapper.text()).toContain('请在桌面应用中准备发布')
  })

  it.each([
    { platform: 'MacIntel', userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15' },
    { platform: 'Linux x86_64', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36' },
  ])('disables in-app assisted publishing and guides to task packages on non-Windows desktop ($platform)', async nav => {
    vi.stubGlobal('navigator', { ...globalThis.navigator, ...nav })
    const { wrapper, router } = await render('/projects/p1/publishing?task=t1&assist=1')
    expect(wrapper.get('#publish-platform-notice').text()).toContain('仅支持 Windows')
    expect(wrapper.get('#publish-confirm').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-export').element.matches(':disabled')).toBe(false)
    expect(router.currentRoute.value.query.assist).toBeUndefined()
    expect(douyin.startDouyinTask).not.toHaveBeenCalled()
    expect(api.openKuaishouWindow).not.toHaveBeenCalled()
  })
  it('requires choosing saved writing explicitly and previews selected exported covers without a model', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([])
    vi.mocked(ai.listVersions).mockResolvedValue([{ id: 'w1', projectId: 'p1', kind: 'publishing', content: { ...emptyPublishing(), title: '已有发布标题', description: '已有内容', tags: '#读书 #测试书 #好书分享', audioPrompt: '提示词' }, versionNo: 1, sourceType: 'manual', modelName: '', promptVersion: '', isConfirmed: false, createdAt: '' }])
    const { wrapper } = await render()
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe('')
    await chooseSelect(wrapper, '#publish-writing-version', /^v1 · 已有发布标题/)
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe('已有发布标题')
    expect(wrapper.get('#publish-tags').element).toHaveProperty('value', '#读书 #测试书 #好书分享')
    expect(wrapper.getComponent(PublishingPage).findAll('img').map(img => img.attributes('alt'))).toEqual(['封面 v1：横版', '封面 v2：竖版'])
    expect(wrapper.get('#publish-landscape').text()).toBe('v1 · 横版')
    expect(wrapper.get('#publish-preflight').text()).toContain('待核对')
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({ writingVersionId: 'w1', title: '已有发布标题', tags: '#读书 #测试书 #好书分享', landscapeCoverId: 'c1', portraitCoverId: 'c2', titleConfirmed: false }))
  })
  it('keeps task text when a historical writing selection is cancelled', async () => {
    vi.mocked(ai.listVersions).mockResolvedValue([{ id: 'old', projectId: 'p1', kind: 'publishing', content: { ...emptyPublishing(), title: '历史标题', description: '历史内容' }, versionNo: 1, sourceType: 'manual', modelName: '', promptVersion: '', isConfirmed: false, createdAt: '' }])
    const { wrapper } = await render()
    await chooseSelect(wrapper, '#publish-writing-version', /^v1 · 历史标题/)
    await answerConfirmation(false)
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe(task.title)
    expect(wrapper.get('#publish-tags').element).toHaveProperty('value', task.tags)
    await chooseSelect(wrapper, '#publish-writing-version', /^v1 · 历史标题/)
    await answerConfirmation(true)
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe('历史标题')
    expect(wrapper.get('#publish-tags').element).toHaveProperty('value', '')
    expect(wrapper.get('#publish-preflight').text()).toContain('待核对')
    await wrapper.get('form').trigger('submit'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith('t1', expect.objectContaining({ writingVersionId: 'old', title: '历史标题' }))
  })
  it('confirms replacing tags even when the new task has no title or description yet', async () => {
    vi.mocked(api.listPublishTasks).mockResolvedValue([])
    vi.mocked(ai.listVersions).mockResolvedValue([{ id: 'w1', projectId: 'p1', kind: 'publishing', content: { ...emptyPublishing(), title: '来源标题', description: '来源内容', tags: '#读书 #来源主题' }, versionNo: 1, sourceType: 'ai', modelName: 'model', promptVersion: 'publishing-v7', isConfirmed: false, createdAt: '' }])
    const { wrapper } = await render()
    await wrapper.get('#publish-tags').setValue('#手动标签')
    await chooseSelect(wrapper, '#publish-writing-version', /^v1 · 来源标题/)
    expect(dialog().text()).toContain('标签')
    await answerConfirmation(false)
    expect(wrapper.get('#publish-tags').element).toHaveProperty('value', '#手动标签')
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '')
    await chooseSelect(wrapper, '#publish-writing-version', /^v1 · 来源标题/)
    await answerConfirmation(true)
    expect(wrapper.get('#publish-tags').element).toHaveProperty('value', '#读书 #来源主题')
    await wrapper.get('#publish-tags').setValue('#读书 #编辑后的主题')
    await button(wrapper, '确认并开始辅助发布').trigger('click'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledWith(null, expect.objectContaining({ writingVersionId: 'w1', tags: '#读书 #编辑后的主题', description: '来源内容' }))
    expect(douyin.startDouyinTask).toHaveBeenCalledWith('t1')
  })
  it('invalidates confirmation after edits and preserves draft on save failure and navigation', async () => {
    const { wrapper, router } = await render()
    await wrapper.get('#publish-title').setValue('新标题')
    expect(wrapper.get('#publish-preflight').text()).toContain('待核对')
    vi.mocked(api.savePublishTask).mockRejectedValueOnce('保存失败')
    await button(wrapper, '确认并导出任务包').trigger('click'); await flushPromises()
    expect(api.preparePublishTask).not.toHaveBeenCalled(); expect(wrapper.text()).toContain('保存失败')
    expect((wrapper.get('#publish-title').element as HTMLInputElement).value).toBe('新标题')
    vi.mocked(drafts.saveDraft).mockRejectedValue(new Error('暂存失败'))
    await router.push('/projects')
    expect(router.currentRoute.value.path).toContain('/publishing')
    expect(wrapper.get('#publish-title').element).toHaveProperty('value', '新标题')
  })
  it('saves before preparing and retains persisted draft after package failure', async () => {
    const { wrapper } = await render()
    await wrapper.get('#publish-description').setValue('新内容\n保留换行')
    vi.mocked(api.preparePublishTask).mockRejectedValueOnce('任务包生成失败：磁盘不可写')
    await button(wrapper, '确认并导出任务包').trigger('click'); await flushPromises()
    expect(api.savePublishTask).toHaveBeenCalledOnce(); expect(api.preparePublishTask).toHaveBeenCalledWith('t1')
    expect(wrapper.text()).toContain('磁盘不可写'); expect((wrapper.get('#publish-description').element as HTMLTextAreaElement).value).toBe('新内容\n保留换行')
    expect(button(wrapper, '记录发布成功').element.disabled).toBe(true)
  })
  it('copies exact Chinese text and explains clipboard failure', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined); vi.stubGlobal('navigator', { clipboard: { writeText } })
    const { wrapper } = await render(); await button(wrapper, '一键复制全部').trigger('click'); await flushPromises()
    expect(writeText).toHaveBeenCalledWith('中文标题\n\n第一行\n第二行\n\n#读书')
    writeText.mockRejectedValueOnce(new Error('denied')); await button(wrapper, '复制内容').trigger('click'); await flushPromises()
    expect(wrapper.text()).toContain('复制失败')
  })
  it('refreshes missing-video state without discarding current edits', async () => {
    const { wrapper } = await render(); await wrapper.get('#publish-tags').setValue('#新标签')
    vi.mocked(projects.listAssets).mockResolvedValue([{ ...asset, existsStatus: 'missing' }, audio])
    vi.mocked(api.listPublishTasks).mockResolvedValue([{ ...task, status: 'draft' }])
    await button(wrapper, '刷新素材与状态').trigger('click'); await flushPromises()
    expect((wrapper.get('#publish-tags').element as HTMLInputElement).value).toBe('#新标签')
    expect(wrapper.text()).toContain('视频文件不可用'); expect(button(wrapper, '记录发布成功').element.disabled).toBe(true)
    expect(wrapper.get('#publish-video').text()).toContain('视频.mp4（文件不可用）')
    expect(wrapper.get('#publish-audio').text()).toContain('本期音频.m4a')
  })
  it('opening portal does not publish; confirmation cancellation and failed record preserve data', async () => {
    const { wrapper } = await render(); await button(wrapper, '打开抖音创作者中心').trigger('click'); await flushPromises()
    expect(api.openPublishItem).toHaveBeenCalledWith('t1', 'portal'); expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    await button(wrapper, '记录发布成功').trigger('click'); await button(wrapper, '取消').trigger('click'); expect(api.recordPublishSuccess).not.toHaveBeenCalled()
    await button(wrapper, '记录发布成功').trigger('click'); await dialog().get('#publish-notes').setValue('真实发布备注')
    vi.mocked(api.recordPublishSuccess).mockRejectedValueOnce('写入失败')
    await dialog().get('form').trigger('submit'); await flushPromises()
    expect(!!document.querySelector('[role="alertdialog"]')).toBe(true); expect((dialog().get('#publish-notes').element as HTMLTextAreaElement).value).toBe('真实发布备注')
    vi.mocked(api.recordPublishSuccess).mockResolvedValue({ ...task, status: 'published', record: { publishedAt: task.createdAt, postUrl: '', notes: '真实发布备注' } })
    await dialog().get('form').trigger('submit'); await flushPromises()
    expect(api.recordPublishSuccess).toHaveBeenLastCalledWith('t1', expect.objectContaining({ confirmed: true, notes: '真实发布备注' }))
    expect(!!document.querySelector('[role="alertdialog"]')).toBe(false); expect(wrapper.text()).toContain('已记录发布成功')
    for (const id of ['publish-title', 'publish-description', 'publish-tags', 'publish-writing-version', 'publish-audio', 'publish-video', 'publish-landscape', 'publish-portrait', 'publish-allow-download', 'publish-mode']) {
      expect(wrapper.get(`#${id}`).element.matches(':disabled'), id).toBe(true)
    }
    expect(button(wrapper, '复制内容').element.disabled).toBe(false)
    const preview = wrapper.get('button[aria-label="放大查看封面 v1"]')
    expect(preview.element.matches(':disabled')).toBe(false)
    await preview.trigger('click'); await flushPromises()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('封面 v1 放大预览')
    expect(api.recordPublishSuccess).toHaveBeenCalledTimes(2)
  })
  it('locks task editing and repeated confirmation while entering the publication result', async () => {
    const { wrapper } = await render()
    await button(wrapper, '记录发布成功').trigger('click')
    await dialog().get('#publish-notes').setValue('正在填写的备注')
    expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(true)
    expect(wrapper.get('#publish-video').element.matches(':disabled')).toBe(true)
    expect(button(wrapper, '关联素材').element.matches(':disabled')).toBe(true)
    expect(button(wrapper, '记录发布成功').element.disabled).toBe(true)
    expect(dialog().get('#publish-notes').element.matches(':disabled')).toBe(false)
    await button(wrapper, '取消').trigger('click')
    expect(wrapper.get('#publish-title').element.matches(':disabled')).toBe(false)
    expect(api.recordPublishSuccess).not.toHaveBeenCalled()
  })
})
