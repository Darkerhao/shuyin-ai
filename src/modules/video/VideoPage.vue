<script setup lang="ts">
import { useWorkflow } from '../../composables/useWorkflow'
import { belongsToChapter, chapterIdFromQuery, chapterQuery } from '../../types/chapter'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, RouterLink, useRoute } from 'vue-router'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import OperationFeedback from '../../components/OperationFeedback.vue'
import VideoThemePicker from '../../components/VideoThemePicker.vue'
import VideoJobProgress from './VideoJobProgress.vue'
import VideoMusicSettings from '../../components/VideoMusicSettings.vue'
import VideoSubtitleEditor from './VideoSubtitleEditor.vue'
import VideoSetupPanel from './VideoSetupPanel.vue'
import VideoStoryboardPanel from './VideoStoryboardPanel.vue'
import VideoPreviewPanel from './VideoPreviewPanel.vue'
import { revealInScroller } from '../../lib/scroll'
import VideoSceneRevision from './VideoSceneRevision.vue'
import { initialPosition, subtitleClock, subtitleRows, type VideoEditorDraft } from './subtitles'
import { inspectStoryboard } from './storyboard'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useOperation } from '../../composables/useOperation'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { requestConfirmation } from '../../composables/useConfirmation'
import { readDraft, saveDraft } from '../../services/drafts'
import { getChapter, getProject, isDesktop, linkAsset, listAssets, listMusicAssets, mediaSource, openAsset, openProjectDirectory } from '../../services/projects'
import { listProviders } from '../../services/ai'
import * as api from '../../services/video'
import type { Asset } from '../../types/project'
import type { ModelProvider } from '../../types/ai'
import { emptyStaticConfig, videoStatusLabel, videoModeLabel, videoThemes, type BackgroundMusic, type VideoMode, type VideoCue, type VideoJob, type VideoScene, type VideoSceneRevisionInput, type VideoSettings } from '../../types/video'

const props = defineProps<{ id: string }>()
const route = useRoute()
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const desktop = isDesktop()
const { busy: operationBusy, error, message, run } = useOperation()
const imageWorking = ref(false)
const musicWorking = ref(false)
const environmentWorking = ref(false)
const sceneRevision = ref<VideoSceneRevisionInput>()
const busy = computed(() => operationBusy.value || musicWorking.value || imageWorking.value || environmentWorking.value || !!sceneRevision.value)
const title = ref('')
const loaded = ref(false)
const assets = ref<Asset[]>([])
const musicAssets = ref<Asset[]>([])
const providers = ref<ModelProvider[]>([])
const imageProviders = ref<ModelProvider[]>([])
const jobs = ref<VideoJob[]>([])
const selectedId = ref('')
const audioId = ref('')
const providerId = ref('')
const subtitleId = ref('auto')
const mode = ref<VideoMode>('animation')
const newStaticConfig = ref(emptyStaticConfig())
const staticConfig = ref(emptyStaticConfig())
const newBackgroundMusic = ref<BackgroundMusic | null>(null)
const backgroundMusic = ref<BackgroundMusic | null>(null)
const theme = ref<keyof typeof videoThemes>('classic')
const config = ref<VideoSettings>({ engineRoot: '', nodePath: '', pythonPath: '', modelPath: '' })
const savedConfig = ref('')
const subtitleText = ref('')
const scenes = ref<VideoScene[]>([])
const savedEditor = ref('')
const editorJobId = ref('')
const draftReady = ref(false)
const position = ref(initialPosition())
const originalCues = ref<VideoCue[]>([])
const originalError = ref('')
const subtitleEditor = ref<InstanceType<typeof VideoSubtitleEditor>>()
const activeSection = ref<'subtitles' | 'storyboard' | 'preview'>('subtitles')
const playbackCue = ref(-1)
const playbackScene = computed(() => scenes.value.findIndex(scene => playbackCue.value >= scene.first && playbackCue.value <= scene.last))
async function onPlayback(index: number, follow: boolean) {
  playbackCue.value = index
  if (!follow || playbackScene.value < 0) return
  await nextTick()
  const row = globalThis.document.getElementById(`video-scene-${playbackScene.value}`)
  revealInScroller(row)
}
const videoUrl = ref('')
const previewUrl = ref('')
const previewFrames = ref<{ sceneIndex: number; src: string }[]>([])
const previewFirstScene = ref('0')
const previewSeconds = ref('30')
const mediaError = ref('')
const progressError = ref('')
const jobPanel = ref<globalThis.HTMLElement>()
const selected = computed(() => jobs.value.find(job => job.id === selectedId.value))
const staticMode = computed(() => selected.value?.plan.mode === 'static')
const selectedTheme = computed(() => selected.value ? videoModeLabel(selected.value.plan) : '')
const currentCues = computed(() => subtitleRows(subtitleText.value))
function staticConfigValid({ background, coverText, subtitle }: ReturnType<typeof emptyStaticConfig>) {
  return !!background.assetId && (!coverText || !!coverText.title.trim())
    && Number.isInteger(subtitle.fontSize) && subtitle.fontSize >= 48 && subtitle.fontSize <= 120
}
const previewStarts = computed(() => staticMode.value ? [{ value: '-1', label: '从视频开头开始' }, ...currentCues.value.map((cue, index) => ({ value: String(index), label: `第 ${index + 1} 句 · ${cue.text}` }))] : scenes.value.map((scene, index) => ({ value: String(index), label: `第 ${index + 1} 镜 · ${scene.title}` })))
const { snapshot } = useWorkflow()
const activeJob = computed(() => jobs.value.find(job => job.status === 'running'))
const running = computed(() => !!activeJob.value)
const workflowJob = computed(() => snapshot.value.resume.find(task => task.projectId === props.id && belongsToChapter(task, chapterId.value) && task.kind === 'video' && !task.stage.startsWith('video_')))
const audios = computed(() => assets.value.filter(a => a.assetType === 'audio' && a.existsStatus === 'available'))
const subtitles = computed(() => assets.value.filter(a => a.assetType === 'subtitle' && /\.srt$/i.test(a.originalName) && a.existsStatus === 'available'))
const editable = computed(() => selected.value && editorJobId.value === selected.value.id && !['running', 'succeeded'].includes(selected.value.status))
const legacyPlan = computed(() => scenes.value.some(scene => !scene.beats?.length && !scene.image && !scene.painting))
const paintingsReady = computed(() => !selected.value?.plan.imageProviderId || (scenes.value.length > 0 && scenes.value.every((scene, i) => !!scene.painting && !!scene.image && scene.painting.description === selected.value?.plan.scenes[i]?.painting?.description)))
const completePlan = computed(() => staticMode.value ? currentCues.value.length > 0 && staticConfigValid(staticConfig.value) : scenes.value.length > 0 && !legacyPlan.value && scenes.value.at(-1)!.last + 1 === selected.value?.plan.cues.length)
const paintingsOnly = computed(() => !!selected.value?.plan.imageProviderId && completePlan.value && scenes.value.every(scene => !!scene.painting))
const storyboardNotes = computed(() => selected.value && !staticMode.value ? inspectStoryboard({ ...selected.value.plan, scenes: scenes.value }) : [])
const sceneSnapshot = computed(() => JSON.stringify(scenes.value))
const editorValue = () => JSON.stringify([subtitleText.value, sceneSnapshot.value, backgroundMusic.value, ...(staticMode.value ? [staticConfig.value] : [])])
const jobLabel = (job: VideoJob) => `${videoStatusLabel(job)} · ${videoModeLabel(job.plan)} · ${job.createdAt ? new Date(job.createdAt).toLocaleString() : job.id}`
const dirty = computed(() => loaded.value && !!editable.value && savedEditor.value !== editorValue())
const draftContent = computed<VideoEditorDraft>(() => ({ backgroundMusic: backgroundMusic.value, subtitles: subtitleText.value, scenes: sceneSnapshot.value, position: position.value, ...(staticMode.value ? { staticConfig: staticConfig.value } : {}) }))
const autosave = useEditorDraft(() => selectedId.value, 'video', draftContent, () => String(selected.value?.runId), dirty, draftReady, canPrepareLeave, true)
const configDirty = computed(() => loaded.value && savedConfig.value !== JSON.stringify(config.value))
const createBlockReason = computed(() => {
  if (running.value) return '当前有视频任务正在运行，完成后即可新建任务。'
  if (!audioId.value) return '请先选择本书可用音频。'
  if (mode.value === 'animation' && !providerId.value) return '请先选择已启用的文本模型。'
  if (mode.value === 'static' && !staticConfigValid(newStaticConfig.value)) return '请检查背景图、蓝金主标题和字幕字号（48—120 整数）。'
  if (!config.value.engineRoot || !config.value.nodePath) return '请先展开下方运行环境，填写 Frametell 引擎目录与 Node 程序并保存。'
  return ''
})
const renderBlockReason = computed(() => {
  if (running.value) return '当前任务正在运行，完成后即可继续。'
  if (!paintingsReady.value) return '水墨画作尚未全部完成，请先在上方继续准备画作。'
  if (!completePlan.value) return staticMode.value ? '请检查字幕、背景图、蓝金主标题和字幕字号（48—120 整数）。' : '当前分镜尚未完整覆盖全部字幕，请先继续准备或重新生成分镜。'
  return ''
})
const previewKey = computed(() => selected.value?.preview && !dirty.value ? `${props.id}:${selected.value.id}:${selected.value.runId}:${selected.value.preview.signature}` : '')
let disposed = false
let polling = false
let timer: ReturnType<typeof globalThis.setInterval> | undefined

