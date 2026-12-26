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

it('rejects duplicate collection names on the same screen or across scrolled pages without rejecting overlapping rows', async () => {
  const createPage = (names: string[], clientHeight = 48) => {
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
    let open = false
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', {
        value: node === dropdown ? () => open ? [1] : [] : () => [1],
      })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    Object.defineProperty(holder, 'clientHeight', { value: clientHeight })
    Object.defineProperty(holder, 'scrollHeight', { value: names.length * 24 })
    const rowsPerPage = Math.ceil(clientHeight / 24)
    const renderRows = () => {
      holder.innerHTML = ''
      const first = Math.floor(holder.scrollTop / 24)
      for (const [index, name] of names.entries()) {
        if (index < first || index >= first + rowsPerPage) continue
        const option = page.createElement('div')
        option.className = 'ant-select-item-option'
        option.setAttribute('title', name)
        option.textContent = name
        option.addEventListener('click', () => selected.setAttribute('title', name))
        holder.append(option)
      }
    }
    selector.addEventListener('mousedown', () => { open = true; renderRows() })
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
    collection: '同名合集',
  }

  const sameScreen = createPage(['同名合集', '同名合集', '其他'])
  await expect(sameScreen.act('fill', basePayload)).rejects.toThrow('快手存在多个同名合集，请手动选择。')

  const acrossPages = createPage(['同名合集', '合集二', '合集三', '合集四', '同名合集'])
  await expect(acrossPages.act('fill', basePayload)).rejects.toThrow('快手存在多个同名合集，请手动选择。')

  const overlappingUnique = createPage(['合集一', '合集二', '同名合集', '合集四', '合集五'], 72)
  await expect(overlappingUnique.act('fill', basePayload)).resolves.toBe(true)
  expect(overlappingUnique.selected.getAttribute('title')).toBe('同名合集')
})

it('navigates multiple months, formats ISO schedule in local time, guards missing time columns, and keeps scheduled mode when skipSchedule is true', async () => {
  const iso = '2027-04-15T18:30:00+08:00'
  const local = new Date(iso)
  const pad = (value: number) => String(value).padStart(2, '0')
  const expectedDate = `${local.getFullYear()}-${pad(local.getMonth() + 1)}-${pad(local.getDate())}`
  const expectedHour = pad(local.getHours())
  const expectedMinute = pad(local.getMinutes())
  const expectedValue = `${expectedDate} ${expectedHour}:${expectedMinute}`

  const buildSchedulePage = (withTimeColumns = true) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML =
      '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
      '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
      '<div id="work-description-edit" contenteditable="true">作品描述</div>' +
      '<label><input type="radio" checked>所有人可见</label>' +
      '<label><input type="radio" checked>立即发布</label>' +
      '<label><input type="radio">定时发布</label>' +
      '<div class="ant-picker-input"><input placeholder="选择日期时间" value=""></div>' +
      '</section>' +
      '<div class="ant-picker-dropdown">' +
      '<button class="ant-picker-header-next-btn"></button>' +
      '<div class="ant-picker-body"></div>' +
      (withTimeColumns
        ? `<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell"><div class="ant-picker-time-panel-cell-inner">${expectedHour}</div></li></ul>` +
          `<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell"><div class="ant-picker-time-panel-cell-inner">${expectedMinute}</div></li></ul>`
        : '') +
      '<div class="ant-picker-ok"><button>确定</button></div>' +
      '</div>'
    const radios = [...page.querySelectorAll<HTMLInputElement>('input[type=radio]')]
    const immediate = radios[1]!
    const scheduled = radios[2]!
    immediate.addEventListener('click', () => { immediate.checked = true; scheduled.checked = false })
    scheduled.addEventListener('click', () => { scheduled.checked = true; immediate.checked = false })
    const field = page.querySelector<HTMLInputElement>('.ant-picker-input input')!
    const popup = page.querySelector('.ant-picker-dropdown')!
    const body = page.querySelector('.ant-picker-body')!
    let open = false
    let monthClicks = 0
    const renderCalendar = () => {
      body.innerHTML = monthClicks >= 3
        ? `<div class="ant-picker-cell" title="${expectedDate}"><div class="ant-picker-cell-inner">${local.getDate()}</div></div>`
        : '<div class="ant-picker-cell" title="2027-01-10"><div class="ant-picker-cell-inner">10</div></div>'
      const targetCell = body.querySelector(`[title="${expectedDate}"]`)
      targetCell?.querySelector('.ant-picker-cell-inner')?.addEventListener('click', () => {
        targetCell.classList.add('ant-picker-cell-selected')
      })
    }
    renderCalendar()
    for (const timeCell of page.querySelectorAll('.ant-picker-time-panel-cell-inner')) {
      timeCell.addEventListener('click', () => {
        timeCell.parentElement?.classList.add('ant-picker-time-panel-cell-selected')
      })
    }
    field.addEventListener('mousedown', () => { open = true })
    page.querySelector('.ant-picker-header-next-btn')!.addEventListener('click', () => {
      monthClicks++
      renderCalendar()
    })
    page.querySelector('.ant-picker-ok button')!.addEventListener('click', () => {
      field.value = expectedValue
      open = false
    })
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', {
        value: node === popup ? () => open ? [1] : [] : () => [1],
      })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
    })
    return { act, field, immediate, scheduled, getMonthClicks: () => monthClicks }
  }

  const okCase = buildSchedulePage(true)
  await expect(okCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: iso,
    collection: null,
  })).resolves.toBe(true)
  expect(okCase.getMonthClicks()).toBe(3)
  expect(okCase.field.value).toBe(expectedValue)
  expect(okCase.scheduled.checked).toBe(true)

  const missingColumnCase = buildSchedulePage(false)
  await expect(missingColumnCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: iso,
    collection: null,
  })).rejects.toThrow('快手时间选择列未就绪，请手动核对。')

  const skipCase = buildSchedulePage(true)
  await expect(skipCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: null,
    skipSchedule: true,
    collection: null,
  })).resolves.toBe(true)
  expect(skipCase.scheduled.checked).toBe(true)
  expect(skipCase.immediate.checked).toBe(false)
  await expect(skipCase.act('review', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: null,
    skipSchedule: true,
    collection: null,
  })).resolves.toBe(true)
})

