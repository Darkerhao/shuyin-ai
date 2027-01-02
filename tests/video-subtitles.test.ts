import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { defineComponent, ref } from 'vue'
import VideoSubtitleEditor from '../src/modules/video/VideoSubtitleEditor.vue'
import { initialPosition, replaceAllSubtitleMatches, replaceSubtitleText, subtitleOriginalDiff, subtitleRows } from '../src/modules/video/subtitles'
import { mediaSource } from '../src/services/projects'
import { mockResizeObserver } from './ui'
vi.mock('../src/services/projects', () => ({ mediaSource: vi.fn() }))
vi.mock('../src/services/audioWaveform', () => ({ loadWaveform: vi.fn().mockResolvedValue([.2, .6, .8, .1]) }))

const srt = '1\r\n00:00:01,200 --> 00:00:02,800\r\n孔字\r\n\r\n2\r\n00:00:03,000 --> 00:00:05,000\r\n原声\r\n'
const originals = [{ start: 1.2, end: 2.8, text: '孔子' }, { start: 3, end: 5, text: '原声' }]
const mounted: ReturnType<typeof mount>[] = []
beforeEach(() => { mockResizeObserver(); vi.mocked(mediaSource).mockResolvedValue('http://asset.localhost/task-audio.m4a') })
afterEach(() => { mounted.splice(0).forEach(wrapper => wrapper.unmount()); vi.restoreAllMocks(); vi.useRealTimers(); vi.unstubAllGlobals() })
async function render() {
  const wrapper = mount(defineComponent({
    components: { VideoSubtitleEditor },
    setup: () => ({ text: ref(srt), position: ref(initialPosition()), originals }),
    template: '<VideoSubtitleEditor v-model="text" v-model:position="position" :originals="originals" original-error="" project-id="p1" audio-asset-id="task-audio" :disabled="false" />',
  }))
  mounted.push(wrapper); await flushPromises(); return wrapper
}
it('replaces only the chosen sentence and preserves BOM, CRLF and every timecode', () => {
  const input = `\uFEFF${srt}`
  const rows = subtitleRows(input)
  expect(rows).toHaveLength(2)
  expect(rows[0]).toMatchObject({ start: 1.2, end: 2.8, text: '孔字' })
  expect(replaceSubtitleText(input, rows[0]!, '孔子')).toBe(input.replace('孔字', '孔子'))
  expect(subtitleRows(`${srt}\r\n3\r\n尚未写完`)).toEqual([])
  expect(subtitleRows(srt.replace('00:00:03,000', '00:60:03,000'))).toEqual([])
})
it('filters real differences and restores one sentence without changing another sentence or timestamps', async () => {
  const wrapper = await render()
  await wrapper.findAll('button').find(button => button.text().startsWith('只看修改项'))!.trigger('click')
  expect(wrapper.findAll('.subtitle-row')).toHaveLength(1)
  await wrapper.get('[aria-label="恢复第1句原文"]').trigger('click')
  expect(wrapper.findAll('.subtitle-row')).toHaveLength(0)
  expect(wrapper.getComponent(VideoSubtitleEditor).props('modelValue')).toBe(srt.replace('孔字', '孔子'))
})
it('seeks the task audio to the cue, tolerates buffering, stops at the end and pauses on unmount', async () => {
  vi.useFakeTimers()
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue()
  const pause = vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  await wrapper.get('[aria-label="试听第1句"]').trigger('click'); await flushPromises()
  const audio = wrapper.get('audio').element as HTMLAudioElement
  expect(audio.currentTime).toBe(1.2)
  expect(play).toHaveBeenCalledOnce()
  await vi.advanceTimersByTimeAsync(2500) // Buffering has not advanced media time.
  expect(pause).not.toHaveBeenCalled()
  audio.currentTime = 2.8
  await wrapper.get('audio').trigger('timeupdate')
  expect(pause).toHaveBeenCalledOnce()
  await wrapper.get('[aria-label="试听第2句"]').trigger('click'); await flushPromises()
  expect(audio.currentTime).toBe(3)
  wrapper.unmount()
  expect(pause).toHaveBeenCalledTimes(2)
})
it('keeps the new sentence boundary when an earlier playback emits a delayed pause event', async () => {
  const wrapper = await render()
  const audio = wrapper.get('audio').element as HTMLAudioElement
  let paused = true
  vi.spyOn(audio, 'paused', 'get').mockImplementation(() => paused)
  const pause = vi.spyOn(audio, 'pause').mockImplementation(() => {
    paused = true
    queueMicrotask(() => audio.dispatchEvent(new Event('pause')))
  })
  vi.spyOn(audio, 'play').mockImplementation(async () => {
    paused = false
    queueMicrotask(() => audio.dispatchEvent(new Event('play')))
  })
  await wrapper.get('[aria-label="试听第1句"]').trigger('click'); await flushPromises()
  await wrapper.get('[aria-label="试听第2句"]').trigger('click'); await flushPromises()
  expect(pause).toHaveBeenCalledOnce()
  expect(audio.currentTime).toBe(3)
  audio.currentTime = 5.1
  await wrapper.get('audio').trigger('timeupdate'); await flushPromises()
  expect(pause).toHaveBeenCalledTimes(2)
  expect(wrapper.getComponent(VideoSubtitleEditor).emitted('playback')!.at(-1)).toEqual([-1, false])
  expect(wrapper.getComponent(VideoSubtitleEditor).props('modelValue')).toBe(srt)
})
it('reports a playback failure without changing text or starting another playback', async () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockRejectedValue(new Error('missing'))
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  await wrapper.get('[aria-label="试听第1句"]').trigger('click'); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('音频无法播放')
  expect(wrapper.getComponent(VideoSubtitleEditor).props('modelValue')).toBe(srt)
})
it('plays continuously across cue boundaries with one audio element and preserves the saved editing position', async () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (this: HTMLMediaElement) { this.dispatchEvent(new Event('play')); return Promise.resolve() })
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  const editor = wrapper.getComponent(VideoSubtitleEditor)
  const before = { ...editor.props('position') }
  await wrapper.get('[aria-label="播放音频"]').trigger('click'); await flushPromises()
  const audio = wrapper.get('audio').element as HTMLAudioElement
  audio.currentTime = 3.5; await wrapper.get('audio').trigger('timeupdate')
  expect(wrapper.findAll('audio')).toHaveLength(1)
  expect(wrapper.get('#subtitle-row-1').classes()).toContain('subtitle-row-playing')
  expect(editor.emitted('playback')!.at(-1)).toEqual([1, false])
  expect(editor.props('position')).toEqual(before)
  expect(editor.props('modelValue')).toBe(srt)
})
it('restores the current cue indication after pausing and resuming the shared player', async () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue()
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  const editor = wrapper.getComponent(VideoSubtitleEditor)
  const audio = wrapper.get('audio').element as HTMLAudioElement
  await wrapper.get('audio').trigger('play')
  audio.currentTime = 3.5; await wrapper.get('audio').trigger('timeupdate')
  await wrapper.get('audio').trigger('pause')
  expect(editor.emitted('playback')!.at(-1)).toEqual([-1, false])
  await wrapper.get('audio').trigger('play'); await wrapper.get('audio').trigger('timeupdate')
  expect(editor.emitted('playback')!.at(-1)).toEqual([1, false])
  expect(wrapper.get('#subtitle-row-1').classes()).toContain('subtitle-row-playing')
})
it('follows playback across pages without replacing an actively edited subtitle or saving a new editing position', async () => {
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue()
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  const editor = wrapper.getComponent(VideoSubtitleEditor)
  const longText = Array.from({ length: 30 }, (_, index) => `${index + 1}\n00:00:${String(index).padStart(2, '0')},000 --> 00:00:${String(index + 1).padStart(2, '0')},000\n字幕${index + 1}\n`).join('\n')
  editor.vm.$emit('update:modelValue', longText); await flushPromises()
  await wrapper.findAll('button').find(item => item.text() === '跟随播放')!.trigger('click')
  const input = wrapper.get('#subtitle-text-0').element as HTMLTextAreaElement
  document.body.appendChild(wrapper.element)
  input.focus()
  const before = { ...editor.props('position') }
  const audio = wrapper.get('audio').element as HTMLAudioElement
  audio.currentTime = 25.2
  await wrapper.get('audio').trigger('play'); await wrapper.get('audio').trigger('timeupdate')
  expect(document.activeElement).toBe(input)
  expect(wrapper.find('#subtitle-text-0').exists()).toBe(true)
  expect(wrapper.find('#subtitle-text-25').exists()).toBe(false)
  expect(editor.emitted('playback')!.at(-1)).toEqual([25, false])
  input.blur()
  audio.currentTime = 26.2
  await wrapper.get('audio').trigger('timeupdate')
  expect(wrapper.find('#subtitle-text-26').exists()).toBe(true)
  expect(editor.emitted('playback')!.at(-1)).toEqual([26, true])
  expect(editor.props('position')).toEqual(before)
  expect(editor.props('modelValue')).toBe(longText)
})

