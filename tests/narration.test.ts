import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import NarrationPanel from '../src/modules/writing/NarrationPanel.vue'
import * as api from '../src/services/narration'
import { readDraft, saveDraft } from '../src/services/drafts'
import { requestConfirmation } from '../src/composables/useConfirmation'
import { resumeRoute } from '../src/services/workflow'

vi.mock('../src/composables/useConfirmation', () => ({ requestConfirmation: vi.fn() }))
vi.mock('../src/services/narration', () => ({ snapshot: vi.fn(), start: vi.fn(), cancel: vi.fn(), importSettings: vi.fn(), importText: vi.fn() }))
vi.mock('../src/services/drafts', () => ({ readDraft: vi.fn(), saveDraft: vi.fn() }))
vi.mock('../src/services/verification', () => ({ isDesktop: () => true, errorMessage: (e: unknown) => String(e) }))
vi.mock('../src/composables/useWindowCloseGuard', () => ({ useWindowCloseGuard: () => ({ error: { value: '' } }) }))
vi.mock('../src/components/AudioPlayer.vue', () => ({ default: { props: ['assetId'], template: '<div data-testid="player">{{ assetId }}</div>' } }))
const mounted: ReturnType<typeof mount>[] = []
const empty = (): api.NarrationView => ({ configured: true, settingsError: null, jobs: [], activeId: null, activeProjectId: null, progress: null })
beforeEach(() => {
  vi.mocked(api.snapshot).mockResolvedValue(empty())
  vi.mocked(readDraft).mockResolvedValue({ basedOn: null, content: { title: '科普讲解', text: '水蒸气遇冷会凝结。' } })
  vi.mocked(saveDraft).mockResolvedValue(undefined)
})
afterEach(async () => { mounted.splice(0).forEach(w => w.unmount()); await flushPromises(); vi.resetAllMocks() })
async function render(chapterId: string | null = null) {
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/:pathMatch(.*)*', component: { template: '<div />' } }] })
  await router.push('/projects/p1/writing?tab=audio'); await router.isReady()
  const wrapper = mount(NarrationPanel, { props: { projectId: 'p1', chapterId }, global: { plugins: [router] } })
  mounted.push(wrapper); await flushPromises(); return wrapper
}
function button(w: Awaited<ReturnType<typeof render>>, label: string) { return w.findAll('button').find(b => b.text().includes(label))! }

it('loads the independent chapter draft and saves before sending the exact narration', async () => {
  const w = await render('ch1')
  expect(readDraft).toHaveBeenCalledWith('p1:chapter:ch1', 'narration')
  await w.get('#narration-text').setValue('这是修改后的正式讲稿。')
  await button(w, '用我的声音生成').trigger('click'); await flushPromises()
  expect(saveDraft).toHaveBeenCalledWith('p1:chapter:ch1', 'narration', { basedOn: null, content: { followScript: false, title: '科普讲解', text: '这是修改后的正式讲稿。' } })
  expect(api.start).toHaveBeenCalledWith({ projectId: 'p1', chapterId: 'ch1', title: '科普讲解', text: '这是修改后的正式讲稿。' })
  expect(vi.mocked(saveDraft).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(api.start).mock.invocationCallOrder[0]!)
})
it('preserves the manuscript and refuses generation when saving fails', async () => {
  const w = await render(); vi.mocked(saveDraft).mockRejectedValue(new Error('磁盘不可写'))
  await button(w, '用我的声音生成').trigger('click'); await flushPromises()
  expect(api.start).not.toHaveBeenCalled(); expect(w.text()).toContain('磁盘不可写')
  expect((w.get('#narration-text').element as HTMLTextAreaElement).value).toBe('水蒸气遇冷会凝结。')
})
it('blocks generation without configured voice or while another task is processing', async () => {
  vi.mocked(api.snapshot).mockResolvedValue({ ...empty(), configured: false })
  const first = await render(); expect(button(first, '用我的声音生成').attributes('disabled')).toBeDefined()
  vi.mocked(api.snapshot).mockResolvedValue({ ...empty(), activeId: 'other', activeProjectId: 'p2' })
  const second = await render(); expect(button(second, '用我的声音生成').attributes('disabled')).toBeDefined()
})
it('shows successful media with the exact chapter video link and resumes on the audio tab', async () => {
  vi.mocked(api.snapshot).mockResolvedValue({ ...empty(), jobs: [{ id: 'j1', projectId: 'p1', chapterId: 'ch1', title: '科普', text: '已完成', status: 'succeeded', error: null, result: { assetId: 'a1', durationSeconds: 15 }, createdAt: 'now' }] })
  const w = await render('ch1'); expect(w.get('[data-testid="player"]').text()).toBe('a1')
  expect(w.get('a').attributes('href')).toContain('chapter=ch1'); expect(w.get('a').attributes('href')).toContain('audio=a1')
  expect(resumeRoute({ projectId: 'p1', chapterId: 'ch1', title: '', kind: 'narration', taskId: 'j1', status: 'running', stage: '', updatedAt: '', running: true })).toEqual({ path: '/projects/p1/writing', query: { chapter: 'ch1', tab: 'audio' } })
})

