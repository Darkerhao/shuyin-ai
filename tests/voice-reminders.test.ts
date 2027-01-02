import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import phrases from '../src/assets/voice/phrases.json'
import type { WorkflowCompletion } from '../src/services/voiceReminders'

const events = vi.hoisted(() => ({ listen: vi.fn(), unlisten: vi.fn() }))
vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => true }))
vi.mock('@tauri-apps/api/event', () => ({ listen: events.listen }))
const sources: { start: ReturnType<typeof vi.fn>; stop: ReturnType<typeof vi.fn>; connect: ReturnType<typeof vi.fn>; disconnect: ReturnType<typeof vi.fn>; onended: (() => void) | null; buffer: unknown }[] = []
const audioContexts: FakeAudioContext[] = []
class FakeAudioContext {
  state = 'suspended'
  currentTime = 10
  destination = {}
  resume = vi.fn(async () => { this.state = 'running' })
  decodeAudioData = vi.fn(async () => ({ duration: 3 }))
  constructor() { audioContexts.push(this) }
  createBufferSource() {
    const source = { start: vi.fn(), stop: vi.fn(), connect: vi.fn(), disconnect: vi.fn(), onended: null, buffer: null }
    sources.push(source)
    return source
  }
}
let service: typeof import('../src/services/voiceReminders')
beforeEach(async () => {
  vi.resetModules()
  vi.clearAllMocks()
  localStorage.clear()
  sources.length = 0
  audioContexts.length = 0
  vi.stubGlobal('AudioContext', FakeAudioContext)
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(8) })))
  events.listen.mockResolvedValue(events.unlisten)
  service = await import('../src/services/voiceReminders')
  service.initializeVoiceReminders()
})
afterEach(() => { service.stopVoiceReminders(); vi.unstubAllGlobals(); vi.restoreAllMocks() })

it('starts silent, persists the switch and never replays completions received while disabled', async () => {
  service.receiveWorkflowCompletion({ id: 'old', kind: 'writing' })
  await flushPromises()
  expect(fetch).not.toHaveBeenCalled()
  service.setVoiceReminders(true)
  await flushPromises()
  expect(localStorage.getItem('shuyin.voice-reminders')).toBe('true')
  expect(sources).toHaveLength(1)
  service.initializeVoiceReminders()
  expect(service.voiceReminders.enabled.value).toBe(true)
  service.receiveWorkflowCompletion({ id: 'old', kind: 'writing' })
  await flushPromises()
  expect(sources).toHaveLength(1)
  service.setVoiceReminders(false)
  service.initializeVoiceReminders()
  expect(service.voiceReminders.enabled.value).toBe(false)
})

it('queues different completions in order without overlapping and deduplicates repeated events', async () => {
  service.setVoiceReminders(true)
  service.receiveWorkflowCompletion({ id: 'book-task', kind: 'audio' })
  service.receiveWorkflowCompletion({ id: 'book-task', kind: 'audio' })
  service.receiveWorkflowCompletion({ id: 'book-task', kind: 'video' })
  service.receiveWorkflowCompletion({ id: 'another-book', kind: 'audio' })
  await flushPromises()
  expect(sources).toHaveLength(4)
  for (const [index, start] of [10, 13.15, 16.3, 19.45].entries()) {
    expect(sources[index]!.start.mock.calls[0]![0]).toBeCloseTo(start)
  }
  expect(vi.mocked(fetch).mock.calls.map(call => String(call[0]))).toEqual([
    expect.stringContaining('enabled.mp3'), expect.stringContaining('audio.mp3'), expect.stringContaining('video.mp3'),
  ])
  expect(audioContexts[0]!.decodeAudioData).toHaveBeenCalledTimes(3)
})

it('stops both playing and scheduled audio immediately when disabled', async () => {
  service.setVoiceReminders(true)
  service.receiveWorkflowCompletion({ id: 'render', kind: 'video' })
  await flushPromises()
  service.setVoiceReminders(false)
  expect(sources).toHaveLength(2)
  expect(sources.every(source => source.stop.mock.calls.length === 1)).toBe(true)
  service.receiveWorkflowCompletion({ id: 'late', kind: 'audio' })
  await flushPromises()
  expect(sources).toHaveLength(2)
})

