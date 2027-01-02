import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import { MAX_CHAPTER_CONTENT, splitChaptersFromText } from '../src/lib/chapterSplit'
import ProjectChapters from '../src/modules/projects/ProjectChapters.vue'
import * as projects from '../src/services/projects'
import * as drafts from '../src/services/drafts'
import { emptyChapter, type Chapter } from '../src/types/chapter'

vi.mock('../src/services/projects', () => ({
  isDesktop: () => true,
  getChapter: vi.fn(),
  listChapters: vi.fn(),
  saveChapter: vi.fn(),
  deleteChapter: vi.fn(),
}))
vi.mock('../src/services/drafts', () => ({ readDraft: vi.fn(), saveDraft: vi.fn() }))
vi.mock('../src/composables/useWindowCloseGuard', () => ({ useWindowCloseGuard: () => ({ error: { value: '' } }) }))

const chapter = (id: string): Chapter => ({
  ...emptyChapter(),
  id,
  projectId: 'book',
  title: `${id}章`,
  content: `${id}章原文`,
  targetDurationSeconds: null,
  audioDurationSource: null,
  createdAt: '2027-01-02T00:00:00Z',
  updatedAt: '2027-01-02T00:00:00Z',
})

describe('splitChaptersFromText', () => {
  it('splits Chinese chapter headings, preserves preface, and ignores sentence-like lines', () => {
    const text = [
      '\uFEFF全书引言内容，介绍一下本书背景。',
      '',
      '第一章：习惯的力量',
      '这一章讲的是习惯如何形成。',
      '第二章讲的是习惯回路，这是一个普通句子。',
      '',
      '第二章 改变的起点',
      '从微小的提示开始调整。',
    ].join('\r\n')

    const result = splitChaptersFromText(text)
    expect(result).toHaveLength(3)
    expect(result[0]).toMatchObject({ title: '开篇', content: '全书引言内容，介绍一下本书背景。', tooLong: false })
    expect(result[1]).toMatchObject({ title: '第一章：习惯的力量', tooLong: false })
    expect(result[1]!.content).toContain('第二章讲的是习惯回路，这是一个普通句子。')
    expect(result[2]).toMatchObject({ title: '第二章 改变的起点', content: '从微小的提示开始调整。', tooLong: false })
  })

  it('splits Markdown headings and marks chapters over the 100,000-char limit', () => {
    const longBody = '字'.repeat(MAX_CHAPTER_CONTENT + 5)
    const text = [
      '# 序言',
      '简短序言。',
      '## Chapter 1: First Principles',
      longBody,
      '## 空章节',
      '   ',
    ].join('\n')

    const result = splitChaptersFromText(text)
    expect(result).toHaveLength(2)
    expect(result[0]).toMatchObject({ title: '序言', tooLong: false })
    expect(result[1]).toMatchObject({ title: 'Chapter 1: First Principles', chars: MAX_CHAPTER_CONTENT + 5, tooLong: true })
  })

  it('returns an empty array when no headings are recognized', () => {
    expect(splitChaptersFromText('这是一段没有章节标题的普通读书笔记。')).toEqual([])
  })
})

describe('ProjectChapters save and continue', () => {
  const wrappers: VueWrapper[] = []

  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(projects.getChapter).mockImplementation(async (_project, id) => chapter(id))
    vi.mocked(projects.saveChapter).mockImplementation(async (_project, id, input) => ({ ...chapter(id ?? 'saved-ch'), ...input }))
    vi.mocked(drafts.readDraft).mockResolvedValue(null)
    vi.mocked(drafts.saveDraft).mockResolvedValue(undefined)
  })

  afterEach(() => {
    wrappers.splice(0).forEach(w => w.unmount())
    document.body.innerHTML = ''
  })

  it('saves a new chapter and routes directly to writing for that chapter', async () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/projects/:id', component: ProjectChapters, props: route => ({ projectId: route.params.id, chapterId: route.query.chapter }) },
        { path: '/projects/:id/writing', component: { template: '<p>内容创作</p>' } },
      ],
    })
    await router.push('/projects/book?chapter=new')
    await router.isReady()
    const wrapper = mount(ProjectChapters, {
      props: { projectId: 'book', chapterId: 'new' },
      global: { plugins: [router] },
    })
    wrappers.push(wrapper)
    await flushPromises()

    await wrapper.get('#chapter-title').setValue('第一章：开端')
    await wrapper.get('#chapter-content').setValue('完整章节正文内容')
    const continueButton = wrapper.findAll('button').find(btn => btn.text() === '保存并进入内容创作')!
    await continueButton.trigger('click')
    await flushPromises()

    expect(projects.saveChapter).toHaveBeenCalledWith('book', null, { title: '第一章：开端', content: '完整章节正文内容' })
    expect(router.currentRoute.value.path).toBe('/projects/book/writing')
    expect(router.currentRoute.value.query.chapter).toBe('saved-ch')
  })
})
