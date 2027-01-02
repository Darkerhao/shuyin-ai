import { blueGoldLayout, coverSizes, type CoverConfig } from '../types/cover'

type Context = globalThis.CanvasRenderingContext2D
export interface CoverTextBounds { x: number; y: number; width: number; height: number }
export const coverFonts = {
  sans: '"Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", sans-serif',
  serif: '"SimSun", "Songti SC", "Noto Serif CJK SC", serif',
}
const segmenter = new Intl.Segmenter('zh', { granularity: 'grapheme' })

export function wrapText(text: string, width: number, measure: (line: string) => number): string[] {
  const lines: string[] = []
  for (const paragraph of text.replace(/\r\n?/g, '\n').split('\n')) {
    let line = ''
    for (const { segment } of segmenter.segment(paragraph)) {
      if (measure(segment) > width) throw new Error('单个字符超出排版区域，请减小字号。')
      if (line && measure(line + segment) > width) { lines.push(line); line = '' }
      line += segment
    }
    lines.push(line)
  }
  return lines
}

// Prefer a balanced break between words. Explicit author breaks always take precedence.
const words = new Intl.Segmenter('zh', { granularity: 'word' })
function balancedLines(text: string, width: number, measure: (line: string) => number) {
  if (measure(text) <= width) return [text]
  if (measure(text) > width * 2) return []
  let best: string[] = []
  let difference = Infinity
  for (const { index } of words.segment(text)) {
    if (!index || /^[，。！？：；、）】》,.!?]/u.test(text.slice(index))) continue
    const left = text.slice(0, index), right = text.slice(index)
    if (/[（【《]$/u.test(left)) continue
    const a = measure(left), b = measure(right)
    if (Math.max(a, b) <= width && Math.abs(a - b) < difference) {
      best = [left, right]
      difference = Math.abs(a - b)
    }
  }
  return best
}

interface FixedBlock { name: string; minSize: number; maxLines: number }
function fitText(ctx: Context, text: string, family: string, requestedSize: number, width: number, height: number, weight: number, preserveLineBreaks = false, fixed?: FixedBlock) {
  if (!text.trim()) return { lines: [], size: requestedSize, lineHeight: 0, height: 0 }
  const paragraphs = text.replace(/\r\n?/g, '\n').split('\n')
  const paragraphCount = paragraphs.length
  const lineLimit = preserveLineBreaks && paragraphCount > 1 ? paragraphCount : Infinity
  const minSize = fixed?.minSize ?? 20
  const trySize = (size: number) => {
    ctx.font = `${weight} ${size}px ${family}`
    const measure = (line: string) => {
      const metrics = ctx.measureText(line)
      return Math.max(metrics.width, metrics.actualBoundingBoxLeft + metrics.actualBoundingBoxRight)
    }
    if (fixed) {
      const lines = paragraphCount > 1 || fixed.maxLines === 1 ? paragraphs : balancedLines(text, width, measure)
      const lineHeight = size * 1.24
      const blockHeight = size + (lines.length - 1) * lineHeight
      if (lines.length && lines.length <= fixed.maxLines && blockHeight <= height && lines.every(line => measure(line) <= width)) {
        return { lines, size, lineHeight, height: blockHeight }
      }
      return null
    }
    let lines: string[]
    try { lines = wrapText(text, width, measure) } catch { return null }
    const lineHeight = size * 1.45
    if (lines.length <= lineLimit && lines.length * lineHeight <= height) return { lines, size, lineHeight, height: lines.length * lineHeight }
    return null
  }
  if (requestedSize >= minSize) {
    // Fast path: most titles fit at the requested size without searching.
    const immediate = trySize(requestedSize)
    if (immediate) return immediate
    // Binary search the largest fitting font size in O(log(requestedSize - minSize)).
    let low = minSize
    let high = requestedSize - 1
    let best: ReturnType<typeof trySize> = null
    while (low <= high) {
      const mid = (low + high) >> 1
      const candidate = trySize(mid)
      if (candidate) { best = candidate; low = mid + 1 }
      else high = mid - 1
    }
    if (best) return best
  }
  if (fixed) throw new Error(fixed.name + '过长，请精简文字或调整换行。')
  throw new Error('文字过多，已超出安全区域。请减少文字或手动调整换行。')
}

type TextBlock = ReturnType<typeof fitText>
function drawBlock(ctx: Context, block: TextBlock, x: number, y: number, family: string, color: string, weight: number, align: 'left' | 'center' = 'center') {
  ctx.font = weight + ' ' + block.size + 'px ' + family
  ctx.fillStyle = color
  ctx.textAlign = align
  ctx.textBaseline = 'middle'
  const first = y + (block.height - (block.lines.length - 1) * block.lineHeight) / 2
  block.lines.forEach((line, i) => ctx.fillText(line, x, first + i * block.lineHeight))
  const width = Math.max(0, ...block.lines.map(line => ctx.measureText(line).width))
  return { x: align === 'center' ? x - width / 2 : x, y, width, height: block.height }
}

