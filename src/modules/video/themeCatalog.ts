import { videoThemes } from '../../types/video'

export type VideoThemeKey = keyof typeof videoThemes
export type VideoThemeCategory = 'hand-drawn' | 'eastern-art' | 'three-d' | 'comic-pixel' | 'diagram-tech'

export interface VideoThemeMeta {
  category: VideoThemeCategory
  palette: readonly [string, string, string]
  badge?: string
  summary: string
}

export const videoThemeCategories: readonly { key: VideoThemeCategory; label: string }[] = [
  { key: 'hand-drawn', label: '手绘与板书' },
  { key: 'eastern-art', label: '国风与艺术' },
  { key: 'three-d', label: '三维场景' },
  { key: 'comic-pixel', label: '漫画与动画' },
  { key: 'diagram-tech', label: '信息图与科技' },
] as const

export const videoThemeCategoryLabels: Record<VideoThemeCategory, string> = {
  'hand-drawn': '手绘与板书',
  'eastern-art': '国风与艺术',
  'three-d': '三维场景',
  'comic-pixel': '漫画与动画',
  'diagram-tech': '信息图与科技',
}

export const videoThemeCatalog: Record<VideoThemeKey, VideoThemeMeta> = {
  classic: { category: 'hand-drawn', palette: ['#f6efe2', '#2f2720', '#b45309'], summary: '暖色书卷纸底与钢笔手绘，适合读书精讲与长文拆解。' },
  whiteboard: { category: 'hand-drawn', palette: ['#ffffff', '#1e293b', '#2563eb'], summary: '清爽白板与马克笔线条，适合方法论、课程与思维梳理。' },
  chalkboard: { category: 'hand-drawn', palette: ['#1b3328', '#f8fafc', '#facc15'], summary: '深绿黑板与粉笔手写质感，课堂讲解氛围鲜明。' },
  'warm-story': { category: 'hand-drawn', palette: ['#fef3c7', '#451a03', '#ea580c'], summary: '柔和暖调故事绘本感，适合传记、情感与人文叙事。' },
  crayon: { category: 'hand-drawn', palette: ['#fffbeb', '#3f3f46', '#e11d48'], summary: '蜡笔肌理与轻快配色，适合轻松寓言与启蒙主题。' },
  'one-line': { category: 'hand-drawn', palette: ['#fafaf9', '#18181b', '#0d9488'], summary: '极简连续单线勾勒，视觉克制且节奏干净。' },
  free: { category: 'hand-drawn', palette: ['#f8fafc', '#334155', '#7c3aed'], summary: '随性自由笔触与开放留白，适合散文与随笔分享。' },
  'ink-wash': { category: 'eastern-art', palette: ['#f3efe6', '#1c1917', '#991b1b'], summary: '宣纸留白与淡墨渲染，适合历史、哲学与东方经典。' },
  watercolor: { category: 'eastern-art', palette: ['#f0f9ff', '#1e3a5f', '#0284c7'], summary: '通透水彩晕染层次，画面柔和且具文学抒情气质。' },
  papercut: { category: 'eastern-art', palette: ['#fef2f2', '#991b1b', '#d97706'], summary: '传统剪纸镂空与朱红金点缀，民俗文化辨识度高。' },
  ukiyoe: { category: 'eastern-art', palette: ['#f5ebd6', '#1d3557', '#c1121f'], summary: '浮世绘版画线条与矿石色块，戏剧感强。' },
  'shadow-puppet': { category: 'eastern-art', palette: ['#1c1410', '#f59e0b', '#dc2626'], summary: '暖灯幕布与剪影光影，适合演义、典故与传奇故事。' },
  engraving: { category: 'eastern-art', palette: ['#f4efe1', '#27272a', '#6b7280'], summary: '精细铜版雕线博物图鉴风，适合自然史与经典考据。' },
  collage: { category: 'eastern-art', palette: ['#e7e5e4', '#1f2937', '#ca8a04'], summary: '纸片剪贴纪实拼贴感，适合社会观察与非虚构议题。' },
  clay: { category: 'eastern-art', palette: ['#fef3c7', '#44403c', '#f97316'], summary: '温润黏土立体手作质感，亲切有趣且记忆点强。' },
  cosmos: { category: 'three-d', palette: ['#070b1a', '#38bdf8', '#a855f7'], badge: '3D 主体', summary: '深空星图与三维天体示意，适合天文、科幻与宏大叙事。' },
  diorama: { category: 'three-d', palette: ['#ecfdf5', '#065f46', '#f59e0b'], badge: '3D 主体', summary: '微缩模型与城市村落示意，适合地理、经济与城乡议题。' },
  exploded: { category: 'three-d', palette: ['#0f172a', '#94a3b8', '#06b6d4'], badge: '3D 主体', summary: '工业结构三维拆解视角，适合科技产品与原理科普。' },
  globe: { category: 'three-d', palette: ['#0c192c', '#22c55e', '#38bdf8'], badge: '3D 主体', summary: '三维地球仪与跨区域视角，适合世界史、地缘与全球贸易。' },
  molecule: { category: 'three-d', palette: ['#09131d', '#2dd4bf', '#60a5fa'], badge: '3D 主体', summary: '微观分子与细胞三维示意，适合生物、医学与科普读物。' },
  pixel: { category: 'comic-pixel', palette: ['#181825', '#a6e3a1', '#f38ba8'], badge: '像素画布', summary: '复古像素角色与游戏场景画布，节奏活泼适合年轻观众。' },
  manga: { category: 'comic-pixel', palette: ['#ffffff', '#09090b', '#52525b'], badge: '漫画分格', summary: '黑白漫画分格与网点张力，适合悬疑、反转与人物冲突。' },
  pop: { category: 'comic-pixel', palette: ['#fef08a', '#18181b', '#ef4444'], badge: '漫画分格', summary: '高饱和波普漫画分格，观点击穿力强、节奏明快。' },
  mascot: { category: 'comic-pixel', palette: ['#eff6ff', '#1e3a8a', '#f59e0b'], summary: '亲和卡通角色伴讲，适合大众科普与轻松干货。' },
  rubberhose: { category: 'comic-pixel', palette: ['#f5f0e1', '#1c1917', '#b91c1c'], summary: '上世纪复古橡皮管卡通风，俏皮幽默、风格独特。' },
  isometric: { category: 'comic-pixel', palette: ['#f1f5f9', '#334155', '#6366f1'], summary: '等距立体世界观构图，空间层次清晰。' },
  inked: { category: 'comic-pixel', palette: ['#f8fafc', '#0f172a', '#0ea5e9'], summary: '利落墨线结合等距透视，兼顾手绘感与结构感。' },
  'tech-dark': { category: 'diagram-tech', palette: ['#060911', '#00e5ff', '#00ff9d'], summary: '深色科技网格与霓虹高亮，适合 AI、商业与前沿趋势。' },
  blueprint: { category: 'diagram-tech', palette: ['#0f2b5b', '#e0f2fe', '#38bdf8'], summary: '经典工程蓝图与制图线条，适合系统架构与方法拆解。' },
  neon: { category: 'diagram-tech', palette: ['#090418', '#f472b6', '#22d3ee'], summary: '赛博霓虹夜景氛围，适合科技文化与都市题材。' },
  broadsheet: { category: 'diagram-tech', palette: ['#f5f2eb', '#1c1917', '#9f1239'], summary: '经典财经报刊版式，适合商业传记、金融与深度评论。' },
  'old-map': { category: 'diagram-tech', palette: ['#efe4c8', '#5c4028', '#9a3412'], summary: '复古羊皮纸航海地图质感，适合探险、古代史与地理志。' },
  chat: { category: 'diagram-tech', palette: ['#f1f5f9', '#0f172a', '#10b981'], summary: '现代对话气泡界面风，适合观点交锋与问答拆解。' },
  instrument: { category: 'diagram-tech', palette: ['#111827', '#d1d5db', '#f59e0b'], summary: '精密仪表刻度与机械感，适合逻辑推理与硬核分析。' },
  isotype: { category: 'diagram-tech', palette: ['#fafaf9', '#1e293b', '#e11d48'], summary: '国际图形统计符号语言，数据对比一目了然。' },
  math: { category: 'diagram-tech', palette: ['#0b132b', '#e2e8f0', '#38bdf8'], summary: '深色数学公式与几何动态演示，适合理工与思维模型。' },
  metro: { category: 'diagram-tech', palette: ['#f8fafc', '#1e293b', '#ef4444'], summary: '地铁线路图式节点串联，适合梳理脉络与时间主线。' },
  midcentury: { category: 'diagram-tech', palette: ['#fdf6e3', '#2d3a3a', '#d97706'], summary: '中世纪现代主义复古教学插画，优雅耐看。' },
  screencast: { category: 'diagram-tech', palette: ['#0f172a', '#cbd5e1', '#6366f1'], summary: '清晰屏幕演示框架，适合工具方法与操作流程讲解。' },
  swiss: { category: 'diagram-tech', palette: ['#ffffff', '#111827', '#dc2626'], summary: '瑞士国际主义网格排版，几何秩序感极强。' },
  tutorial: { category: 'diagram-tech', palette: ['#f8fafc', '#0f172a', '#0284c7'], summary: '步骤清晰的教程演示板式，适合实战指南类书籍。' },
  vector: { category: 'diagram-tech', palette: ['#f8fafc', '#1e293b', '#8b5cf6'], summary: '现代扁平矢量图形，配色明快、适配题材广泛。' },
}

export interface VideoThemeOption {
  key: VideoThemeKey
  name: string
  meta: VideoThemeMeta
}

export const videoThemeOptions: readonly VideoThemeOption[] = (Object.entries(videoThemes) as [VideoThemeKey, string][]).map(([key, name]) => ({
  key,
  name,
  meta: videoThemeCatalog[key],
}))

export function filterVideoThemes(category: 'all' | VideoThemeCategory, keyword: string): VideoThemeOption[] {
  const query = keyword.trim().toLowerCase()
  return videoThemeOptions.filter(option => {
    if (category !== 'all' && option.meta.category !== category) return false
    if (!query) return true
    const categoryLabel = videoThemeCategoryLabels[option.meta.category]
    return [option.key, option.name, categoryLabel, option.meta.badge ?? '', option.meta.summary]
      .some(field => field.toLowerCase().includes(query))
  })
}
