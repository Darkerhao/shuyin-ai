import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import { expect, it, vi } from 'vitest'

it('waits for the cropper to draw and for the new preview before reporting a Kuaishou cover', async () => {
  const page = document.implementation.createHTMLDocument()
  page.body.innerHTML =
    '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
    '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video><div id="work-description-edit" contenteditable="true"></div>' +
    '<div class="_default-cover_test"><img></div><button>发布</button></section>' +
    '<div role="dialog">封面截取 上传封面 清空上传<canvas class="_cutter-raw_test"></canvas><button>确认</button></div>'
  const modal = page.querySelector('[role=dialog]')!
  const preview = page.querySelector('img')!
  let drawn = false
  let updated = false
  for (const node of page.querySelectorAll('*')) {
    Object.defineProperty(node, 'innerText', { get: () => node.textContent })
    Object.defineProperty(node, 'getClientRects', { value: () => [1] })
  }
  Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
  Object.defineProperty(page.querySelector('canvas')!, 'getContext', { value: () => ({
    getImageData: () => ({ data: [0, 0, 0, drawn ? 255 : 0] }),
  }) })
  Object.defineProperties(preview, {
    naturalWidth: { value: 1280 },
    currentSrc: { get: () => updated ? 'blob:custom' : 'blob:original' },
  })
  const publish = vi.fn()
  page.querySelector('section button')!.addEventListener('click', publish)
  modal.querySelector('button')!.addEventListener('click', () => modal.remove())
  const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
  vi.useFakeTimers()
  try {
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date,
    })
    const done = vi.fn()
    const result = act('confirmCover', { account: { name: '创作者', id: '123' }, video: 'blob:video' }).then(done)
    await vi.advanceTimersByTimeAsync(300)
    expect(page.contains(modal)).toBe(true)
    drawn = true
    await vi.advanceTimersByTimeAsync(300)
    expect(page.contains(modal)).toBe(false)
    expect(done).not.toHaveBeenCalled()
    updated = true
    await vi.advanceTimersByTimeAsync(300)
    await result
    expect(done).toHaveBeenCalledWith(true)
    expect(publish).not.toHaveBeenCalled()
  } finally {
    vi.useRealTimers()
  }
})