it('queues offline error and attention speech and drops alerts received while muted', async () => {
  service.playVoiceReminder('attention')
  service.playVoiceReminder('error')
  await flushPromises()
  expect(fetch).not.toHaveBeenCalled()
  service.setVoiceReminders(true)
  await flushPromises()
  expect(sources).toHaveLength(1)
  service.playVoiceReminder('attention')
  service.playVoiceReminder('error')
  await flushPromises()
  expect(vi.mocked(fetch).mock.calls.map(call => String(call[0]))).toEqual([
    expect.stringContaining('enabled.mp3'), expect.stringContaining('attention.mp3'), expect.stringContaining('error.mp3'),
  ])
  expect(sources[2]!.start.mock.calls[0]![0]).toBeCloseTo(16.3)
  service.setVoiceReminders(false)
  expect(sources.every(source => source.stop.mock.calls.length === 1)).toBe(true)
})

it('exposes playback only after audio starts and clears it when the entire queue ends', async () => {
  expect(service.voiceReminders.playing.value).toBe(false)
  service.setVoiceReminders(true)
  expect(service.voiceReminders.playing.value).toBe(false)
  service.receiveWorkflowCompletion({ id: 'render', kind: 'video' })
  await flushPromises()
  expect(service.voiceReminders.playing.value).toBe(true)
  sources[0]!.onended!()
  expect(service.voiceReminders.playing.value).toBe(true)
  sources[1]!.onended!()
  expect(service.voiceReminders.playing.value).toBe(false)
})

it('resets playback on stop without letting an old ended event clear a new reminder', async () => {
  service.setVoiceReminders(true)
  await flushPromises()
  service.stopVoiceReminders()
  expect(service.voiceReminders.playing.value).toBe(false)
  service.previewVoiceReminder()
  await flushPromises()
  sources[0]!.onended!()
  expect(service.voiceReminders.playing.value).toBe(true)
  service.setVoiceReminders(false)
  expect(service.voiceReminders.playing.value).toBe(false)
})

it('stops queued decoding with the preview control and accepts future completion reminders', async () => {
  service.setVoiceReminders(true)
  await flushPromises()
  let finish!: (value: { duration: number }) => void
  audioContexts[0]!.decodeAudioData.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  service.receiveWorkflowCompletion({ id: 'decoding', kind: 'audio' })
  await flushPromises()
  service.stopVoiceReminders()
  finish({ duration: 3 })
  await flushPromises()
  expect(service.voiceReminders.enabled.value).toBe(true)
  expect(service.voiceReminders.playing.value).toBe(false)
  expect(sources).toHaveLength(1)
  service.receiveWorkflowCompletion({ id: 'next-completion', kind: 'video' })
  await flushPromises()
  expect(sources).toHaveLength(2)
  expect(service.voiceReminders.playing.value).toBe(true)
})

it('announces each exported package while ignoring repeated delivery of the same export', async () => {
  service.receiveWorkflowCompletion({ id: 'book/publish/package-1', kind: 'publish-package' })
  service.setVoiceReminders(true)
  await flushPromises()
  service.receiveWorkflowCompletion({ id: 'book/publish/package-2', kind: 'publish-package' })
  service.receiveWorkflowCompletion({ id: 'book/publish/package-2', kind: 'publish-package' })
  service.receiveWorkflowCompletion({ id: 'book/publish/package-3', kind: 'publish-package' })
  await flushPromises()
  expect(sources).toHaveLength(3)
  expect(vi.mocked(fetch).mock.calls.map(call => String(call[0]))).toEqual([
    expect.stringContaining('enabled.mp3'), expect.stringContaining('publish-package.mp3'),
  ])
  expect(audioContexts[0]!.decodeAudioData).toHaveBeenCalledTimes(2)
})

