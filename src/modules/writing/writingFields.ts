import type { PublishingField, PublishingTextField } from '../../types/ai'

export interface WritingFieldMeta {
  key: PublishingTextField
  label: string
  rows: number
  limit: number
  help?: string
}

export const writingFields: WritingFieldMeta[] = [
  { key: 'title', label: '发布标题', rows: 2, limit: 30 },
  { key: 'description', label: '发布内容', rows: 7, limit: 1000 },
  { key: 'tags', label: '发布标签', rows: 2, limit: 500, help: 'AI 会生成与书籍和本期主题相关的 #标签，可修改或清空。选择文案来源后自动带入发布准备，辅助发布时追加到抖音内容末尾。旧文案可通过按项调整单独生成标签。' },
  { key: 'narrationScript', label: '正式讲稿', rows: 24, limit: 30000, help: '一键生成不包含正式讲稿。可手动填写，或在按项调整中勾选“正式讲稿”单独生成，最多 30000 字；可复制朗读，或在下方用我的声音配音。' },
  { key: 'audioPrompt', label: '音频生成提示词', rows: 18, limit: 20000, help: '自动任务会把这里已保存的完整指导写入 Gemini Notebook；也可手动复制到网站。网站格式和时间档位不保证精确分钟或单人效果。' },
  { key: 'coverTitle', label: '封面主标题', rows: 2, limit: 30, help: '写清人物或对象与具体矛盾，建议 8—12 字。可换行分为两句，本地排版会适配字号以保留换行；三种比例都需检查。' },
  { key: 'coverSubtitle', label: '封面副标题', rows: 2, limit: 60, help: '用真实书名和简短章节信息标明来源，避免重复主标题或堆叠长回目。' },
  { key: 'coverPromptLandscape', label: '横版 4:3 封面提示词', rows: 7, limit: 2000, help: '用于 1440 × 1080 横版画面，明确主体、配色和文字留白。封面工坊可选无字背景后排字，或按指定文案生成 AI 整图封面。' },
  { key: 'coverPromptPortrait', label: '竖版 3:4 封面提示词', rows: 7, limit: 2000, help: '用于 1080 × 1440 竖版构图，复制到图片工具并选择 3:4。与横版保持同一主题，分别安排主体和留白。' },
  { key: 'coverPromptWidescreen', label: '横版 16:9 封面提示词', rows: 7, limit: 2000, help: '用于 1920 × 1080 宽屏构图，独立安排横向叙事与文字留白。旧内容可通过按项调整单独补充，不改动其他结果。' },
]

export const writingRevisionOptions: { key: PublishingField; label: string }[] = [
  ...writingFields,
  { key: 'coverDesign', label: '封面字号与配色' },
]

export function writingFieldTab(key: string) {
  return key.startsWith('cover') ? 'cover' : ['audioPrompt', 'narrationScript'].includes(key) ? 'audio' : 'publishing'
}