it('searches subtitles, highlights original differences, warns over 32 chars and toggles inline stop', async () => {
  expect(subtitleOriginalDiff('孔子说仁者爱人', '孔字说仁者爱人')).toEqual([
    { text: '孔', changed: false },
    { text: '子', changed: true },
    { text: '说仁者爱人', changed: false },
  ])
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue()
  const pause = vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  expect(wrapper.get('#subtitle-row-0 .subtitle-diff-mark').text()).toBe('子')
  await wrapper.get('[aria-label="试听第1句"]').trigger('click'); await flushPromises()
  expect(play).toHaveBeenCalledOnce()
  await wrapper.get('[aria-label="停止试听第1句"]').trigger('click'); await flushPromises()
  expect(pause).toHaveBeenCalledOnce()

  await wrapper.get('input[aria-label="搜索字幕"]').setValue('孔子')
  expect(wrapper.findAll('.subtitle-row')).toHaveLength(1)
  expect((wrapper.get('#subtitle-text-0').element as HTMLTextAreaElement).value).toBe('孔字')
  await wrapper.get('input[aria-label="搜索字幕"]').setValue('不存在的关键词')
  expect(wrapper.findAll('.subtitle-row')).toHaveLength(0)
  expect(wrapper.text()).toContain('没有匹配该关键词的字幕')
  await wrapper.get('input[aria-label="搜索字幕"]').setValue('')

  const longLine = '这是一条超过三十二个汉字限制用于检验实时预警提示的测试字幕文本内容'
  await wrapper.get('#subtitle-text-0').setValue(longLine)
  expect(wrapper.get('#subtitle-row-0 .subtitle-char-count').attributes('data-over-limit')).toBe('true')
  expect(wrapper.get('#subtitle-row-0 .subtitle-limit-warning').text()).toContain('超出')
  const overBtn = wrapper.findAll('button').find(b => b.text().startsWith('超 32 字'))!
  await overBtn.trigger('click')
  expect(wrapper.findAll('.subtitle-row')).toHaveLength(1)
  expect(wrapper.find('#subtitle-row-0').exists()).toBe(true)
})