it('normalizes blank lines and falls back when execCommand fails without hiding truncation', async () => {
  const createEditorPage = (opts: { execResult: boolean, collapseOnWrite?: boolean, truncateOnWrite?: boolean }) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML =
      '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
      '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
      '<div id="work-description-edit" contenteditable="true"></div>' +
      '<label><input type="radio" checked>所有人可见</label>' +
      '<label><input type="radio" checked>立即发布</label>' +
      '</section>'
    const editor = page.querySelector('#work-description-edit')!
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', {
        get: () => node.textContent,
        set: (value: string) => { node.textContent = value },
      })
      Object.defineProperty(node, 'getClientRects', { value: () => [1] })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    const inputEvents = vi.fn()
    editor.addEventListener('input', inputEvents)
    page.execCommand = vi.fn((_cmd: string, _ui: boolean, value: string) => {
      if (!opts.execResult) return false
      if (opts.truncateOnWrite) editor.textContent = value.slice(0, 4)
      else if (opts.collapseOnWrite) editor.textContent = value.replace(/\n+/g, '\n') + '\u200b'
      else editor.textContent = value
      return true
    })
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
    })
    return { act, editor, execCommand: page.execCommand, inputEvents }
  }

  const basePayload = {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '第一段正文\n\n第二段正文\n\n#读书 #好书分享',
    visibility: '所有人可见',
    time: null,
    collection: null,
  }

  const collapsed = createEditorPage({ execResult: true, collapseOnWrite: true })
  await expect(collapsed.act('fill', basePayload)).resolves.toBe(true)
  await expect(collapsed.act('review', basePayload)).resolves.toBe(true)
  expect(collapsed.inputEvents).not.toHaveBeenCalled()

  const fallback = createEditorPage({ execResult: false })
  await expect(fallback.act('fill', basePayload)).resolves.toBe(true)
  expect(fallback.execCommand).toHaveBeenCalledOnce()
  expect(fallback.inputEvents).toHaveBeenCalledOnce()
  await expect(fallback.act('review', basePayload)).resolves.toBe(true)

  const truncated = createEditorPage({ execResult: true, truncateOnWrite: true })
  await expect(truncated.act('fill', basePayload)).rejects.toThrow('快手作品描述未完整写入，请检查字数及话题。')
  expect(truncated.inputEvents).not.toHaveBeenCalled()
})

