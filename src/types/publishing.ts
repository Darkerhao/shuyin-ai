export interface PublishInput {
  platform?: 'douyin' | 'kuaishou'
  visibility?: 'public' | 'friends' | 'private'
  chapterId?: string | null
  writingVersionId: string | null
  projectId: string
  title: string
  description: string
  tags: string
  videoAssetId: string | null
  audioAssetId: string | null
  landscapeCoverId: string | null
  portraitCoverId: string | null
  titleConfirmed: boolean
  coversConfirmed: boolean
  allowDownload: boolean
  scheduledAt: string | null
  kuaishouCollection?: string | null
}
export interface PublishRecord { publishedAt: string; postUrl: string; notes: string }
export interface DouyinCollection { accountId: string | null; accountName: string; id: string | null; name: string | null }
export interface PublishTask extends PublishInput {
  id: string
  status: 'draft' | 'ready' | 'published'
  taskDirectory: string | null
  createdAt: string
  updatedAt: string
  checklist: { key: string; label: string; passed: boolean }[]
  record: PublishRecord | null
  douyinCollection?: DouyinCollection | null
  contentCheckWarnings?: string[]
}
export const publishStatuses = { draft: '草稿', ready: '待发布', published: '已发布' } as const
export const publishPlatforms = { douyin: '抖音', kuaishou: '快手' } as const
export interface PublishQueueItem extends PublishTask { projectTitle: string; chapterTitle?: string | null }
export function publishInput(task: PublishInput): PublishInput {
  const { projectId, title, description, tags, videoAssetId, audioAssetId, landscapeCoverId, portraitCoverId, titleConfirmed, coversConfirmed } = task
  return { platform: task.platform ?? 'douyin', visibility: task.visibility ?? 'public', ...(task.chapterId ? { chapterId: task.chapterId } : {}), projectId, title, description, tags, videoAssetId, audioAssetId, landscapeCoverId, portraitCoverId, titleConfirmed, coversConfirmed, allowDownload: task.allowDownload, scheduledAt: task.scheduledAt, kuaishouCollection: task.kuaishouCollection ?? null, writingVersionId: task.writingVersionId ?? null }
}

export function publishScheduleError(scheduledAt: string | null, now = Date.now(), platform: PublishInput['platform'] = 'douyin'): string {
  if (scheduledAt === null) return ''
  const time = Date.parse(scheduledAt)
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:00\+08:00$/.test(scheduledAt) || !Number.isFinite(time)
    || new Date(time + 8 * 3600000).toISOString().slice(0, 16) !== scheduledAt.slice(0, 16)) return '请选择有效的定时发布时间。'
  if (platform === 'kuaishou') return time <= now ? '定时发布时间必须晚于当前时间，具体可选范围请在快手页面核对。' : ''
  return time < now + 2 * 60 * 60 * 1000 ? '定时发布时间至少需要在当前时间两小时后。' : ''
}

export function publishTagsError(tags: string): string {
  if (!tags.trim()) return ''
  if ([...tags].length > 500) return '发布标签最多 500 字。'
  const invalid = tags.trim().split(/\s+/).find(tag => !/^#[\p{L}\p{N}_]+$/u.test(tag))
  return invalid ? `标签「${invalid}」格式无效：请使用空格分隔的 #标签（仅含中英文、数字或下划线）。` : ''
}