function drawBlueGold(ctx: Context, config: CoverConfig) {
  const { width, height, accentColor, subtitleColor } = config
  const layout = blueGoldLayout(width)
  const family = coverFonts[config.fontFamily]
  const available = width * (1 - 2 * layout.left / 100)
  const groupHeight = height * (layout.bottom - layout.top) / 100
  const fixed = (name: string, text: string | undefined, size: number, maxWidth: number, minSize: number, maxLines = 1, weight = 400, maxHeight = height * .09) =>
    fitText(ctx, text?.trim() ?? '', family, size, maxWidth, maxHeight, weight, false, { name: layout.ratio + ' ' + name, minSize, maxLines })
  const logo = fixed('品牌', config.brand, layout.meta, width * .34, 26, 1, 700)
  const book = fixed('书名', config.bookLabel, layout.meta, width * .43, 26, 2, 400, height * .09 - 12)
  const footer = fixed('栏目文案', config.footer, layout.meta - 2, width * .84, 26)
  const subtitle = fixed('副标题', config.subtitle, config.subtitleSize, available * .81, 30)
  const gap = subtitle.height ? height * .032 : 0
  const title = fixed('主标题', config.title, config.titleSize, available, Math.round(layout.titleSize * .67), 2, 700, groupHeight - subtitle.height - gap)
  const margin = width * .08
  const headerY = height * .125
  drawBlock(ctx, logo, margin, headerY - logo.height / 2, family, accentColor, 700, 'left')
  if (book.height) {
    ctx.font = '400 ' + book.size + 'px ' + family
    const pillWidth = Math.max(...book.lines.map(line => ctx.measureText(line).width)) + layout.meta * 1.3
    const pillHeight = Math.min(height * .09, book.height + layout.meta * .7)
    ctx.fillStyle = '#c9e1fa20'
    ctx.beginPath()
    ctx.roundRect(width - margin - pillWidth, headerY - pillHeight / 2, pillWidth, pillHeight, pillHeight / 2)
    ctx.fill()
    drawBlock(ctx, book, width - margin - pillWidth / 2, headerY - book.height / 2, family, subtitleColor, 400)
  }
  const start = height * layout.top / 100 + (groupHeight - title.height - subtitle.height - gap) / 2
  const titleBounds = drawBlock(ctx, title, width / 2, start, family, config.textColor, 700)
  const subtitleBounds = drawBlock(ctx, subtitle, width / 2, start + title.height + gap, family, subtitleColor, 400)
  if (subtitle.height) {
    const y = subtitleBounds.y + subtitle.height / 2
    const offset = subtitleBounds.width / 2 + available * .022
    ctx.fillRect(width / 2 - offset - available * .07, y, available * .07, 2)
    ctx.fillRect(width / 2 + offset, y, available * .07, 2)
  }
  if (footer.height) {
    ctx.fillStyle = accentColor
    ctx.fillRect(margin, height * .837, width * .84, 2)
    drawBlock(ctx, footer, margin, height * .895 - footer.height / 2, family, accentColor, 400, 'left')
  }
  return { titleSize: title.size, subtitleSize: subtitle.size, bounds: { title: titleBounds, subtitle: subtitleBounds } }
}

export async function decodeBackground(bytes: ArrayBuffer): Promise<globalThis.HTMLImageElement> {
  const blob = new Blob([bytes])
  const createUrl = globalThis.URL?.createObjectURL
  const isObjectUrl = typeof createUrl === 'function'
  const source = isObjectUrl
    ? createUrl(blob)
    : await new Promise<string>((resolve, reject) => {
        const reader = new globalThis.FileReader()
        reader.onload = () => resolve(String(reader.result))
        reader.onerror = () => reject(new Error('背景图读取失败。'))
        reader.readAsDataURL(blob)
      })
  const image = new globalThis.Image()
  image.src = source
  try { await image.decode() } catch {
    if (isObjectUrl) globalThis.URL?.revokeObjectURL?.(source)
    throw new Error('背景图无法解码，请选择有效的 PNG、JPEG 或 WebP 图片。')
  }
  if (image.naturalWidth * image.naturalHeight > 40_000_000) {
    if (isObjectUrl) globalThis.URL?.revokeObjectURL?.(source)
    throw new Error('背景图超过 4000 万像素，请缩小后再使用。')
  }
  return image
}