it('skips schedule gracefully when date or time is disabled while filling collection first, closing the popup, and supporting prev-month navigation', async () => {
  const buildPage = (opts: { disabledDate?: boolean; disabledHour?: boolean; startMonth?: string; targetDate: string; targetHour: string; targetMinute: string }) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML =
      '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
      '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
      '<div id="work-description-edit" contenteditable="true">作品描述</div>' +
      '<label><input type="radio" checked>所有人可见</label>' +
      '<label><input type="radio" checked>立即发布</label>' +
      '<label><input type="radio">定时发布</label>' +
      '<div class="ant-select"><div class="ant-select-selection-placeholder">选择要加入到的合集</div>' +
      '<span class="ant-select-selection-item"></span><div class="ant-select-selector"></div>' +
      '<div class="ant-select-dropdown"><div class="rc-virtual-list-holder"></div></div></div>' +
      '<div class="ant-picker-input"><input placeholder="选择日期时间" value=""></div>' +
      '</section>' +
      '<div class="ant-picker-dropdown">' +
      '<button class="ant-picker-header-prev-btn"></button>' +
      `<div class="ant-picker-header-view">${opts.startMonth ?? '2027年2月'}</div>` +
      '<button class="ant-picker-header-next-btn"></button>' +
      '<div class="ant-picker-body"></div>' +
      `<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell${opts.disabledHour ? ' ant-picker-time-panel-cell-disabled' : ''}"><div class="ant-picker-time-panel-cell-inner">${opts.targetHour}</div></li></ul>` +
      `<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell"><div class="ant-picker-time-panel-cell-inner">${opts.targetMinute}</div></li></ul>` +
      '<div class="ant-picker-ok"><button>确定</button></div>' +
      '</div>'
    const radios = [...page.querySelectorAll<HTMLInputElement>('input[type=radio]')]
    const immediate = radios[1]!
    const scheduled = radios[2]!
    immediate.addEventListener('click', () => { immediate.checked = true; scheduled.checked = false })
    scheduled.addEventListener('click', () => { scheduled.checked = true; immediate.checked = false })
    const selector = page.querySelector('.ant-select-selector')!
    const collectionDropdown = page.querySelector('.ant-select-dropdown')!
    const holder = page.querySelector('.rc-virtual-list-holder')!
    const selectedCollection = page.querySelector('.ant-select-selection-item')!
    let collectionOpen = false
    const renderCollection = () => {
      holder.innerHTML = '<div class="ant-select-item-option" title="目标合集">目标合集</div>'
      holder.querySelector('.ant-select-item-option')!.addEventListener('click', () => {
        selectedCollection.setAttribute('title', '目标合集')
        collectionOpen = false
      })
    }
    selector.addEventListener('mousedown', () => { collectionOpen = true; renderCollection() })

    const field = page.querySelector<HTMLInputElement>('.ant-picker-input input')!
    const popup = page.querySelector('.ant-picker-dropdown')!
    const headerView = page.querySelector('.ant-picker-header-view')!
    const body = page.querySelector('.ant-picker-body')!
    let pickerOpen = false
    let prevClicks = 0
    const renderCalendar = () => {
      const showTarget = !opts.startMonth || prevClicks >= 1
      body.innerHTML = showTarget
        ? `<div class="ant-picker-cell ant-picker-cell-in-view${opts.disabledDate ? ' ant-picker-cell-disabled' : ''}" title="${opts.targetDate}"><div class="ant-picker-cell-inner">${Number(opts.targetDate.slice(8))}</div></div>`
        : '<div class="ant-picker-cell ant-picker-cell-in-view" title="2027-02-01"><div class="ant-picker-cell-inner">1</div></div>'
      const targetCell = body.querySelector(`[title="${opts.targetDate}"]`)
      targetCell?.querySelector('.ant-picker-cell-inner')?.addEventListener('click', () => {
        targetCell.classList.add('ant-picker-cell-selected')
      })
    }
    renderCalendar()
    for (const timeCell of page.querySelectorAll('.ant-picker-time-panel-cell-inner')) {
      timeCell.addEventListener('click', () => {
        timeCell.parentElement?.classList.add('ant-picker-time-panel-cell-selected')
      })
    }
    field.addEventListener('mousedown', () => { pickerOpen = true })
    field.addEventListener('keydown', event => {
      if ((event as KeyboardEvent).key === 'Escape') pickerOpen = false
    })
    page.querySelector('.ant-picker-header-prev-btn')!.addEventListener('click', () => {
      prevClicks++
      headerView.textContent = '2027年1月'
      renderCalendar()
    })
    page.querySelector('.ant-picker-ok button')!.addEventListener('click', () => {
      field.value = `${opts.targetDate} ${opts.targetHour}:${opts.targetMinute}`
      pickerOpen = false
    })
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', {
        value: node === popup
          ? () => pickerOpen ? [1] : []
          : node === collectionDropdown
            ? () => collectionOpen ? [1] : []
            : () => [1],
      })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent, KeyboardEvent,
    })
    return { act, scheduled, selectedCollection, isPickerOpen: () => pickerOpen, getPrevClicks: () => prevClicks, field }
  }

  const disabledDateCase = buildPage({ disabledDate: true, targetDate: '2027-02-02', targetHour: '20', targetMinute: '30' })
  await expect(disabledDateCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: '2027-02-02 20:30',
    collection: '目标合集',
  })).resolves.toEqual({ skippedSchedule: true, reason: '该日期不可选，请在快手页面修改。' })
  expect(disabledDateCase.selectedCollection.getAttribute('title')).toBe('目标合集')
  expect(disabledDateCase.scheduled.checked).toBe(true)
  expect(disabledDateCase.isPickerOpen()).toBe(false)
  await expect(disabledDateCase.act('review', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: null,
    skipSchedule: true,
    collection: '目标合集',
  })).resolves.toBe(true)

  const disabledHourCase = buildPage({ disabledHour: true, targetDate: '2027-02-02', targetHour: '20', targetMinute: '30' })
  await expect(disabledHourCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: '2027-02-02 20:30',
    collection: '目标合集',
  })).resolves.toEqual({ skippedSchedule: true, reason: '快手限制了所选时间，请手动核对。' })
  expect(disabledHourCase.isPickerOpen()).toBe(false)
  expect(disabledHourCase.scheduled.checked).toBe(true)

  const prevMonthCase = buildPage({ startMonth: '2027年2月', targetDate: '2027-01-15', targetHour: '18', targetMinute: '30' })
  await expect(prevMonthCase.act('fill', {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    time: '2027-01-15 18:30',
    collection: '目标合集',
  })).resolves.toBe(true)
  expect(prevMonthCase.getPrevClicks()).toBe(1)
  expect(prevMonthCase.field.value).toBe('2027-01-15 18:30')
})