function canPrepareLeave() {
  if (configDirty.value || busy.value) { error.value = '请先保存运行环境或等待当前操作完成，再离开视频制作。'; return false }
  return true
}
async function canLeave() {
  if (!canPrepareLeave()) return false
  try { await autosave.flush(); return true } catch { return false }
}
onBeforeRouteLeave(canLeave)
onBeforeRouteUpdate((to, from) => (to.params.id === from.params.id && to.query.job === from.query.job && to.query.chapter === from.query.chapter) || canLeave())

async function adopt(job: VideoJob | undefined, restoreDraft = true) {
  draftReady.value = false
  editorJobId.value = ''
  autosave.reset()
  position.value = initialPosition(); originalCues.value = []; originalError.value = ''
  if (!job) { subtitleText.value = ''; scenes.value = []; savedEditor.value = editorValue(); return }
  const projectId = props.id
  const [text, draft] = await Promise.all([api.subtitles(job.id), restoreDraft && !['running', 'succeeded'].includes(job.status) ? readDraft<Partial<VideoEditorDraft>>(job.id, 'video') : null])
  if (disposed || selectedId.value !== job.id || projectId !== props.id) return
  subtitleText.value = text
  scenes.value = JSON.parse(JSON.stringify(job.plan.scenes))
  backgroundMusic.value = job.plan.backgroundMusic ? { ...job.plan.backgroundMusic } : null
  staticConfig.value = job.plan.staticConfig ? JSON.parse(JSON.stringify(job.plan.staticConfig)) : emptyStaticConfig()
  savedEditor.value = editorValue()
  if (draft && draft.basedOn === String(job.runId)) {
    subtitleText.value = typeof draft.content.subtitles === 'string' ? draft.content.subtitles : text
    if (typeof draft.content.scenes === 'string') scenes.value = JSON.parse(draft.content.scenes)
    position.value = draft.content.position ?? initialPosition()
    if (Object.hasOwn(draft.content, 'backgroundMusic')) backgroundMusic.value = draft.content.backgroundMusic ?? null
    if (job.plan.mode === 'static' && draft.content.staticConfig) staticConfig.value = draft.content.staticConfig
    autosave.status.value = typeof draft.content.scenes === 'string' ? '已恢复上次暂存的编辑位置和内容' : '已恢复上次暂存的编辑位置'
  }
  editorJobId.value = job.id
  if (job.plan.cues.length) {
    try {
      const cues = await api.originalCues(job.id)
      if (!disposed && selectedId.value === job.id && projectId === props.id) originalCues.value = cues
    } catch (cause) {
      if (!disposed && selectedId.value === job.id && projectId === props.id) originalError.value = String(cause)
    }
  }
  await nextTick()
  if (disposed || selectedId.value !== job.id || projectId !== props.id) return
  draftReady.value = !!editable.value
  if (draft) {
    if (position.value.section === 'scene') focusScene(position.value.index)
    else subtitleEditor.value?.restorePosition()
  }
  return !!draft
}
function put(job: VideoJob) { jobs.value = [job, ...jobs.value.filter(j => j.id !== job.id)]; selectedId.value = job.id }
const load = () => run(async () => {
  loaded.value = false; draftReady.value = false
  const projectId = props.id
  const [book, files, models, settings, history, chapter, musicFiles] = await Promise.all([getProject(props.id), listAssets(props.id, chapterId.value), listProviders(), api.settings(), api.listJobs(props.id, chapterId.value), chapterId.value ? getChapter(props.id, chapterId.value) : null, listMusicAssets(props.id)])
  if (disposed || projectId !== props.id) return
  if (route.query.job && !history.some(job => job.id === route.query.job)) throw new Error('视频任务不属于当前书籍或章节，请从对应成果入口打开。')
  if (route.query.audio && !files.some(asset => asset.id === route.query.audio && asset.assetType === 'audio')) throw new Error('音频不属于当前书籍或章节，请选择本章音频。')
  title.value = chapter ? `${book.title} · ${chapter.title}` : book.title; assets.value = files; providers.value = models.filter(p => p.modelKind === 'text' && p.isEnabled)
  musicAssets.value = musicFiles
  imageProviders.value = models.filter(p => p.modelKind === 'image' && p.isEnabled)
  config.value = settings; savedConfig.value = JSON.stringify(settings)
  jobs.value = history
  const recentDraft = history.filter(j => j.draftUpdatedAt).sort((a, b) => b.draftUpdatedAt!.localeCompare(a.draftUpdatedAt!))[0]
  selectedId.value = history.find(j => j.id === route.query.job)?.id ?? recentDraft?.id ?? history[0]?.id ?? ''
  audioId.value = audios.value.find(a => a.id === route.query.audio)?.id ?? audios.value[0]?.id ?? ''
  restoreProvider(selected.value)
  mode.value = selected.value?.plan.mode ?? 'animation'
  newBackgroundMusic.value = selected.value?.plan.backgroundMusic ? { ...selected.value.plan.backgroundMusic } : null
  newStaticConfig.value = selected.value?.plan.staticConfig ? JSON.parse(JSON.stringify(selected.value.plan.staticConfig)) : emptyStaticConfig()
  const restored = await adopt(selected.value)
  loaded.value = true
  await nextTick()
  if (restored) {
    if (position.value.section === 'scene') focusScene(position.value.index)
    else subtitleEditor.value?.restorePosition()
  }
})
let requestedJob: string | null | undefined
function syncHistory() {
  requestedJob = null
  void poll()
}
async function poll() {
  if (!loaded.value || polling || busy.value || disposed || globalThis.document.hidden) return
  // A null request reconciles the entire history when the window becomes visible again.
  const jobId = requestedJob === undefined ? activeJob.value?.id : requestedJob
  if (jobId === undefined) return
  requestedJob = undefined
  const projectId = props.id
  const scope = chapterId.value
  polling = true
  try {
    const previous = selected.value
    const history = await api.listJobs(projectId, scope, jobId ?? undefined)
    if (disposed || projectId !== props.id || scope !== chapterId.value) return
    if (busy.value || previous !== selected.value) {
      if (requestedJob === undefined) requestedJob = jobId
      return
    }
    progressError.value = ''
    if (jobId === null) jobs.value = history
    else if (history[0]) {
      const index = jobs.value.findIndex(job => job.id === jobId)
      if (index < 0) jobs.value.unshift(history[0])
      else jobs.value[index] = history[0]
    }
    if (!previous && history.length) selectedId.value = history[0]!.id
    if (previous?.providerId !== selected.value?.providerId) restoreProvider(selected.value)
    if (previous?.status !== selected.value?.status || previous?.runId !== selected.value?.runId) {
      if (selected.value?.status === 'running') {
        draftReady.value = false
        autosave.reset()
        return
      }
      await adopt(selected.value)
      const files = await listAssets(projectId, chapterId.value)
      if (disposed || projectId !== props.id) return
      assets.value = files
      if (selected.value?.status === 'succeeded') message.value = '视频已保存，可直接播放或用于发布。'
      else if (selected.value?.preview) message.value = '试片已就绪，未登记为正式成片。请播放检查，再确认完整视频。'
    }
  } catch (cause) {
    if (requestedJob === undefined) requestedJob = jobId
    if (!disposed && projectId === props.id) progressError.value = String(cause)
  }
  finally { polling = false }
}
const choosePath = (key: keyof VideoSettings, directory: boolean) => run(async () => {
  const path = await api.chooseRuntimePath(directory)
  if (typeof path === 'string') config.value[key] = path
})
const saveConfig = () => run(async () => { await api.saveSettings(config.value); savedConfig.value = JSON.stringify(config.value); message.value = '视频运行环境已保存，可点击“一键检查环境”验证。' })
const begin = (sourceAudio: string, sourceSubtitle: string | null) => run(async () => {
  if (dirty.value || configDirty.value) throw new Error('请先保存或还原字幕、分镜和运行环境修改。')
  const job = await (mode.value === 'static'
    ? api.startJob(props.id, sourceAudio, '', sourceSubtitle, chapterId.value, theme.value, newStaticConfig.value, newBackgroundMusic.value)
    : api.startJob(props.id, sourceAudio, providerId.value, sourceSubtitle, chapterId.value, theme.value, undefined, newBackgroundMusic.value))
  put(job); await adopt(job)
  await nextTick()
  jobPanel.value?.scrollIntoView({ block: 'start' })
})
const create = () => begin(audioId.value, subtitleId.value === 'auto' ? null : subtitleId.value)
const importSubtitle = () => run(async () => {
  const path = await api.chooseSubtitle()
  if (typeof path !== 'string') return
  if (!/\.srt$/i.test(path)) throw new Error('请选择 SRT 格式字幕。')
  const id = await linkAsset(props.id, path, null, chapterId.value)
  assets.value = await listAssets(props.id, chapterId.value)
  subtitleId.value = id
})
const remake = () => { const job = selected.value; if (job?.audioAssetId && job.subtitleAssetId) return begin(job.audioAssetId, job.subtitleAssetId) }
const resume = (render: boolean) => run(async () => {
  if (!selected.value) return
  if (!render && !staticMode.value && !providerId.value && !paintingsOnly.value) throw new Error('请选择已启用的文本模型生成分镜。')
  if (configDirty.value) throw new Error('请先保存运行环境配置。')
  if (render) { await persistPlan(scenes.value); selected.value.preview = null }
  else if (dirty.value) {
    if (staticMode.value && currentCues.value.length) await persistPlan([])
    else throw new Error('字幕已修改，请先保存校对。')
  }
  await startSavedWork(() => api.continueJob(selected.value!.id, render, render || staticMode.value || !providerId.value ? null : providerId.value))
  await nextTick()
  jobPanel.value?.scrollIntoView({ block: 'start' })
})
const preview = () => run(async () => {
  if (!selected.value) return
  if (configDirty.value) throw new Error('请先保存运行环境配置。')
  await persistPlan(scenes.value)
  selected.value.preview = null
  await startSavedWork(() => staticMode.value
    ? api.previewJob(selected.value!.id, 0, Number(previewSeconds.value), Number(previewFirstScene.value) >= 0 ? Number(previewFirstScene.value) : undefined)
    : api.previewJob(selected.value!.id, Number(previewFirstScene.value), Number(previewSeconds.value)))
  await nextTick()
  jobPanel.value?.scrollIntoView({ block: 'start' })
})
async function refreshImages() { assets.value = await listAssets(props.id, chapterId.value) }
async function refreshMusic() {
  const [files, musicFiles] = await Promise.all([listAssets(props.id, chapterId.value), listMusicAssets(props.id)])
  assets.value = files; musicAssets.value = musicFiles
}
const reviseScene = (sceneIndex: number) => run(async () => {
  if (!selected.value || !editable.value || !completePlan.value || running.value || !providerId.value) return
  await autosave.flush()
  position.value = { ...position.value, section: 'scene', index: sceneIndex }
  sceneRevision.value = { jobId: selected.value.id, runId: selected.value.runId, providerId: providerId.value, sceneIndex, subtitles: subtitleText.value, scenes: JSON.parse(sceneSnapshot.value), instruction: '' }
})
function adoptScene(candidate: VideoScene) {
  const snapshot = sceneRevision.value
  if (!snapshot) return
  if (!editable.value || selected.value?.id !== snapshot.jobId || selected.value.runId !== snapshot.runId || subtitleText.value !== snapshot.subtitles || sceneSnapshot.value !== JSON.stringify(snapshot.scenes)) {
    error.value = '编辑内容或任务已变化，候选已过期，请重新生成这一镜。'
    sceneRevision.value = undefined
    return
  }
  scenes.value[snapshot.sceneIndex] = candidate
  sceneRevision.value = undefined
  message.value = `已采用第${snapshot.sceneIndex + 1}镜，其余分镜和字幕保留。请保存校对并查看试片。`
}
function focusScene(index: number) {
  activeSection.value = 'storyboard'
  position.value = { ...position.value, section: 'scene', index }
  const card = jobPanel.value?.querySelector<globalThis.HTMLElement>(`#video-scene-${index}`)
  card?.scrollIntoView?.({ block: 'nearest' })
  card?.querySelector('input')?.focus({ preventScroll: true })
}
function goToSection(section: 'subtitles' | 'storyboard' | 'preview') {
  activeSection.value = section
  const target = jobPanel.value?.querySelector<globalThis.HTMLElement>(`#video-workbench-${section}`)
  target?.scrollIntoView?.({ block: 'start' })
  target?.focus({ preventScroll: true })
}
function saveShortcut(event: globalThis.KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
    event.preventDefault()
    if (globalThis.document.querySelector('[role="dialog"], [role="alertdialog"]')) return
    if (loaded.value && editable.value && dirty.value && completePlan.value && !busy.value) void saveEditor()
  }
}
const regenerate = () => run(async () => {
  if (!selected.value) return
  if (!providerId.value) throw new Error('请选择已启用的文本模型生成分镜。')
  if (configDirty.value) throw new Error('请先保存运行环境配置。')
  if (scenes.value.length && !legacyPlan.value) {
    const accepted = await requestConfirmation(`将保存当前字幕并清空已有 ${scenes.value.length} 镜分镜重新生成，手工分镜调整不会保留；原音频和历史任务不受影响。确认继续？`, 'video-regenerate-storyboard')
    if (!accepted) return
  }
  await persistPlan([])
  selected.value.preview = null
  await startSavedWork(() => api.continueJob(selected.value!.id, false, providerId.value))
})
const proofread = () => run(async () => {
  if (!selected.value || !providerId.value) throw new Error('请先选择用于主动校对的文本模型。')
  if (configDirty.value) throw new Error('请先保存运行环境配置。')
  await persistPlan([])
  selected.value.preview = null
  await startSavedWork(() => api.continueJob(selected.value!.id, false, providerId.value, true))
})
const stop = () => run(async () => { if (selected.value) { await api.cancelJob(selected.value.id); message.value = '正在停止本任务的识别或渲染进程，原音频不受影响。' } })
function restoreProvider(job: VideoJob | undefined) {
  providerId.value = job
    ? providers.value.find(provider => provider.id === job.providerId)?.id ?? ''
    : providers.value.find(provider => provider.isDefault)?.id ?? providers.value[0]?.id ?? ''
}
const switchJob = (id: unknown) => run(async () => {
  await autosave.flush()
  selectedId.value = String(id)
  restoreProvider(selected.value)
  mode.value = selected.value?.plan.mode ?? 'animation'
  newBackgroundMusic.value = selected.value?.plan.backgroundMusic ? { ...selected.value.plan.backgroundMusic } : null
  if (selected.value?.plan.staticConfig) newStaticConfig.value = JSON.parse(JSON.stringify(selected.value.plan.staticConfig))
  await adopt(selected.value)
})
const resetEditor = () => run(async () => {
  await autosave.flush()
  draftReady.value = false
  try { await saveDraft(selectedId.value, 'video', null); await adopt(selected.value, false) }
  finally { draftReady.value = !!editable.value }
})
async function persistPlan(nextScenes: VideoScene[]) {
  await autosave.flush()
  draftReady.value = false
  try {
    if (staticMode.value) await api.savePlan(selectedId.value, subtitleText.value, [], staticConfig.value, backgroundMusic.value)
    else await api.savePlan(selectedId.value, subtitleText.value, nextScenes, undefined, backgroundMusic.value)
    scenes.value = nextScenes
    savedEditor.value = editorValue()
  } finally { await nextTick(); draftReady.value = !!editable.value }
}
async function startSavedWork(start: () => Promise<VideoJob>) {
  await autosave.flush()
  draftReady.value = false
  try { put(await start()) }
  finally { await nextTick(); draftReady.value = !!editable.value }
}
const saveEditor = () => run(async () => {
  if (!selected.value) return
  await persistPlan(scenes.value)
  selected.value.preview = null
  jobs.value = await api.listJobs(props.id, chapterId.value)
  await adopt(selected.value, false)
  await autosave.flush()
  message.value = staticMode.value ? '字幕和画面设置已保存，尚未启动渲染。' : '字幕和分镜校对已保存，尚未启动渲染。'
})
const exportSrt = () => run(async () => {
  if (!selected.value || dirty.value) throw new Error('请先保存字幕校对。')
  const id = await api.exportSubtitles(selected.value.id)
  jobs.value = await api.listJobs(props.id, chapterId.value)
  assets.value = await listAssets(props.id, chapterId.value)
  await openAsset(id, true)
  message.value = '已将当前保存的字幕导出为独立 SRT。'
})
const showAsset = (id: string, directory = false) => run(() => openAsset(id, directory))
const showDirectory = () => run(() => openProjectDirectory(props.id))

