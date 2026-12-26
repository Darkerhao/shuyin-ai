(async (action, data) => {
  const one = (root, selector) => {
    const matches = root.querySelectorAll(selector)
    return matches.length === 1 ? matches[0] : null
  }
  const visible = el => el?.getClientRects().length && getComputedStyle(el).visibility !== 'hidden'
  const requireState = (ok, message) => { if (!ok) throw new Error(message) }
  const readUser = () => {
    if (location.origin !== 'https://cp.kuaishou.com') return null
    const badge = one(document, '.user-info-dpd')
    const name = badge?.innerText.trim()
    if (!visible(badge) || !name) return null
    const id = one(document, '.user-kwai-id')?.textContent.trim()
    if (id && name === one(document, '.user-name')?.textContent.trim()) return { id, name }
    return location.pathname === '/article/publish/video' ? null : { needsUploadPage: true }
  }
  const account = () => {
    if (location.pathname !== '/article/publish/video') return null
    const user = readUser()
    return user?.id && user?.name ? user : null
  }
  if (action === 'account') return readUser()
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
  const checkbox = label => {
    const items = [...panel.querySelectorAll('input[type=checkbox]')].filter(el => clean(el.closest('label')?.innerText || '') === label)
    return items.length === 1 ? items[0] : null
  }
  const interactionChecks = [
    ['允许别人跟我拍同框', data.allowDuet],
    ['允许下载此作品', data.allowDownload],
    ['作品展示在同城页', data.showNearby],
  ]
  const picker = () => one(panel, '.ant-picker-input input[placeholder="选择日期时间"]')
  const clean = s => s.replace(/\u200b/g, '').replace(/\u00a0/g, ' ').replace(/\r\n?/g, '\n').trim()
  const normalizeDescription = s => clean(s).split('\n').map(line => {
    const trimmed = line.trimEnd()
    return /^(?:\s*#[\p{L}\p{N}_]+\s*)+$/u.test(trimmed) ? trimmed.trim().split(/\s+/).join(' ') : trimmed
  }).filter(line => line.length > 0).join('\n')
  const collectionControl = () => {
    const byPlaceholder = [...panel.querySelectorAll('.ant-select')].find(el => (el.querySelector('.ant-select-selection-placeholder')?.textContent || '').includes('合集') || (el.querySelector('input')?.getAttribute('placeholder') || '').includes('合集'))
    if (byPlaceholder) return byPlaceholder
    const labels = [...panel.querySelectorAll('*')].filter(el => !el.querySelector('.ant-select') && clean(el.textContent || '') === '加入合集').reverse()
    for (const label of labels) {
      let node = label.parentElement
      while (node && node !== panel) {
        const selects = node.querySelectorAll('.ant-select')
        if (selects.length === 1) return selects[0]
        if (selects.length > 1) break
        node = node.parentElement
      }
    }
    const containers = [...panel.querySelectorAll('.ant-form-item, .ant-row, .ant-col')].reverse()
    const item = containers.find(el => el.innerText.includes('加入合集') && el.querySelectorAll('.ant-select').length === 1)
    return item?.querySelector('.ant-select') || null
  }
  const collectionTitle = option => {
    const title = clean(option.getAttribute('title') || '')
    const content = clean(option.querySelector('.ant-select-item-option-content')?.textContent || option.textContent || '')
    return (title || content).replace(/\s*包含\s*\d+\s*个作品\s*$/, '').trim()
  }
  const selectedCollection = control => {
    const item = control?.querySelector('.ant-select-selection-item')
    return item ? collectionTitle(item) : ''
  }
  const collectionDropdown = control => [...control.querySelectorAll('.ant-select-dropdown')].find(visible) || [...document.querySelectorAll('.ant-select-dropdown')].find(visible)
  const formatLocalSchedule = raw => {
    if (!raw) return null
    if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/.test(raw)) return raw
    const date = new Date(raw)
    requireState(Number.isFinite(date.getTime()), '定时时间格式无效，请手动核对。')
    const pad = value => String(value).padStart(2, '0')
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`
  }
  const targetTime = data.skipSchedule ? null : formatLocalSchedule(data.time)
  const useScheduled = Boolean(data.skipSchedule || targetTime)
  const optionKey = (el, localIndex, options, holder, dropdown) => {
    if (el.id) return `id:${el.id}`
    const pos = el.getAttribute('aria-posinset')
    if (pos) return `pos:${pos}`
    const rowHeight = el.offsetHeight > 0 ? el.offsetHeight : (holder && options.length ? holder.clientHeight / options.length : 24)
    const inner = dropdown.querySelector('.rc-virtual-list-holder-inner')
    const transform = inner ? (inner.style.transform || getComputedStyle(inner).transform || '') : ''
    const translateMatch = transform.match(/translateY\(([-\d.]+)px\)/i)
    const matrixMatch = !translateMatch ? transform.match(/matrix\([^,]+,[^,]+,[^,]+,[^,]+,[^,]+,\s*([-\d.]+)\)/i) : null
    const offset = translateMatch ? Number(translateMatch[1]) : matrixMatch ? Number(matrixMatch[1]) : (holder ? holder.scrollTop : 0)
    const firstRow = Math.round(offset / rowHeight)
    return `row:${firstRow + localIndex}`
  }
  const findCollectionOption = async (dropdown, name) => {
    const loadEnd = Date.now() + 5000
    const searchEnd = Date.now() + 15000
    const holder = dropdown.querySelector('.rc-virtual-list-holder')
    if (holder?.scrollTop) {
      holder.scrollTop = 0
      holder.dispatchEvent(new Event('scroll', { bubbles: true }))
      await new Promise(resolve => setTimeout(resolve, 180))
    }
    let position = 0
    const matchedKeys = new Set()
    let matchedScrollTop = null
    let matchedElement = null
    while (true) {
      verify()
      if (!visible(dropdown) || Date.now() >= searchEnd) return null
      const options = [...dropdown.querySelectorAll('.ant-select-item-option')]
      if (!options.length) {
        if (Date.now() >= loadEnd) return null
        await new Promise(resolve => setTimeout(resolve, 150))
        continue
      }
      for (const [index, el] of options.entries()) {
        if (collectionTitle(el) === name) {
          const key = optionKey(el, index, options, holder, dropdown)
          if (!matchedKeys.has(key)) {
            matchedKeys.add(key)
            if (matchedKeys.size > 1) throw new Error('快手存在多个同名合集，请手动选择。')
            matchedScrollTop = holder ? holder.scrollTop : 0
            matchedElement = el
          }
        }
      }
      const max = holder ? Math.max(0, holder.scrollHeight - holder.clientHeight) : 0
      if (position >= max) break
      position = Math.min(max, position + Math.max(24, holder.clientHeight - 24))
      holder.scrollTop = position
      holder.dispatchEvent(new Event('scroll', { bubbles: true }))
      await new Promise(resolve => setTimeout(resolve, 180))
    }
    if (!matchedKeys.size) return null
    if (holder && holder.scrollTop !== matchedScrollTop) {
      holder.scrollTop = matchedScrollTop
      holder.dispatchEvent(new Event('scroll', { bubbles: true }))
      await new Promise(resolve => setTimeout(resolve, 180))
      const refreshed = [...dropdown.querySelectorAll('.ant-select-item-option')].find(el => collectionTitle(el) === name)
      requireState(refreshed, '快手合集列表已变化，请手动核对。')
      return refreshed
    }
    return matchedElement
  }
  const closePicker = async (popup, field) => {
    if (visible(popup)) {
      const target = field || popup
      if (typeof KeyboardEvent === 'function') {
        target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true }))
      }
      field?.blur?.()
      await new Promise(resolve => setTimeout(resolve, 100))
    }
  }
  let skippedScheduleReason = ''
  const skippedInteractions = []
  if (action === 'fill') {
    const description = editor()
    const value = clean(data.text)
    const expectedDescription = normalizeDescription(value)
    requireState(!normalizeDescription(description.innerText) || normalizeDescription(description.innerText) === expectedDescription, '已有其他作品描述，请在快手页面核对。')
    if (!normalizeDescription(description.innerText)) {
      description.focus()
      const inserted = typeof document.execCommand === 'function' ? document.execCommand('insertText', false, value) : false
      if (!inserted || !clean(description.innerText)) {
        description.textContent = value
        description.dispatchEvent(new Event('input', { bubbles: true }))
      }
      description.blur()
    }
    requireState(normalizeDescription(description.innerText) === expectedDescription, '快手作品描述未完整写入，请检查字数及话题。')
    await select(data.visibility)
    for (const [label, desired] of interactionChecks) {
      if (typeof desired !== 'boolean') continue
      const box = checkbox(label)
      if (!box) {
        skippedInteractions.push(`未找到「${label}」`)
        continue
      }
      if (box.checked === desired) continue
      if (box.disabled) {
        skippedInteractions.push(`快手当前不允许修改「${label}」`)
        continue
      }
      box.click()
      await waitFor(() => checkbox(label)?.checked === desired, `快手互动设置「${label}」未生效，请手动核对。`)
    }
    if (data.collection) {
      const control = collectionControl()
      requireState(control, '请在快手页面手动选择合集。')
      if (selectedCollection(control) !== data.collection) {
        const selector = control.querySelector('.ant-select-selector') || control
        selector.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
        selector.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
        let dropdown = collectionDropdown(control)
        if (!dropdown) {
          selector.click?.()
          dropdown = await waitFor(() => collectionDropdown(control), '请在快手页面手动选择合集。')
        }
        const option = await findCollectionOption(dropdown, data.collection)
        requireState(option, '快手当前账号未找到该合集，请核对完整名称或手动选择。')
        requireState(!option.classList.contains('ant-select-item-option-disabled'), '快手该合集已不可选，请手动核对。')
        option.click()
        await waitFor(() => selectedCollection(control) === data.collection, '快手合集未选中，请手动核对。')
      }
    }
    await select(useScheduled ? '定时发布' : '立即发布')
    if (targetTime) {
      const field = await waitFor(picker, '请在快手页面设置定时时间。')
      if (field.value !== targetTime) {
        field.focus()
        field.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
        field.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
        const findPopup = () => [...document.querySelectorAll('.ant-picker-dropdown')].find(visible)
        let popup = findPopup()
        if (!popup) {
          field.click?.()
          popup = await waitFor(findPopup, '请手动设置快手定时时间。')
        }
        const day = targetTime.slice(0, 10)
        const targetYM = Number(day.slice(0, 4)) * 12 + Number(day.slice(5, 7))
        const readHeaderYM = () => {
          const view = popup.querySelector('.ant-picker-header-view')
          const match = (view?.textContent || '').match(/(\d{4})\D+(\d{1,2})/)
          return match ? Number(match[1]) * 12 + Number(match[2]) : null
        }
        const dateCell = () => one(popup, '.ant-picker-cell-in-view[title="' + day + '"] .ant-picker-cell-inner') || one(popup, '.ant-picker-cell[title="' + day + '"] .ant-picker-cell-inner')
        let cell = dateCell()
        for (let step = 0; !cell && step < 12; step++) {
          const currentYM = readHeaderYM()
          const goPrev = currentYM !== null && targetYM < currentYM
          const btn = one(popup, goPrev ? '.ant-picker-header-prev-btn' : '.ant-picker-header-next-btn')
          if (!btn || btn.disabled) {
            skippedScheduleReason = '快手日历无法切换到目标月份，请手动核对。'
            break
          }
          btn.click()
          await new Promise(resolve => setTimeout(resolve, 150))
          verify()
          cell = dateCell()
        }
        if (!skippedScheduleReason && !cell) {
          try {
            cell = await waitFor(dateCell, '快手日历中未找到该日期，请手动核对。')
          } catch (error) {
            skippedScheduleReason = error.message
          }
        }
        if (!skippedScheduleReason && cell.closest('.ant-picker-cell-disabled')) {
          skippedScheduleReason = '该日期不可选，请在快手页面修改。'
        }
        if (!skippedScheduleReason) {
          cell.click()
          for (const [index, part] of targetTime.slice(11).split(':').entries()) {
            await new Promise(resolve => setTimeout(resolve, 150))
            verify()
            const column = popup.querySelectorAll('.ant-picker-time-panel-column')[index]
            requireState(column, '快手时间选择列未就绪，请手动核对。')
            const option = [...column.querySelectorAll('.ant-picker-time-panel-cell-inner')].find(el => el.textContent.trim() === part)
            if (!option || option.closest('.ant-picker-time-panel-cell-disabled')) {
              skippedScheduleReason = '快手限制了所选时间，请手动核对。'
              break
            }
            option.scrollIntoView?.({ block: 'center' })
            option.click()
          }
        }
        if (skippedScheduleReason) {
          await closePicker(popup, field)
        } else {
          await waitFor(() => one(popup, '.ant-picker-cell-selected')?.title === day && [...popup.querySelectorAll('.ant-picker-time-panel-cell-selected')].map(el => el.innerText.trim()).join(':') === targetTime.slice(11), '日期或时分与任务不符，请手动核对。')
          const ok = one(popup, '.ant-picker-ok button')
          requireState(ok && !ok.disabled && ok.innerText.trim() === '确定', '请在快手日历中确认时间。')
          ok.click()
          await waitFor(() => !visible(popup) && picker()?.value === targetTime, '快手未确认定时时间，请检查。')
        }
      }
    }
  }
  if (action === 'fill' || action === 'review') {
    const checkSchedule = !skippedScheduleReason && Boolean(targetTime)
    const mismatches = []
    if (normalizeDescription(editor().innerText) !== normalizeDescription(data.text)) mismatches.push('作品描述')
    if (!radio(data.visibility).checked) mismatches.push('可见范围')
    if (!radio(useScheduled ? '定时发布' : '立即发布').checked) mismatches.push('发布时间模式')
    if (checkSchedule && picker()?.value !== targetTime) mismatches.push(`定时发布时间（页面为「${picker()?.value || '空'}」）`)
    if (data.collection) {
      const actualCollection = selectedCollection(collectionControl())
      if (actualCollection !== data.collection) mismatches.push(`合集（页面为「${actualCollection || '未选择'}」）`)
    }
    for (const [label, desired] of interactionChecks) {
      if (typeof desired !== 'boolean') continue
      const box = checkbox(label)
      if (box && !box.disabled && box.checked !== desired) mismatches.push(`互动设置「${label}」`)
    }
    requireState(mismatches.length === 0, `${mismatches.join('、')}与任务不符，请手动核对。`)
    if (action === 'fill' && (skippedScheduleReason || skippedInteractions.length)) {
      return {
        skippedSchedule: Boolean(skippedScheduleReason),
        ...(skippedScheduleReason ? { reason: skippedScheduleReason } : {}),
        ...(skippedInteractions.length ? { skippedInteractions } : {}),
      }
    }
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
