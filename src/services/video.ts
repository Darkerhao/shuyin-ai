import type { Asset } from '../types/project'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type { BackgroundMusic, StaticVideoConfig, VideoMode, VideoCue, VideoEnvironmentReport, VideoJob, VideoScene, VideoSceneRevisionInput, VideoSettings, videoThemes } from '../types/video'

export const settings = () => invoke<VideoSettings>('video_settings')
export const saveSettings = (settings: VideoSettings) => invoke<void>('save_video_settings', { settings })
export const checkEnvironment = (settings: VideoSettings, needsTranscription: boolean, mode?: VideoMode) => invoke<VideoEnvironmentReport>('check_video_environment', { settings, needsTranscription, ...(mode ? { mode } : {}) })
export const listJobs = (projectId: string, chapterId: string | null = null, jobId?: string) => invoke<VideoJob[]>('list_video_jobs', { projectId, ...(jobId ? { jobId } : {}), ...(chapterId ? { chapterId } : {}) })
export const startJob = (projectId: string, audioAssetId: string, providerId: string, subtitleAssetId: string | null, chapterId: string | null = null, theme: keyof typeof videoThemes = 'classic', staticConfig?: StaticVideoConfig, backgroundMusic?: BackgroundMusic | null) => invoke<VideoJob>('start_video_job', { input: { projectId, audioAssetId, providerId, subtitleAssetId, theme, ...(backgroundMusic ? { backgroundMusic } : {}), ...(staticConfig ? { mode: 'static', staticConfig } : {}), ...(chapterId ? { chapterId } : {}) } })
export const continueJob = (id: string, render: boolean, providerId: string | null, proofread?: boolean) => invoke<VideoJob>('continue_video_job', { id, render, providerId, ...(proofread ? { proofread } : {}) })
export const previewJob = (id: string, firstScene: number, seconds: number, firstCue?: number) => invoke<VideoJob>('preview_video_job', { id, request: { firstScene, seconds, ...(firstCue !== undefined ? { firstCue } : {}) } })
export const previewSource = async (projectId: string, id: string, runId: number, scene?: number) => convertFileSrc(await invoke<string>('video_preview_media', { projectId, id, runId, scene: scene ?? null }))
export const cancelJob = (id: string) => invoke<void>('cancel_video_job', { id })
export const savePlan = (id: string, subtitles: string, scenes: VideoScene[], staticConfig?: StaticVideoConfig, backgroundMusic?: BackgroundMusic | null) => invoke<void>('save_video_plan', { id, subtitles, scenes, backgroundMusic: backgroundMusic ?? null, ...(staticConfig ? { staticConfig } : {}) })
export const startSceneRevision = (input: VideoSceneRevisionInput) => invoke<string>('start_video_scene_revision', { input })
export const executeSceneRevision = (id: string) => invoke<VideoScene>('execute_video_scene_revision', { id })
export const subtitles = (id: string) => invoke<string>('video_subtitles', { id })
export const originalCues = (id: string) => invoke<VideoCue[]>('original_video_cues', { id })
export const exportSubtitles = (id: string) => invoke<string>('export_video_subtitles', { id })
export const chooseRuntimePath = (directory: boolean) => open({ title: directory ? '选择独立引擎或本地模型目录' : '选择 Node / Python 可执行文件', directory, multiple: false, ...(directory ? {} : { filters: [{ name: 'Windows 程序', extensions: ['exe'] }] }) })

export const chooseImage = () => open({ title: '导入本书视频图片', multiple: false, filters: [{ name: '静态图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] })
export const chooseSubtitle = () => open({ title: '导入原声字幕', multiple: false, filters: [{ name: 'SRT 字幕', extensions: ['srt'] }] })
export const importImage = (projectId: string, path: string, chapterId: string | null = null) => invoke<string>('import_video_image', { projectId, path, ...(chapterId ? { chapterId } : {}) })
export const readImage = (projectId: string, assetId: string) => invoke<ArrayBuffer>('read_video_image', { projectId, assetId })
export const videoCoverText = (projectId: string, assetId: string, chapterId: string | null) => invoke<NonNullable<StaticVideoConfig['coverText']> | null>('video_cover_text', { projectId, assetId, chapterId })
export const startIllustration = (projectId: string, providerId: string, description: string, chapterId: string | null = null) => invoke<string>('start_video_illustration', { input: { projectId, providerId, description, width: 1920, height: 1080, ...(chapterId ? { chapterId } : {}) } })
export const executeIllustration = (id: string) => invoke<Asset>('execute_video_illustration', { id })