watch(() => selected.value?.videoAssetId, async id => {
  videoUrl.value = ''; mediaError.value = ''
  if (!id || !desktop) return
  try { const url = await mediaSource(props.id, id); if (!disposed && id === selected.value?.videoAssetId) videoUrl.value = url }
  catch (cause) { mediaError.value = `视频无法预览：${String(cause)}` }
})
watch(selectedId, () => { previewFirstScene.value = staticMode.value ? '-1' : '0' })
watch(previewKey, async (key, _previous, onCleanup) => {
  previewUrl.value = ''; previewFrames.value = []
  const job = selected.value
  if (!key || !job?.preview || !desktop) return
  let current = true
  onCleanup(() => { current = false })
  try {
    const [url, ...frames] = await Promise.all([
      api.previewSource(props.id, job.id, job.runId),
      ...job.preview.scenes.map(async sceneIndex => ({ sceneIndex, src: await api.previewSource(props.id, job.id, job.runId, sceneIndex) })),
    ])
    if (current && !disposed) { previewUrl.value = url; previewFrames.value = frames }
  } catch (cause) { if (current && !disposed) mediaError.value = `试片无法读取，请重新生成：${String(cause)}` }
})
watch(workflowJob, task => {
  if (!task) return
  const known = jobs.value.find(job => job.id === task.taskId)
  if (known && known.status === task.status && known.stage === task.stage) return
  requestedJob = task.taskId
  void poll()
})
watch(autosave.error, value => {
  if (value && selectedId.value) requestedJob = selectedId.value
})
watch(() => [props.id, route.query.job], () => { if (desktop) void load() })
onMounted(() => {
  globalThis.addEventListener('keydown', saveShortcut)
  if (desktop) {
    void load()
    globalThis.document.addEventListener('visibilitychange', syncHistory)
    timer = globalThis.setInterval(() => { void poll() }, 1500)
  }
})
onBeforeUnmount(() => {
  disposed = true
  globalThis.removeEventListener('keydown', saveShortcut)
  globalThis.document.removeEventListener('visibilitychange', syncHistory)
  if (timer) globalThis.clearInterval(timer)
})
</script>

