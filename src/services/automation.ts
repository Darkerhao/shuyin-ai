import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'
import type { CoverConfig } from '../types/cover'
import type { AudioSourceInput } from '../types/audio'
import type { BackgroundMusic, StaticVideoConfig, VideoMode, VideoTheme } from '../types/video'
import { coverPng, decodeBackground } from './coverRenderer'
import { releaseObjectUrl } from '../lib/objectUrl'
import { readBackground } from './covers'
import { playVoiceReminder } from './voiceReminders'

export type AutomationPublishDelivery = 'pool' | 'upload' | 'submit'
export interface AutomationInput {
  backgroundMusic?: BackgroundMusic
  projectId: string
  source: AudioSourceInput
  textProviderId: string
  imageProviderId: string
  format: 'deep_dive' | 'brief'
  requestKey: string
  theme?: VideoTheme
  videoMode?: VideoMode
  videoSubtitle?: StaticVideoConfig['subtitle']
  coverTextMode?: CoverConfig['textMode']
  coverTemplateId?: CoverConfig['templateId'] | null
  coverFooter?: string
  detailedInk?: boolean
  collectionName?: string | null
  allowDownload?: boolean
  publishMode?: 'immediate' | 'scheduled'
  scheduledAt?: string | null
  scheduleFromRunId?: string | null
  publishDelivery?: AutomationPublishDelivery
  bindAccount?: boolean
}
export interface AutomationRun {
  id: string
  chapterId?: string | null
  projectId: string
  input: { workflowVersion: number; title: string; author: string; chapterSource?: { chapterTitle: string }; selection: AutomationInput; account?: AutomationAccount | null; textProvider?: { name: string; modelName: string }; imageProvider?: { name: string; modelName: string } }
  status: 'queued' | 'running' | 'paused' | 'waiting_user' | 'awaiting_publish' | 'completed' | 'cancelled'
  stage: string
  runId: number
  error: string
  audioJobId: string | null
  videoJobId: string | null
  writingTaskId: string | null
  durationTaskId: string | null
  contentCheckTaskId: string | null
  contentCheckWarnings: string[]
  writingVersionId: string | null
  finalWritingVersionId: string | null
  actualDurationSeconds: number | null
  landscapeTaskId: string | null
  portraitTaskId: string | null
  widescreenTaskId: string | null
  coverImages?: { stage: string; status: string; error: string }[]
  audioStatus?: string | null
  landscapeCoverId: string | null
  portraitCoverId: string | null
  widescreenCoverId: string | null
  publishTaskId: string | null
  createdAt: string
  updatedAt: string
}
export interface AutomationAccount { id: string | null; name: string; key: string }
export const isActiveAutomationRun = (run: Pick<AutomationRun, 'status'>) => !['completed', 'cancelled'].includes(run.status)
export const isProductionQueueRun = (run: Pick<AutomationRun, 'status'>) => ['running', 'paused', 'waiting_user', 'queued'].includes(run.status)
export const occupiesProductionSlot = (run: Pick<AutomationRun, 'status'>) => ['running', 'paused', 'waiting_user'].includes(run.status)
export const isAwaitingPublishRun = (run: Pick<AutomationRun, 'status'>) => run.status === 'awaiting_publish'
export const automationRuns = ref<AutomationRun[]>([])
export const automationError = ref('')
export const automationConsent = ref(false)
export const automationAccount = ref<AutomationAccount | null>(null)
export const getAutomationAccountReuse = () => invoke<boolean>('automation_account_reuse')
export const setAutomationAccountReuse = (enabled: boolean) => invoke<void>('set_automation_account_reuse', { enabled })
export const stages: Record<string, string> = {
  video_prepare: '准备字幕与分镜（旧流程）',
  duration: '准备创作', writing: '生成完整创作方案', audio: '按本次方案制作音频', transcript: '识别并校对实际字幕', content_check: '核对文案与实际音频',
  landscape_image: '生成横版封面图片', landscape_cover: '导出横版封面', portrait_image: '生成竖版封面图片',
  portrait_cover: '导出竖版封面', widescreen_image: '生成16:9宽屏封面图片', widescreen_cover: '导出16:9宽屏封面', storyboard: '根据实际字幕生成分镜', render: '渲染成片', publishing: '上传并填写抖音',
}
export const startAutomation = (input: AutomationInput) => invoke<AutomationRun>('start_automation', { input })
export const controlAutomation = (id: string, action: 'pause' | 'resume' | 'cancel' | 'retry') => invoke<AutomationRun>('control_automation', { id, action })
export function prepareAccount() {
  automationAccount.value = null
  return invoke<AutomationAccount>('prepare_automation_account')
}
export async function confirmAccount(expected: AutomationAccount) {
  automationAccount.value = null
  const confirmed = await invoke<AutomationAccount>('confirm_automation_account', { expected })
  automationAccount.value = confirmed
  return confirmed
}

