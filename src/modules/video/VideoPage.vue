<script setup lang="ts">
import { chapterIdFromQuery, chapterQuery } from '../../types/chapter'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, RouterLink, useRoute } from 'vue-router'
import AppIcon from '../../components/AppIcon.vue'
import AudioPlayer from '../../components/AudioPlayer.vue'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import OperationFeedback from '../../components/OperationFeedback.vue'
import VideoThemePicker from '../../components/VideoThemePicker.vue'
import VideoJobProgress from './VideoJobProgress.vue'
import VideoSceneEditor from './VideoSceneEditor.vue'
import VideoStaticSettings from './VideoStaticSettings.vue'
import VideoMusicSettings from '../../components/VideoMusicSettings.vue'
import VideoSubtitleEditor from './VideoSubtitleEditor.vue'
import { revealInScroller } from '../../lib/scroll'
import VideoEnvironmentCheck from './VideoEnvironmentCheck.vue'
import VideoSceneRevision from './VideoSceneRevision.vue'
import { initialPosition, subtitleClock, subtitleRows, type VideoEditorDraft } from './subtitles'
import { inspectStoryboard } from './storyboard'
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Input } from '@/components/ui/input'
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
import { visualCatalog, emptyStaticConfig, videoStatusLabel, videoModeLabel, videoThemes, type BackgroundMusic, type VideoMode, type VideoCue, type VideoJob, type VideoScene, type VideoSceneRevisionInput, type VideoSettings } from '../../types/video'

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
const running = computed(() => jobs.value.some(job => job.status === 'running'))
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
const runtimeFields: { key: keyof VideoSettings; label: string; directory: boolean; hint: string }[] = [
  { key: 'engineRoot', label: 'Frametell 引擎目录', directory: true, hint: '选择 whiteboard-teacher-video 内的 engine，当前适配 0.7.3。' },
  { key: 'nodePath', label: 'Node 程序', directory: false, hint: '选择 Node.js 24.13.1 或更新的 24.x LTS（推荐 24.22.2）的 node.exe，避免旧版中文路径崩溃。' },
  { key: 'pythonPath', label: '字幕识别程序', directory: false, hint: '选择已安装 faster-whisper 1.2.1 的环境内 python.exe。使用已有 SRT 时不需要。' },
  { key: 'modelPath', label: '本地语音模型目录', directory: true, hint: '选择包含 model.bin 的多语言 small 模型。不会隐式下载模型。' },
]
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
async function poll() {
  if (!loaded.value || polling || busy.value || disposed) return
  const projectId = props.id
  polling = true
  try {
    const previous = selected.value
    const history = await api.listJobs(projectId, chapterId.value)
    if (disposed || projectId !== props.id) return
    progressError.value = ''
    jobs.value = history
    if (previous?.providerId !== selected.value?.providerId) restoreProvider(selected.value)
    if (previous && (previous.status !== selected.value?.status || previous.runId !== selected.value?.runId)) {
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
  } catch (cause) { if (!disposed && projectId === props.id) progressError.value = String(cause) }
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
  target?.scrollIntoView({ block: 'start' })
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
watch(() => [props.id, route.query.job], () => { if (desktop) void load() })
onMounted(() => {
  globalThis.addEventListener('keydown', saveShortcut)
  if (desktop) { void load(); timer = globalThis.setInterval(() => { void poll() }, 1500) }
})
onBeforeUnmount(() => {
  disposed = true
  globalThis.removeEventListener('keydown', saveShortcut)
  if (timer) globalThis.clearInterval(timer)
})
</script>

<template>
  <div class="video-page">
    <div class="video-backbar">
      <RouterLink
        class="back-link"
        :to="{ path: `/projects/${id}/covers`, query: chapterQuery(chapterId) }"
      >
        <AppIcon name="back" />返回封面工坊<span v-if="title"> · {{ title }}</span>
      </RouterLink>
      <Button
        variant="outline"
        :disabled="busy || !loaded"
        @click="showDirectory"
      >
        <AppIcon name="folder" />打开书籍目录
      </Button>
    </div>
    <header class="video-heading">
      <div class="video-title-row">
        <h1>视频制作</h1>
        <span
          v-if="loaded"
          class="video-environment-badge"
        >{{ config.engineRoot && config.nodePath ? 'Frametell · 已配置路径' : '视频环境待配置' }}</span>
      </div>
      <p class="muted">
        选择动画或静态图文，配上原声与字幕，制作完整的视频。
      </p>
    </header>
    <ProjectNavigation
      :id="id"
      :editing="dirty"
      :busy="busy"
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
    <Button
      v-else-if="!loaded"
      :disabled="busy"
      @click="load"
    >
      {{ busy ? '正在读取…' : '重新读取' }}
    </Button>
    <div
      v-else
      class="video-workspace"
    >
      <Collapsible
        v-slot="{ open: setupOpen }"
        class="panel video-setup"
        :default-open="!jobs.length"
        :disabled="busy"
        :unmount-on-hide="false"
      >
        <CollapsibleTrigger class="disclosure-trigger video-setup-trigger">
          <AppIcon name="headphones" />
          <span>
            <span class="video-section-title">制作设置</span>
            <span class="muted">{{ jobs.length ? '音频、制作方式与运行环境；从原声制作另一版视频。' : '选择原声与制作方式，开始制作第一支视频。' }}</span>
          </span>
          <AppIcon name="chevron" />
        </CollapsibleTrigger>
        <CollapsibleContent class="video-inputs">
          <p class="muted">
            横屏 1920 × 1080 · 24 fps · {{ mode === 'static' ? '单张背景图配原声和字幕，可套用典藏蓝金版式。' : '按实际字幕编排分镜，以所选画面风格绘制，全程使用原声音频与字幕时间轴。' }}
          </p>
          <div class="video-form-grid">
            <div class="video-field">
              <label for="video-mode">制作方式</label>
              <Select
                v-model="mode"
                :disabled="running || busy"
              >
                <SelectTrigger id="video-mode">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="animation">
                    动画视频
                  </SelectItem><SelectItem value="static">
                    静态图文
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="video-field">
              <label for="video-audio">制作音频</label><Select
                v-model="audioId"
                :disabled="running || busy"
              >
                <SelectTrigger
                  id="video-audio"
                  class="w-full min-w-0"
                >
                  <SelectValue placeholder="选择本书音频" />
                </SelectTrigger><SelectContent>
                  <SelectItem
                    v-for="asset in audios"
                    :key="asset.id"
                    :value="asset.id"
                  >
                    {{ asset.originalName }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="video-field">
              <label for="video-provider">{{ mode === 'static' ? 'AI 字幕校对模型（可选）' : '字幕校对与分镜模型' }}</label><Select
                v-model="providerId"
                :disabled="running || busy"
              >
                <SelectTrigger
                  id="video-provider"
                  class="w-full min-w-0"
                >
                  <SelectValue placeholder="选择已启用的文本模型" />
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
            </div>
            <div
              v-if="mode !== 'static'"
              class="video-field video-theme-field"
            >
              <label for="video-theme">新视频主题</label>
              <VideoThemePicker
                id="video-theme"
                v-model="theme"
                :disabled="running || busy"
              />
            </div>
            <div class="video-field video-subtitle-source">
              <label for="video-subtitle-source">字幕来源</label><Select
                v-model="subtitleId"
                :disabled="running || busy"
              >
                <SelectTrigger
                  id="video-subtitle-source"
                  class="w-full min-w-0"
                >
                  <SelectValue />
                </SelectTrigger><SelectContent>
                  <SelectItem value="auto">
                    从原声自动识别
                  </SelectItem><SelectItem
                    v-for="asset in subtitles"
                    :key="asset.id"
                    :value="asset.id"
                  >
                    {{ asset.originalName }}
                  </SelectItem>
                </SelectContent>
              </Select><p class="muted">
                使用已有字幕不需要语音模型；导入后会按完整音频时间轴校验。
              </p>
              <Button
                variant="outline"
                :disabled="running || busy"
                @click="importSubtitle"
              >
                导入 SRT 字幕
              </Button>
            </div>
          </div>
          <VideoStaticSettings
            v-if="mode === 'static'"
            v-model="newStaticConfig"
            prefix="new-static"
            :project-id="id"
            :chapter-id="chapterId"
            :assets="assets"
            :disabled="running || busy"
            @refresh-assets="refreshImages"
            @working="imageWorking = $event"
          />
          <VideoMusicSettings
            v-model="newBackgroundMusic"
            prefix="new"
            :project-id="id"
            :chapter-id="chapterId"
            :assets="musicAssets"
            :disabled="running || busy"
            @refresh-assets="refreshMusic"
            @working="musicWorking = $event"
          />
          <AudioPlayer
            v-if="audioId && setupOpen"
            :project-id="id"
            :asset-id="audioId"
            :title="title"
            :format="audios.find(asset => asset.id === audioId)?.originalName.split('.').pop()?.toUpperCase()"
            subtitle="制作原声 · 本地音频"
            aria-label="所选原声音频"
          />
          <p
            v-if="!audios.length"
            class="notice"
          >
            尚无可用音频。请先在音频制作中生成或导入成品。
          </p>
          <p
            v-if="!providers.length && mode !== 'static'"
            class="notice"
          >
            请先在模型设置中配置可用的文本模型，用于字幕校对和生成分镜。
          </p>
          <Button
            class="video-primary-action"
            :disabled="busy || !!createBlockReason"
            @click="create"
          >
            <AppIcon name="bolt" />{{ mode === 'static' ? '准备字幕' : '生成字幕与分镜' }}
          </Button>
          <p
            v-if="createBlockReason"
            class="muted video-block-reason"
          >
            {{ createBlockReason }}
          </p>
          <Collapsible
            class="video-runtime"
            :default-open="!config.engineRoot || !config.nodePath"
            :unmount-on-hide="false"
          >
            <CollapsibleTrigger class="disclosure-trigger video-runtime-trigger">
              <span>
                <span class="video-section-title">视频运行环境 · 首次使用时配置</span>
                <span class="muted">配置本机引擎、Node、字幕识别程序与语音模型路径，保存后可一键检查。</span>
              </span>
              <AppIcon name="chevron" />
            </CollapsibleTrigger>
            <CollapsibleContent class="video-runtime-content">
              <div class="video-form-grid">
                <div
                  v-for="field in runtimeFields"
                  :key="field.key"
                  class="video-field"
                >
                  <label :for="`video-${field.key}`">{{ field.label }}</label><div class="video-path">
                    <Input
                      :id="`video-${field.key}`"
                      v-model="config[field.key]"
                      :disabled="busy || running"
                      :aria-describedby="`hint-${field.key}`"
                    /><Button
                      variant="outline"
                      :disabled="busy || running"
                      :aria-label="`选择${field.label}`"
                      @click="choosePath(field.key, field.directory)"
                    >
                      选择
                    </Button>
                  </div><p
                    :id="`hint-${field.key}`"
                    class="muted"
                  >
                    {{ field.hint }}
                  </p>
                </div>
              </div>
              <div class="actions">
                <Button
                  :disabled="busy || running"
                  @click="saveConfig"
                >
                  保存运行环境
                </Button><Button
                  variant="ghost"
                  :disabled="busy || !configDirty"
                  @click="config = JSON.parse(savedConfig)"
                >
                  还原配置
                </Button>
              </div>
              <VideoEnvironmentCheck
                :settings="config"
                :video-mode="mode"
                :has-subtitles="subtitleId !== 'auto' || !!selected?.plan.cues.length"
                :disabled="busy || running"
                @working="environmentWorking = $event"
                @apply="config = $event"
                @choose="choosePath($event, $event === 'engineRoot' || $event === 'modelPath')"
              />
              <details class="video-inline-details">
                <summary>查看引擎依赖、许可与隐私说明</summary>
                <p class="muted">
                  独立安装的引擎还需要 Chrome/Edge、FFmpeg 和字体。转写在本地 CPU 运行，模型建议放 D 盘，不自动下载。动画模式会校对字幕并生成分镜；静态图文仅在主动 AI 校对时发送字幕、书名及首尾参考，不发送音频。Frametell 为 AGPL-3.0 引擎，当前不随书引捆绑分发。
                </p>
              </details>
            </CollapsibleContent>
          </Collapsible>
        </CollapsibleContent>
      </Collapsible>

      <div
        v-if="jobs.length"
        ref="jobPanel"
        class="video-task-workspace"
      >
        <section class="panel video-job">
          <div class="video-job-heading">
            <div>
              <h2 class="video-section-title">
                当前制作任务
              </h2>
              <p class="muted">
                进度与成果随任务更新，可切换查看历史制作。
              </p>
              <p
                v-if="selected?.plan.imageProviderId"
                class="muted"
              >
                本任务画作模型：{{ imageProviders.find(provider => provider.id === selected?.plan.imageProviderId)?.name ?? '原模型已停用或移除' }} · 已保存 {{ selected.plan.scenes.filter(scene => scene.image).length }} / {{ selected.plan.scenes.length }} 张
              </p>
            </div><Select
              :model-value="selectedId"
              :disabled="busy"
              @update:model-value="switchJob"
            >
              <SelectTrigger aria-label="选择视频历史任务">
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
              <div class="actions video-job-actions">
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
                  class="video-stop-action"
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
                  class="video-publish-action"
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
              class="video-cinema-stage"
            >
              <div class="video-cinema-header">
                <span class="video-cinema-badge"><AppIcon name="check" />正式成片 · {{ selectedTheme }}</span>
                <span class="video-cinema-meta">1920 × 1080 · {{ staticMode ? '静态背景' : `${selected.plan.scenes.length} 镜` }}</span>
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
        </section>
        <template v-if="selected">
          <nav
            v-if="editable && selected.plan.cues.length"
            class="video-section-nav"
            aria-label="视频编辑分区"
          >
            <div class="video-section-links">
              <span>工作区定位</span>
              <Button
                variant="ghost"
                size="sm"
                :class="{ 'is-active': activeSection === 'subtitles' }"
                :aria-current="activeSection === 'subtitles' ? 'location' : undefined"
                @click="goToSection('subtitles')"
              >
                <AppIcon name="headphones" />字幕校对
              </Button>
              <Button
                variant="ghost"
                size="sm"
                :class="{ 'is-active': activeSection === 'storyboard' }"
                :aria-current="activeSection === 'storyboard' ? 'location' : undefined"
                @click="goToSection('storyboard')"
              >
                <AppIcon name="pen" />{{ staticMode ? '画面设置' : '分镜精修' }}
              </Button>
              <Button
                v-if="completePlan"
                variant="ghost"
                size="sm"
                :class="{ 'is-active': activeSection === 'preview' }"
                :aria-current="activeSection === 'preview' ? 'location' : undefined"
                @click="goToSection('preview')"
              >
                <AppIcon name="video" />试片与成片
              </Button>
            </div>
            <div
              v-if="subtitleEditor?.audio"
              class="video-mini-player"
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
              <span class="video-mini-time">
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
            <section
              id="video-workbench-subtitles"
              class="panel video-proofread"
              tabindex="-1"
              aria-labelledby="video-subtitles-heading"
              @focusin="activeSection = 'subtitles'"
            >
              <div class="video-editor-heading">
                <h2
                  id="video-subtitles-heading"
                  class="video-section-title"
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
              <div class="actions video-draft-status">
                <p
                  role="status"
                  aria-live="polite"
                  class="muted"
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
              <div class="actions video-editor-actions">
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
            </section>
            <section class="panel video-refinement">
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
            </section>
            <section
              v-if="staticMode"
              id="video-workbench-storyboard"
              class="panel video-refinement"
              tabindex="-1"
              aria-label="静态画面设置"
              @focusin="activeSection = 'storyboard'"
            >
              <h2 class="video-section-title">
                画面设置
              </h2>
              <VideoStaticSettings
                v-model="staticConfig"
                prefix="edit-static"
                :project-id="id"
                :chapter-id="chapterId"
                :assets="assets"
                :disabled="busy || running"
                :text="currentCues[playbackCue >= 0 ? playbackCue : position.index]?.text ?? currentCues[0]?.text"
                @refresh-assets="refreshImages"
                @working="imageWorking = $event"
              />
            </section>
            <section
              v-else
              id="video-workbench-storyboard"
              class="panel video-refinement"
              tabindex="-1"
              aria-labelledby="video-storyboard-heading"
            >
              <header class="video-refinement-heading">
                <div class="video-editor-heading">
                  <h2
                    id="video-storyboard-heading"
                    class="video-section-title"
                  >
                    分镜精修
                  </h2>
                  <p class="muted">
                    按原声时间码逐镜调整，试听后再决定画面与文字。
                  </p>
                </div>
                <span class="video-scene-count">{{ selectedTheme }} · {{ scenes.length }} 镜</span>
              </header>
              <aside
                v-if="storyboardNotes.length"
                class="video-storyboard-notes"
                aria-label="分镜观看提醒"
              >
                <h3>观看提醒</h3>
                <p class="muted">
                  请结合原声判断，必要的停留和回扣可以保留；不会自动改稿。
                </p>
                <ul>
                  <li
                    v-for="note in storyboardNotes"
                    :key="`${note.sceneIndex}-${note.code}`"
                  >
                    <Button
                      variant="link"
                      @click="focusScene(note.sceneIndex)"
                    >
                      第{{ note.sceneIndex + 1 }}镜
                    </Button>
                    <span>{{ note.message }}</span>
                  </li>
                </ul>
              </aside>
              <div class="video-scenes">
                <VideoSceneEditor
                  v-for="(scene, index) in scenes"
                  :key="index"
                  :project-id="id"
                  :chapter-id="chapterId"
                  :scene-index="index"
                  :scene="scene"
                  :theme="selected.plan.theme ?? 'classic'"
                  :cues="selected.plan.cues"
                  :assets="assets"
                  :providers="imageProviders"
                  :disabled="busy"
                  :image-disabled="busy || running || !completePlan"
                  :revision-disabled="running || !completePlan || !providerId"
                  :playing="playbackScene === index"
                  :audio-available="!!subtitleEditor?.audio"
                  @play="subtitleEditor?.play(scene.first)"
                  @revise="reviseScene(index)"
                  @focusin="activeSection = 'storyboard'; position = { ...position, section: 'scene', index }"
                  @update:scene="scenes[index] = $event"
                  @refresh-assets="refreshImages"
                  @working="imageWorking = $event"
                />
              </div>
              <p
                v-if="!selected.plan.imageProviderId"
                class="muted"
              >
                共{{ Object.keys(visualCatalog.objects).length }}种通用物体，主题专属主体列在物体目录中，每镜最多3个。三维主题的普通物体保留原图解；天体、分子、产品与城市场景只作示意，不代表真实比例或历史复原。
              </p>
            </section>
            <section
              v-if="completePlan"
              id="video-workbench-preview"
              class="panel video-preview"
              tabindex="-1"
              aria-labelledby="video-preview-heading"
              @focusin="activeSection = 'preview'"
            >
              <div class="video-editor-heading">
                <h2
                  id="video-preview-heading"
                  class="video-section-title"
                >
                  试片与成片
                </h2>
                <p class="muted">
                  使用当前保存的字幕和画面设置。试片不是正式成片，不会登记到发布素材。
                </p>
              </div>
              <div
                v-if="!previewKey"
                class="video-preview-empty"
              >
                <AppIcon name="video" />
                <strong>{{ dirty ? '校对有修改，生成试片查看最新画面' : '先看一小段，再做整片' }}</strong>
                <p>{{ staticMode ? '选择开头或字幕起点，检查原声、字幕与背景。' : '选择起始分镜，先检查原声、字幕与画面是否合拍。' }}</p>
              </div>
              <div class="video-preview-controls">
                <div class="video-field">
                  <label for="preview-first-scene">{{ staticMode ? '试片起点' : '从哪一镜开始' }}</label>
                  <Select
                    v-model="previewFirstScene"
                    :disabled="busy || running"
                  >
                    <SelectTrigger id="preview-first-scene">
                      <SelectValue>{{ previewStarts.find(item => item.value === previewFirstScene)?.label }}</SelectValue>
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem
                        v-for="item in previewStarts"
                        :key="item.value"
                        :value="item.value"
                      >
                        {{ item.label }}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div class="video-field">
                  <label for="preview-seconds">片段时长</label>
                  <Select
                    v-model="previewSeconds"
                    :disabled="busy || running"
                  >
                    <SelectTrigger id="preview-seconds">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="30">
                        30秒
                      </SelectItem><SelectItem value="60">
                        60秒
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <Button
                  data-test="preview-video"
                  variant="outline"
                  :disabled="busy || running || !paintingsReady"
                  @click="preview"
                >
                  <AppIcon name="video" />生成{{ previewSeconds }}秒试片
                </Button>
              </div>
              <p class="muted">
                从所选起点截取，片尾不足时使用剩余时长；原音频、字幕和已有成片保持不变。
              </p>
              <template v-if="previewKey && selected.preview">
                <div class="video-preview-stage">
                  <div class="video-cinema-header">
                    <span class="video-preview-badge"><AppIcon name="video" />试片预览（非正式成片）</span>
                    <span class="video-cinema-meta">原声 {{ selected.preview.start.toFixed(2) }}—{{ selected.preview.end.toFixed(2) }} 秒 · 检查完仍需确认完整视频</span>
                  </div>
                  <video
                    v-if="previewUrl"
                    :src="previewUrl"
                    controls
                    preload="metadata"
                    aria-label="原声试片（非正式成片）"
                    @error="mediaError = '试片无法播放，请重新生成试片。'"
                  />
                  <p
                    v-else
                    class="muted video-preview-loading"
                    role="status"
                  >
                    正在读取本次试片…
                  </p>
                </div>
                <div
                  v-if="!staticMode"
                  class="video-thumbnails"
                >
                  <Button
                    v-for="frame in previewFrames"
                    :key="frame.sceneIndex"
                    type="button"
                    variant="outline"
                    class="video-thumbnail h-auto whitespace-normal"
                    :aria-label="`查看第${frame.sceneIndex + 1}镜校对`"
                    @click="focusScene(frame.sceneIndex)"
                  >
                    <img
                      :src="frame.src"
                      :alt="`第${frame.sceneIndex + 1}镜渲染缩略图`"
                      loading="lazy"
                      width="1920"
                      height="1080"
                    >
                    <span>第 {{ frame.sceneIndex + 1 }} 镜 · {{ scenes[frame.sceneIndex]?.title }}</span>
                  </Button>
                </div>
                <p
                  v-if="!staticMode"
                  class="muted"
                >
                  缩略图来自本次试片，最多展示12镜。点击可定位校对；修改后需重新生成试片。
                </p>
              </template>
              <div class="video-render-action">
                <div>
                  <h3>画面确认后，制作完整视频</h3>
                  <p class="muted">
                    {{ renderBlockReason || '使用当前校对与完整原声，保留原音频和已有成片。' }}
                  </p>
                </div>
                <Button
                  data-test="render-video"
                  class="video-primary-action"
                  :disabled="busy || running || !completePlan || !paintingsReady"
                  @click="resume(true)"
                >
                  <AppIcon name="video" />确认并生成视频
                </Button>
              </div>
            </section>
            <div class="sticky-actions video-sticky-actions">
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
      <section
        v-else
        class="panel video-empty"
      >
        <AppIcon name="video" />
        <h2>还没有视频任务</h2>
        <p class="muted">
          选择本书音频和制作方式，准备字幕后，在这里查看进度和成片。
        </p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.video-page, .video-workspace, .video-task-workspace { display: grid; grid-template-columns: minmax(0, 1fr); gap: 20px; min-width: 0; }
.video-backbar { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-width: 0; }
.video-backbar .back-link { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; font: 400 12px/18px var(--font-mono); }
.video-backbar .back-link:hover, .video-backbar button .app-icon { color: var(--video-accent); }
.video-backbar button { min-height: 30px; height: auto; padding: 6px 14px; flex-shrink: 0; font: 400 12px/16px var(--font-mono); }
.video-title-row { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
.video-heading h1 { margin: 0; font-size: 24px; line-height: 32px; font-weight: 700; letter-spacing: -.5px; }
.video-heading p { margin: 4px 0 0; font-size: 14px; line-height: 20px; }
.video-environment-badge { padding: 2px 10px; border: 1px solid var(--video-border); border-radius: 999px; background: var(--video-surface); color: var(--video-accent); font: 400 12px/16px var(--font-mono); }
.video-page :deep(.project-navigation) { margin: 0; }
.video-inputs, .video-job, .video-proofread, .video-refinement, .video-preview { display: grid; grid-template-columns: minmax(0, 1fr); gap: 20px; padding: 24px; min-width: 0; }
.video-inputs { gap: 20px; }
.video-setup { padding: 0; }
.video-setup-trigger { display: flex; align-items: center; gap: 14px; width: 100%; padding: 18px 24px; text-align: left; }
.video-setup-trigger > span { flex: 1; min-width: 0; display: grid; gap: 4px; }
.video-setup-trigger > .app-icon:first-child { color: var(--video-accent); width: 22px; height: 22px; }
.video-setup-trigger > .app-icon:last-child { transform: rotate(90deg); transition: transform 180ms; }
.video-setup-trigger[data-state='open'] > .app-icon:last-child { transform: rotate(-90deg); }
.video-setup-trigger::after { display: none; }
.video-setup-trigger:hover { background: var(--accent); }
.video-setup-trigger .video-section-title { border: 0; padding: 0; }
.video-setup .video-inputs { border-top: 1px solid var(--border); }
.video-setup .video-inputs[data-state='closed'] { padding: 0; border: 0; }
.video-workspace .panel { margin: 0; background: var(--panel-surface); box-shadow: var(--panel-shadow); }
.video-workspace .muted { margin: 0; font: 400 12px/1.75 var(--font-sans); }
.video-inputs > .muted { line-height: 16px; }
.video-workspace :deep(button), .video-workspace :deep(input) { font-family: var(--font-sans); font-size: 13px; }
.video-workspace :deep(label) { margin: 0; }
.video-workspace :deep([data-slot='select-trigger']) { background: var(--input-surface); }
.video-section-title { display: flex; align-items: center; margin: 0; padding-left: 12px; border-left: 3px solid var(--video-accent); color: var(--foreground); font-size: 16px; line-height: 24px; font-weight: 650; }
.video-form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px 16px; }
.video-field { display: grid; align-content: start; gap: 6px; min-width: 0; }
.video-field label { color: var(--text-secondary); font: 500 13px/20px var(--font-sans); }
.video-field [role='combobox'] { width: 100%; min-width: 0; }
.video-inputs [role='combobox'] { height: 42px; padding: 12px; }
.video-subtitle-source { grid-column: 1 / -1; }
.video-workspace :deep([data-slot='select-value']) { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
.video-field .muted { font-size: 12px; line-height: 1.65; }
.video-inputs :deep(.audio-player:not([data-theme='oled'])) { background: var(--player-surface); border-color: var(--player-line); }
.video-workspace :deep(.audio-waveform) { padding: 12px; border: 1px solid var(--player-line); border-radius: 12px; background: var(--player-surface); }
.video-workspace :deep(.waveform-surface), .video-workspace :deep(.waveform-image) { height: 48px; }
.video-workspace :deep(.player-times) { padding-top: 8px; border-top: 1px solid var(--player-line); margin: 4px 0 0; font-size: 10px; line-height: 15px; }
.video-workspace :deep(.player-times > span:first-child) { color: var(--player-muted); }
.video-workspace :deep(.player-tools) { padding: 0; border: 0; margin-top: 16px; }
.video-workspace :deep(.player-art) { background: color-mix(in srgb, var(--player-accent) 10%, transparent); border-color: color-mix(in srgb, var(--player-accent) 30%, transparent); }
.video-workspace :deep(.player-state) { padding: 4px 12px; border: 1px solid color-mix(in srgb, var(--player-accent) 30%, transparent); border-radius: 999px; background: color-mix(in srgb, var(--player-accent) 10%, transparent); }
.video-workspace :deep(.player-jump) { width: auto; gap: 4px; background: var(--input-surface); }
.video-workspace :deep(.player-jump span) { display: inline; font-size: 10px; }
.video-primary-action { height: auto; min-height: 44px; padding: 12px 24px; border: 0; border-radius: 10px; color: var(--video-action-foreground); font-weight: 650; background: var(--video-action-gradient); box-shadow: var(--video-glow); }
.video-primary-action:hover:not(:disabled) { filter: brightness(1.07); }
.video-inputs > .video-primary-action { width: 100%; }
.video-block-reason { margin-top: -12px; color: var(--warning); }
.video-theme-field { grid-column: 1 / -1; }
.video-runtime { padding: 0; overflow: hidden; border: 1px solid var(--border); border-radius: 12px; background: color-mix(in srgb, var(--input-surface) 75%, transparent); }
.video-inline-details { font-size: 12px; color: var(--muted-foreground); }
.video-inline-details summary { cursor: pointer; font-weight: 500; color: var(--text-secondary); }
.video-inline-details p { margin-top: 8px; }
.video-runtime-trigger { display: flex; width: 100%; align-items: center; justify-content: space-between; gap: 16px; padding: 20px; text-align: left; }
.video-runtime-trigger > span { display: grid; gap: 4px; min-width: 0; }
.video-runtime-trigger .video-section-title { font-size: 14px; }
.video-runtime-trigger .video-section-title { border-color: var(--info); }
.video-runtime-trigger .muted { padding-left: 15px; font-size: 12px; }
.video-runtime-trigger > .app-icon { transform: rotate(90deg); transition: transform 180ms; }
.video-runtime-trigger::after { display: none; }
.video-runtime-trigger[data-state='open'] > .app-icon { transform: rotate(-90deg); }
.video-runtime-trigger:hover { background: color-mix(in srgb, var(--secondary) 40%, transparent); }
.video-runtime-content { display: grid; gap: 20px; padding: 20px 24px 24px; border-top: 1px solid var(--border); }
.video-runtime-content[data-state='closed'] { padding: 0; border: 0; }
.video-path { display: flex; gap: 8px; min-width: 0; }
.video-path input { min-width: 0; }
.video-job-heading, .video-refinement-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding-bottom: 16px; border-bottom: 1px solid var(--border); }
.video-job-heading > div { min-width: 0; }
.video-job-heading p { margin-top: 4px; padding-left: 15px; font-size: 12px; }
.video-job-heading [role='combobox'] { width: auto; min-width: 0; max-width: 360px; }
.video-task-workspace { scroll-margin-top: calc(var(--workspace-sticky-top) + 20px); }
.video-section-nav { position: sticky; top: 72px; z-index: 20; display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px 16px; padding: 10px 14px; border: 1px solid var(--border); border-radius: 8px; background: var(--card); box-shadow: var(--panel-shadow); }
.video-section-links { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.video-section-links > span { padding-inline: 8px; font-size: 12px; color: var(--muted-foreground); }
.video-section-links button { gap: 6px; }
.video-section-links button.is-active { background: var(--video-surface); color: var(--video-accent); border: 1px solid var(--video-border); }
.video-section-links .app-icon { color: var(--video-accent); }
.video-mini-player { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding-left: 12px; border-left: 1px solid var(--border); }
.video-mini-time { font: 400 12px/18px var(--font-mono); font-variant-numeric: tabular-nums; color: var(--text-secondary); }
.video-sticky-actions { margin-top: 0; border-color: var(--video-border); box-shadow: var(--video-glow); }
.video-proofread, .video-refinement, .video-preview { scroll-margin-top: calc(var(--workspace-sticky-top) + 72px); }
.video-proofread:focus-visible, .video-refinement:focus-visible, .video-preview:focus-visible { outline: 2px solid var(--video-accent); outline-offset: 4px; }
.video-job-actions { gap: 12px; margin: 0; }
.video-stop-action { color: var(--destructive); border-color: color-mix(in srgb, var(--destructive) 33%, transparent); }
.video-publish-action { margin-left: auto; }
.video-proofread .video-section-title { border-color: var(--info); }
.video-scene-count { padding: 4px 12px; border-radius: 6px; color: var(--video-accent); background: var(--video-surface); font: 500 12px/20px var(--font-mono); white-space: nowrap; align-self: flex-start; }
.video-editor-heading { display: grid; gap: 6px; }
.video-draft-status { margin: -12px 0 0; }
.video-draft-status p { font-size: 12px; }
.video-editor-actions { margin: 0; padding-top: 16px; border-top: 1px solid var(--border); gap: 12px; }
.video-preview-controls { display: grid; grid-template-columns: minmax(0, 2fr) minmax(100px, 1fr) auto; gap: 16px; align-items: end; }
.video-preview .video-section-title { border-color: var(--primary); }
.video-preview-empty { display: grid; justify-items: center; align-content: center; gap: 10px; min-height: 200px; padding: 24px; border: 1px dashed var(--input-border); border-radius: 12px; background: var(--input-surface); text-align: center; }
.video-preview-empty > .app-icon { width: 28px; height: 28px; color: var(--video-accent); }
.video-preview-empty strong { font-size: 14px; font-weight: 500; }
.video-preview-empty p { margin: 0; color: var(--muted-foreground); font-size: 12px; line-height: 1.7; }
.video-cinema-stage, .video-preview-stage { display: grid; gap: 12px; padding: 16px; border: 1px solid var(--video-border); border-radius: 16px; background: radial-gradient(ellipse at 50% 0%, color-mix(in srgb, var(--video-accent) 12%, transparent), transparent 65%), var(--terminal); box-shadow: var(--panel-shadow); }
.video-preview-stage { border-color: color-mix(in srgb, var(--info) 35%, var(--border)); background: radial-gradient(ellipse at 50% 0%, color-mix(in srgb, var(--info) 9%, transparent), transparent 65%), var(--terminal); }
.video-cinema-header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; }
.video-cinema-badge, .video-preview-badge { display: inline-flex; align-items: center; gap: 6px; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; }
.video-cinema-badge { border: 1px solid color-mix(in srgb, var(--primary) 35%, transparent); background: color-mix(in srgb, var(--primary) 14%, transparent); color: var(--primary); }
.video-preview-badge { border: 1px solid color-mix(in srgb, var(--info) 35%, transparent); background: color-mix(in srgb, var(--info) 12%, transparent); color: var(--info); }
.video-cinema-badge .app-icon, .video-preview-badge .app-icon { width: 14px; height: 14px; }
.video-cinema-meta { font: 400 12px/18px var(--font-mono); font-variant-numeric: tabular-nums; color: var(--muted-foreground); }
.video-preview-loading { padding: 24px 0; text-align: center; }
.video-thumbnails { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
.video-thumbnail { display: grid; gap: 8px; text-align: left; border: 1px solid var(--border); border-radius: 8px; padding: 8px; background: var(--card); min-width: 0; }
.video-thumbnail img { width: 100%; height: auto; aspect-ratio: 16 / 9; border-radius: 4px; }
.video-thumbnail span { font-size: 12px; overflow-wrap: anywhere; }
.video-storyboard-notes { display: grid; gap: 8px; padding: 16px; border-left: 3px solid var(--warning); background: var(--warning-surface); border-radius: 0 8px 8px 0; }
.video-storyboard-notes h3 { margin: 0; color: var(--warning); font-size: 14px; font-weight: 600; }
.video-storyboard-notes ul { padding: 0; margin: 8px 0 0; max-height: 220px; overflow-y: auto; }
.video-storyboard-notes li { display: flex; gap: 10px; align-items: baseline; margin-top: 6px; font: 400 13px/1.7 var(--font-sans); }
.video-storyboard-notes button { padding: 0; height: auto; color: var(--primary); flex-shrink: 0; }
.video-scenes { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-items: start; gap: 20px; max-height: 760px; overflow: auto; padding: 3px; }
.video-render-action { display: flex; align-items: center; justify-content: space-between; gap: 24px; border-top: 1px solid var(--border); padding-top: 16px; }
.video-render-action .muted { max-width: 640px; }
.video-render-action h3 { margin: 0 0 6px; font-size: 15px; font-weight: 600; }
.video-render-action button { flex-shrink: 0; }
.video-empty { display: grid; justify-items: center; gap: 12px; padding: 40px 24px; text-align: center; }
.video-empty > .app-icon { width: 32px; height: 32px; color: var(--video-accent); }
.video-empty h2 { margin: 0; font-size: 16px; }
video { display: block; width: 100%; max-height: 640px; aspect-ratio: 16 / 9; background: #020617; border: 1px solid color-mix(in srgb, var(--input-border) 70%, transparent); border-radius: 12px; box-shadow: 0 18px 36px -14px #00000080; }
@media (max-width: 1100px) { .video-job-heading, .video-refinement-heading, .video-render-action { align-items: stretch; flex-direction: column; gap: 12px; } .video-job-heading [role='combobox'] { width: 100%; max-width: none; } }
@media (max-width: 980px) { .video-form-grid, .video-scenes, .video-preview-controls { grid-template-columns: minmax(0, 1fr); } .video-mini-player { padding-left: 0; border-left: 0; } }
@media (max-width: 600px) { .video-backbar { align-items: flex-start; flex-direction: column; gap: 12px; } .video-backbar button { align-self: flex-end; } .video-publish-action { margin-left: 0; } .video-thumbnails { grid-template-columns: minmax(0, 1fr); } .video-job-actions, .video-editor-actions { align-items: stretch; flex-direction: column; } }
@media (max-width: 520px) { .video-inputs, .video-job, .video-proofread, .video-refinement, .video-preview { padding: 16px; } .video-runtime-content { padding: 16px; } .video-runtime-trigger, .video-setup-trigger { padding: 16px; } .video-runtime-trigger .muted { display: none; } .video-section-nav > span { flex-basis: 100%; } }
@media (prefers-reduced-motion: reduce) { .video-setup-trigger > .app-icon, .video-runtime-trigger > .app-icon { transition: none; } }
@media (prefers-reduced-transparency: reduce) { .video-workspace .panel { background: var(--card); } }
</style>