// Preview and export call this same renderer at the full output resolution.
export function backgroundRect(config: CoverConfig, image: { naturalWidth: number; naturalHeight: number }) {
  const zoom = config.backgroundZoom ?? 1
  const x = config.backgroundX ?? 0.5; const y = config.backgroundY ?? 0.5
  if (![zoom,x,y].every(Number.isFinite) || zoom < 1 || zoom > 3 || x < 0 || x > 1 || y < 0 || y > 1) throw new Error('背景缩放或位置无效。')
  const scale = Math.max(config.width / image.naturalWidth, config.height / image.naturalHeight) * zoom
  const width = image.naturalWidth * scale; const height = image.naturalHeight * scale
  return { x: (config.width - width) * x, y: (config.height - height) * y, width, height }
}
export function renderCover(canvas: globalThis.HTMLCanvasElement, config: CoverConfig, background: globalThis.HTMLImageElement | null) {
  if (!coverSizes.some(size => size.width === config.width && size.height === config.height)) throw new Error('封面尺寸无效。')
  if (!Number.isInteger(config.titleSize) || config.titleSize < 40 || config.titleSize > 160 || !Number.isInteger(config.subtitleSize) || config.subtitleSize < 24 || config.subtitleSize > 80) throw new Error('标题字号须为 40–160，副标题字号须为 24–80 的整数。')
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('当前环境无法创建封面画布。')
  if (canvas.width !== config.width || canvas.height !== config.height) {
    canvas.width = config.width
    canvas.height = config.height
  } else {
    ctx.clearRect?.(0, 0, config.width, config.height)
  }
  const { width, height } = config
  if (config.textMode === 'embedded') {
    if (!config.backgroundAssetId || !background) throw new Error('完整封面图片不可用，请重新选择或生成。')
    if (background.naturalWidth * height !== background.naturalHeight * width) throw new Error('完整封面图片比例与当前尺寸不一致，请为该尺寸单独生成，避免裁掉文字。')
    ctx.drawImage(background, 0, 0, width, height)
    return { titleSize: config.titleSize, subtitleSize: config.subtitleSize, bounds: null }
  }
  ctx.fillStyle = config.backgroundColor; ctx.fillRect(0, 0, width, height)
  if (config.backgroundAssetId) {
    if (!background) throw new Error('背景图不可用，请重新选择图片或使用纯色背景。')
    const rect = backgroundRect(config, background)
    ctx.drawImage(background, rect.x, rect.y, rect.width, rect.height)
    if (config.templateId === 'blueGold') {
      const shade = ctx.createLinearGradient(0, 0, 0, height)
      for (const [y, alpha] of [[0, .54], [.18, .32], [.44, .38], [.68, .22], [.76, .09], [.86, .5], [1, .74]] as const) {
        const opacity = Math.min(1, config.overlayOpacity * alpha / .38)
        shade.addColorStop(y, config.backgroundColor + Math.round(opacity * 255).toString(16).padStart(2, '0'))
      }
      ctx.fillStyle = shade
    } else {
      ctx.globalAlpha = config.overlayOpacity
      ctx.fillStyle = config.backgroundColor
    }
    ctx.fillRect(0, 0, width, height)
    ctx.globalAlpha = 1
  }
  if (!config.title.trim()) throw new Error('请填写封面主标题。')
  if (config.templateId === 'blueGold') return drawBlueGold(ctx, config)
  const family = coverFonts[config.fontFamily]
  const padding = width * 0.09; const textWidth = width - padding * 2
  const title = fitText(ctx, config.title, family, config.titleSize, textWidth, height * 0.42, 700, true)
  const subtitle = fitText(ctx, config.subtitle, family, config.subtitleSize, textWidth, height * 0.18, 400)
  const brand = fitText(ctx, config.brand, family, 32, textWidth, height * 0.09, 400)
  const gap = subtitle.lines.length ? 32 : 0
  const total = title.height + subtitle.height + gap
  const y = config.position === 'top' ? height * 0.23 : config.position === 'bottom' ? height * 0.9 - total : (height - total) / 2
  const top = Math.max(height * 0.23, y)
  if (top + total > height * 0.92) throw new Error('文字超出安全区域，请减少文字。')
  const x = config.align === 'center' ? width / 2 : padding
  const draw = (block: TextBlock, start: number, color: string, weight: number) =>
    drawBlock(ctx, block, x, start, family, color, weight, config.align)
  draw(brand, height * 0.06, config.accentColor, 400)
  ctx.fillStyle = config.accentColor
  ctx.fillRect(config.align === 'center' ? width / 2 - 32 : padding, top - 28, 64, 6)
  const titleBounds = draw(title, top, config.textColor, 700)
  const subtitleBounds = draw(subtitle, top + title.height + gap, config.subtitleColor ?? config.textColor, 400)
  return { titleSize: title.size, subtitleSize: subtitle.size, bounds: { title: titleBounds, subtitle: subtitleBounds } }
}

export async function coverPng(config: CoverConfig, background: globalThis.HTMLImageElement | null): Promise<number[]> {
  await globalThis.document.fonts.ready
  const canvas = globalThis.document.createElement('canvas')
  renderCover(canvas, config, background)
  const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob(result => result ? resolve(result) : reject(new Error('PNG 导出失败，编辑内容已保留。')), 'image/png'))
  return Array.from(new Uint8Array(await blob.arrayBuffer()))
}
