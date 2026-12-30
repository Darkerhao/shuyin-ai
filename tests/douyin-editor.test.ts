import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const source = readFileSync('src-tauri/src/douyin_editor.js', 'utf8')
const innerTextDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'innerText')
const pageLocation = { origin: 'https://creator.douyin.com', pathname: '/creator-micro/content/post/video' }
let act: (action: string, payload?: Record<string, unknown>, page?: unknown) => Record<string, unknown>
const payload = { title: '中文书名', description: '第一段\n第二段', tags: '#读书' }
beforeEach(() => {
  Object.assign(pageLocation, { origin: 'https://creator.douyin.com', pathname: '/creator-micro/content/post/video' })
  document.body.innerHTML = `<input placeholder="填写作品标题，为作品获得更多流量"><div contenteditable="true" data-slate-editor="true" class="editor-comp-publish"></div><video></video>
    <div class="coverControl-a"><span>选择封面</span><div>横封面4:3</div></div>
    <div class="coverControl-b"><span>选择封面</span><div>竖封面3:4</div></div><span>预览视频</span><button id="publish">发布</button>`
  vi.spyOn(HTMLElement.prototype, 'getClientRects').mockReturnValue([1] as unknown as DOMRectList)
  Object.defineProperty(HTMLElement.prototype, 'innerText', { configurable: true, get() { return this.textContent }, set(value: string) { this.textContent = value } })
  vi.spyOn(HTMLMediaElement.prototype, 'readyState', 'get').mockReturnValue(2)
  vi.spyOn(HTMLMediaElement.prototype, 'duration', 'get').mockReturnValue(60)
  vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(true)
  document.execCommand = vi.fn(() => false)
  act = runInNewContext(source, { document, window, location: pageLocation, navigator, getComputedStyle, HTMLInputElement, Event, KeyboardEvent })
})
afterEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
  if (innerTextDescriptor) Object.defineProperty(HTMLElement.prototype, 'innerText', innerTextDescriptor)
  else Reflect.deleteProperty(HTMLElement.prototype, 'innerText')
})

