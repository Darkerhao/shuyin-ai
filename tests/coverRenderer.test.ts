import { describe, expect, it, vi } from 'vitest'
import { backgroundRect, renderCover, wrapText } from '../src/services/coverRenderer'
import { bytesToBase64 } from '../src/lib/objectUrl'
import { applyCoverTemplate, blueGoldLayout, coverSizes, coverTemplates, coverWorkspace, normalizeCover, newCover, type CoverVersion } from '../src/types/cover'

function canvas() {
  const ctx = { beginPath: vi.fn(), roundRect: vi.fn(), fill: vi.fn(), font: '', fillStyle: '', textAlign: '', textBaseline: '', fillRect: vi.fn(), drawImage: vi.fn(), fillText: vi.fn(), measureText(text: string) {
    const size = Number(this.font.match(/(\d+)px/)?.[1] ?? 20)
    return { width: Array.from(text).length * size, actualBoundingBoxLeft: 0, actualBoundingBoxRight: Array.from(text).length * size }
  } }
  return { ctx, canvas: { width: 0, height: 0, getContext: () => ctx } as unknown as HTMLCanvasElement }
}
describe('cover text layout', () => {
  it.each(coverSizes)('keeps blue gold lettering inside the prescribed regions at $width × $height', size => {
    const { ctx, canvas: target } = canvas()
    const config = { ...newCover('真正的强者\n从不急于证明自己'), ...size, subtitle: '第三十八回 · 隆中对' }
    applyCoverTemplate(config, 'blueGold', '三国演义')
    const { bounds, titleSize } = renderCover(target, config, null)
    const layout = blueGoldLayout(size.width)
    expect(titleSize).toBe(layout.titleSize)
    expect(ctx.fillText.mock.calls.map(call => call[0])).toEqual(['甲子 · 读书', '三国演义', '真正的强者', '从不急于证明自己', '第三十八回 · 隆中对', '深度解读'])
    expect(bounds!.title.y).toBeGreaterThanOrEqual(layout.top * size.height / 100)
    expect(bounds!.subtitle.y + bounds!.subtitle.height).toBeLessThanOrEqual(layout.bottom * size.height / 100)
    expect(ctx.roundRect).toHaveBeenCalledOnce()
    expect(ctx.fillRect).toHaveBeenCalledTimes(4)
    ctx.fillRect.mockClear()
    const simple = { ...config, brand: '', subtitle: '', bookLabel: '', footer: '' }
    renderCover(target, simple, null)
    expect(ctx.fillRect).toHaveBeenCalledOnce()
    expect(ctx.roundRect).toHaveBeenCalledOnce()
    expect(() => renderCover(target, { ...config, title: '字'.repeat(80) }, null)).toThrow(layout.ratio + ' 主标题过长')
    expect(() => renderCover(target, { ...config, subtitle: '字'.repeat(60) }, null)).toThrow('副标题过长')
  })
  it.each(coverSizes)('fits explicit long title lines without splitting their phrases at $width × $height', size => {
    for (const template of Object.values(coverTemplates)) {
      const target = canvas()
      const lines = ['贾诩为何劝别追', '后来又催追']
      const config = { ...newCover(lines.join('\r\n')), ...template.style, ...size, subtitle: '《三国演义》·第十八回' }
      const result = renderCover(target.canvas, config, null)
      const drawn = target.ctx.fillText.mock.calls.map(([text]) => text)
      expect(drawn.slice(1, 3)).toEqual(lines)
      expect(result.bounds!.title.height).toBeCloseTo(result.titleSize * 1.45 * 2)
      expect(result.bounds!.title.width).toBeLessThanOrEqual(size.width * 0.82)
      expect(result.titleSize).toBeLessThanOrEqual(config.titleSize)
      expect(result.titleSize).toBeGreaterThan(result.subtitleSize * 2)
    }
  })
  it.each(coverSizes)('keeps semantic title lines and subtitle hierarchy in every template at $width × $height', size => {
    for (const template of Object.values(coverTemplates)) {
      const target = canvas()
      const config = { ...newCover('曹操夸他\n刘备却慌了'), ...template.style, ...size, subtitle: '《三国演义》·第二十一回' }
      const result = renderCover(target.canvas, config, null)
      const drawn = target.ctx.fillText.mock.calls.map(([text]) => text)
      expect(drawn).toContain('曹操夸他')
      expect(drawn).toContain('刘备却慌了')
      expect(result.titleSize).toBeGreaterThan(result.subtitleSize * 2)
      expect(result.bounds!.title.y + result.bounds!.title.height).toBeLessThan(result.bounds!.subtitle.y)
      expect(result.bounds!.subtitle.y + result.bounds!.subtitle.height).toBeLessThan(size.height * 0.92)
    }
  })
  it.each(coverSizes)('exports an embedded cover without text, masks, decorations or cropping at $width × $height', size => {
    const target = canvas()
    const config = { ...newCover('图片里的标题'), ...size, textMode: 'embedded' as const, backgroundAssetId: 'complete', overlayOpacity: 0.85, backgroundZoom: 2, backgroundX: 0 }
    const image = { naturalWidth: size.width, naturalHeight: size.height } as HTMLImageElement
    expect(renderCover(target.canvas, config, image).bounds).toBeNull()
    expect(target.ctx.drawImage).toHaveBeenCalledExactlyOnceWith(image, 0, 0, size.width, size.height)
    expect(target.ctx.fillText).not.toHaveBeenCalled()
    expect(target.ctx.fillRect).not.toHaveBeenCalled()
    expect(() => renderCover(target.canvas, config, null)).toThrow('完整封面图片不可用')
    expect(() => renderCover(target.canvas, config, { naturalWidth: 100, naturalHeight: 100 } as HTMLImageElement)).toThrow('比例')
  })
  it('defaults old covers to local text and never copies embedded lettering into another ratio', () => {
    const legacy = newCover('旧标题')
    Reflect.deleteProperty(legacy, 'textMode')
    expect(normalizeCover(legacy).textMode).toBe('overlay')
    const config = { ...newCover('整图标题'), textMode: 'embedded' as const, backgroundAssetId: 'complete' }
    const workspace = coverWorkspace([{ config } as CoverVersion])
    expect(workspace.covers[0]).toMatchObject({ textMode: 'embedded', backgroundAssetId: 'complete' })
    expect(workspace.covers.slice(1).every(cover => cover.textMode === 'overlay' && cover.backgroundAssetId === null)).toBe(true)
  })
  it.each(coverSizes)('draws title, subtitle and accents with independent colors at $width × $height', size => {
    const target = canvas()
    const colors: Record<string, string> = {}
    target.ctx.fillText.mockImplementation((text: string) => { colors[text] = target.ctx.fillStyle })
    const config = { ...newCover('主标题'), ...size, subtitle: '副标题', brand: '品牌', textColor: '#ffe45c', subtitleColor: '#a8e5ff', accentColor: '#ff7547' }
    renderCover(target.canvas, config, null)
    expect(colors).toEqual({ 主标题: config.textColor, 副标题: config.subtitleColor, 品牌: config.accentColor })
    const legacy = { ...config }
    Reflect.deleteProperty(legacy, 'subtitleColor')
    renderCover(target.canvas, legacy, null)
    expect(colors['副标题']).toBe(config.textColor)
  })
  it.each(coverSizes)('preserves the chosen focal point and covers all edges at $width × $height', size => {
    const image = { naturalWidth: 2000, naturalHeight: 1000 } as HTMLImageElement
    const config = { ...newCover('主体'), width: size.width, height: size.height, backgroundAssetId: 'image', backgroundX: 0.2, backgroundY: 0.9, backgroundZoom: 1.5 }
    const rect = backgroundRect(config, image)
    expect(rect.x).toBeCloseTo((config.width - rect.width) * 0.2)
    expect(rect.y).toBeCloseTo((config.height - rect.height) * 0.9)
    expect(rect.x).toBeLessThanOrEqual(0); expect(rect.y).toBeLessThanOrEqual(0)
    expect(rect.x + rect.width).toBeGreaterThanOrEqual(config.width)
    expect(rect.y + rect.height).toBeGreaterThanOrEqual(config.height)
    const target = canvas()
    renderCover(target.canvas, config, image)
    expect(target.ctx.drawImage).toHaveBeenCalledWith(image, rect.x, rect.y, rect.width, rect.height)
    expect(() => backgroundRect({ ...config, backgroundZoom: NaN }, image)).toThrow('背景')
  })
  it('wraps Chinese, long words, explicit newlines and whole graphemes', () => {
    const measure = (line: string) => [...new Intl.Segmenter('zh', { granularity: 'grapheme' }).segment(line)].length * 10
    expect(wrapText('中文封面\r\nABCDEF\n👨‍👩‍👧‍👦你好', 20, measure)).toEqual(['中文', '封面', 'AB', 'CD', 'EF', '👨‍👩‍👧‍👦你', '好'])
  })
  it.each(coverSizes)('fits long Chinese text inside $width × $height', size => {
    const target = canvas(); const config = { ...newCover('中文长标题'.repeat(35)), ...size, subtitle: '副标题'.repeat(70), brand: '甲子', titleSize: 160, subtitleSize: 80 }
    const result = renderCover(target.canvas, config, null)
    expect(target.canvas.width).toBe(size.width); expect(target.canvas.height).toBe(size.height)
    expect(result.titleSize).toBeLessThan(160)
    for (const [, x, y] of target.ctx.fillText.mock.calls as [string, number, number][]) {
      expect(x).toBeGreaterThanOrEqual(size.width * 0.09)
      expect(y).toBeGreaterThan(0); expect(y).toBeLessThan(size.height * 0.92)
    }
  })
  it('rejects unsafe sizes, empty title, unavailable background and overflowing line breaks', () => {
    const target = canvas(); const config = newCover('测试')
    for (const [width, height] of [[1080, 1920], [1280, 720], [1080, 1080], [1440, 1440]]) {
      expect(() => renderCover(target.canvas, { ...config, width: width!, height: height! }, null)).toThrow('尺寸无效')
    }
    expect(() => renderCover(target.canvas, { ...config, titleSize: Infinity }, null)).toThrow('字号')
    expect(() => renderCover(target.canvas, { ...config, title: '' }, null)).toThrow('主标题')
    expect(() => renderCover(target.canvas, { ...config, backgroundAssetId: 'a1' }, null)).toThrow('背景图')
    expect(() => renderCover(target.canvas, { ...config, title: '字\n'.repeat(99) }, null)).toThrow('安全区域')
  })
  it('avoids reallocating canvas backing store on same-size redraw and encodes base64 chunks accurately', () => {
    const clearRect = vi.fn()
    const ctx = { clearRect, beginPath: vi.fn(), roundRect: vi.fn(), fill: vi.fn(), font: '', fillStyle: '', textAlign: '', textBaseline: '', fillRect: vi.fn(), drawImage: vi.fn(), fillText: vi.fn(), measureText(text: string) {
      const size = Number(this.font.match(/(\d+)px/)?.[1] ?? 20)
      return { width: Array.from(text).length * size, actualBoundingBoxLeft: 0, actualBoundingBoxRight: Array.from(text).length * size }
    } }
    let widthWrites = 0
    let w = 0
    let h = 0
    const mockCanvas = {
      get width() { return w },
      set width(value: number) { widthWrites++; w = value },
      get height() { return h },
      set height(value: number) { h = value },
      getContext: () => ctx,
    } as unknown as HTMLCanvasElement
    const config = newCover('测试书名')
    renderCover(mockCanvas, config, null)
    expect(widthWrites).toBe(1)
    expect(clearRect).not.toHaveBeenCalled()
    renderCover(mockCanvas, { ...config, title: '改一个字' }, null)
    expect(widthWrites).toBe(1)
    expect(clearRect).toHaveBeenCalledOnce()
    expect(bytesToBase64([137, 80, 78, 71])).toBe('iVBORw==')
  })
})
