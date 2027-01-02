import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import AudioWaveform from '../src/components/AudioWaveform.vue'
import { audioPeaks, loadWaveform } from '../src/services/audioWaveform'
import { mediaClock } from '../src/lib/mediaTime'
import { mockResizeObserver } from './ui'

afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals() })
it('uses actual channel amplitudes and preserves silence instead of fabricating a decorative waveform', () => {
  const channel = Float32Array.from([0, 0, 0, 0, .5, .5, .5, .5, 1, 1, 1, 1, 0, 0, 0, 0])
  expect(audioPeaks({ length: 16, numberOfChannels: 1, getChannelData: () => channel }, 4)).toEqual([0, .5, 1, 0])
  expect(audioPeaks({ length: 16, numberOfChannels: 2, getChannelData: index => index ? channel : new Float32Array(16) }, 4)).toEqual([0, .5, 1, 0])
  expect(audioPeaks({ length: 16, numberOfChannels: 1, getChannelData: () => new Float32Array(16) }, 4)).toEqual([0, 0, 0, 0])
  expect(mediaClock(663.9)).toBe('11:03')
  expect(mediaClock(3605)).toBe('1:00:05')
})
it('shares one decode per source and decodes files sequentially at a low sample rate', async () => {
  let finish!: (buffer: AudioBuffer) => void
  const buffer = { length: 256, numberOfChannels: 1, getChannelData: () => new Float32Array(256).fill(.5) } as unknown as AudioBuffer
  const decode = vi.fn().mockReturnValueOnce(new Promise(resolve => { finish = resolve })).mockResolvedValue(buffer)
  const context = vi.fn(function () { return { decodeAudioData: decode } })
  vi.stubGlobal('OfflineAudioContext', context)
  const fetch = vi.fn().mockResolvedValue({ ok: true, arrayBuffer: async () => new ArrayBuffer(4) })
  vi.stubGlobal('fetch', fetch)
  const first = loadWaveform('http://asset.localhost/test-one.wav')
  expect(loadWaveform('http://asset.localhost/test-one.wav')).toBe(first)
  const second = loadWaveform('http://asset.localhost/test-two.wav')
  await flushPromises()
  expect(fetch).toHaveBeenCalledOnce()
  expect(context).toHaveBeenCalledWith(1, 1, 8000)
  finish(buffer)
  expect(await first).toHaveLength(256)
  expect(await second).toHaveLength(256)
  expect(fetch).toHaveBeenCalledTimes(2)
})
it('keeps media seeking usable when waveform decoding fails, and hover previews never seek by themselves', async () => {
  mockResizeObserver()
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: false }))
  const wrapper = mount(AudioWaveform, { props: { source: 'http://asset.localhost/unreadable.wav', currentTime: 0, duration: 66, playing: false, disabled: false } })
  try {
    await flushPromises()
    expect(wrapper.attributes('data-waveform')).toBe('unavailable')
    expect(wrapper.text()).toContain('仍可拖动定位')
    const stage = wrapper.get('.waveform-stage')
    vi.spyOn(stage.element, 'getBoundingClientRect').mockReturnValue({ left: 0, width: 200 } as DOMRect)
    stage.element.dispatchEvent(new MouseEvent('pointermove', { clientX: 100, bubbles: true })); await flushPromises()
    expect(wrapper.get('.waveform-tooltip').text()).toBe('0:33')
    expect(wrapper.emitted('seek')).toBeUndefined()
    await wrapper.get('[role="slider"]').trigger('keydown', { key: 'End' })
    expect(wrapper.emitted('seek')!.at(-1)).toEqual([66])
    await stage.trigger('pointerleave')
    expect(wrapper.find('.waveform-tooltip').exists()).toBe(false)
  } finally { wrapper.unmount() }
})

it('keeps decoded peaks when scrolling out and back into view and positions playhead via GPU transform', async () => {
  mockResizeObserver()
  let notifyIntersection!: (entries: IntersectionObserverEntry[]) => void
  vi.stubGlobal('IntersectionObserver', class {
    constructor(cb: (entries: IntersectionObserverEntry[]) => void) { notifyIntersection = cb }
    observe() { notifyIntersection([{ isIntersecting: true } as IntersectionObserverEntry]) }
    disconnect() {}
  })
  const buffer = { length: 256, numberOfChannels: 1, getChannelData: () => new Float32Array(256).fill(.6) } as unknown as AudioBuffer
  vi.stubGlobal('OfflineAudioContext', vi.fn(function () { return { decodeAudioData: vi.fn().mockResolvedValue(buffer) } }))
  const fetchMock = vi.fn().mockResolvedValue({ ok: true, arrayBuffer: async () => new ArrayBuffer(4) })
  vi.stubGlobal('fetch', fetchMock)

  const wrapper = mount(AudioWaveform, { props: { source: 'http://asset.localhost/gpu-wave.wav', currentTime: 25, duration: 100, playing: false, disabled: false } })
  try {
    await flushPromises()
    expect(wrapper.attributes('data-waveform')).toBe('ready')
    expect((wrapper.get('.waveform-playhead').element as HTMLElement).style.transform).toContain('translate3d(25.000%')
    expect((wrapper.get('.waveform-played').element as SVGElement).style.clipPath).toContain('inset(0 75.000%')

    notifyIntersection([{ isIntersecting: false } as IntersectionObserverEntry])
    await flushPromises()
    notifyIntersection([{ isIntersecting: true } as IntersectionObserverEntry])
    await flushPromises()
    expect(wrapper.attributes('data-waveform')).toBe('ready')
    expect(fetchMock).toHaveBeenCalledOnce()
  } finally { wrapper.unmount() }
})

it('retains more than 4 decoded waveforms in the LRU cache without refetching', async () => {
  const buffer = { length: 256, numberOfChannels: 1, getChannelData: () => new Float32Array(256).fill(.4) } as unknown as AudioBuffer
  vi.stubGlobal('OfflineAudioContext', vi.fn(function () { return { decodeAudioData: vi.fn().mockResolvedValue(buffer) } }))
  const fetchMock = vi.fn().mockResolvedValue({ ok: true, arrayBuffer: async () => new ArrayBuffer(4) })
  vi.stubGlobal('fetch', fetchMock)

  const urls = Array.from({ length: 8 }, (_, index) => `http://asset.localhost/lru-wave-${index}.wav`)
  await Promise.all(urls.map(url => loadWaveform(url)))
  expect(fetchMock).toHaveBeenCalledTimes(8)

  await Promise.all(urls.map(url => loadWaveform(url)))
  expect(fetchMock).toHaveBeenCalledTimes(8)
})