it('discards in-flight clip decoding after disabling, even if enabled again before decoding finishes', async () => {
  service.setVoiceReminders(true)
  await flushPromises()
  let finish!: (value: { duration: number }) => void
  audioContexts[0]!.decodeAudioData.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  service.receiveWorkflowCompletion({ id: 'slow-clip', kind: 'writing' })
  await flushPromises()
  service.setVoiceReminders(false)
  service.setVoiceReminders(true)
  await flushPromises()
  finish({ duration: 3 })
  await flushPromises()
  expect(sources).toHaveLength(2)
})

it('keeps the saved switch state on storage failure and reports the failure', () => {
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('disk unavailable') })
  service.setVoiceReminders(true)
  expect(service.voiceReminders.enabled.value).toBe(false)
  expect(service.voiceReminders.error.value).toContain('未保存')
})

it('reports unavailable audio without rejecting the completion or blocking later reminders', async () => {
  service.setVoiceReminders(true)
  await flushPromises()
  vi.mocked(fetch).mockRejectedValueOnce(new Error('file unavailable'))
  expect(() => service.receiveWorkflowCompletion({ id: 'missing', kind: 'preview' })).not.toThrow()
  await flushPromises()
  expect(service.voiceReminders.error.value).toContain('具体任务状态请查看原页面')
  service.receiveWorkflowCompletion({ id: 'next', kind: 'video' })
  await flushPromises()
  expect(sources).toHaveLength(2)
  expect(service.voiceReminders.error.value).toBe('')
})

it('uses the next user interaction to activate audio after restoring an enabled preference', async () => {
  localStorage.setItem('shuyin.voice-reminders', 'true')
  service.initializeVoiceReminders()
  service.activateVoiceReminders()
  service.receiveWorkflowCompletion({ id: 'restored-session', kind: 'storyboard' })
  await flushPromises()
  expect(audioContexts[0]!.resume).toHaveBeenCalledOnce()
  expect(sources).toHaveLength(1)
})

it('silently skips reminders before the first user interaction on a restored enabled session', async () => {
  localStorage.setItem('shuyin.voice-reminders', 'true')
  service.initializeVoiceReminders()
  service.playVoiceReminder('error')
  service.receiveWorkflowCompletion({ id: 'before-gesture', kind: 'audio' })
  await flushPromises()
  expect(fetch).not.toHaveBeenCalled()
  expect(service.voiceReminders.error.value).toBe('')
  expect(sources).toHaveLength(0)
  service.activateVoiceReminders()
  service.receiveWorkflowCompletion({ id: 'after-gesture', kind: 'audio' })
  await flushPromises()
  expect(sources).toHaveLength(1)
  expect(service.voiceReminders.error.value).toBe('')
})

it('resumes an activated context suspended later and still reports resume failures', async () => {
  service.setVoiceReminders(true)
  await flushPromises()
  const context = audioContexts[0]!
  context.state = 'suspended'
  service.playVoiceReminder('audio')
  await flushPromises()
  expect(context.resume).toHaveBeenCalledTimes(2)
  expect(sources).toHaveLength(2)
  expect(service.voiceReminders.error.value).toBe('')
  context.state = 'suspended'
  context.resume.mockRejectedValueOnce(new Error('device unavailable'))
  service.playVoiceReminder('video')
  await flushPromises()
  expect(service.voiceReminders.error.value).toContain('未能播放')
})

it('ignores unknown event types and does not speak arbitrary event text', async () => {
  service.setVoiceReminders(true)
  service.receiveWorkflowCompletion({ id: 'unknown', kind: 'failed' } as unknown as WorkflowCompletion)
  await flushPromises()
  expect(sources).toHaveLength(1)
})

it('keeps a single global event listener with a labelled switch and preview control', async () => {
  const Toggle = (await import('../src/components/VoiceReminderToggle.vue')).default
  const wrapper = mount(Toggle)
  await flushPromises()
  expect(events.listen).toHaveBeenCalledOnce()
  expect(events.listen.mock.calls[0]![0]).toBe('workflow-completed')
  expect(wrapper.get('[role="switch"]').attributes('aria-checked')).toBe('false')
  await wrapper.get('[role="switch"]').trigger('click')
  await flushPromises()
  expect(wrapper.get('[role="switch"]').attributes('aria-checked')).toBe('true')
  expect(wrapper.find('[aria-label="停止语音播放"]').exists()).toBe(true)
  const callback = events.listen.mock.calls[0]![1] as (event: { payload: WorkflowCompletion }) => void
  callback({ payload: { id: 'background', kind: 'audio' } })
  await flushPromises()
  expect(sources).toHaveLength(2)
  wrapper.unmount()
  expect(events.unlisten).toHaveBeenCalledOnce()
  expect(sources.every(source => source.stop.mock.calls.length === 1)).toBe(true)
})

