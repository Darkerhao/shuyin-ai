import visualCatalog from '../../src-tauri/video/visual-catalog.json'
import themeCatalog from '../../src-tauri/video/themes.json'
import sceneKits from '../../src-tauri/video/scene-kits.json'
import type { CoverText } from './cover'

export { visualCatalog }
export const videoThemes = themeCatalog
export type VideoTheme = keyof typeof videoThemes | 'ink'
type KitObject = { [K in keyof typeof sceneKits]: keyof typeof sceneKits[K]['objects'] }[keyof typeof sceneKits]
export const videoObjects = Object.assign({}, visualCatalog.objects, ...Object.values(sceneKits).map(kit => kit.objects)) as typeof visualCatalog.objects & Record<KitObject, string>
export const themeObjects = (theme: VideoTheme = 'classic'): Partial<typeof videoObjects> => ({ ...(sceneKits[theme as keyof typeof sceneKits]?.objects ?? {}), ...visualCatalog.objects })
export const themeActions = (theme: VideoTheme, object: keyof typeof videoObjects) =>
  sceneKits[theme as keyof typeof sceneKits]?.webgl && !Object.hasOwn(visualCatalog.objects, object)
    ? { draw: visualCatalog.actions.draw, check: visualCatalog.actions.check, cross: visualCatalog.actions.cross }
    : visualCatalog.actions
export const videoThemeLabel = (theme: VideoTheme = 'classic') => theme === 'ink' ? '水墨宣纸（历史主题）' : videoThemes[theme]
export interface VideoBeat {
  cue: number
  object: keyof typeof videoObjects
  action: keyof typeof visualCatalog.actions
  label: string
}
export interface VideoSettings { engineRoot: string; nodePath: string; pythonPath: string; modelPath: string }
export interface VideoEnvironmentItem { id: 'node' | 'engine' | 'ffmpeg' | 'browser' | 'fonts' | 'python' | 'model'; status: 'ok' | 'error' | 'skipped'; version: string; path: string; detail: string }
export interface VideoEnvironmentReport { settings: VideoSettings; items: VideoEnvironmentItem[] }
export interface VideoCue { start: number; end: number; text: string }
export interface VideoSceneRevisionInput { jobId: string; runId: number; providerId: string; sceneIndex: number; subtitles: string; scenes: VideoScene[]; instruction: string }
export interface VideoSceneImage {
  assetId: string; source: string; rights: string; creator?: string
  fit: 'contain' | 'cover'; x: number; y: number; sha256?: string
}
export interface VideoScene {
  first: number; last: number; kind: keyof typeof visualCatalog.kinds | 'book' | 'quote' | 'flow' | 'timeline'; title: string
  environment?: keyof typeof visualCatalog.environments
  framing?: keyof typeof visualCatalog.framings
  beats?: VideoBeat[]
  labels?: string[]
  image?: VideoSceneImage
  painting?: { description: string; motion: 'static' | 'push_in' | 'pull_out' | 'pan_left' | 'pan_right'; taskId?: string }
}
export interface VideoSubtitleReview {
  promptVersion: string; completed: number
  reference: { book: string; author: string; opening: string; ending: string }
}
export type VideoMode = 'animation' | 'static'
export interface StaticVideoConfig {
  coverText?: CoverText
  background: { assetId: string; sha256: string; fit: 'cover' | 'contain' }
  subtitle: { fontSize: number; position: 'bottom' | 'center'; textColor?: string; effectColor?: string; style?: 'outline' | 'shadow' | 'box' | 'plain'; bold?: boolean }
}
export const warmWhite = '#f5f3ee'
export const emptyStaticConfig = (): StaticVideoConfig => ({
  background: { assetId: '', sha256: '', fit: 'cover' },
  subtitle: { fontSize: 72, position: 'bottom', textColor: warmWhite, style: 'shadow' },
})
export const videoModeLabel = (plan: VideoPlan) => plan.mode === 'static' ? '静态图文' : videoThemeLabel(plan.theme)
export const videoStatusLabel = (job: VideoJob) => job.plan.mode === 'static' && job.status === 'awaiting_confirmation' ? '等待确认画面与字幕' : videoStatuses[job.status]
export interface BackgroundMusic { assetId: string; sha256: string; volume: number }
export interface VideoPlan { backgroundMusic?: BackgroundMusic; mode?: VideoMode; staticConfig?: StaticVideoConfig; title: string; audioSha256: string; duration: number; cues: VideoCue[]; scenes: VideoScene[]; theme?: VideoTheme; imageProviderId?: string; subtitleReview?: VideoSubtitleReview }
export interface VideoProgress {
  startedAt: number; stage: string; phase: string; completed: number; total: number
  cueCount: number; preview: VideoCue[]
  unit?: 'frames' | 'seconds' | 'cues' | null; speed?: number | null; updatedAt?: number
}
export interface VideoPreview { start: number; end: number; signature: string; scenes: number[] }
export interface VideoJob {
  chapterId?: string | null
  id: string; projectId: string; audioAssetId: string | null; sourceSubtitleId: string | null; providerId: string | null
  status: 'draft' | 'running' | 'awaiting_confirmation' | 'succeeded' | 'failed' | 'cancelled'
  stage: string; runId: number; plan: VideoPlan; error: string
  subtitleAssetId: string | null; videoAssetId: string | null; createdAt: string; updatedAt: string
  progress?: VideoProgress | null
  preview?: VideoPreview | null
  draftUpdatedAt?: string | null
}
export const videoStatuses: Record<VideoJob['status'], string> = { draft: '待开始', running: '制作中', awaiting_confirmation: '等待确认分镜', succeeded: '成片已保存', failed: '处理失败', cancelled: '已停止' }
export const videoStages: Record<string, string> = { layout_ready: '画面与字幕待确认', preparing: '检查音频与运行环境', transcribing: '识别原声字幕', proofreading: 'AI 校对原声字幕', transcript_ready: '字幕已就绪，自动流程正在准备文案和封面', storyboard: '生成分镜', painting: '逐镜绘制精细水墨画作', previewing: '渲染原声试片', rendering: '绘制画面与合入原声', validating: '校验成片并归档', complete: '制作完成' }