let refreshing: Promise<void> | null = null
function reconcileRuns(previous: AutomationRun[], next: AutomationRun[]) {
  const byId = new Map(previous.map(item => [item.id, item]))
  const rows = next.map(item => {
    const old = byId.get(item.id)
    return old && JSON.stringify(old) === JSON.stringify(item) ? old : item
  })
  return rows.length === previous.length && rows.every((item, index) => item === previous[index]) ? previous : rows
}
export function refreshAutomation(): Promise<void> {
  if (refreshing) return refreshing
  refreshing = invoke<AutomationRun[]>('automation_snapshot').then(runs => {
    for (const run of runs) {
      const previous = automationRuns.value.find(item => item.id === run.id)
      // Only announce a live transition; loading saved tasks must not replay old problems.
      const needsAttention = run.status === 'waiting_user' || (run.status === 'paused' && !!run.error)
      if (previous && needsAttention && (previous.status !== run.status || previous.runId !== run.runId || previous.error !== run.error)) {
        playVoiceReminder('attention')
      }
    }
    const reconciled = reconcileRuns(automationRuns.value, runs)
    if (reconciled !== automationRuns.value) automationRuns.value = reconciled
    automationError.value = ''
  })
    .catch(() => { automationError.value = '自动流程状态读取失败，请稍后刷新。' })
    .finally(() => { refreshing = null })
  return refreshing
}

const coverSlots = { landscape_cover: 'landscapeCoverId', portrait_cover: 'portraitCoverId', widescreen_cover: 'widescreenCoverId' } as const
const rendering = new Set<string>()
export async function renderAutomationCover(run: AutomationRun): Promise<void> {
  const slot = coverSlots[run.stage as keyof typeof coverSlots]
  if (run.status !== 'running' || !slot || run[slot]) return
  const key = `${run.id}:${run.runId}:${run.stage}`
  if (rendering.has(key)) return
  rendering.add(key)
  let backgroundSrc: string | undefined
  try {
    const config = await invoke<CoverConfig>('automation_cover', { id: run.id })
    if (!config.backgroundAssetId) throw new Error('背景尚未就绪。')
    const background = await decodeBackground(await readBackground(run.projectId, config.backgroundAssetId))
    backgroundSrc = background.src
    const png = await coverPng(config, background)
    await invoke<void>('complete_automation_cover', { id: run.id, runId: run.runId, stage: run.stage, png })
  } catch (cause) {
    const detail = cause instanceof Error && cause.message.includes('过长，请精简文字')
      ? { layoutError: cause.message + '已保留背景，可停止流程后到封面工坊调整并导出。' } : {}
    await invoke<void>('fail_automation_cover', { id: run.id, runId: run.runId, stage: run.stage, ...detail }).catch(() => { automationError.value = '封面导出状态保存失败，请暂停并检查原流程。' })
  } finally {
    releaseObjectUrl(backgroundSrc)
    rendering.delete(key)
  }
}