it('cleans up a listener whose registration finishes after the control unmounts', async () => {
  let finish!: (stop: () => void) => void
  events.listen.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  const Toggle = (await import('../src/components/VoiceReminderToggle.vue')).default
  const wrapper = mount(Toggle)
  wrapper.unmount()
  finish(events.unlisten)
  await flushPromises()
  expect(events.unlisten).toHaveBeenCalledOnce()
})

it('shows the playing icon during reminders and lets the preview control stop without disabling reminders', async () => {
  const Toggle = (await import('../src/components/VoiceReminderToggle.vue')).default
  const wrapper = mount(Toggle)
  await wrapper.get('[role="switch"]').trigger('click')
  await flushPromises()
  expect(wrapper.find('.voice-wave').exists()).toBe(true)
  expect(wrapper.get('[role="status"]').text()).toBe('正在播放语音提醒')
  await wrapper.get('[aria-label="停止语音播放"]').trigger('click')
  expect(wrapper.find('.voice-wave').exists()).toBe(false)
  expect(wrapper.get('[role="switch"]').attributes('aria-checked')).toBe('true')
  await wrapper.get('[aria-label="试听语音提醒"]').trigger('click')
  await flushPromises()
  expect(wrapper.find('.voice-wave').exists()).toBe(true)
  sources[1]!.onended!()
  await flushPromises()
  expect(wrapper.find('.voice-wave').exists()).toBe(false)
  expect(wrapper.find('[aria-label="试听语音提醒"]').exists()).toBe(true)
  wrapper.unmount()
})

it('keeps the idle icon after playback failure and switches only when retry starts audio', async () => {
  vi.mocked(fetch).mockRejectedValueOnce(new Error('clip unavailable'))
  const Toggle = (await import('../src/components/VoiceReminderToggle.vue')).default
  const wrapper = mount(Toggle)
  await wrapper.get('[role="switch"]').trigger('click')
  await flushPromises()
  expect(service.voiceReminders.error.value).toContain('未能播放')
  expect(wrapper.find('.voice-wave').exists()).toBe(false)
  expect(wrapper.get('[role="status"]').text()).toBe('')
  await wrapper.get('[aria-label="试听语音提醒"]').trigger('click')
  await flushPromises()
  expect(wrapper.find('.voice-wave').exists()).toBe(true)
  expect(service.voiceReminders.error.value).toBe('')
  wrapper.unmount()
  expect(service.voiceReminders.playing.value).toBe(false)
})

it('does not leave a playing icon or start audio when the switch is quickly turned off', async () => {
  const Toggle = (await import('../src/components/VoiceReminderToggle.vue')).default
  const wrapper = mount(Toggle)
  await wrapper.get('[role="switch"]').trigger('click')
  await wrapper.get('[role="switch"]').trigger('click')
  await flushPromises()
  expect(sources).toHaveLength(0)
  expect(wrapper.find('.voice-wave').exists()).toBe(false)
  expect(wrapper.find('[aria-label="停止语音播放"]').exists()).toBe(false)
  expect(wrapper.get('[role="switch"]').attributes('aria-checked')).toBe('false')
  wrapper.unmount()
})

it('ships a playable, nonempty MP3 recording for every phrase', () => {
  for (const kind of Object.keys(phrases)) {
    const clip = readFileSync(resolve('src/assets/voice', `${kind}.mp3`))
    const hasId3 = clip.subarray(0, 3).toString() === 'ID3'
    const hasMpegSync = clip[0] === 0xff && (clip[1]! & 0xe0) === 0xe0
    expect(hasId3 || hasMpegSync).toBe(true)
    expect(clip.length).toBeGreaterThan(10000)
  }
})