it('fills an empty narration draft from the generated script and sends long text unchanged', async () => {
  vi.mocked(readDraft).mockResolvedValue(null)
  const w = await render('chapter-long')
  const text = '这是可直接朗读的讲稿。'.repeat(1000)
  await w.setProps({ generatedScript: text, generatedTitle: '完整讲稿' })
  expect(w.get('#narration-text').element).toHaveProperty('value', text)
  expect(w.get('#narration-text').attributes('maxlength')).toBe('30000')
  await button(w, '用我的声音生成').trigger('click'); await flushPromises()
  expect(api.start).toHaveBeenCalledWith({ projectId: 'p1', chapterId: 'chapter-long', title: '完整讲稿', text })
})
it('preserves a manual draft until the user explicitly adopts the generated version', async () => {
  const w = await render()
  await w.setProps({ generatedScript: '新生成的正式讲稿。', generatedTitle: '新标题' })
  expect(w.get('#narration-text').element).toHaveProperty('value', '水蒸气遇冷会凝结。')
  vi.mocked(requestConfirmation).mockResolvedValue(false)
  await button(w, '采用创作稿').trigger('click'); await flushPromises()
  expect(w.get('#narration-text').element).toHaveProperty('value', '水蒸气遇冷会凝结。')
  vi.mocked(requestConfirmation).mockResolvedValue(true)
  await button(w, '采用创作稿').trigger('click'); await flushPromises()
  expect(w.get('#narration-text').element).toHaveProperty('value', '新生成的正式讲稿。')
  expect(saveDraft).toHaveBeenLastCalledWith('p1', 'narration', { basedOn: null, content: { followScript: true, title: '新标题', text: '新生成的正式讲稿。' } })
})
it('does not allow an oversized script to start', async () => {
  const w = await render()
  await w.get('#narration-text').setValue('字'.repeat(30001))
  expect(button(w, '用我的声音生成').attributes('disabled')).toBeDefined()
  await button(w, '用我的声音生成').trigger('click'); await flushPromises()
  expect(api.start).not.toHaveBeenCalled()
})

it('keeps narration controls from submitting the surrounding writing form', async () => {
  const w = await render()
  await w.setProps({ generatedScript: '新讲稿。' })
  for (const control of w.findAll('button')) expect(control.attributes('type')).toBe('button')
})

it('follows every edit, clear and paste until an independent text is imported', async () => {
  vi.mocked(readDraft).mockResolvedValue(null)
  const w = await render()
  for (const generatedScript of ['今天', '今天我们来聊一本书。', '', '重新粘贴的完整稿件。']) {
    await w.setProps({ generatedScript })
    expect(w.get('#narration-text').element).toHaveProperty('value', generatedScript)
  }
  await button(w, '用我的声音生成').trigger('click'); await flushPromises()
  expect(api.start).toHaveBeenCalledWith(expect.objectContaining({ text: '重新粘贴的完整稿件。' }))
  vi.mocked(api.importText).mockResolvedValue('独立导入稿')
  await button(w, '导入 TXT').trigger('click'); await flushPromises()
  await w.setProps({ generatedScript: '下一版' })
  expect(w.get('#narration-text').element).toHaveProperty('value', '独立导入稿')
  expect(saveDraft).toHaveBeenLastCalledWith('p1', 'narration', expect.objectContaining({ content: expect.objectContaining({ followScript: false }) }))
})

it('resumes a linked draft and refreshes once when returning from Notebook', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
  try {
    vi.mocked(readDraft).mockResolvedValue({ basedOn: null, content: { title: '上次标题', text: '旧内容', followScript: true } })
    const w = await render()
    await w.setProps({ generatedScript: '更新后的内容', visible: false })
    await vi.advanceTimersByTimeAsync(6000)
    expect(api.snapshot).toHaveBeenCalledOnce()
    await w.setProps({ visible: true })
    expect(api.snapshot).toHaveBeenCalledTimes(2)
    expect(w.get('#narration-text').element).toHaveProperty('value', '更新后的内容')
  } finally { vi.useRealTimers() }
})