it('keeps targeting the collection row after placeholder unmount when earlier selects exist in the same outer column', async () => {
  const page = document.implementation.createHTMLDocument()
  page.body.innerHTML =
    '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
    '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
    '<div class="ant-col" data-testid="outer-col">' +
    '<div id="work-description-edit" contenteditable="true">正文内容\n\n#读书   #三国演义</div>' +
    '<div class="ant-row" data-testid="service-row"><span>作者服务</span><div class="ant-select" data-testid="service-select"><div class="ant-select-selector"><span class="ant-select-selection-placeholder">选择服务类型</span></div></div></div>' +
    '<div class="ant-row" data-testid="collection-row"><span>加入合集</span><div class="ant-select" data-testid="collection-select"><div class="ant-select-selector"><span class="ant-select-selection-placeholder">选择要加入到的合集</span></div><div class="ant-select-dropdown"><div class="rc-virtual-list-holder"></div></div></div></div>' +
    '<label><input type="radio" checked>所有人可见</label>' +
    '<label><input type="radio" checked>立即发布</label>' +
    '<label><input type="radio">定时发布</label>' +
    '<div class="ant-picker-input"><input placeholder="选择日期时间" value=""></div>' +
    '</div></section>' +
    '<div class="ant-picker-dropdown">' +
    '<div class="ant-picker-header-view">2027年1月</div>' +
    '<div class="ant-picker-body"><div class="ant-picker-cell ant-picker-cell-in-view" title="2027-01-03"><div class="ant-picker-cell-inner">3</div></div></div>' +
    '<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell"><div class="ant-picker-time-panel-cell-inner">20</div></li></ul>' +
    '<ul class="ant-picker-time-panel-column"><li class="ant-picker-time-panel-cell"><div class="ant-picker-time-panel-cell-inner">30</div></li></ul>' +
    '<div class="ant-picker-ok"><button>确定</button></div>' +
    '</div>'
  const radios = [...page.querySelectorAll<HTMLInputElement>('input[type=radio]')]
  const immediate = radios[1]!
  const scheduled = radios[2]!
  immediate.addEventListener('click', () => { immediate.checked = true; scheduled.checked = false })
  scheduled.addEventListener('click', () => { scheduled.checked = true; immediate.checked = false })

  const collectionSelect = page.querySelector('[data-testid="collection-select"]')!
  const collectionSelector = collectionSelect.querySelector('.ant-select-selector')!
  const collectionDropdown = collectionSelect.querySelector('.ant-select-dropdown')!
  const holder = collectionSelect.querySelector('.rc-virtual-list-holder')!
  let collectionOpen = false
  collectionSelector.addEventListener('mousedown', () => {
    collectionOpen = true
    holder.innerHTML = '<div class="ant-select-item-option" title="三国演义 包含 8 个作品"><div class="ant-select-item-option-content">三国演义 包含 8 个作品</div></div>'
    holder.querySelector('.ant-select-item-option')!.addEventListener('click', () => {
      // Ant Design unmounts the placeholder node once a value is selected.
      collectionSelector.innerHTML = '<span class="ant-select-selection-item" title="三国演义 包含 8 个作品">三国演义 包含 8 个作品</span>'
      collectionOpen = false
    })
  })

  const field = page.querySelector<HTMLInputElement>('.ant-picker-input input')!
  const popup = page.querySelector('.ant-picker-dropdown')!
  let pickerOpen = false
  field.addEventListener('mousedown', () => { pickerOpen = true })
  const dayCell = popup.querySelector('.ant-picker-cell')!
  dayCell.querySelector('.ant-picker-cell-inner')!.addEventListener('click', () => dayCell.classList.add('ant-picker-cell-selected'))
  for (const timeCell of popup.querySelectorAll('.ant-picker-time-panel-cell-inner')) {
    timeCell.addEventListener('click', () => timeCell.parentElement!.classList.add('ant-picker-time-panel-cell-selected'))
  }
  popup.querySelector('.ant-picker-ok button')!.addEventListener('click', () => {
    field.value = '2027-01-03 20:30'
    pickerOpen = false
  })

  for (const node of page.querySelectorAll('*')) {
    Object.defineProperty(node, 'innerText', { get: () => node.textContent })
    Object.defineProperty(node, 'getClientRects', {
      value: node === popup
        ? () => pickerOpen ? [1] : []
        : node === collectionDropdown
          ? () => collectionOpen ? [1] : []
          : () => [1],
    })
  }
  Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
  const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
  const act = runInNewContext(source, {
    document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
    getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent, KeyboardEvent,
  })

  const payload = {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '正文内容\n#读书 #三国演义',
    visibility: '所有人可见',
    time: '2027-01-03 20:30',
    collection: '三国演义',
  }
  await expect(act('fill', payload)).resolves.toBe(true)
  await expect(act('review', payload)).resolves.toBe(true)
  expect(page.querySelector('[data-testid="service-select"] .ant-select-selection-item')).toBeNull()
  expect(collectionSelect.querySelector('.ant-select-selection-placeholder')).toBeNull()
  expect(collectionSelect.querySelector('.ant-select-selection-item')?.getAttribute('title')).toBe('三国演义 包含 8 个作品')

  await expect(act('review', { ...payload, collection: '不存在的合集' })).rejects.toThrow('合集（页面为「三国演义」）与任务不符，请手动核对。')
  collectionSelector.innerHTML = '<span class="ant-select-selection-placeholder">选择要加入到的合集</span>'
  await expect(act('review', payload)).rejects.toThrow('合集（页面为「未选择」）与任务不符，请手动核对。')
})