<template>
  <div class="video-page grid min-w-0 grid-cols-1 gap-3">
    <div class="page-return-row min-w-0 max-[600px]:flex-col max-[600px]:items-start">
      <RouterLink
        class="back-link m-0 flex flex-wrap gap-1.5 font-mono text-xs leading-[18px] hover:text-[var(--video-accent)]"
        :to="{ path: `/projects/${id}/covers`, query: chapterQuery(chapterId) }"
      >
        <AppIcon name="back" />返回封面工坊<span v-if="title"> · {{ title }}</span>
      </RouterLink>
      <Button
        variant="outline"
        size="sm"
        class="font-mono max-[600px]:self-end [&_svg]:text-[var(--video-accent)]"
        :disabled="busy || !loaded"
        @click="showDirectory"
      >
        <AppIcon name="folder" />打开书籍目录
      </Button>
    </div>
    <header class="compact-heading">
      <div class="flex flex-wrap items-center gap-3">
        <h1>
          视频制作
        </h1>
        <Badge
          v-if="loaded"
          variant="outline"
          class="rounded-full border-[var(--video-border)] bg-[var(--video-surface)] px-2.5 py-0.5 font-mono text-xs font-normal leading-4 text-[var(--video-accent)]"
        >
          {{ config.engineRoot && config.nodePath ? 'Frametell · 已配置路径' : '视频环境待配置' }}
        </Badge>
      </div>
      <p class="muted mt-1 mb-0 text-sm leading-5">
        选择动画或静态图文，配上原声与字幕，制作完整的视频。
      </p>
    </header>
    <ProjectNavigation
      :id="id"
      :editing="dirty"
      :busy="!loaded || busy"
      :task-status="activeJob?.id"
    />
    <OperationFeedback
      :error="error || autosave.error.value"
      :message="message"
      @dismiss="message = ''"
    />
    <OperationFeedback :error="mediaError" />
    <VideoSceneRevision
      v-if="sceneRevision"
      :input="sceneRevision"
      :providers="providers"
      @adopt="adoptScene"
      @close="sceneRevision = undefined"
    />
    <p
      v-if="!desktop"
      class="notice"
    >
      请在桌面应用中制作视频。
    </p>
    <template v-else-if="!loaded">
      <PageLoading
        :open="busy"
        label="正在读取视频制作…"
      />
      <Button
        v-if="!busy"
        @click="load"
      >
        <AppIcon name="refresh" />重新读取
      </Button>
    </template>
    <div
      v-else
      class="video-workspace grid min-w-0 grid-cols-1 gap-5 [&_.muted]:m-0 [&_.muted]:font-sans [&_.muted]:text-xs [&_.muted]:leading-[1.75] [&_button]:font-sans [&_button]:text-[13px] [&_input]:font-sans [&_input]:text-[13px] [&_label]:m-0"
    >
      <VideoSetupPanel
        :project-id="id"
        :chapter-id="chapterId"
        :title="title"
        :has-jobs="jobs.length > 0"
        :busy="busy"
        :running="running"
        :mode="mode"
        :audio-id="audioId"
        :provider-id="providerId"
        :theme="theme"
        :subtitle-id="subtitleId"
        :audios="audios"
        :providers="providers"
        :subtitles="subtitles"
        :assets="assets"
        :music-assets="musicAssets"
        :new-static-config="newStaticConfig"
        :new-background-music="newBackgroundMusic"
        :create-block-reason="createBlockReason"
        :config="config"
        :config-dirty="configDirty"
        :has-existing-subtitles="subtitleId !== 'auto' || !!selected?.plan.cues.length"
        @update:mode="mode = $event"
        @update:audio-id="audioId = $event"
        @update:provider-id="providerId = $event"
        @update:theme="theme = $event"
        @update:subtitle-id="subtitleId = $event"
        @update:new-static-config="newStaticConfig = $event"
        @update:new-background-music="newBackgroundMusic = $event"
        @import-subtitle="importSubtitle"
        @refresh-images="refreshImages"
        @refresh-music="refreshMusic"
        @image-working="imageWorking = $event"
        @music-working="musicWorking = $event"
        @environment-working="environmentWorking = $event"
        @create="create"
        @patch-config="Object.assign(config, $event)"
        @apply-config="config = $event"
        @choose-path="choosePath"
        @save-config="saveConfig"
        @reset-config="config = JSON.parse(savedConfig)"
      />

      <div
        v-if="jobs.length"
        ref="jobPanel"
        class="video-task-workspace grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+20px)] grid-cols-1 gap-5"
      >
        <Card
          as="section"
          class="video-job grid min-w-0 grid-cols-1 gap-5 p-6 max-[520px]:p-4"
        >
          <div class="flex items-center justify-between gap-5 border-b border-border pb-4 max-[1100px]:flex-col max-[1100px]:items-stretch max-[1100px]:gap-3">
            <div class="min-w-0">
              <h2 class="m-0 flex items-center border-l-[3px] border-l-[var(--video-accent)] pl-3 text-base font-semibold leading-6 text-foreground">
                当前制作任务
              </h2>
              <p class="muted mt-1 pl-[15px] text-xs">
                进度与成果随任务更新，可切换查看历史制作。
              </p>
              <p
                v-if="selected?.plan.imageProviderId"
                class="muted mt-1 pl-[15px] text-xs"
              >
                本任务画作模型：{{ imageProviders.find(provider => provider.id === selected?.plan.imageProviderId)?.name ?? '原模型已停用或移除' }} · 已保存 {{ selected.plan.scenes.filter(scene => scene.image).length }} / {{ selected.plan.scenes.length }} 张
              </p>
            </div><Select
              :model-value="selectedId"
              :disabled="busy"
              @update:model-value="switchJob"
            >
              <SelectTrigger
                class="w-auto min-w-0 max-w-[360px] max-[1100px]:w-full max-[1100px]:max-w-none"
                aria-label="选择视频历史任务"
              >
                <SelectValue>{{ selected ? jobLabel(selected) : '选择视频任务' }}</SelectValue>
              </SelectTrigger><SelectContent>
                <SelectItem
                  v-for="job in jobs"
                  :key="job.id"
                  :value="job.id"
                >
                  {{ jobLabel(job) }}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <VideoJobProgress
            v-if="selected"
            :job="selected"
            :sync-error="selected.status === 'running' ? progressError : ''"
          >
            <template #actions>
              <div class="actions m-0 gap-3 max-[600px]:flex-col max-[600px]:items-stretch">
                <Button
                  v-if="selected.plan.cues.length"
                  variant="outline"
                  :disabled="busy || !!dirty"
                  @click="exportSrt"
                >
                  导出已保存 SRT
                </Button>
                <Button
                  v-if="selected.status === 'running'"
                  variant="outline"
                  class="border-destructive/35 text-destructive"
                  :disabled="busy"
                  @click="stop"
                >
                  停止当前任务
                </Button>
                <Button
                  v-if="['draft', 'failed', 'cancelled'].includes(selected.status) || (selected.status === 'awaiting_confirmation' && !paintingsReady)"
                  :disabled="busy || running || legacyPlan || (!staticMode && !providerId && !paintingsOnly)"
                  @click="resume(false)"
                >
                  {{ staticMode ? '继续准备字幕' : selected.plan.imageProviderId ? '继续准备字幕、分镜与水墨画作' : '继续准备字幕与分镜' }}
                </Button>
                <template v-if="selected.status === 'succeeded' && selected.audioAssetId && selected.subtitleAssetId">
                  <Button
                    variant="outline"
                    :disabled="busy || running || (mode === 'static' ? !staticConfigValid(newStaticConfig) : !providerId)"
                    @click="remake"
                  >
                    用原字幕制作新版 · {{ mode === 'static' ? '静态图文' : videoThemes[theme] }}
                  </Button>
                  <VideoThemePicker
                    v-if="mode !== 'static'"
                    v-model="theme"
                    compact
                    compact-label="切换新版风格"
                    :disabled="busy || running"
                  />
                </template>
                <Button
                  v-if="selected.subtitleAssetId"
                  variant="outline"
                  :disabled="busy"
                  @click="showAsset(selected.subtitleAssetId, true)"
                >
                  <AppIcon name="folder" />打开 SRT 所在目录
                </Button>
                <Button
                  v-if="selected.videoAssetId"
                  variant="outline"
                  :disabled="busy"
                  @click="showAsset(selected.videoAssetId)"
                >
                  用系统播放器打开
                </Button>
                <Button
                  v-if="selected.status === 'succeeded' && selected.videoAssetId"
                  class="ml-auto max-[600px]:ml-0"
                  as-child
                >
                  <RouterLink :to="{ path: `/projects/${id}/publishing`, query: { ...chapterQuery(chapterId), task: 'new', videoJob: selected.id } }">
                    用于发布<AppIcon name="arrow" />
                  </RouterLink>
                </Button>
              </div>
            </template>
            <div
              v-if="videoUrl"
              class="video-cinema-stage grid gap-3 rounded-lg border border-border bg-[var(--terminal)] p-4 shadow-[var(--panel-shadow)]"
            >
              <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                <Badge
                  variant="outline"
                  class="video-cinema-badge inline-flex items-center gap-1.5 rounded-full border-primary/35 bg-primary/14 px-2.5 py-[3px] text-xs font-semibold text-primary [&_svg]:size-3.5"
                >
                  <AppIcon name="check" />正式成片 · {{ selectedTheme }}
                </Badge>
                <span class="font-mono text-xs leading-[18px] tabular-nums text-muted-foreground">1920 × 1080 · {{ staticMode ? '静态背景' : `${selected.plan.scenes.length} 镜` }}</span>
              </div>
              <video
                :src="videoUrl"
                controls
                preload="metadata"
                aria-label="原声视频成片"
                @error="mediaError = '成片预览失败，请刷新任务或使用系统播放器。'"
              />
            </div>
          </VideoJobProgress>
        </Card>
        <template v-if="selected">
          <nav
            v-if="editable && selected.plan.cues.length"
            class="sticky top-[72px] z-20 flex flex-wrap items-center justify-between gap-x-4 gap-y-2.5 rounded-lg border border-border bg-card px-3.5 py-2.5 shadow-[var(--panel-shadow)] max-[520px]:[&>span]:basis-full"
            aria-label="视频编辑分区"
          >
            <div class="flex flex-wrap items-center gap-1.5">
              <span class="px-2 text-xs text-muted-foreground">工作区定位</span>
              <Button
                variant="ghost"
                size="sm"
                class="gap-1.5 [&_svg]:text-[var(--video-accent)]"
                :class="activeSection === 'subtitles' ? 'border border-[var(--video-border)] bg-[var(--video-surface)] text-[var(--video-accent)]' : ''"
                :aria-current="activeSection === 'subtitles' ? 'location' : undefined"
                @click="goToSection('subtitles')"
              >
                <AppIcon name="headphones" />字幕校对
              </Button>
              <Button
                variant="ghost"
                size="sm"
                class="gap-1.5 [&_svg]:text-[var(--video-accent)]"
                :class="activeSection === 'storyboard' ? 'border border-[var(--video-border)] bg-[var(--video-surface)] text-[var(--video-accent)]' : ''"
                :aria-current="activeSection === 'storyboard' ? 'location' : undefined"
                @click="goToSection('storyboard')"
              >
                <AppIcon name="pen" />{{ staticMode ? '画面设置' : '分镜精修' }}
              </Button>
              <Button
                v-if="completePlan"
                variant="ghost"
                size="sm"
                class="gap-1.5 [&_svg]:text-[var(--video-accent)]"
                :class="activeSection === 'preview' ? 'border border-[var(--video-border)] bg-[var(--video-surface)] text-[var(--video-accent)]' : ''"
                :aria-current="activeSection === 'preview' ? 'location' : undefined"
                @click="goToSection('preview')"
              >
                <AppIcon name="video" />试片与成片
              </Button>
            </div>
            <div
              v-if="subtitleEditor?.audio"
              class="video-mini-player flex flex-wrap items-center gap-2 border-l border-border pl-3 max-[980px]:border-l-0 max-[980px]:pl-0"
              aria-label="原声快捷试听"
            >
              <Button
                type="button"
                variant="outline"
                size="sm"
                :disabled="busy"
                :aria-label="subtitleEditor.isPlaying ? '暂停原声试听' : '播放原声试听'"
                @click="subtitleEditor.togglePlay()"
              >
                <AppIcon :name="subtitleEditor.isPlaying ? 'pause' : 'play'" />{{ subtitleEditor.isPlaying ? '暂停原声' : '试听原声' }}
              </Button>
              <span class="font-mono text-xs leading-[18px] tabular-nums text-[var(--text-secondary)]">
                {{ subtitleClock(subtitleEditor.playbackTime) }}<template v-if="subtitleEditor.isPlaying && playbackCue >= 0"> · 第 {{ playbackCue + 1 }} 句<template v-if="playbackScene >= 0"> / 第 {{ playbackScene + 1 }} 镜</template></template>
              </span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                :aria-pressed="subtitleEditor.followPlayback"
                :disabled="busy"
                @click="subtitleEditor.toggleFollow()"
              >
                <AppIcon :name="subtitleEditor.followPlayback ? 'check' : 'headphones'" />跟随
              </Button>
            </div>
          </nav>
          <Button
            v-if="editorJobId !== selected.id && !['running', 'succeeded'].includes(selected.status)"
            variant="outline"
            :disabled="busy"
            @click="run(async () => { await adopt(selected) })"
          >
            重新读取字幕与草稿
          </Button>
          <template v-if="editable && selected.plan.cues.length">
            <Card
              id="video-workbench-subtitles"
              as="section"
              class="grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+72px)] grid-cols-1 gap-5 p-6 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--video-accent)] max-[520px]:p-4"
              tabindex="-1"
              aria-labelledby="video-subtitles-heading"
              @focusin="activeSection = 'subtitles'"
            >
              <div class="grid gap-1.5">
                <h2
                  id="video-subtitles-heading"
                  class="m-0 flex items-center border-l-[3px] border-l-info pl-3 text-base font-semibold leading-6 text-foreground"
                >
                  字幕校对
                </h2><p class="muted">
                  {{ staticMode ? '以实际原声为准，每条字幕最多32字。可以直接手动校对；AI 校对仅在主动点击时运行，不改变时间码。' : '以实际原声为准，AI 校对后仍需试听人名和外语；每条字幕最多32字。“保存字幕并重新生成分镜”会先重新校对全文。' }} 原始 SRT 保留在本书素材中。
                </p>
              </div>
              <p
                v-if="legacyPlan"
                class="notice"
              >
                当前是旧版文字图解分镜，不会按旧模板继续渲染。请保留字幕并升级手绘分镜，原音频和历史成片不变。
              </p>
              <div class="actions -mt-3 mb-0">
                <p
                  role="status"
                  aria-live="polite"
                  class="muted text-xs"
                >
                  {{ autosave.error.value || autosave.status.value || '编辑会自动暂存；正式保存后才用于制作。' }}
                </p>
                <Button
                  v-if="autosave.error.value"
                  variant="outline"
                  :disabled="busy"
                  @click="run(() => autosave.flush())"
                >
                  重试暂存
                </Button>
              </div>
              <VideoSubtitleEditor
                :key="selected.id"
                ref="subtitleEditor"
                v-model="subtitleText"
                v-model:position="position"
                :originals="originalCues"
                :original-error="originalError"
                :project-id="id"
                :audio-asset-id="selected.audioAssetId"
                :disabled="busy"
                @playback="onPlayback"
              />
              <div class="actions m-0 gap-3 border-t border-border pt-4 max-[600px]:flex-col max-[600px]:items-stretch">
                <Button
                  v-if="!staticMode"
                  id="video-regenerate-storyboard"
                  variant="outline"
                  :disabled="busy || running || !providerId"
                  @click="regenerate"
                >
                  {{ legacyPlan ? '保留字幕并升级手绘分镜' : '保存字幕并重新生成分镜' }}
                </Button>
                <template v-if="staticMode">
                  <Select
                    v-model="providerId"
                    :disabled="busy || running"
                  >
                    <SelectTrigger aria-label="主动校对字幕的文本模型">
                      <SelectValue placeholder="选择文本模型（可选）" />
                    </SelectTrigger><SelectContent>
                      <SelectItem
                        v-for="provider in providers"
                        :key="provider.id"
                        :value="provider.id"
                      >
                        {{ provider.name }}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                  <Button
                    variant="outline"
                    :disabled="busy || running || !providerId"
                    @click="proofread"
                  >
                    AI 校对字幕
                  </Button>
                  <span class="muted">无需 AI 校对也可以保存并生成视频。</span>
                </template>
                <span
                  v-else
                  class="muted"
                >仅修改错别字或分镜时，使用底部「保存校对」即可，无需重新生成全部分镜。</span>
              </div>
            </Card>
            <Card
              as="section"
              class="grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+72px)] grid-cols-1 gap-5 p-6 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--video-accent)] max-[520px]:p-4"
            >
              <VideoMusicSettings
                v-model="backgroundMusic"
                prefix="edit"
                :project-id="id"
                :chapter-id="chapterId"
                :assets="musicAssets"
                :disabled="busy || running"
                @refresh-assets="refreshMusic"
                @working="musicWorking = $event"
              />
            </Card>
            <VideoStoryboardPanel
              :project-id="id"
              :chapter-id="chapterId"
              :static-mode="staticMode"
              :static-config="staticConfig"
              :preview-subtitle-text="currentCues[playbackCue >= 0 ? playbackCue : position.index]?.text ?? currentCues[0]?.text"
              :selected-theme="selectedTheme"
              :plan-theme="selected.plan.theme ?? 'classic'"
              :cues="selected.plan.cues"
              :has-image-provider="!!selected.plan.imageProviderId"
              :scenes="scenes"
              :storyboard-notes="storyboardNotes"
              :assets="assets"
              :image-providers="imageProviders"
              :busy="busy"
              :running="running"
              :complete-plan="completePlan"
              :provider-id="providerId"
              :playback-scene="playbackScene"
              :audio-available="!!subtitleEditor?.audio"
              @update:static-config="staticConfig = $event"
              @activate="activeSection = 'storyboard'"
              @focus-scene="focusScene"
              @play-cue="subtitleEditor?.play($event)"
              @revise-scene="reviseScene"
              @scene-focus="index => { activeSection = 'storyboard'; position = { ...position, section: 'scene', index } }"
              @update-scene="(index, scene) => { scenes[index] = scene }"
              @refresh-images="refreshImages"
              @image-working="imageWorking = $event"
            />
            <VideoPreviewPanel
              v-if="completePlan"
              :static-mode="staticMode"
              :dirty="dirty"
              :busy="busy"
              :running="running"
              :complete-plan="completePlan"
              :paintings-ready="paintingsReady"
              :render-block-reason="renderBlockReason"
              :preview-key="previewKey"
              :preview="selected.preview"
              :preview-url="previewUrl"
              :preview-frames="previewFrames"
              :preview-starts="previewStarts"
              :preview-first-scene="previewFirstScene"
              :preview-seconds="previewSeconds"
              :scenes="scenes"
              @activate="activeSection = 'preview'"
              @update:preview-first-scene="previewFirstScene = $event"
              @update:preview-seconds="previewSeconds = $event"
              @preview="preview"
              @render="resume(true)"
              @focus-scene="focusScene"
              @media-error="mediaError = $event"
            />
            <div class="sticky-actions mt-0 border-border">
              <span
                class="save-status"
                :class="{ 'is-dirty': dirty, 'is-saved': !dirty }"
                role="status"
                aria-live="polite"
              ><i class="status-dot" />{{ autosave.error.value || autosave.status.value || (dirty ? (staticMode ? '字幕或画面设置有未保存修改' : '字幕或分镜有未保存修改') : (staticMode ? '字幕与画面设置已保存' : '字幕与分镜已保存')) }}<span class="shortcut-hint"> · Ctrl / ⌘ S 快速保存校对</span></span>
              <div class="actions wrap">
                <Button
                  v-if="autosave.error.value"
                  variant="outline"
                  size="sm"
                  :disabled="busy"
                  @click="run(() => autosave.flush())"
                >
                  重试暂存
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  :disabled="busy || !dirty"
                  @click="resetEditor"
                >
                  还原未保存修改
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  :disabled="busy || !dirty || !completePlan"
                  @click="saveEditor"
                >
                  <AppIcon name="save" />保存校对
                </Button>
                <Button
                  v-if="completePlan"
                  variant="secondary"
                  size="sm"
                  :disabled="busy"
                  @click="goToSection('preview')"
                >
                  <AppIcon name="video" />去试片 / 生成成片
                </Button>
              </div>
            </div>
          </template>
        </template>
      </div>
      <Card
        v-else
        as="section"
        class="grid justify-items-center gap-3 px-6 py-10 text-center"
      >
        <AppIcon
          name="video"
          class="size-8 text-[var(--video-accent)]"
        />
        <h2 class="m-0 text-base font-semibold">
          还没有视频任务
        </h2>
        <p class="muted">
          选择本书音频和制作方式，准备字幕后，在这里查看进度和成片。
        </p>
      </Card>
    </div>
  </div>