it('bulk replaces subtitle matches while preserving timestamps and supports Alt proofreading shortcuts', async () => {
  const multiSrt = '\uFEFF1\r\n00:00:01,200 --> 00:00:02,800\r\n孔字说仁，孔字又说礼\r\n\r\n2\r\n00:00:03,000 --> 00:00:05,000\r\n孔字与原声\r\n'
  const parsed = subtitleRows(multiSrt)
  const replaced = replaceAllSubtitleMatches(multiSrt, parsed, '孔字', '孔子')
  expect(replaced.replacedCues).toBe(2)
  expect(replaced.replacedCount).toBe(3)
  expect(replaced.srt).toBe('\uFEFF1\r\n00:00:01,200 --> 00:00:02,800\r\n孔子说仁，孔子又说礼\r\n\r\n2\r\n00:00:03,000 --> 00:00:05,000\r\n孔子与原声\r\n')

  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue()
  const pause = vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const wrapper = await render()
  document.body.appendChild(wrapper.element)

  // Bulk replace via UI toolbar
  await wrapper.findAll('button').find(b => b.text() === '批量替换')!.trigger('click')
  await wrapper.get('input[aria-label="查找字幕文本"]').setValue('孔字')
  await wrapper.get('input[aria-label="替换为文本"]').setValue('孔夫子')
  await wrapper.findAll('button').find(b => b.text().startsWith('全部替换'))!.trigger('click')
  expect(wrapper.getComponent(VideoSubtitleEditor).props('modelValue')).toBe(srt.replace('孔字', '孔夫子'))

  // Alt+Space plays and stops current sentence, Alt+R restores original, Alt+ArrowDown moves focus
  const firstInput = wrapper.get('#subtitle-text-0')
  ;(firstInput.element as HTMLTextAreaElement).focus()
  await firstInput.trigger('keydown', { key: ' ', code: 'Space', altKey: true })
  await flushPromises()
  expect(play).toHaveBeenCalledOnce()
  await firstInput.trigger('keydown', { key: ' ', code: 'Space', altKey: true })
  expect(pause).toHaveBeenCalledOnce()
  await firstInput.trigger('keydown', { key: 'r', altKey: true })
  expect(wrapper.getComponent(VideoSubtitleEditor).props('modelValue')).toBe(srt.replace('孔字', '孔子'))
  await firstInput.trigger('keydown', { key: 'ArrowDown', altKey: true })
  await flushPromises()
  expect(document.activeElement).toBe(wrapper.get('#subtitle-text-1').element)
})