it('detects login state on other cp.kuaishou.com pages while keeping editing restricted to the upload page', async () => {
  const buildPage = (url: string, html: string, badgeVisible = true) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML = html
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', {
        value: node.classList.contains('user-info-dpd') && !badgeVisible ? () => [] : () => [1],
      })
    }
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    return runInNewContext(source, {
      document: page, location: new URL(url),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
    })
  }

  const manageFull = buildPage(
    'https://cp.kuaishou.com/article/manage/video',
    '<div class="user-info-dpd">甲子</div><div class="user-name">甲子</div><div class="user-kwai-id">123</div>',
  )
  await expect(manageFull('account', null)).resolves.toEqual({ id: '123', name: '甲子' })
  await expect(manageFull('video', { account: { id: '123', name: '甲子' } })).rejects.toThrow('快手账号或页面已变化，请重新核对。')
  await expect(manageFull('fill', { account: { id: '123', name: '甲子' }, text: '正文', visibility: '所有人可见', time: null })).rejects.toThrow('快手账号或页面已变化，请重新核对。')

  const manageBadgeOnly = buildPage(
    'https://cp.kuaishou.com/article/manage/video',
    '<div class="user-info-dpd">甲子</div>',
  )
  await expect(manageBadgeOnly('account', null)).resolves.toEqual({ needsUploadPage: true })

  const manageLoggedOut = buildPage(
    'https://cp.kuaishou.com/article/manage/video',
    '<div class="user-info-dpd">甲子</div>',
    false,
  )
  await expect(manageLoggedOut('account', null)).resolves.toBeNull()
})