</template>

<style scoped>
.video-page > .page-return-row, .video-page > .compact-heading, .video-page :deep(.project-navigation) { margin-bottom: 0; }
.video-workspace :deep(.audio-waveform) { padding: 12px; border: 1px solid var(--player-line); border-radius: 12px; background: var(--player-surface); }
.video-workspace :deep(.waveform-surface), .video-workspace :deep(.waveform-image) { height: 48px; }
.video-workspace :deep(.player-times) { padding-top: 8px; border-top: 1px solid var(--player-line); margin: 4px 0 0; font-size: 12px; line-height: 15px; }
.video-workspace :deep(.player-times > span:first-child) { color: var(--player-muted); }
.video-workspace :deep(.player-tools) { padding: 0; border: 0; margin-top: 16px; }
.video-workspace :deep(.player-art) { background: color-mix(in srgb, var(--player-accent) 10%, transparent); border-color: color-mix(in srgb, var(--player-accent) 30%, transparent); }
.video-workspace :deep(.player-state) { padding: 4px 12px; border: 1px solid color-mix(in srgb, var(--player-accent) 30%, transparent); border-radius: 999px; background: color-mix(in srgb, var(--player-accent) 10%, transparent); }
.video-workspace :deep(.player-jump) { width: auto; gap: 4px; background: var(--input-surface); }
.video-workspace :deep(.player-jump span) { display: inline; font-size: 12px; }
video { display: block; width: 100%; max-height: 640px; aspect-ratio: 16 / 9; background: #020617; border: 1px solid color-mix(in srgb, var(--input-border) 70%, transparent); border-radius: 12px; box-shadow: 0 18px 36px -14px #00000080; }
</style>