describe('official editor adapter safeguards (local DOM fixtures)', () => {
  function settings(download = true, scheduled = false) {
    document.body.insertAdjacentHTML('beforeend', `<div class="content-obt4oA"><div><span>保存权限</span></div><div class="download-content-Lci5tL"><label data-checked="${download}"><input type="checkbox" value="1"><span>允许 </span></label><label data-checked="${!download}"><input type="checkbox" checked value="0"><span>不允许 </span></label></div></div>
      <div class="content-obt4oA"><div><span>发布时间</span></div><div class="schedule-part-V615Zn"><div class="row-suTOx_"><label data-checked="${!scheduled}"><input type="checkbox" value="0"><span>立即发布 </span></label><label data-checked="${scheduled}"><input type="checkbox" value="1"><span>定时发布 </span></label></div><div class="date-picker-ioPchj"><input class="semi-input" placeholder="日期和时间"></div></div></div>`)
    document.querySelectorAll('label[data-checked]').forEach(label => label.addEventListener('click', event => {
      if (event.target instanceof HTMLInputElement) return
      label.parentElement!.querySelectorAll('label').forEach(item => item.setAttribute('data-checked', String(item === label)))
    }))
  }
  function submission(scheduled = false) {
    settings(true, scheduled)
    document.querySelector('video')!.src = 'blob:current-video'
    document.querySelector('input')!.value = payload.title
    document.querySelector('.editor-comp-publish')!.textContent = payload.description
    document.querySelectorAll('[class^="coverControl-"] span').forEach((tile, index) => {
      tile.outerHTML = `<div class="background-a" style="background-image:url(https://example.test/${index}.png)"></div>`
    })
    document.body.insertAdjacentHTML('beforeend', `<div class="content-a"><span>谁可以看</span><label data-checked="true">公开</label></div>
      <div class="semi-select select-collection-a"><span class="semi-select-selection-text">读书</span></div>`)
    const button = document.querySelector<HTMLButtonElement>('#publish')!
    button.className = 'button-dhlUZE primary-cECiOJ fixed-a'
    const click = vi.fn()
    button.addEventListener('click', click)
    if (scheduled) document.querySelector<HTMLInputElement>('.date-picker-ioPchj input')!.value = '2099-01-05 18:30'
    const input = { editor: act('read'), accountKey: '123', collection: '读书', allowDownload: true, scheduledAt: act('settings').scheduledAt }
    return { button, click, input, page: { authenticated: true, account: { key: '123' } } }
  }
  it.each([false, true])('checks the frozen editor before one explicit submit and only accepts a new success toast (scheduled %s)', scheduled => {
    const { click, input, page } = submission(scheduled)
    expect(act('checkSubmit', input, page)).toEqual({ ok: true })
    expect(click).not.toHaveBeenCalled()
    expect(act('submit', input, page)).toEqual({ ok: true })
    document.body.insertAdjacentHTML('beforeend', '<span>发布成功</span><div class="semi-toast-content">上传成功</div>')
    expect(act('receipt')).toEqual({ ok: true, accepted: false })
    document.querySelector('.semi-toast-content')!.textContent = '发布成功'
    expect(act('submit', input, page)).toMatchObject({ ok: false })
    pageLocation.pathname = '/creator-micro/content/manage'
    expect(act('receipt')).toEqual({ ok: true, accepted: true })
    expect(click).toHaveBeenCalledOnce()
  })
  it('refuses to click on identity, content or setting drift, ambiguous actions and platform challenges', () => {
    const { button, click, input, page } = submission()
    expect(act('submit', input, { ...page, account: { key: '456' } })).toMatchObject({ ok: false })
    expect(act('submit', input, { ...page, processing: true })).toMatchObject({ ok: false })
    for (const change of [{ collection: null }, { allowDownload: false }, { scheduledAt: '2099-01-05T18:30:00+08:00' }, { editor: { ...input.editor, title: '其他' } }, { editor: { ...input.editor, videoKey: 'blob:other' } }]) {
      expect(act('submit', { ...input, ...change }, page)).toMatchObject({ ok: false })
    }
    button.disabled = true
    expect(act('submit', input, page)).toMatchObject({ ok: false })
    button.disabled = false
    for (const html of ['<button>发布</button>', '<div role="dialog">确认声明</div>', '<iframe src="about:blank#captcha"></iframe>']) {
      document.body.insertAdjacentHTML('beforeend', html)
      expect(act('submit', input, page)).toMatchObject({ ok: false })
      document.body.lastElementChild!.remove()
    }
    document.querySelector('.content-a label')!.textContent = '仅自己可见'
    expect(act('submit', input, page)).toMatchObject({ ok: false })
    expect(click).not.toHaveBeenCalled()
  })
  it('reads the account again in the same script that dispatches the click', () => {
    const { input, click } = submission()
    document.body.insertAdjacentHTML('beforeend', '<div id="header-avatar"><img src="https://example.test/a.png"></div><div id="douyin-creator-master-side-upload">作品发布</div><div class="tabItem-a active-a">预览视频</div><span>上传成功</span>')
    const page = readFileSync('src-tauri/src/douyin_page.js', 'utf8')
    const context = { document, window, location: pageLocation, navigator, getComputedStyle }
    input.accountKey = runInNewContext(page, context).account.key
    const dispatch = () => runInNewContext(`(${source})("submit", ${JSON.stringify(input)}, ${page})`, context)
    const image = document.querySelector('img')!
    image.src = 'https://example.test/b.png'
    expect(dispatch()).toMatchObject({ ok: false })
    expect(click).not.toHaveBeenCalled()
    image.src = 'https://example.test/a.png'
    expect(dispatch()).toMatchObject({ ok: true })
    expect(click).toHaveBeenCalledOnce()
  })
  it('reads save permissions from the official selected label and applies both settings without submitting', () => {
    settings()
    const publish = vi.fn()
    document.querySelector('#publish')!.addEventListener('click', publish)
    expect(act('settings')).toMatchObject({ ok: true, allowDownload: true, scheduledAt: null })
    expect(act('setDownload', { allowDownload: false })).toMatchObject({ ok: true })
    expect(act('settings')).toMatchObject({ allowDownload: false })
    expect(act('setPublishMode', { scheduled: true })).toMatchObject({ ok: true })
    const scheduledAt = '2099-01-05T18:30:00+08:00'
    const input = document.querySelector<HTMLInputElement>('input[placeholder="日期和时间"]')!
    let committed = ''
    // Semi Input commits through keypress; merely changing the DOM value is insufficient.
    input.addEventListener('keypress', event => { if (event.key === 'Enter') committed = input.value })
    input.addEventListener('blur', () => { input.value = committed })
    expect(act('setSchedule', { scheduledAt })).toMatchObject({ ok: true })
    expect(committed).not.toBe('')
    expect(act('settings')).toMatchObject({ allowDownload: false, scheduledAt })
    expect(act('setPublishMode', { scheduled: false })).toMatchObject({ ok: true })
    expect(act('settings')).toMatchObject({ allowDownload: false, scheduledAt: null })
    expect(publish).not.toHaveBeenCalled()
  })
  it('never toggles already matching options and refuses missing, ambiguous, disabled or modal controls', () => {
    settings()
    const click = vi.fn()
    document.querySelectorAll('label').forEach(label => label.addEventListener('click', click))
    expect(act('setDownload', { allowDownload: true })).toMatchObject({ ok: true })
    expect(act('setPublishMode', { scheduled: false })).toMatchObject({ ok: true })
    expect(click).not.toHaveBeenCalled()
    document.querySelector('.download-content-Lci5tL input[value="0"]')!.setAttribute('disabled', '')
    expect(act('setDownload', { allowDownload: false })).toMatchObject({ ok: false })
    expect(act('setSchedule', { scheduledAt: 'invalid' })).toMatchObject({ ok: false })
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog">官方提示</div>')
    expect(act('settings')).toMatchObject({ ok: false })
    document.querySelector('[role="dialog"]')!.remove()
    document.body.append(document.querySelector('.content-obt4oA')!.cloneNode(true))
    expect(act('settings')).toMatchObject({ ok: true, allowDownload: null, scheduled: false, scheduledAt: null })
    expect(act('setDownload', { allowDownload: true })).toMatchObject({ ok: false })
    expect(click).not.toHaveBeenCalled()
  })
  it('does not treat an empty or rejected scheduled time as immediate publication', () => {
    settings(true, true)
    expect(act('settings')).toMatchObject({ ok: true, scheduledAt: '' })
    const input = document.querySelector<HTMLInputElement>('input[placeholder="日期和时间"]')!
    input.addEventListener('input', () => { input.value = '2099-01-05 16:00' })
    const scheduledAt = '2099-01-05T18:30:00+08:00'
    act('setSchedule', { scheduledAt })
    expect(act('settings').scheduledAt).not.toBe(scheduledAt)
  })
  it('preserves readable save permission when publish-time controls are unavailable', () => {
    settings(true)
    document.querySelectorAll('.content-obt4oA')[1]!.remove()
    expect(act('settings')).toMatchObject({ ok: true, allowDownload: true, scheduled: null, scheduledAt: null })
    expect(act('setPublishMode', { scheduled: true })).toMatchObject({ ok: false })
  })
  it('preserves readable publish mode and time when save permission or the date input is unavailable', () => {
    settings(false, true)
    document.querySelector('.content-obt4oA')!.remove()
    const input = document.querySelector<HTMLInputElement>('input[placeholder="日期和时间"]')!
    input.value = '2099-01-05 18:30'
    expect(act('settings')).toMatchObject({ ok: true, allowDownload: null, scheduled: true })
    expect(act('settings').scheduledAt).toBeTruthy()
    input.remove()
    expect(act('settings')).toMatchObject({ ok: true, allowDownload: null, scheduled: true, scheduledAt: null })
  })
  it('waits for the official document and the unique upload control to mount', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    pageLocation.pathname = '/creator-micro/content/upload'
    document.body.innerHTML = ''
    const readyState = vi.spyOn(document, 'readyState', 'get').mockReturnValue('loading')
    expect(inspect()).toBeNull()
    readyState.mockReturnValue('complete')
    expect(inspect()).toMatchObject({ kind: 'upload', uploadReady: false })
    document.body.innerHTML = '<input type="file" accept="video/*" disabled>'
    expect(inspect()).toMatchObject({ uploadReady: false })
    document.querySelector('input')!.disabled = false
    expect(inspect()).toMatchObject({ kind: 'upload', uploadReady: true })
    document.body.append(document.querySelector('input')!.cloneNode())
    expect(inspect()).toMatchObject({ uploadReady: false })
  })

  it('recognizes the creator home without requiring its publish menu to be expanded', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    pageLocation.pathname = '/creator-micro/home'
    document.body.innerHTML = '<div id="header-avatar"><div class="avatar-a" style="background-image:url(https://example.test/avatar.png)"></div></div><div id="douyin-creator-master-side-upload"><svg></svg>作品发布</div>'
    expect(inspect()).toMatchObject({ kind: 'home', authenticated: true, blocked: false })
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog">你还有上次未发布的视频，是否继续编辑？</div>')
    expect(inspect()).toMatchObject({ kind: 'draft', blocked: true })
    pageLocation.origin = 'https://example.com'
    expect(inspect()).toBeNull()
  })

  it('reads platform status text beside decorative child icons', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    document.body.insertAdjacentHTML('beforeend', '<span id="status"><svg></svg>上传成功</span>')
    expect(inspect()).toMatchObject({ processed: true, uploading: false })
    document.querySelector('#status')!.innerHTML = '<svg></svg>上传中'
    expect(inspect()).toMatchObject({ processed: false, uploading: true })
  })
  it('prepares exact Chinese and line breaks for native input, fires title events and never clicks publish', () => {
    const title = document.querySelector('input')!
    const input = vi.fn(); title.addEventListener('input', input)
    const publish = vi.fn(); document.getElementById('publish')!.addEventListener('click', publish)
    const prepared = act('prepareText', payload)
    expect(prepared).toMatchObject({ ok: true, needsInput: true, text: '第一段\n第二段\n#读书' })
    expect(input).toHaveBeenCalledOnce()
    expect(document.querySelector('[contenteditable]')!.textContent).toBe('')
    document.querySelector('[contenteditable]')!.textContent = prepared.text as string
    expect(act('prepareText', payload)).toMatchObject({ ok: true, needsInput: false })
    expect(input).toHaveBeenCalledOnce()
    expect(act('publish').ok).toBe(false)
    expect(publish).not.toHaveBeenCalled()
  })
  it('prepares all generated hashtags once and does not request native insertion on continuation', () => {
    const generated = { title: '如何把钱花在值得的地方', description: '读《高性价比人生指南》，一起看清生活中的取舍。', tags: '#读书 #高性价比人生指南 #生活选择 #好书分享' }
    const expected = `${generated.description}\n${generated.tags}`
    expect(act('prepareText', generated)).toMatchObject({ ok: true, needsInput: true, text: expected })
    document.querySelector('[contenteditable]')!.textContent = expected
    expect(act('read')).toMatchObject({ description: expected.replace(/\n+/g, '\n') })
    expect(act('prepareText', generated)).toMatchObject({ ok: true, needsInput: false, text: expected })
    expect(document.execCommand).not.toHaveBeenCalled()
  })
  it('distinguishes typed hashtags from confirmed official topic nodes', () => {
    const editor = document.querySelector('[contenteditable]')!
    editor.textContent = '正文\n#读书 #美国历史'
    expect(act('read')).toMatchObject({ topics: [] })
    editor.innerHTML = '正文\n<span contenteditable="false"><div data-mention="#">&nbsp;<span>#读书</span>&nbsp;</div></span>  #美国历史'
    expect(act('read')).toMatchObject({ description: '正文\n#读书 #美国历史', topics: ['#读书'] })
  })
  it('focuses an unconfirmed whole hashtag and selects only the exact official suggestion', () => {
    const editor = document.querySelector('[contenteditable]')!
    editor.textContent = '正文\n#读书分享 #读书'
    expect(act('prepareTopic', { tag: '#读书', occurrence: 1 })).toMatchObject({ ok: true, confirmed: false })
    expect(window.getSelection()!.anchorOffset).toBe(editor.textContent.length)
    document.body.insertAdjacentHTML('beforeend', '<div class="mention-suggest-mount-dom"><div class="tag-a tag-hash-a"><span class="tag-hash-view-name-a">读书分享</span></div><div class="tag-a tag-hash-a"><span class="tag-hash-view-name-a">读书</span></div></div>')
    const options = document.querySelectorAll('[class^="tag-hash-view-name-"]')
    const wrong = vi.fn(); options[0]!.parentElement!.addEventListener('click', wrong)
    const correct = vi.fn(); options[1]!.parentElement!.addEventListener('click', correct)
    expect(act('selectTopic', { tag: '#读书' })).toMatchObject({ ok: true, selected: true })
    expect(correct).toHaveBeenCalledOnce()
    expect(wrong).not.toHaveBeenCalled()
    options[1]!.parentElement!.after(options[1]!.parentElement!.cloneNode(true))
    expect(act('selectTopic', { tag: '#读书' })).toMatchObject({ ok: false })
    editor.textContent = '#不存在'
    act('prepareTopic', { tag: '#不存在', occurrence: 1 })
    expect(act('selectTopic', { tag: '#不存在' })).toMatchObject({ ok: true, selected: false })
    expect(act('selectTopic', { tag: '#读书' })).toMatchObject({ ok: false })
  })
  it('resumes partially confirmed topics without modifying or duplicating text', () => {
    const editor = document.querySelector('[contenteditable]')!
    editor.innerHTML = '正文\n<span contenteditable="false"><div data-mention="#">&nbsp;<span>#读书</span>&nbsp;</div></span>  #美国历史'
    const before = editor.innerHTML
    expect(act('prepareTopic', { tag: '#读书', occurrence: 1 })).toMatchObject({ ok: true, confirmed: true })
    expect(act('prepareTopic', { tag: '#美国历史', occurrence: 1 })).toMatchObject({ ok: true, confirmed: false })
    expect(editor.innerHTML).toBe(before)
    expect(act('prepareTopic', { tag: '#不存在', occurrence: 1 })).toMatchObject({ ok: false })
    expect(act('prepareTopic', { tag: '无井号', occurrence: 1 })).toMatchObject({ ok: false })
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog">提示</div>')
    expect(act('prepareTopic', { tag: '#美国历史', occurrence: 1 })).toMatchObject({ ok: false })
    expect(act('selectTopic', { tag: '#美国历史' })).toMatchObject({ ok: false })
  })
  it('does not select a topic after the cursor moves inside a longer hashtag', () => {
    const editor = document.querySelector('[contenteditable]')!
    editor.textContent = '#读书 #读书分享'
    document.body.insertAdjacentHTML('beforeend', '<div class="mention-suggest-mount-dom"><div class="tag-a tag-hash-a"><span class="tag-hash-view-name-a">读书</span></div></div>')
    const click = vi.fn()
    document.querySelector('.tag-hash-a')!.addEventListener('click', click)
    expect(act('prepareTopic', { tag: '#读书', occurrence: 1 })).toMatchObject({ ok: true, confirmed: false })
    const range = document.createRange()
    range.setStart(editor.firstChild!, '#读书 #读书'.length)
    range.collapse(true)
    const selection = window.getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
    expect(act('selectTopic', { tag: '#读书' })).toMatchObject({ ok: false })
    expect(click).not.toHaveBeenCalled()
    expect(editor.textContent).toBe('#读书 #读书分享')
  })
  it('selects only the description and sends paragraph boundaries without empty placeholder lines', () => {
    const editor = document.querySelector<HTMLElement>('[contenteditable]')!
    const multiline = { ...payload, description: '第一段\n\n第二段\n第三段', tags: '#读书 #阅读' }
    const expected = `${multiline.description}\n\n${multiline.tags}`.replace(/\n+/g, '\n')
    editor.setAttribute('tabindex', '0')
    expect(act('prepareText', multiline)).toMatchObject({ ok: true, needsInput: true, text: expected })
    const range = window.getSelection()!.getRangeAt(0)
    expect(range.commonAncestorContainer).toBe(editor)
    expect(document.activeElement).toBe(editor)
    expect(editor.textContent).toBe('')
    expect(document.execCommand).not.toHaveBeenCalled()
  })
  it('refuses a different existing description before changing either field', () => {
    document.querySelector('[contenteditable]')!.removeAttribute('data-placeholder')
    document.querySelector('[contenteditable]')!.textContent = '人工编辑的内容'
    expect(act('prepareText', payload)).toMatchObject({ ok: false })
    expect(document.querySelector('input')!.value).toBe('')
    expect(document.querySelector('[contenteditable]')!.textContent).toBe('人工编辑的内容')
  })
  it('accepts equivalent paragraph spacing but refuses text with missing or reordered paragraphs', () => {
    const editor = document.querySelector<HTMLElement>('[contenteditable]')!
    editor.textContent = '第一段\n第二段\u200b\n#读书'
    expect(act('prepareText', payload)).toMatchObject({ ok: true, needsInput: false })
    editor.textContent = '第一段第二段#读书'
    expect(act('prepareText', payload)).toMatchObject({ ok: false })
    editor.textContent = '第二段\n第一段\n#读书'
    expect(act('prepareText', payload)).toMatchObject({ ok: false })
  })
  it('refuses missing or duplicate controls without changing existing text', () => {
    document.body.append(document.querySelector('input')!.cloneNode())
    expect(act('prepareText', payload).ok).toBe(false)
    expect(document.querySelector('[contenteditable]')!.textContent).toBe('')
    document.querySelectorAll('input').forEach(input => input.remove())
    expect(act('prepareText', payload).ok).toBe(false)
  })
  it('pauses for offline state, a modal and unprocessed video', () => {
    vi.mocked(vi.spyOn(navigator, 'onLine', 'get')).mockReturnValue(false)
    expect(act('prepareText', payload).ok).toBe(false)
    vi.mocked(vi.spyOn(navigator, 'onLine', 'get')).mockReturnValue(true)
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog">需要人工确认</div>')
    expect(act('prepareText', payload).ok).toBe(false)
    document.querySelector('[role=dialog]')!.remove()
    document.querySelector('video')!.remove()
    expect(act('prepareText', payload).ok).toBe(false)
  })
  it('cannot select a video over a retained draft or on the editor route', () => {
    expect(act('videoInput').ok).toBe(false)
    pageLocation.pathname = '/creator-micro/content/upload'
    document.body.innerHTML = '<input type="file" accept="video/*"><span>你还有上次未发布的视频，是否继续编辑？</span>'
    expect(act('videoInput')).toMatchObject({ ok: false })
    document.querySelector('span')!.remove()
    expect(act('videoInput')).toBeInstanceOf(HTMLInputElement)
    pageLocation.origin = 'https://example.com'
    expect(act('videoInput').ok).toBe(false)
  })
  it('requires the matching cover ratio and a unique visible upload input', () => {
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog"><span>横封面预览（4:3）</span><div class="semi-upload">点击上传文件<input type="file" class="semi-upload-hidden-input"></div><button>完成</button></div>')
    expect(act('coverInput', { ratio: 'portrait' }).ok).toBe(false)
    expect(act('coverInput', { ratio: 'landscape' })).toBeInstanceOf(HTMLInputElement)
    document.querySelector('.semi-upload')!.append(document.querySelector('input[type=file]')!.cloneNode())
    expect(act('coverInput', { ratio: 'landscape' }).ok).toBe(false)
    expect(act('coverReady', { ratio: 'landscape' })).toMatchObject({ ok: true, ready: false })
  })
  it('preserves already selected covers', () => {
    document.querySelector('.coverControl-a span')!.remove()
    const click = vi.fn(); document.querySelector('.coverControl-a')!.addEventListener('click', click)
    expect(act('openCover', { ratio: 'landscape' }).ok).toBe(false)
    expect(click).not.toHaveBeenCalled()
    expect(act('read')).toMatchObject({ covers: [{ ratio: 'landscape', selected: true }, { ratio: 'portrait', selected: false }] })
  })
  it('selects the video preview tab with its nested help icon while the video is processing', () => {
    document.querySelector('video')!.remove()
    document.body.insertAdjacentHTML('beforeend', '<div class="tabItem-a">预览视频<div class="tooltip-icon-a"><svg></svg></div></div><div class="tabItem-b">预览封面/标题</div>')
    const click = vi.fn(); document.querySelector('.tabItem-a')!.addEventListener('click', click)
    expect(act('previewVideo')).toMatchObject({ ok: true })
    expect(click).toHaveBeenCalledOnce()
  })
  it('waits for the preview panel to mount after the left editor controls', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    expect(inspect()).toMatchObject({ editorReady: false })
    document.body.insertAdjacentHTML('beforeend', '<div class="tabItem-a">预览视频<div><svg></svg></div></div>')
    expect(inspect()).toMatchObject({ editorReady: true })
  })
  it('ignores hidden platform dialogs and reads a restored editor without its empty placeholder', () => {
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog" style="visibility:hidden">平台隐藏的充值窗口</div>')
    expect(act('prepareText', payload)).toMatchObject({ ok: true, needsInput: true })
    document.querySelector('[contenteditable]')!.textContent = '第一段\n第二段\n\n#读书'
    expect(act('read')).toMatchObject({ coverDialog: false, description: '第一段\n第二段\n#读书' })
  })
  it('does not infer authentication from a missing login form or processing from playable video', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    expect(inspect()).toMatchObject({ authenticated: false, processed: false })
    document.body.insertAdjacentHTML('beforeend', '<div id="header-avatar"><div class="avatar-a" style="background-image:url(https://example.test/avatar.png)"></div></div><span id="douyin-creator-master-side-upload">作品发布</span>')
    expect(inspect()).toMatchObject({ authenticated: true, account: { id: null } })
    const avatar = document.querySelector('.avatar-a') as HTMLElement
    const background = avatar.style.backgroundImage
    avatar.style.backgroundImage = 'none'
    expect(inspect()).toMatchObject({ account: { key: '0' } })
    avatar.style.backgroundImage = background
    document.body.insertAdjacentHTML('beforeend', '<span>上传成功</span><div role="progressbar"></div>')
    expect(inspect()).toMatchObject({ processed: false, uploading: true })
    document.querySelector('[role=progressbar]')!.remove()
    expect(inspect()).toMatchObject({ processed: true })
    document.body.insertAdjacentHTML('beforeend', '<input placeholder="请输入手机号">')
    expect(inspect()).toMatchObject({ authenticated: false, loginVisible: true, account: null })
  })
  it('reads the captured collection control and selects only an exact unique option', () => {
    document.body.insertAdjacentHTML('beforeend', '<div class="semi-select select-collection-a"><span class="semi-select-selection-text">请选择合集</span></div><div role="listbox"><div role="option"><span class="option-title-a">读书</span></div><div role="option"><span class="option-title-b">历史</span></div></div>')
    expect(act('collections')).toMatchObject({ available: true, loaded: true, selected: null, options: [{ id: null, name: '读书' }, { id: null, name: '历史' }] })
    const click = vi.fn(); document.querySelector('[role=option]')!.addEventListener('click', click)
    expect(act('selectCollection', { name: '读书' })).toMatchObject({ ok: true })
    expect(click).toHaveBeenCalledOnce()
    document.querySelector('[role=listbox]')!.append(document.querySelector('[role=option]')!.cloneNode(true))
    expect(act('selectCollection', { name: '读书' })).toMatchObject({ ok: false })
    expect(act('selectCollection', { name: '失效合集' })).toMatchObject({ ok: false })
    expect(click).toHaveBeenCalledOnce()
  })
  it('reads only the collection title when the selected value also shows its work count', () => {
    document.body.insertAdjacentHTML('beforeend', '<div class="semi-select select-collection-a"><span class="semi-select-selection-text"><div class="selected-item-uCP2L_"><div class="selected-item-title-ebAmMX">甲子读书 | 读懂一本书</div><div class="selected-item-extra-text-M2lci5">共24个作品</div></div></span></div>')
    expect(act('collections')).toMatchObject({ available: true, loaded: false, options: [], selected: '甲子读书 | 读懂一本书' })
    document.querySelector('.selected-item-extra-text-M2lci5')!.textContent = '共25个作品'
    expect(act('collections')).toMatchObject({ selected: '甲子读书 | 读懂一本书' })
  })
  it('keeps the same account key when only avatar query parameters or fallback images change', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    document.body.insertAdjacentHTML('beforeend', '<div id="header-avatar"><div class="avatar-a"></div></div><span id="douyin-creator-master-side-upload">作品发布</span>')
    const avatar = document.querySelector('.avatar-a') as HTMLElement
    avatar.style.backgroundImage = 'url("https://example.test/avatar.png")'
    const original = inspect().account.key
    avatar.style.backgroundImage = 'url("https://example.test/avatar.png?size=80"), url("https://example.test/fallback.png")'
    expect(inspect().account.key).toBe(original)
    avatar.style.backgroundImage = 'url("https://example.test/another.png?size=80")'
    expect(inspect().account.key).not.toBe(original)
  })
  it('keeps one account identity when Douyin serves the same avatar from another CDN or at another size', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    document.body.insertAdjacentHTML('beforeend', '<div id="header-avatar"><div class="avatar-a"></div></div><span id="douyin-creator-master-side-upload">作品发布</span>')
    const avatar = document.querySelector('.avatar-a') as HTMLElement
    avatar.style.backgroundImage = 'url("https://p11.douyinpic.com/aweme/100x100/aweme-avatar/tos-cn-i-account-a.jpeg?from=2956013662")'
    const original = inspect().account.key
    avatar.style.backgroundImage = 'url("https://p3.douyinpic.com/aweme/200x200/aweme-avatar/tos-cn-i-account-a.jpeg?from=another-page")'
    expect(inspect().account.key).toBe(original)
    avatar.style.backgroundImage = 'url("https://p3.douyinpic.com/aweme/200x200/aweme-avatar/tos-cn-i-account-b.jpeg")'
    expect(inspect().account.key).not.toBe(original)
  })
  it('cannot claim no collection while another selection is present or accept an unloaded list', () => {
    document.body.insertAdjacentHTML('beforeend', '<div class="semi-select select-collection-a"><span class="semi-select-selection-text">手工合集</span></div>')
    expect(act('selectCollection', { name: null })).toMatchObject({ ok: false })
    expect(act('selectCollection', { name: '读书' })).toMatchObject({ ok: false })
    expect(act('collections')).toMatchObject({ selected: '手工合集', loaded: false })
    expect(act('read')).toMatchObject({ title: '', description: '' })
  })
  it('detects background-image cover changes and retains a video identity for recovery', () => {
    document.querySelector('.coverControl-a')!.insertAdjacentHTML('afterbegin', '<div class="background-a" style="background-image:url(https://example.test/cover.png?identity=1)"></div>')
    document.querySelector('video')!.src = 'blob:current-video'
    expect(act('read')).toMatchObject({ videoKey: 'blob:current-video', covers: [{ preview: 'url("https://example.test/cover.png?identity=1")' }, { preview: '' }] })
  })
  it('restores video preview before checking the confirmed video at the collection step', () => {
    const video = document.querySelector('video')!
    video.src = 'blob:current-video'
    const confirmed = act('read')
    video.remove()
    document.body.insertAdjacentHTML('beforeend', '<div class="tabItem-a">预览视频<div><svg></svg></div></div><div class="tabItem-b active-a">预览封面/标题</div>')
    document.querySelector('.tabItem-a')!.addEventListener('click', () => document.body.append(video))
    const publish = vi.fn(); document.getElementById('publish')!.addEventListener('click', publish)

    expect(act('read')).toMatchObject({ videoPreview: false, videoKey: '' })
    expect(act('read', { video: true })).toMatchObject({ ok: true, videoPreview: true, videoKey: confirmed.videoKey })
    video.src = 'blob:another-video'
    expect(act('read', { video: true }).videoKey).not.toBe(confirmed.videoKey)
    expect(publish).not.toHaveBeenCalled()
  })
  it('does not use a cover-dialog video as proof of the publishing video or switch tabs through a dialog', () => {
    document.querySelector('video')!.src = 'blob:current-video'
    document.body.insertAdjacentHTML('beforeend', '<div class="tabItem-a">预览视频</div><div role="dialog"><video src="blob:cover-preview"></video></div>')
    const click = vi.fn(); document.querySelector('.tabItem-a')!.addEventListener('click', click)

    expect(act('read')).toMatchObject({ videoKey: 'blob:current-video', coverDialog: true })
    expect(act('read', { video: true })).toMatchObject({ ok: false })
    expect(click).not.toHaveBeenCalled()
  })
  it('reads a player mounted after the preview tab becomes active without clicking the tab again', () => {
    const video = document.querySelector('video')!
    video.src = 'blob:current-video'
    video.remove()
    document.body.insertAdjacentHTML('beforeend', '<div class="tabItem-a">预览视频</div>')
    const tab = document.querySelector('.tabItem-a')!
    const click = vi.fn(() => tab.classList.add('active-a'))
    tab.addEventListener('click', click)

    expect(act('read', { video: true })).toMatchObject({ ok: true, videoPreview: false, videoKey: '' })
    document.body.append(video)
    expect(act('read', { video: true })).toMatchObject({ ok: true, videoPreview: true, videoKey: 'blob:current-video' })
    expect(click).toHaveBeenCalledOnce()
  })

  it('normalizes hyphenated Douyin CDN hosts and falls back to img avatars', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    document.body.insertAdjacentHTML('beforeend', '<div id="header-avatar"><div class="avatar-a"></div></div><span id="douyin-creator-master-side-upload">作品发布</span>')
    const avatar = document.querySelector('.avatar-a') as HTMLElement
    avatar.style.backgroundImage = 'url("https://p11.douyinpic.com/aweme/100x100/aweme-avatar/tos-cn-i-account-a.jpeg?from=1")'
    const baseline = inspect().account.key
    avatar.style.backgroundImage = 'url("https://p3-pc.douyinpic.com/aweme/200x200/aweme-avatar/tos-cn-i-account-a.jpeg?from=2")'
    expect(inspect().account.key).toBe(baseline)
    avatar.style.backgroundImage = 'url("https://p6-sign.douyinpic.com/img/aweme-avatar/tos-cn-i-account-a.jpeg?x-expires=9")'
    expect(inspect().account.key).toBe(baseline)
    avatar.style.backgroundImage = 'none'
    document.querySelector('#header-avatar')!.insertAdjacentHTML('beforeend', '<img src="https://p3-pc.douyinpic.com/aweme/100x100/aweme-avatar/tos-cn-i-account-a.jpeg?x=1">')
    expect(inspect().account.key).toBe(baseline)
  })

  it('ignores percentages in editable text or announcements while detecting real upload progress', () => {
    const inspect = () => runInNewContext(readFileSync('src-tauri/src/douyin_page.js', 'utf8'), { document, location: pageLocation, navigator, getComputedStyle })
    document.querySelector('[contenteditable]')!.innerHTML = '<span>100%</span>'
    document.body.insertAdjacentHTML('beforeend', '<div class="notice">100%</div><span>上传成功</span>')
    expect(inspect()).toMatchObject({ uploading: false, processed: true })
    document.body.insertAdjacentHTML('beforeend', '<div class="upload-progress-wrap"><span>45%</span></div>')
    expect(inspect()).toMatchObject({ uploading: true })
    document.querySelector('.upload-progress-wrap')!.remove()
    document.body.insertAdjacentHTML('beforeend', '<div class="status-line">视频上传 <span>80%</span></div>')
    expect(inspect()).toMatchObject({ uploading: true })
    document.querySelector('.status-line')!.remove()
    document.body.insertAdjacentHTML('beforeend', '<div class="done-line">上传成功 <span>100%</span></div>')
    expect(inspect()).toMatchObject({ uploading: false })
    document.querySelector('.done-line')!.remove()
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog"><div role="progressbar"></div></div>')
    expect(inspect()).toMatchObject({ uploading: false, blocked: true })
  })

  it.each([
    ['landscape', '横封面预览（4:3）', 'videoHor', 90, 68],
    ['portrait', '竖封面预览（3:4）', 'video', 62, 84],
  ])('reads the painted %s cover from the official phone preview canvas', (ratio, label, id, width, height) => {
    document.body.insertAdjacentHTML('beforeend', `<div role="dialog"><div class="previewphone-a">
      <div class="canvas-container"><canvas id="${id}" width="${width}" height="${height}"></canvas><canvas class="upper-canvas"></canvas></div>
      <span>${label}</span></div><button>完成</button></div>`)
    const canvas = document.querySelector<HTMLCanvasElement>(`canvas#${id}`)!
    const finish = document.querySelector<HTMLButtonElement>('[role="dialog"] button')!
    const pixels = new Uint8ClampedArray(width * height * 4)
    const getImageData = vi.fn(() => ({ data: pixels }))
    vi.spyOn(canvas, 'getContext').mockReturnValue({ getImageData } as unknown as CanvasRenderingContext2D)

    const empty = act('coverReady', { ratio })
    expect(empty).toMatchObject({ ok: true, ready: false })
    pixels.set([25, 50, 75, 255])
    finish.disabled = true
    const disabled = act('coverReady', { ratio })
    expect(disabled).toMatchObject({ ok: true, ready: false })
    finish.disabled = false
    const before = act('coverReady', { ratio })
    expect(before).toMatchObject({ ok: true, ready: true })
    expect(before.previewKey).not.toBe(empty.previewKey)
    expect(before.previewKey).toBe(disabled.previewKey)
    expect(act('coverReady', { ratio }).previewKey).toBe(before.previewKey)

    pixels.set([75, 50, 25, 255])
    const after = act('coverReady', { ratio })
    expect(after.ready).toBe(true)
    expect(after.previewKey).not.toBe(before.previewKey)
    expect(getImageData).toHaveBeenCalledWith(0, 0, width, height)
    getImageData.mockImplementationOnce(() => { throw new DOMException('Canvas is tainted', 'SecurityError') })
    expect(act('coverReady', { ratio })).toMatchObject({ ok: true, ready: false })
  })

  it('reports scroll metadata and dispatches scroll events for virtualized collections', () => {
    document.body.insertAdjacentHTML('beforeend', '<div class="semi-select select-collection-a"><span class="semi-select-selection-text">请选择合集</span></div><div role="listbox"><div class="semi-select-option-list"><div role="option" id="opt-1"><span class="option-title-a">读书</span></div><div role="option" aria-posinset="2"><span class="option-title-b">历史</span></div></div></div>')
    const listbox = document.querySelector('[role="listbox"]') as HTMLElement
    Object.defineProperty(listbox, 'clientHeight', { value: 48 })
    Object.defineProperty(listbox, 'scrollHeight', { value: 120 })
    const onScroll = vi.fn()
    listbox.addEventListener('scroll', onScroll)
    expect(act('collections')).toMatchObject({
      ok: true,
      available: true,
      loaded: true,
      optionKeys: ['id:opt-1', 'pos:2'],
      scrollTop: 0,
      maxScroll: 72,
    })
    expect(act('scrollCollections', { step: true })).toMatchObject({ ok: true, scrollTop: 24, maxScroll: 72 })
    expect(onScroll).toHaveBeenCalledOnce()
    expect(act('scrollCollections', { top: 200 })).toMatchObject({ ok: true, scrollTop: 72, maxScroll: 72 })
    expect(onScroll).toHaveBeenCalledTimes(2)
  })

  it('dispatches non-mutating selection events when preparing a Slate topic', () => {
    const editor = document.querySelector('[contenteditable]')!
    editor.textContent = '正文\n#读书'
    const events: string[] = []
    document.addEventListener('selectionchange', () => events.push('selectionchange'))
    editor.addEventListener('mouseup', () => events.push('mouseup'))
    editor.addEventListener('keyup', event => events.push(`keyup:${(event as KeyboardEvent).key}`))
    expect(act('prepareTopic', { tag: '#读书', occurrence: 1 })).toMatchObject({ ok: true, confirmed: false })
    expect(editor.textContent).toBe('正文\n#读书')
    expect(window.getSelection()!.anchorOffset).toBe(editor.textContent.length)
    expect(events).toEqual(['selectionchange', 'mouseup', 'keyup:Shift'])
  })
})
