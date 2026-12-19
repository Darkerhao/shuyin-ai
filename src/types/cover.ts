import templates from "./coverTemplates.json"

export interface CoverConfig {
  schemaVersion: 1
  templateId: keyof typeof templates
  width: number
  height: number
  title: string
  subtitle: string
  brand: string
  bookLabel?: string
  footer?: string
  layoutVersion?: number
  fontFamily: 'sans' | 'serif'
  titleSize: number
  subtitleSize: number
  align: 'left' | 'center'
  position: 'top' | 'center' | 'bottom'
  backgroundColor: string
  textColor: string
  subtitleColor: string
  accentColor: string
  backgroundAssetId: string | null
  overlayOpacity: number
  backgroundX: number
  backgroundY: number
  backgroundZoom: number
  backgroundPrompt: string
  textMode: 'overlay' | 'embedded'
}
export type CoverText = Pick<CoverConfig, 'title' | 'subtitle' | 'brand' | 'bookLabel' | 'footer'>
export type CoverLayout = Pick<CoverConfig, 'backgroundColor' | 'textColor' | 'subtitleColor' | 'accentColor'> & { version: number }
export type CoverDesign = Pick<CoverConfig, 'titleSize' | 'subtitleSize' | 'backgroundColor' | 'textColor' | 'subtitleColor' | 'accentColor' | 'overlayOpacity'>
export type CoverStyle = Pick<CoverConfig, 'templateId' | 'brand' | 'footer' | 'layoutVersion' | 'fontFamily' | 'align' | 'position'> & CoverDesign
export interface CoverPreset { id: string; name: string; style: CoverStyle }
export interface CoverVersion {
  id: string
  chapterId?: string | null
  projectId: string
  versionNo: number
  config: CoverConfig
  exportedPath: string | null
  createdAt: string
}
export const coverSizes = [
  { label: '横版 4:3 · 1440 × 1080', width: 1440, height: 1080, promptField: 'coverPromptLandscape' },
  { label: '竖版 3:4 · 1080 × 1440', width: 1080, height: 1440, promptField: 'coverPromptPortrait' },
  { label: '横版 16:9 · 1920 × 1080', width: 1920, height: 1080, promptField: 'coverPromptWidescreen' },
] as const
export interface CoverWorkspace {
  schemaVersion: 2
  activeSize: number
  covers: CoverConfig[]
}
export function coverSizeIndex(config: CoverConfig): number {
  const index = coverSizes.findIndex(s => s.width === config.width && s.height === config.height)
  return index < 0 ? (config.width > config.height ? 0 : 1) : index
}
export function normalizeCover(config: CoverConfig, index = coverSizeIndex(config)): CoverConfig {
  const { width, height } = coverSizes[index]!
  const result = { ...newCover(), ...config, width, height, subtitleColor: config.subtitleColor ?? config.textColor }
  if (config.templateId === 'blueGold' && width !== config.width) {
    const { titleSize, subtitleSize } = blueGoldLayout(width)
    Object.assign(result, { titleSize, subtitleSize, backgroundPrompt: '' })
  }
  return result
}
export function coverWorkspace(versions: CoverVersion[], fallback = newCover()): CoverWorkspace {
  const latest = versions[0]?.config ?? fallback
  return {
    schemaVersion: 2,
    activeSize: coverSizeIndex(latest),
    covers: coverSizes.map((size, index) => {
      const saved = versions.find(v => v.config.width === size.width && v.config.height === size.height)?.config
      // An embedded title belongs to its original composition; do not crop it into a missing ratio.
      return normalizeCover(saved ?? (latest.textMode === 'embedded' ? { ...latest, textMode: 'overlay', backgroundAssetId: null } : latest), index)
    }),
  }
}
export function recoverCoverWorkspace(content: CoverWorkspace | CoverConfig): CoverWorkspace {
  if (content.schemaVersion === 1) return coverWorkspace([], content)
  return { ...content, covers: content.covers.map((config, index) => normalizeCover(config, index)) }
}
export const coverTemplates = templates as { [K in CoverConfig['templateId']]: { label: string; description: string; style: Omit<CoverStyle, 'templateId' | 'brand'> } }
export const blueGold = templates.blueGold
export function blueGoldLayout(width: number) {
  return blueGold.layouts.find(layout => layout.width === width)!
}
export function applyCoverTemplate(config: CoverConfig, key: CoverConfig['templateId'], book: string) {
  Object.assign(config, coverTemplates[key].style, { templateId: key })
  if (key === 'blueGold') {
    const { titleSize, subtitleSize } = blueGoldLayout(config.width)
    Object.assign(config, { titleSize, subtitleSize, layoutVersion: blueGold.version })
    config.bookLabel ??= book
    config.footer ??= blueGold.footer
  } else {
    delete config.layoutVersion
    delete config.bookLabel
    delete config.footer
  }
}
export function coverLayout(config: CoverConfig): CoverLayout | undefined {
  if (config.templateId !== 'blueGold') return
  const { backgroundColor, textColor, subtitleColor, accentColor } = config
  return { version: config.layoutVersion ?? blueGold.version, backgroundColor, textColor, subtitleColor, accentColor }
}
export function newCover(title = ''): CoverConfig {
  return { schemaVersion: 1, templateId: 'spotlight', width: 1440, height: 1080, title, subtitle: '读懂一本书', brand: '甲子 · 读书', backgroundAssetId: null, backgroundX: 0.5, backgroundY: 0.5, backgroundZoom: 1, backgroundPrompt: '', textMode: 'overlay', ...coverTemplates.spotlight.style }
}
