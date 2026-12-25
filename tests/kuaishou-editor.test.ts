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

it('scrolls the virtualized collection list before choosing the requested collection', async () => {
  const page = document.implementation.createHTMLDocument()
  page.body.innerHTML =
    '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
    '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
    '<div id="work-description-edit" contenteditable="true">作品描述</div>' +
    '<label><input type="radio" checked>所有人可见</label><label><input type="radio">立即发布</label>' +
    '<div class="ant-select"><div class="ant-select-selection-placeholder">选择要加入到的合集</div>' +
    '<span class="ant-select-selection-item"></span><div class="ant-select-selector"></div>' +
    '<div class="ant-select-dropdown"><div class="rc-virtual-list-holder"></div></div></div></section>'
  const selector = page.querySelector('.ant-select-selector')!
  const dropdown = page.querySelector('.ant-select-dropdown')!
  const holder = page.querySelector('.rc-virtual-list-holder')!
  const selected = page.querySelector('.ant-select-selection-item')!
  const names = ['合集一', '合集二', '合集三', '合集四', '合集五', '目标合集']
  let open = false
  for (const node of page.querySelectorAll('*')) {
    Object.defineProperty(node, 'innerText', { get: () => node.textContent })
    Object.defineProperty(node, 'getClientRects', {
      value: node === dropdown ? () => open ? [1] : [] : () => [1],
    })
  }
  Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
  Object.defineProperty(holder, 'clientHeight', { value: 96 })
  Object.defineProperty(holder, 'scrollHeight', { value: 144 })
  const renderRows = () => {
    holder.innerHTML = ''
    const first = Math.floor(holder.scrollTop / 24)
    for (const [index, name] of names.entries()) {
      if (index < first || index >= first + 4) continue
      const option = page.createElement('div')
      option.className = 'ant-select-item-option'
      option.setAttribute('title', name)
      option.textContent = name
      option.addEventListener('click', () => selected.setAttribute('title', name))
      holder.append(option)
    }
  }
  selector.addEventListener('mousedown', () => {
    open = true
    renderRows()
  })
  holder.addEventListener('scroll', renderRows)
  const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
  const act = runInNewContext(source, {
    document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
    getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
  })
  await expect(act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: null,
    collection: '目标合集',
  })).resolves.toBe(true)
  expect(holder.scrollTop).toBe(48)
  expect(selected.getAttribute('title')).toBe('目标合集')
})

it('resets a scrolled list, strips count suffixes without title attributes, and reports disabled or missing collections', async () => {
  const createPage = (items: Array<{ text: string, disabled?: boolean }>, initialScrollTop = 0) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML =
      '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
      '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
      '<div id="work-description-edit" contenteditable="true">作品描述</div>' +
      '<label><input type="radio" checked>所有人可见</label><label><input type="radio">立即发布</label>' +
      '<div class="ant-select"><div class="ant-select-selection-placeholder">选择要加入到的合集</div>' +
      '<span class="ant-select-selection-item"></span><div class="ant-select-selector"></div>' +
      '</div></section><div class="ant-select-dropdown"><div class="rc-virtual-list-holder"></div></div>'
    const selector = page.querySelector('.ant-select-selector')!
    const dropdown = page.querySelector('.ant-select-dropdown')!
    const holder = page.querySelector('.rc-virtual-list-holder')!
    const selected = page.querySelector('.ant-select-selection-item')!
    let open = false
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', {
        value: node === dropdown ? () => open ? [1] : [] : () => [1],
      })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    Object.defineProperty(holder, 'clientHeight', { value: 48 })
    Object.defineProperty(holder, 'scrollHeight', { value: items.length * 24 })
    holder.scrollTop = initialScrollTop
    const renderRows = () => {
      holder.innerHTML = ''
      const first = Math.floor(holder.scrollTop / 24)
      for (const [index, item] of items.entries()) {
        if (index < first || index >= first + 2) continue
        const option = page.createElement('div')
        option.className = item.disabled ? 'ant-select-item-option ant-select-item-option-disabled' : 'ant-select-item-option'
        option.innerHTML = `<div class="ant-select-item-option-content">${item.text}</div>`
        option.addEventListener('click', () => { selected.textContent = item.text })
        holder.append(option)
      }
    }
    selector.addEventListener('mousedown', () => {
      open = true
      renderRows()
    })
    holder.addEventListener('scroll', renderRows)
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
    })
    return { act, holder, selected }
  }

  const basePayload = {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: null,
  }

  const resetCase = createPage([
    { text: '目标合集 包含 12 个作品' },
    { text: '合集二 包含 3 个作品' },
    { text: '合集三 包含 5 个作品' },
  ], 24)
  await expect(resetCase.act('fill', { ...basePayload, collection: '目标合集' })).resolves.toBe(true)
  expect(resetCase.holder.scrollTop).toBe(0)
  expect(resetCase.selected.textContent).toBe('目标合集 包含 12 个作品')

  const disabledCase = createPage([{ text: '已满合集 包含 50 个作品', disabled: true }])
  await expect(disabledCase.act('fill', { ...basePayload, collection: '已满合集' })).rejects.toThrow('快手该合集已不可选，请手动核对。')

  const missingCase = createPage([{ text: '合集一 包含 1 个作品' }])
  await expect(missingCase.act('fill', { ...basePayload, collection: '不存在合集' })).rejects.toThrow('快手当前账号未找到该合集，请核对完整名称或手动选择。')
})
