(async (action, data) => {
  const one = (root, selector) => {
    const matches = root.querySelectorAll(selector)
    return matches.length === 1 ? matches[0] : null
  }
  const visible = el => el?.getClientRects().length && getComputedStyle(el).visibility !== 'hidden'
  const requireState = (ok, message) => { if (!ok) throw new Error(message) }
  const account = () => {
    if (location.origin !== 'https://cp.kuaishou.com' || location.pathname !== '/article/publish/video') return null
    const badge = one(document, '.user-info-dpd')
    const name = badge?.innerText.trim()
    const id = one(document, '.user-kwai-id')?.textContent.trim()
    if (!visible(badge) || !name || !id || name !== one(document, '.user-name')?.textContent.trim()) return null
    return { id, name }
  }
  if (action === 'account') return account()
  const check = () => {
    const current = account()
    requireState(current && current.id === data.account.id && current.name === data.account.name, '快手账号或页面已变化，请重新核对。')
  }
  check()
  const panel = one(document, '[role=tabpanel].ant-tabs-tabpane-active')
  requireState(panel, '请进入快手的上传视频页。')
  const editor = () => one(panel, '#work-description-edit[contenteditable=true]')
  if (action === 'video') {
    requireState(!panel.innerText.includes('上次未发布的视频'), '快手有上次未发布的视频，请先在官方页处理草稿。')
    const input = one(panel, 'input[type=file][accept^="video/"]')
    requireState(input && !input.disabled && !input.files.length && !editor() && !panel.querySelector('video') && panel.innerText.includes('拖拽视频到此或点击上传'), '页面已有视频或上传控件未就绪，请检查当前作品。')
    return input
  }
  const video = () => one(panel, 'video')
  const verify = () => {
    check()
    requireState(panel.isConnected && video()?.currentSrc === data.video && editor(), '快手预览已变化，请在官方页核对当前作品。')
  }
  const waitFor = async (read, error, timeout = 5000) => {
    const end = Date.now() + timeout
    do {
      if (data.video) verify()
      else check()
      const value = read()
      if (value) return value
      await new Promise(resolve => setTimeout(resolve, 150))
    } while (Date.now() < end)
    throw new Error(error)
  }
  if (action === 'preview') {
    requireState(!/上传失败|转码失败/.test(panel.innerText), '快手提示上传或转码失败，请在官方页处理。')
    return editor() && video()?.readyState >= 1 && !/上传中|转码中/.test(panel.innerText) ? video().currentSrc : ''
  }
  verify()
  const radio = label => {
    const items = [...panel.querySelectorAll('input[type=radio]')].filter(el => el.closest('label')?.innerText.trim() === label)
    requireState(items.length === 1 && !items[0].disabled, '请在快手页面手动核对「' + label + '」。')
    return items[0]
  }
  const select = async label => {
    if (!radio(label).checked) radio(label).click()
    await waitFor(() => radio(label).checked, '快手设置未生效，请手动核对。')
  }
  const picker = () => one(panel, '.ant-picker-input input[placeholder="选择日期时间"]')
  const clean = s => s.replace(/\u00a0/g, ' ').replace(/\r\n/g, '\n').trim()
  const collectionControl = () => {
    const byPlaceholder = [...panel.querySelectorAll('.ant-select')].find(el => (el.querySelector('.ant-select-selection-placeholder')?.textContent || '').includes('合集') || (el.querySelector('input')?.getAttribute('placeholder') || '').includes('合集'))
    if (byPlaceholder) return byPlaceholder
    const item = [...panel.querySelectorAll('.ant-form-item, .ant-col')].find(el => el.innerText.includes('加入合集'))
    return item?.querySelector('.ant-select') || null
  }
  const collectionTitle = option => {
    const title = clean(option.getAttribute('title') || '')
    if (title) return title
    const content = option.querySelector('.ant-select-item-option-content')?.textContent || option.textContent || ''
    return clean(content).replace(/\s*包含\s*\d+\s*个作品\s*$/, '').trim()
  }
  const selectedCollection = control => {
    const item = control?.querySelector('.ant-select-selection-item')
    return item ? collectionTitle(item) : ''
  }
  const collectionDropdown = control => [...control.querySelectorAll('.ant-select-dropdown')].find(visible) || [...document.querySelectorAll('.ant-select-dropdown')].find(visible)
  const findCollectionOption = async (dropdown, name) => {
    const loadEnd = Date.now() + 5000
    const searchEnd = Date.now() + 15000
    let position = 0
    let reset = false
    while (true) {
      verify()
      if (!visible(dropdown) || Date.now() >= searchEnd) return null
      const options = [...dropdown.querySelectorAll('.ant-select-item-option')]
      const match = options.find(el => collectionTitle(el) === name)
      if (match) return match
      const holder = dropdown.querySelector('.rc-virtual-list-holder')
      if (holder?.scrollTop && position === 0 && !reset) {
        reset = true
        holder.scrollTop = 0
        holder.dispatchEvent(new Event('scroll', { bubbles: true }))
        await new Promise(resolve => setTimeout(resolve, 180))
        continue
      }
      if (!options.length) {
        if (Date.now() >= loadEnd) return null
        await new Promise(resolve => setTimeout(resolve, 150))
        continue
      }
      const max = holder ? Math.max(0, holder.scrollHeight - holder.clientHeight) : 0
      if (position >= max) return null
      position = Math.min(max, position + Math.max(24, holder.clientHeight - 24))
      holder.scrollTop = position
      holder.dispatchEvent(new Event('scroll', { bubbles: true }))
      await new Promise(resolve => setTimeout(resolve, 180))
    }
  }
  if (action === 'fill') {
    const description = editor()
    const value = clean(data.text)
    requireState(!clean(description.innerText) || clean(description.innerText) === value, '已有其他作品描述，请在快手页面核对。')
    if (!clean(description.innerText)) {
      description.focus()
      document.execCommand('insertText', false, value)
      description.blur()
    }
    requireState(clean(description.innerText) === value, '快手作品描述未完整写入，请检查字数及话题。')
    await select(data.visibility)
    await select(data.time ? '定时发布' : '立即发布')
    if (data.time) {
      const field = await waitFor(picker, '请在快手页面设置定时时间。')
      if (field.value !== data.time) {
        field.focus()
        field.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
        field.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
        const popup = await waitFor(() => [...document.querySelectorAll('.ant-picker-dropdown')].find(visible), '请手动设置快手定时时间。')
        const day = data.time.slice(0, 10)
        const dateCell = () => one(popup, '.ant-picker-cell[title="' + day + '"] .ant-picker-cell-inner')
        if (!dateCell()) one(popup, '.ant-picker-header-next-btn')?.click()
        const cell = await waitFor(dateCell, '快手日历中未找到该日期，请手动核对。')
        requireState(!cell.closest('.ant-picker-cell-disabled'), '该日期不可选，请在快手页面修改。')
        cell.click()
        for (const [index, part] of data.time.slice(11).split(':').entries()) {
          await new Promise(resolve => setTimeout(resolve, 150))
          verify()
          const column = popup.querySelectorAll('.ant-picker-time-panel-column')[index]
          const option = [...column.querySelectorAll('.ant-picker-time-panel-cell-inner')].find(el => el.textContent === part)
          requireState(option && !option.closest('.ant-picker-time-panel-cell-disabled'), '快手限制了所选时间，请手动核对。')
          option.click()
        }
        await waitFor(() => one(popup, '.ant-picker-cell-selected')?.title === day && [...popup.querySelectorAll('.ant-picker-time-panel-cell-selected')].map(el => el.innerText.trim()).join(':') === data.time.slice(11), '日期或时分与任务不符，请手动核对。')
        const ok = one(popup, '.ant-picker-ok button')
        requireState(ok && !ok.disabled && ok.innerText.trim() === '确定', '请在快手日历中确认时间。')
        ok.click()
        await waitFor(() => !visible(popup) && picker()?.value === data.time, '快手未确认定时时间，请检查。')
      }
    }
    if (data.collection) {
      const control = collectionControl()
      requireState(control, '请在快手页面手动选择合集。')
      if (selectedCollection(control) !== data.collection) {
        const selector = control.querySelector('.ant-select-selector') || control
        selector.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
        selector.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
        const dropdown = await waitFor(() => collectionDropdown(control), '请在快手页面手动选择合集。')
        const option = await findCollectionOption(dropdown, data.collection)
        requireState(option, '快手当前账号未找到该合集，请核对完整名称或手动选择。')
        requireState(!option.classList.contains('ant-select-item-option-disabled'), '快手该合集已不可选，请手动核对。')
        option.click()
        await waitFor(() => selectedCollection(control) === data.collection, '快手合集未选中，请手动核对。')
      }
    }
  }
  if (action === 'fill' || action === 'review') {
    requireState(clean(editor().innerText) === clean(data.text) && radio(data.visibility).checked && radio(data.time ? '定时发布' : '立即发布').checked && (!data.time || picker()?.value === data.time) && (!data.collection || selectedCollection(collectionControl()) === data.collection), '作品描述、可见范围、定时或合集与任务不符，请手动核对。')
    return true
  }
  const dialog = () => [...document.querySelectorAll('[role=dialog]')].find(el => visible(el) && el.innerText.includes('封面截取') && el.innerText.includes('上传封面'))
  if (action === 'cover') {
    const trigger = one(panel, '[class*="_cover-full-editor_"]')
    requireState(trigger && !dialog(), '请在快手页面手动设置封面。')
    trigger.click()
    const modal = await waitFor(dialog, '快手封面编辑器未打开。')
    const tab = [...modal.querySelectorAll('[class*="_header-title-item_"]')].find(el => el.innerText === '上传封面')
    requireState(tab, '请手动选择上传封面。')
    tab.click()
    requireState(!modal.innerText.includes('清空上传'), '已有自定义封面，请在快手页面核对。')
    return await waitFor(() => one(modal, 'input[type=file][accept^="image/"]'), '请在快手页面手动选择封面文件。')
  }
  if (action === 'confirmCover') {
    const modal = await waitFor(() => dialog()?.innerText.includes('清空上传') && dialog(), '快手封面尚未加载，请手动检查。', 12000)
    // 快手先显示“清空上传”，再异步把图片绘到裁剪画布。空画布确认后会生成黑图。
    await waitFor(() => {
      const canvas = one(modal, 'canvas[class*="_cutter-raw_"]')
      if (!canvas?.width || !canvas.height) return false
      const context = canvas.getContext('2d')
      return context?.getImageData(canvas.width / 2, canvas.height / 2, 1, 1).data[3] > 0
    }, '快手尚未绘制封面，请在裁剪窗口核对图片后确认。', 12000)
    const preview = () => one(panel, '[class*="_default-cover_"] img')
    const previous = preview()?.currentSrc
    const ok = [...modal.querySelectorAll('button')].find(el => el.innerText.trim() === '确认' && !el.disabled)
    requireState(ok, '请在封面编辑器确认裁剪。')
    ok.click()
    await waitFor(() => {
      const image = preview()
      return !dialog() && image?.complete && image.naturalWidth && image.currentSrc !== previous
    }, '请在官方页确认封面预览。', 12000)
    return true
  }
  throw new Error('未知快手操作。')
})