it('toggles Kuaishou interaction checkboxes, skips disabled options without blocking, and reports editable mismatches', async () => {
  const buildPage = (duetDisabled = false, duetChecked = true) => {
    const page = document.implementation.createHTMLDocument()
    page.body.innerHTML =
      '<div class="user-info-dpd">创作者</div><div class="user-name">创作者</div><div class="user-kwai-id">123</div>' +
      '<section role="tabpanel" class="ant-tabs-tabpane-active"><video></video>' +
      '<div id="work-description-edit" contenteditable="true">作品描述</div>' +
      `<label><input type="checkbox" data-name="duet"${duetChecked ? ' checked' : ''}${duetDisabled ? ' disabled' : ''}>允许别人跟我拍同框</label>` +
      '<label><input type="checkbox" data-name="download" checked>允许下载此作品</label>' +
      '<label><input type="checkbox" data-name="nearby" checked>作品展示在同城页</label>' +
      '<label><input type="radio" checked>所有人可见</label>' +
      '<label><input type="radio" checked>立即发布</label>' +
      '</section>'
    for (const node of page.querySelectorAll('*')) {
      Object.defineProperty(node, 'innerText', { get: () => node.textContent })
      Object.defineProperty(node, 'getClientRects', { value: () => [1] })
    }
    Object.defineProperty(page.querySelector('video')!, 'currentSrc', { value: 'blob:video' })
    const source = readFileSync('src-tauri/src/kuaishou_editor.js', 'utf8')
    const act = runInNewContext(source, {
      document: page, location: new URL('https://cp.kuaishou.com/article/publish/video'),
      getComputedStyle: () => ({ visibility: 'visible' }), setTimeout, Date, Event, MouseEvent,
    })
    return {
      act,
      duet: page.querySelector<HTMLInputElement>('[data-name="duet"]')!,
      download: page.querySelector<HTMLInputElement>('[data-name="download"]')!,
      nearby: page.querySelector<HTMLInputElement>('[data-name="nearby"]')!,
    }
  }

  const editable = buildPage(false, true)
  const payload = {
    account: { name: '创作者', id: '123' },
    video: 'blob:video',
    text: '作品描述',
    visibility: '所有人可见',
    allowDuet: false,
    allowDownload: false,
    showNearby: false,
    time: null,
  }
  await expect(editable.act('fill', payload)).resolves.toBe(true)
  expect(editable.duet.checked).toBe(false)
  expect(editable.download.checked).toBe(false)
  expect(editable.nearby.checked).toBe(false)
  await expect(editable.act('review', payload)).resolves.toBe(true)

  editable.download.checked = true
  await expect(editable.act('review', payload)).rejects.toThrow('互动设置「允许下载此作品」与任务不符，请手动核对。')

  const disabledDuet = buildPage(true, false)
  const partialPayload = { ...payload, allowDuet: true, allowDownload: false, showNearby: false }
  await expect(disabledDuet.act('fill', partialPayload)).resolves.toEqual({
    skippedSchedule: false,
    skippedInteractions: ['快手当前不允许修改「允许别人跟我拍同框」'],
  })
  expect(disabledDuet.duet.checked).toBe(false)
  expect(disabledDuet.download.checked).toBe(false)
  expect(disabledDuet.nearby.checked).toBe(false)
  await expect(disabledDuet.act('review', partialPayload)).resolves.toBe(true)
})
