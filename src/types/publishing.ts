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
  kuaishouAllowDuet?: boolean
  kuaishouShowNearby?: boolean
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
  douyinSubmission?: 'unknown' | 'accepted' | null
  contentCheckWarnings?: string[]
}
export const publishStatuses = { draft: '草稿', ready: '待发布', submitted: '已提交', unknown: '待核对', published: '已发布' } as const
export function publishDisplayStatus(task: Pick<PublishTask, 'status' | 'douyinSubmission'>) {
  if (task.status === 'published' || !task.douyinSubmission) return task.status
  return task.douyinSubmission === 'accepted' ? 'submitted' : 'unknown'
}
export const publishPlatforms = { douyin: '抖音', kuaishou: '快手' } as const
export interface PublishQueueItem extends PublishTask { projectTitle: string; chapterTitle?: string | null }
export type PublishedItem = Pick<PublishQueueItem, 'id' | 'projectId' | 'chapterId' | 'projectTitle' | 'chapterTitle' | 'platform' | 'title'> & { record: PublishRecord }
export interface PublishHistory { items: PublishedItem[]; matched: number; total: number }
export function publishInput(task: PublishInput): PublishInput {
  const { projectId, title, description, tags, videoAssetId, audioAssetId, landscapeCoverId, portraitCoverId, titleConfirmed, coversConfirmed } = task
  return { platform: task.platform ?? 'douyin', visibility: task.visibility ?? 'public', ...(task.chapterId ? { chapterId: task.chapterId } : {}), projectId, title, description, tags, videoAssetId, audioAssetId, landscapeCoverId, portraitCoverId, titleConfirmed, coversConfirmed, allowDownload: task.allowDownload, kuaishouAllowDuet: task.kuaishouAllowDuet ?? true, kuaishouShowNearby: task.kuaishouShowNearby ?? true, scheduledAt: task.scheduledAt, kuaishouCollection: task.kuaishouCollection ?? null, writingVersionId: task.writingVersionId ?? null }
}

export const DOUYIN_SCHEDULE_MIN_LEAD_MS = 2 * 60 * 60 * 1000
export const KUAISHOU_SCHEDULE_MIN_LEAD_MS = 60 * 60 * 1000
export const KUAISHOU_SCHEDULE_MAX_DAYS = 12
export const KUAISHOU_SCHEDULE_MAX_AHEAD_MS = KUAISHOU_SCHEDULE_MAX_DAYS * 24 * 60 * 60 * 1000

const DAY_MS = 24 * 60 * 60 * 1000
const toBeijingDate = (ms: number) => new Date(ms + 8 * 3600000).toISOString().slice(0, 10)
const toBeijingDateTime = (ms: number) => `${new Date(ms + 8 * 3600000).toISOString().slice(0, 16)}:00+08:00`
const addBeijingDays = (date: string, days: number) => toBeijingDate(Date.parse(`${date}T00:00:00+08:00`) + days * DAY_MS)
const isValidTimePart = (time: string | null | undefined): time is string => {
  if (!time || !/^\d{2}:\d{2}$/.test(time)) return false
  const hour = Number(time.slice(0, 2))
  const minute = Number(time.slice(3, 5))
  return hour >= 0 && hour <= 23 && minute >= 0 && minute <= 59
}

export interface KuaishouPublishPreset {
  visibility: 'public' | 'friends' | 'private'
  allowDownload: boolean
  kuaishouAllowDuet: boolean
  kuaishouShowNearby: boolean
  kuaishouCollection: string | null
  publishMode: 'immediate' | 'scheduled'
  scheduledTime: string | null
}

export interface KuaishouPublishDefaults {
  preset: KuaishouPublishPreset | null
  lastScheduledAt: string | null
}

export function nextKuaishouScheduledAt(
  options: { scheduledTime?: string | null; lastScheduledAt?: string | null } = {},
  now = Date.now(),
): string {
  const last = options.lastScheduledAt
  const lastMs = last && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:00\+08:00$/.test(last) ? Date.parse(last) : NaN
  const lastValid = Number.isFinite(lastMs) && new Date(lastMs + 8 * 3600000).toISOString().slice(0, 16) === last!.slice(0, 16)
  const lastTime = lastValid ? last!.slice(11, 16) : null
  const timePart = isValidTimePart(options.scheduledTime) ? options.scheduledTime : lastTime
  if (!timePart) return toBeijingDateTime(now + 70 * 60_000)

  const today = toBeijingDate(now)
  const maxDate = toBeijingDate(now + KUAISHOU_SCHEDULE_MAX_DAYS * DAY_MS)
  let datePart = lastValid ? addBeijingDays(last!.slice(0, 10), 1) : today
  if (datePart < today) datePart = today
  while (datePart < maxDate && Date.parse(`${datePart}T${timePart}:00+08:00`) < now + KUAISHOU_SCHEDULE_MIN_LEAD_MS) {
    datePart = addBeijingDays(datePart, 1)
  }
  if (datePart > maxDate) datePart = maxDate
  return `${datePart}T${timePart}:00+08:00`
}

export function publishScheduleDateRange(platform: PublishInput['platform'] = 'douyin', now = Date.now()): { minDate: string; maxDate?: string } {
  if (platform === 'kuaishou') {
    return {
      minDate: toBeijingDate(now + KUAISHOU_SCHEDULE_MIN_LEAD_MS),
      maxDate: toBeijingDate(now + KUAISHOU_SCHEDULE_MAX_DAYS * DAY_MS),
    }
  }
  return { minDate: toBeijingDate(now + DOUYIN_SCHEDULE_MIN_LEAD_MS) }
}

export function publishScheduleError(scheduledAt: string | null, now = Date.now(), platform: PublishInput['platform'] = 'douyin'): string {
  if (scheduledAt === null) return ''
  const time = Date.parse(scheduledAt)
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:00\+08:00$/.test(scheduledAt) || !Number.isFinite(time)
    || new Date(time + 8 * 3600000).toISOString().slice(0, 16) !== scheduledAt.slice(0, 16)) return '请选择有效的定时发布时间。'
  if (platform === 'kuaishou') {
    if (time < now + KUAISHOU_SCHEDULE_MIN_LEAD_MS) return '快手定时发布时间至少需要在当前时间 1 小时后。'
    const maxDate = toBeijingDate(now + KUAISHOU_SCHEDULE_MAX_DAYS * DAY_MS)
    if (scheduledAt.slice(0, 10) > maxDate) return `快手定时发布日期不能超过今天起 12 天内（最晚可选 ${maxDate}），请调整日期。`
    return ''
  }
  return time < now + DOUYIN_SCHEDULE_MIN_LEAD_MS ? '定时发布时间至少需要在当前时间两小时后。' : ''
}

export function publishTagsError(tags: string): string {
  if (!tags.trim()) return ''
  if ([...tags].length > 500) return '发布标签最多 500 字。'
  const invalid = tags.trim().split(/\s+/).find(tag => !/^#[\p{L}\p{N}_]+$/u.test(tag))
  return invalid ? `标签「${invalid}」格式无效：请使用空格分隔的 #标签（仅含中英文、数字或下划线）。` : ''
}
