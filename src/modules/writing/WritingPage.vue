<script setup lang="ts">
import { listReturn } from '../../app/router/listReturn'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Collapsible, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, onBeforeRouteLeave, onBeforeRouteUpdate, useRouter, useRoute } from 'vue-router'
import * as api from '../../services/ai'
import * as audioApi from '../../services/audio'
import { chooseAudio, chooseSourceDocument, getProject, getChapter, isDesktop, linkAsset, listAssets } from '../../services/projects'
import { errorMessage } from '../../services/verification'
import { emptyPublishing, type ModelProvider, type PublishingContent, type PublishingField, type PublishingTextField, type WritingVersion } from '../../types/ai'
import { generationJobs, generationKey, isGenerating, startWritingGeneration, cancelGenerationJob, dismissGeneration } from '../../services/generation'
import { automationRuns, isProductionQueueRun, refreshAutomation, stages } from '../../services/automation'
import CoverDesignPreview from '../../components/CoverDesignPreview.vue'
import type { Asset } from '../../types/project'
import type { AudioFormat, AudioJob, AudioJobAction, AudioJobStatus, AudioJobView } from '../../types/audio'
import { useOperation } from '../../composables/useOperation'
import { useQueryState } from '../../composables/useQueryState'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { countChars } from '../../lib/text'
import { readDraft } from '../../services/drafts'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import NarrationPanel from './NarrationPanel.vue'
import WritingRevisionPanel from './WritingRevisionPanel.vue'
import WritingAudioPanel from './WritingAudioPanel.vue'
import WritingCandidatePanel from './WritingCandidatePanel.vue'
import WritingHistoryPanel from './WritingHistoryPanel.vue'
import { writingFields, writingFieldTab } from './writingFields'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import OperationFeedback from '../../components/OperationFeedback.vue'
import { requestConfirmation } from '../../composables/useConfirmation'
import { useCopyFeedback } from '../../composables/useCopyFeedback'
import CopyButton from '../../components/CopyButton.vue'
import { chapterIdFromQuery, chapterOwner, chapterQuery, belongsToChapter, type Chapter } from '../../types/chapter'
const shelfLink = listReturn('/projects')
const props = defineProps<{ id: string }>()
const route = useRoute()
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const chapter = ref<Chapter | null>(null)
const scopeInput = computed(() => chapterId.value ? { chapterId: chapterId.value } : {})
const readAudioView = () => audioApi.getAudioJobView(props.id, typeof route.query.audioJob === 'string' ? route.query.audioJob : undefined, chapterId.value)
const router = useRouter()
const desktop = isDesktop()
const title = ref('')
const generation = computed(() => generationJobs.get(generationKey(props.id, 'writing', chapterId.value)))
const automaticRun = computed(() => automationRuns.value.find(item => item.projectId === props.id && belongsToChapter(item, chapterId.value) && item.input.workflowVersion === 2 && isProductionQueueRun(item)))
const generating = computed(() => isGenerating(generation.value))
const ready = ref(false)
const providers = ref<ModelProvider[]>([])
const providerId = ref('')
const versions = ref<WritingVersion[]>([])
const audioAssets = ref<Asset[]>([])
const documents = ref<Asset[]>([])
const sourceNotes = ref('')
const audioView = ref<AudioJobView | null>(null)
const audioConfirmation = ref<{ job: AudioJob; action: 'cancel' | 'confirm_notebook'; url?: string } | null>(null)
const audioSourceKey = ref('')
const audioFormat = ref<AudioFormat>('deep_dive')
const clock = ref(Date.now())
let audioPollTimer: ReturnType<typeof globalThis.setInterval> | undefined
let clockTimer: ReturnType<typeof globalThis.setInterval> | undefined
const selected = ref<WritingVersion | null>(null)
const blueGold = ref(false)
const coverChoice = computed(() => blueGold.value ? { coverTemplateId: 'blueGold' as const } : {})
const draft = ref(emptyPublishing())
const original = ref(emptyPublishing())
const dirty = computed(() => {
  const current = draft.value
  const baseline = original.value
  for (const key of ['title', 'description', 'tags', 'audioPrompt', 'narrationScript', 'coverTitle', 'coverSubtitle', 'coverPromptLandscape', 'coverPromptPortrait', 'coverPromptWidescreen'] as const) {
    if ((current[key] ?? '') !== (baseline[key] ?? '')) return true
  }
  return JSON.stringify(current.coverDesign ?? null) !== JSON.stringify(baseline.coverDesign ?? null)
})
const taskId = computed(() => generating.value ? generation.value?.id ?? '' : '')
const liveContent = computed(() => generation.value?.preview ?? {})
const cancelling = computed(() => generation.value?.cancelling ?? false)
const revisionOpen = ref(false)
const revisionFields = ref<PublishingField[]>(['title'])
const revisionInstruction = ref('')
const revising = computed(() => generating.value && generation.value?.mode === 'revision')
const preview = computed(() => {
  const result = generation.value?.result
  return result && 'taskId' in result ? result : null
})
const revisionLocked = computed(() => revising.value || !!preview.value)
const activeTab = useQueryState('tab', 'publishing', ['publishing', 'audio', 'cover'])
const audioMode = ref<'narration' | 'notebook'>(route.query.audioJob ? 'notebook' : 'narration')
let audioModeTouched = false
function selectAudioMode(mode: 'narration' | 'notebook') {
  audioModeTouched = true
  audioMode.value = mode
}
const clipboard = useCopyFeedback()
const copiedField = clipboard.copied
const copyLabel = ref('')
const historyOpen = ref(false)
const historyVersionId = ref<string | null>(null)
const historyVersion = computed(() => versions.value.find(version => version.id === historyVersionId.value))
const historyAudioCompatible = computed(() => !chapterId.value || (!!historyVersion.value?.sourceSnapshot && !!selected.value?.sourceSnapshot
  && JSON.stringify({ ...historyVersion.value.sourceSnapshot, targetDurationSeconds: null }) === JSON.stringify({ ...selected.value.sourceSnapshot, targetDurationSeconds: null })))
const candidateVersion = computed(() => versions.value[0]?.sourceType === 'ai' && versions.value[0]?.id !== selected.value?.id ? versions.value[0] : null)
const candidateVisible = computed(() => !preview.value && (generating.value || !!candidateVersion.value))
const candidateContent = computed(() => generating.value ? liveContent.value : candidateVersion.value?.content ?? {})
const candidateStatus = computed(() => generating.value ? Object.keys(liveContent.value).length ? '正在接收' : '等待返回' : '生成完成')
const versionSource = (version: WritingVersion) => version.sourceType === 'ai' ? 'AI 生成' : version.sourceType === 'mixed' ? 'AI 生成后修改' : '手动修改'
async function viewCandidate() {
  historyVersionId.value = candidateVersion.value?.id ?? null
  historyOpen.value = true
  await nextTick()
  globalThis.document.getElementById('writing-version')?.focus()
}
const savedFlash = ref(false)
const waitingSeconds = ref(0)
let savedTimer: ReturnType<typeof globalThis.setTimeout> | undefined
let waitingTimer: ReturnType<typeof globalThis.setInterval> | undefined
watch(taskId, id => {
  globalThis.clearInterval(waitingTimer)
  if (!id) return
  const started = generation.value?.startedAt ?? Date.now(); waitingSeconds.value = Math.floor((Date.now() - started) / 1000)
  waitingTimer = globalThis.setInterval(() => { waitingSeconds.value = Math.floor((Date.now() - started) / 1000) }, 1000)
}, { immediate: true })
function flashSave() {
  globalThis.clearTimeout(savedTimer); savedFlash.value = true
  savedTimer = globalThis.setTimeout(() => { savedFlash.value = false }, 1000)
}
const tabs = [
  { value: 'publishing', label: '发布文案', icon: 'pen' },
  { value: 'audio', label: '音频制作', icon: 'headphones' },
  { value: 'cover', label: '封面素材', icon: 'image' },
] as const
const { busy: operationBusy, error, message, operation, run } = useOperation()
const busy = computed(() => operationBusy.value || generating.value)
// Preserve the current source when a newer history entry has not been adopted.
const draftRequired = computed(() => dirty.value || selected.value?.id !== versions.value[0]?.id || !!generation.value)
const autosave = useEditorDraft(() => chapterOwner(props.id, chapterId.value), 'writing', draft, () => selected.value?.id ?? null, draftRequired, ready, prepareLeave)
const audioBrowser = computed(() => audioView.value?.browser ?? null)
const audioJob = computed(() => audioView.value?.job ?? null)
const activeAudioJob = computed(() => {
  const job = audioView.value?.activeJob
  return job && !['succeeded', 'cancelled'].includes(job.status) ? job : null
})
const otherActiveAudioJob = computed(() => activeAudioJob.value && (activeAudioJob.value.projectId !== props.id || !belongsToChapter(activeAudioJob.value, chapterId.value)) ? activeAudioJob.value : null)
const shownAudioJob = computed(() => route.query.audioJob && audioJob.value ? audioJob.value : otherActiveAudioJob.value ?? audioJob.value)
const completedAudioId = computed(() => shownAudioJob.value?.projectId === props.id && shownAudioJob.value.status === 'succeeded' ? shownAudioJob.value.assetId : null)
watch([() => route.query.audioJob, () => activeAudioJob.value?.id, () => shownAudioJob.value?.id], ([queryJob, liveId, shownId]) => {
  if (queryJob || liveId || (shownId && !audioModeTouched)) audioMode.value = 'notebook'
})
const selectedDocument = computed(() => documents.value.find(item => `asset:${item.id}` === audioSourceKey.value) ?? null)
const audioSourceReady = computed(() => audioSourceKey.value === 'text' || audioSourceKey.value === 'chapter'
  ? !!sourceNotes.value.trim()
  : !!selectedDocument.value && selectedDocument.value.existsStatus === 'available')
const audioFieldsReady = computed(() => [draft.value.title, draft.value.description, draft.value.audioPrompt].every(value => value.trim()))
const canStartAudio = computed(() => desktop && ready.value && !busy.value && !!audioBrowser.value?.supported
  && !activeAudioJob.value && !automaticRun.value && audioFieldsReady.value
  && audioSourceReady.value)
const liveAudioStatuses = new Set<AudioJobStatus>(['created', 'waiting_login', 'preparing', 'generating', 'downloading', 'importing'])
function accept(version: WritingVersion | null) {
  selected.value = version
  blueGold.value = version?.coverTemplateId === 'blueGold'
  draft.value = { ...emptyPublishing(), ...version?.content }
  original.value = { ...draft.value, coverDesign: draft.value.coverDesign ? { ...draft.value.coverDesign } : undefined }
}
function canDiscard(returnFocusId?: string) { return (!dirty.value && !preview.value) || requestConfirmation(preview.value ? '候选结果尚未采用，确定放弃？' : '当前内容尚未保存，确定放弃修改？', returnFocusId) }
function prepareLeave() { return !operationBusy.value }
const canLeave = async () => {
  if (!prepareLeave()) return false
  try { if (ready.value) await autosave.flush(); return true } catch { return false }
}
onBeforeRouteLeave(canLeave)
onBeforeRouteUpdate((to, from) => (to.params.id === from.params.id && to.query.chapter === from.query.chapter && to.query.audioJob === from.query.audioJob && to.query.writingVersion === from.query.writingVersion) || canLeave())
function beforeUnload(event: globalThis.BeforeUnloadEvent) { if (dirty.value || busy.value || preview.value) event.preventDefault() }
globalThis.addEventListener('beforeunload', beforeUnload)
onBeforeUnmount(() => { globalThis.removeEventListener('beforeunload', beforeUnload); globalThis.clearTimeout(savedTimer); globalThis.clearInterval(waitingTimer) })
function setAssets(files: Asset[]) {
  documents.value = files.filter(asset => asset.assetType === 'document')
  audioAssets.value = files.filter(asset => asset.assetType === 'audio')
  if (chapterId.value) { audioSourceKey.value = 'chapter'; return }
  if (audioSourceKey.value.startsWith('asset:') && documents.value.some(item => `asset:${item.id}` === audioSourceKey.value)) return
  if (audioSourceKey.value === 'text') {
    if (sourceNotes.value.trim()) return
    audioSourceKey.value = ''
  }
  const available = documents.value.find(item => item.existsStatus === 'available')
  audioSourceKey.value = available ? `asset:${available.id}` : sourceNotes.value.trim() ? 'text' : ''
}
async function refreshAudioAssets() {
  setAssets(await listAssets(props.id, chapterId.value))
}
function applyAudioView(next: AudioJobView, refreshOnSuccess = true) {
  const previous = audioView.value
  audioView.value = next
  const nextJob = shownAudioJob.value
  const previousJob = [previous?.job, previous?.activeJob].find(job => job?.id === nextJob?.id)
  if (previous && nextJob?.errorMessage && ['waiting_user', 'failed'].includes(nextJob.status) &&
    (previousJob?.errorMessage !== nextJob.errorMessage || previousJob?.errorCode !== nextJob.errorCode || previousJob?.runId !== nextJob.runId)) {
    error.value = `《${nextJob.projectTitle}》的音频任务：${nextJob.errorMessage}`
  }
  if (refreshOnSuccess && next.job?.status === 'succeeded' &&
    (previous?.job?.status !== 'succeeded' || previous?.job?.assetId !== next.job.assetId)) {
    void refreshAudioAssets().catch(cause => { error.value = errorMessage(cause) })
  }
}
async function refreshAudio(showFailure = false) {
  try { applyAudioView(await readAudioView()) }
  catch (cause) { if (showFailure) error.value = errorMessage(cause) }
}
function startAudioTimers() {
  if (!desktop || audioPollTimer) return
  audioPollTimer = globalThis.setInterval(() => {
    if (!globalThis.document.hidden && (activeAudioJob.value || (shownAudioJob.value && isLiveAudio(shownAudioJob.value)))) void refreshAudio()
  }, 15_000)
  clockTimer = globalThis.setInterval(() => {
    if (!globalThis.document.hidden && (activeAudioJob.value || (shownAudioJob.value && isLiveAudio(shownAudioJob.value)))) clock.value = Date.now()
  }, 30_000)
}
function stopAudioTimers() {
  globalThis.clearInterval(audioPollTimer)
  globalThis.clearInterval(clockTimer)
  audioPollTimer = undefined
  clockTimer = undefined
}
function refreshAudioOnFocus() { if (desktop) void refreshAudio() }
function refreshAudioOnVisibility() { if (desktop && !globalThis.document.hidden) void refreshAudio() }
const load = () => run(async () => {
  ready.value = false
  const [project, models, saved, recovery, files, savedAudio, sourceChapter] = await Promise.all([getProject(props.id), api.listProviders(), api.listVersions(props.id, 'publishing', chapterId.value), readDraft<PublishingContent>(chapterOwner(props.id, chapterId.value), 'writing'), listAssets(props.id, chapterId.value), readAudioView(), chapterId.value ? getChapter(props.id, chapterId.value) : null])
  if (chapterId.value && !sourceChapter) throw new Error('章节内容无法读取，请返回章节资料检查。')
  chapter.value = sourceChapter
  title.value = sourceChapter ? `${project.title} · ${sourceChapter.title}` : project.title
  sourceNotes.value = sourceChapter ? sourceChapter.content : project.sourceNotes
  setAssets(files)
  // Restore task history without replaying past errors as new notifications.
  audioView.value = savedAudio
  providers.value = models.filter(p => p.isEnabled && p.modelKind === 'text')
  providerId.value = providers.value.find(p => p.isDefault)?.id ?? providers.value[0]?.id ?? ''
  versions.value = saved
  accept(recovery ? saved.find(v => v.id === recovery.basedOn) ?? null : saved[0] ?? null)
  if (recovery) {
    draft.value = { ...emptyPublishing(), ...recovery.content }
    if (dirty.value) message.value = '已恢复自动暂存的草稿，保存修改后才会新增历史版本。'
  }
  if (typeof route.query.writingVersion === 'string') {
    const requested = saved.find(version => version.id === route.query.writingVersion)
    if (!requested) error.value = '本次创作版本不可读取，请保留当前稿并检查任务。'
    else if (recovery) {
      historyVersionId.value = requested.id; historyOpen.value = true
      message.value = '本次创作方案已在历史对照中打开，当前暂存稿保持不变。'
    } else accept(requested)
  }
  if (route.query.coverLayout === 'blueGold') blueGold.value = true
  if (generation.value?.revision) {
    revisionOpen.value = true
    revisionFields.value = [...generation.value.revision.fields]
    revisionInstruction.value = generation.value.revision.instruction
  }
  ready.value = true
})
watch([ready, () => generation.value?.status], () => {
  const job = generation.value
  if (!ready.value || !job || isGenerating(job)) return
  if (job.error) {
    error.value = job.error
    dismissGeneration(job)
    return
  }
  const result = job.result
  if (!result || 'assetType' in result) return
  if ('taskId' in result) {
    revisionOpen.value = true
    revisionFields.value = [...result.fields]
    return
  }
  versions.value = [result, ...versions.value.filter(version => version.id !== result.id)]
  const first = !selected.value && !dirty.value
  if (first) accept(result)
  historyVersionId.value = result.id; historyOpen.value = !first
  message.value = first ? `已生成并保存 v${result.versionNo}，可继续编辑。` : `已保存备选 v${result.versionNo}。当前内容保留，可在版本对照中取用。`
  dismissGeneration(job)
})
async function switchVersion(id: string | null) {
  if (await canDiscard('writing-version')) accept(versions.value.find(v => v.id === id) ?? null)
}
async function persistWriting() {
  await autosave.flush()
  const saved = await api.saveWriting({ projectId: props.id, ...scopeInput.value, kind: 'publishing', content: { ...draft.value }, basedOn: selected.value?.id ?? null, isConfirmed: false })
  const selectedLayout = blueGold.value
  accept(saved); versions.value = [saved, ...versions.value]
  blueGold.value = selectedLayout
  await autosave.flush()
}
const save = () => run(async () => { await persistWriting(); flashSave() })
function isLiveAudio(job: AudioJob) { return liveAudioStatuses.has(job.status) }
const addSourceDocument = () => run(async () => {
  const path = await chooseSourceDocument()
  if (!path) return
  const id = await linkAsset(props.id, path)
  await refreshAudioAssets()
  const linked = documents.value.find(item => item.id === id)
  if (!linked) throw new Error('所选文件不是支持的书籍资料。')
  audioSourceKey.value = `asset:${linked.id}`
  message.value = '原书文件已加入本书来源，启动自动任务时会核验文件指纹。'
})
const startAudio = () => run(async () => {
  if (!audioBrowser.value?.supported) throw new Error(audioBrowser.value?.message || '当前平台暂不支持应用内自动音频。')
  if (!audioSourceReady.value) throw new Error('请选择可用的原书文件或书籍资料文本。')
  if (dirty.value || !selected.value) await persistWriting()
  if (!selected.value) throw new Error('请先保存一套音频提示词。')
  const source = chapterId.value ? { kind: 'chapter' as const, chapterId: chapterId.value } : audioSourceKey.value === 'text'
    ? { kind: 'text' as const }
    : { kind: 'asset' as const, assetId: selectedDocument.value!.id }
  applyAudioView(await audioApi.startAudioJob({ projectId: props.id, writingVersionId: selected.value.id, source, format: audioFormat.value }))
  message.value = '自动音频任务已启动。请按提示完成 Google 登录，后续生成和下载会持续跟进。'
})
const controlAudio = (job: AudioJob, action: AudioJobAction) => {
  if (action === 'cancel') { audioConfirmation.value = { job, action }; return }
  return run(async () => {
    if (action === 'resume' && !job.notebookUrl && ['creating_notebook', 'verify_remote'].includes(job.stage)) {
      const view = await readAudioView()
      applyAudioView(view)
      const url = view.browser.url
      if (!view.browser.open || !url) throw new Error('请先点击“查看网站”，打开原任务的空白笔记本，再继续跟进。')
      audioConfirmation.value = { job, action: 'confirm_notebook', url }
      return
    }
    applyAudioView(await audioApi.controlAudioJob(job.id, action))
    message.value = action === 'open_browser' ? '已显示应用内任务网站。'
      : action === 'refresh_browser' || action === 'reopen_browser' ? job.status === 'succeeded' ? '已重新加载任务网站。' : '已重新加载任务网站。请核对页面，准备好后点击“继续跟进”。'
      : action === 'pause' ? '已暂停本地跟进，Google 中的生成状态不受影响。'
        : action === 'resume' ? '已继续跟进当前任务。'
          : '已停止本地跟进。Google 中已提交的生成可能仍在继续。'
  }, action === 'resume' ? 'resumeAudio' : '')
}
const confirmAudio = () => run(async () => {
  const pending = audioConfirmation.value
  if (!pending) return
  applyAudioView(await (pending.url
    ? audioApi.controlAudioJob(pending.job.id, pending.action, pending.url)
    : audioApi.controlAudioJob(pending.job.id, pending.action)))
  audioConfirmation.value = null
  message.value = pending.action === 'cancel' ? '已停止本地跟进。Google 中已提交的生成可能仍在继续。' : '已关联当前笔记本并继续原任务。'
})
const importAudio = () => run(async () => {
  const path = await chooseAudio()
  if (!path) return
  await linkAsset(props.id, path, null, chapterId.value)
  await refreshAudioAssets()
  message.value = '音频已导入。可在视频制作中识别字幕并生成原声 MG 视频，也可使用外部剪辑工具。'
})
const generate = () => run(async () => {
  await startWritingGeneration({ ...coverChoice.value, projectId: props.id, ...scopeInput.value, providerId: providerId.value }, title.value)
})
function openRevision() { revisionOpen.value = true }
function selectRevision(field: PublishingField, checked: boolean | 'indeterminate') {
  revisionFields.value = checked === true ? [...revisionFields.value, field] : revisionFields.value.filter(key => key !== field)
}
const generateRevision = () => run(async () => {
  if (dirty.value) await persistWriting()
  if (!selected.value) throw new Error('请先生成或保存一套内容。')
  await startWritingGeneration({ ...coverChoice.value, projectId: props.id, ...scopeInput.value, providerId: providerId.value, revision: { basedOn: selected.value.id, fields: [...revisionFields.value], instruction: revisionInstruction.value.trim() } }, title.value)
})
const applyRevision = () => run(async () => {
  if (!preview.value) return
  const saved = await api.applyGeneration(preview.value.taskId)
  accept(saved); versions.value = [saved, ...versions.value.filter(v => v.id !== saved.id)]
  if (generation.value) dismissGeneration(generation.value)
  revisionOpen.value = false
  message.value = '已采用选中内容并保存新版本，其余内容保持原样。'
})
function closeRevision() { if (generation.value) dismissGeneration(generation.value); revisionOpen.value = false }
async function cancel() {
  if (!generation.value) return
  try { await cancelGenerationJob(generation.value) }
  catch { error.value = '取消失败，请稍后重试。' }
}
async function makeCover() {
  if (dirty.value) await save()
  if (!dirty.value && selected.value) await router.push({ path: `/projects/${props.id}/covers`, query: { ...chapterQuery(chapterId.value), writingVersion: selected.value.id, ...(blueGold.value ? { coverLayout: 'blueGold' } : selected.value.coverTemplateId ? { coverLayout: 'auto' } : {}) } })
}
async function copy(field: PublishingTextField, label: string) {
  copyLabel.value = label
  error.value = ''; message.value = ''
  await clipboard.copy(draft.value[field] ?? '', field)
  error.value = clipboard.error.value
}
const canSave = computed(() => [draft.value.title, draft.value.description, draft.value.audioPrompt].every(value => value.trim()))
const historyFields = computed(() => writingFields.filter(field => writingFieldTab(field.key) === activeTab.value))
function takeHistoryField(field: PublishingTextField) {
  if (['audioPrompt', 'narrationScript'].includes(field) && !historyAudioCompatible.value) return
  if (historyVersion.value && !busy.value && !revisionLocked.value) draft.value[field] = historyVersion.value.content[field] ?? ''
}
function saveShortcut(event: globalThis.KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
    event.preventDefault()
    if (ready.value && !busy.value && !revisionLocked.value && canSave.value) {
      if (dirty.value) void save()
      else flashSave()
    }
  }
}
watch([() => route.query.audioJob, () => route.query.writingVersion], () => { if (desktop) void load() })
watch([ready, () => automaticRun.value?.writingVersionId], async ([loaded, id]) => {
  if (!loaded || !id || versions.value.some(version => version.id === id)) return
  try {
    const saved = await api.listVersions(props.id, 'publishing', chapterId.value)
    if (automaticRun.value?.writingVersionId !== id) return
    const generated = saved.find(version => version.id === id)
    if (!generated) return
    versions.value = saved
    if (!selected.value && !dirty.value) accept(generated)
    else { historyVersionId.value = id; historyOpen.value = true }
    message.value = '本次创作方案已保存，自动流程将使用该版本制作音频。'
  } catch (cause) { error.value = errorMessage(cause) }
})
onMounted(() => globalThis.addEventListener('keydown', saveShortcut))
onMounted(() => {
  if (!desktop) return
  globalThis.addEventListener('focus', refreshAudioOnFocus)
  globalThis.document.addEventListener('visibilitychange', refreshAudioOnVisibility)
  startAudioTimers()
})
onBeforeUnmount(() => globalThis.removeEventListener('keydown', saveShortcut))
onBeforeUnmount(() => {
  stopAudioTimers()
  globalThis.removeEventListener('focus', refreshAudioOnFocus)
  globalThis.document.removeEventListener('visibilitychange', refreshAudioOnVisibility)
})
onMounted(() => {
  if (!desktop) return
  void refreshAutomation()
  void load()
})
</script>
<template>
  <div class="page-return-row">
    <RouterLink
      class="back-link"
      :to="shelfLink"
    >
      <AppIcon name="back" />返回我的书籍
    </RouterLink>
    <Button
      variant="outline"
      size="sm"
      class="font-mono"
      as-child
    >
      <RouterLink :to="{ path: `/projects/${id}`, query: chapterQuery(chapterId) }">
        <AppIcon name="pen" />{{ chapterId ? '修改章节资料' : '修改书籍资料' }}
      </RouterLink>
    </Button>
  </div>
  <header class="page-heading compact-heading">
    <div>
      <div class="flex flex-wrap items-center gap-3">
        <h1>{{ title || '书籍' }}</h1><span class="creation-chip">{{ taskId ? 'AI 正在生成' : 'AI 内容创作' }}</span>
      </div>
    </div>
  </header>
  <ProjectNavigation
    :id="id"
    :editing="dirty"
    :busy="!ready || busy"
  />
  <p
    v-if="!desktop"
    class="notice"
  >
    请在桌面应用中生成内容。
  </p>
  <OperationFeedback
    :error="error"
    :message="message"
    @dismiss="message = ''"
  />
  <OperationFeedback :error="autosave.error.value" />
  <p
    v-if="automaticRun"
    class="notice"
    role="status"
  >
    自动制作：{{ stages[automaticRun.stage] || '准备中' }}。
    已保存的方案会直接用于音频；当前手工草稿保留，查看本次方案可使用全局任务入口。
  </p>
  <PageLoading
    :open="!ready && desktop && busy"
    label="正在读取内容创作…"
  />
  <Button
    v-if="!ready && !busy"
    :disabled="!desktop"
    type="button"
    @click="load"
  >
    <AppIcon name="refresh" />重新读取
  </Button>
  <template v-if="ready">
    <section class="panel generation-panel">
      <div class="generation-info">
        <span class="generation-symbol"><AppIcon
          name="bolt"
          :class="{ spin: !!taskId }"
        /></span>
        <div>
          <h2>让灵感，成为这一期内容</h2>
          <p>甲子 · {{ chapterId ? '读懂一章' : '读懂一本书' }} · 按内容自然展开</p>
          <label class="mt-2 flex items-center gap-2 text-sm">
            <Checkbox
              v-model="blueGold"
              :disabled="busy || generating || revisionLocked"
            />
            典藏蓝金封面 · 书名独立，按三种比例留白
          </label>
        </div>
      </div>
      <div class="generation-actions">
        <template v-if="providers.length">
          <label
            class="sr-only"
            for="writing-provider"
          >文本模型</label>
          <Select
            v-model="providerId"
            :disabled="busy"
          >
            <SelectTrigger
              id="writing-provider"
              class="writing-model w-64 max-sm:w-full min-w-0 py-2.5 data-[size=default]:h-[44px]"
              :title="providers.find(provider => provider.id === providerId)?.name"
            >
              <span
                class="status-dot"
                aria-hidden="true"
              /><SelectValue placeholder="请选择">
                <span class="font-bold text-info">{{ providers.find(provider => provider.id === providerId)?.name }}</span>
              </SelectValue><span class="model-kind-badge">文本</span>
            </SelectTrigger>
            <SelectContent>
              <SelectItem
                v-for="provider in providers"
                :key="provider.id"
                :value="provider.id"
              >
                {{ provider.name }}
              </SelectItem>
            </SelectContent>
          </Select>
        </template>
        <Button
          class="primary-gradient"
          :disabled="busy || !!automaticRun || !providerId || !!preview"
          type="button"
          @click="generate"
        >
          <AppIcon name="sparkle" />{{ taskId ? '生成中…' : versions.length ? '生成备选' : '一键生成' }}
        </Button>
        <Button
          class="px-4"
          variant="outline"
          :disabled="busy || !!automaticRun || !selected || !!preview || !providerId"
          type="button"
          @click="openRevision"
        >
          按项调整
        </Button>
        <Button
          v-if="taskId"
          :disabled="cancelling"
          variant="outline"
          type="button"
          @click="cancel"
        >
          取消生成
        </Button>
      </div>
    </section>
    <p
      v-if="!providers.length"
      class="notice"
    >
      先 <RouterLink to="/settings/models">
        配置文本模型
      </RouterLink>，即可开始生成。
    </p>
    <p
      v-if="taskId"
      class="notice"
      role="status"
    >
      {{ revising ? '正在调整选中内容，完成后先预览再采用。' : '正在生成备选，你可以继续编辑，当前内容保留。' }}可切换页面继续创作，请保持应用运行。已等待 {{ waitingSeconds }} 秒，单次最多等待 5 分钟。
    </p>
    <WritingRevisionPanel
      v-if="revisionOpen"
      :busy="busy"
      :dirty="dirty"
      :can-save="canSave"
      :provider-id="providerId"
      :revision-fields="revisionFields"
      :revision-instruction="revisionInstruction"
      :preview="preview"
      @select-field="selectRevision"
      @update:revision-instruction="revisionInstruction = $event"
      @apply-revision="applyRevision"
      @generate-revision="generateRevision"
      @close-revision="closeRevision"
    />
    <Collapsible
      v-model:open="historyOpen"
      class="writing-workspace"
      :class="{ 'has-candidate': candidateVisible }"
      :unmount-on-hide="false"
    >
      <form
        class="writing-editor"
        @submit.prevent="save"
      >
        <div class="writing-editor-heading">
          <div>
            <h2 class="studio-section-title">
              <AppIcon name="pen" />当前稿
            </h2>
            <p>{{ selected ? `基于 v${selected.versionNo} · ${versionSource(selected)}` : '从这一期想分享的内容开始' }}</p>
          </div>
          <CollapsibleTrigger as-child>
            <Button
              type="button"
              variant="ghost"
              :disabled="!versions.length || busy"
            >
              <AppIcon name="clock" />历史版本<span class="history-count">{{ versions.length }}</span>
            </Button>
          </CollapsibleTrigger>
        </div>
        <Tabs
          v-model="activeTab"
          class="gap-0"
          :unmount-on-hide="false"
        >
          <TabsList
            class="mb-2 w-full"
            aria-label="创作内容"
          >
            <TabsTrigger
              v-for="tab in tabs"
              :key="tab.value"
              :value="tab.value"
            >
              <AppIcon :name="tab.icon" />{{ tab.label }}
            </TabsTrigger>
          </TabsList>
          <TabsContent
            v-for="tab in tabs"
            :key="tab.value"
            :value="tab.value"
          >
            <p class="tab-intro sr-only">
              {{ tab.value === 'publishing' ? '准备标题、介绍和话题标签，让感兴趣的观众找到你的作品。' : tab.value === 'audio' ? '自动生成或手动导入音频，再到视频制作识别字幕、生成原声 MG 成片。' : '为同一本书准备三种构图，用文字引出故事的第一眼。' }}
            </p>
            <p
              v-if="tab.value === 'cover' && blueGold"
              class="mb-3 text-sm text-muted-foreground"
            >
              典藏蓝金 · 新封面采用固定版式。按项调整时勾选要更新的副标题或画面描述。
            </p>
            <section
              v-if="tab.value === 'cover' && draft.coverDesign && !blueGold"
              class="panel editor-section"
              aria-label="AI 推荐排版"
            >
              <div class="result-heading">
                <h2 class="flex items-center gap-2 text-xs font-bold">
                  <AppIcon
                    name="palette"
                    class="text-warning"
                  />AI 推荐字号与配色
                </h2>
                <span class="text-xs font-mono text-info">建议 {{ Math.round(draft.coverDesign.overlayOpacity * 100) }}% 底色蒙层自动适配</span>
              </div>
              <CoverDesignPreview :design="draft.coverDesign">
                <template #hint>
                  <p class="muted !m-0">
                    建议底色蒙层 {{ Math.round(draft.coverDesign.overlayOpacity * 100) }}%，突出文字；长文字仍会按各比例自动缩小。制作新封面时自动带入；已有封面可在「排版样式」中应用。
                  </p>
                </template>
              </CoverDesignPreview>
            </section>
            <div
              v-if="tab.value === 'audio'"
              class="audio-mode-switcher"
              role="group"
              aria-label="选择音频制作方式"
            >
              <button
                type="button"
                class="audio-mode-card"
                :class="{ 'is-active': audioMode === 'narration' }"
                :aria-pressed="audioMode === 'narration'"
                @click="selectAudioMode('narration')"
              >
                <span class="audio-mode-icon"><AppIcon name="microphone" /></span>
                <span class="audio-mode-copy">
                  <strong>我的声音 · 单人配音<span
                    v-if="draft.narrationScript?.trim()"
                    class="audio-mode-badge"
                  >含讲稿</span></strong>
                  <small>用个人音色朗读正式讲稿，适合单人科普与读书分享</small>
                </span>
              </button>
              <button
                type="button"
                class="audio-mode-card is-notebook"
                :class="{ 'is-active': audioMode === 'notebook' }"
                :aria-pressed="audioMode === 'notebook'"
                @click="selectAudioMode('notebook')"
              >
                <span class="audio-mode-icon"><AppIcon name="headphones" /></span>
                <span class="audio-mode-copy">
                  <strong>Gemini Notebook · 自动音频<span
                    v-if="activeAudioJob"
                    class="audio-mode-badge is-live"
                  >进行中</span><span
                    v-else-if="completedAudioId"
                    class="audio-mode-badge"
                  >已保存</span></strong>
                  <small>使用音频提示词与原书来源，在应用内自动生成播客音频</small>
                </span>
              </button>
            </div>
            <div
              class="editor-fields"
              :data-tab="tab.value"
              :class="{ 'cover-fields': tab.value === 'cover' }"
            >
              <section
                v-for="field in writingFields.filter(item => writingFieldTab(item.key) === tab.value)"
                v-show="tab.value !== 'audio' || (field.key === 'narrationScript' ? audioMode === 'narration' : audioMode === 'notebook')"
                :key="field.key"
                :data-field="field.key"
                class="panel editor-section"
              >
                <div class="result-heading">
                  <div class="flex items-center gap-2">
                    <span
                      v-if="field.key.startsWith('coverPrompt')"
                      class="ratio-tag"
                      :data-ratio="field.key"
                    >{{ field.key === 'coverPromptLandscape' ? '4:3 RATIO' : field.key === 'coverPromptPortrait' ? '3:4 RATIO' : '16:9 WIDE' }}</span><label :for="`result-${field.key}`">{{ field.key === 'narrationScript' ? '创作讲稿' : field.label }}</label>
                  </div>
                  <CopyButton
                    compact
                    :label="`复制${field.label}`"
                    :copied="copiedField === field.key"
                    :disabled="!draft[field.key]"
                    @click="copy(field.key, field.label)"
                  />
                </div>
                <div class="editor-input-wrap">
                  <Textarea
                    :id="`result-${field.key}`"
                    v-model="draft[field.key]"
                    :class="[
                      'editor-input text-sm leading-[1.8]',
                      field.key === 'title' ? 'block h-16 min-h-0 resize-none py-4 pr-24 text-xl font-semibold leading-[30px] text-foreground' : '',
                      field.key === 'coverTitle' || field.key === 'coverSubtitle' ? 'min-h-[72px] py-2.5 pr-20 font-medium leading-6' : '',
                      field.key === 'tags' ? 'min-h-[72px] py-2.5 font-mono font-normal leading-6 text-info' : '',
                      field.key === 'description' ? 'min-h-72 text-[15px] leading-[1.9]' : '',
                      field.key === 'narrationScript' ? 'min-h-[420px]' : '',
                      field.key === 'audioPrompt' ? 'block min-h-80 bg-terminal p-4 leading-relaxed' : '',
                      field.key.startsWith('coverPrompt') ? 'min-h-48 p-3.5' : '',
                      tab.value === 'publishing' ? 'bg-transparent' : '',
                    ]"
                    :rows="field.key === 'title' ? 1 : field.key === 'coverTitle' || field.key === 'coverSubtitle' || field.key === 'tags' ? 2 : field.key === 'description' ? 10 : field.key === 'audioPrompt' ? 14 : field.key.startsWith('coverPrompt') ? 7 : field.rows"
                    :wrap="field.key === 'title' ? 'off' : undefined"
                    :maxlength="field.limit"
                    :disabled="(busy && !taskId) || revisionLocked"
                    :aria-describedby="field.help ? `result-help-${field.key}` : undefined"
                    :placeholder="field.key === 'tags' ? '#读书 #好书分享 #书籍主题' : `生成后在这里查看和修改${field.label}`"
                  />
                  <p
                    v-if="field.key !== 'audioPrompt'"
                    class="character-count"
                  >
                    {{ countChars(draft[field.key] ?? '') }} / {{ field.limit }}
                  </p>
                </div>
                <p
                  v-if="field.help"
                  :id="`result-help-${field.key}`"
                  class="muted editor-field-help"
                >
                  {{ blueGold && field.key === 'coverSubtitle' ? '右上角已显示书名。副标题只写短主题，章节有明确编号时使用「原编号 · 主题」。' : field.help }}
                </p>
              </section>
            </div>
            <NarrationPanel
              v-if="tab.value === 'audio'"
              v-show="audioMode === 'narration'"
              :key="chapterOwner(id, chapterId)"
              :project-id="id"
              :chapter-id="chapterId"
              :disabled="!!automaticRun"
              :visible="audioMode === 'narration'"
              :generated-script="draft.narrationScript"
              :generated-title="draft.title"
              @completed="refreshAudioAssets"
            />
            <WritingAudioPanel
              v-if="tab.value === 'audio'"
              :project-id="id"
              :chapter-id="chapterId"
              :title="title"
              :desktop="desktop"
              :busy="busy"
              :operation="operation"
              :active-tab="activeTab"
              :audio-mode="audioMode"
              :audio-browser="audioBrowser"
              :audio-source-key="audioSourceKey"
              :audio-format="audioFormat"
              :documents="documents"
              :selected-document="selectedDocument"
              :source-notes="sourceNotes"
              :chapter="chapter"
              :selected="selected"
              :active-audio-job="activeAudioJob"
              :other-active-audio-job="otherActiveAudioJob"
              :shown-audio-job="shownAudioJob"
              :completed-audio-id="completedAudioId"
              :can-start-audio="canStartAudio"
              :audio-assets="audioAssets"
              :clock="clock"
              :audio-confirmation="audioConfirmation"
              @update:audio-source-key="audioSourceKey = $event"
              @update:audio-format="audioFormat = $event"
              @update:audio-mode="audioMode = $event"
              @add-source-document="addSourceDocument"
              @start-audio="startAudio"
              @control-audio="controlAudio"
              @confirm-audio="confirmAudio"
              @cancel-confirmation="audioConfirmation = null"
              @import-audio="importAudio"
            />
          </TabsContent>
        </Tabs>
        <div class="sticky-actions">
          <span
            class="save-status"
            :class="{ 'is-dirty': dirty, 'is-saved': savedFlash }"
            role="status"
            aria-live="polite"
          ><i class="status-dot" /><CollapsibleTrigger as-child><Button
            type="button"
            variant="ghost"
            class="save-history-trigger inline-block h-auto p-0 font-mono text-xs font-normal"
            aria-label="预览历史版本"
            :disabled="!versions.length || busy"
          ><template v-if="dirty">{{ autosave.error.value || autosave.status.value || '有未保存的修改' }}</template><template v-else-if="selected">已保存为版本 <strong class="text-primary">v{{ selected.versionNo }}</strong></template><template v-else>尚无保存版本</template><span class="sr-only">历史版本（{{ versions.length }}）</span></Button></CollapsibleTrigger><span class="shortcut-hint"> · Ctrl / ⌘ S 快速保存当前状态</span></span>
          <div class="actions wrap">
            <Button
              type="submit"
              size="sm"
              :disabled="busy || revisionLocked || !dirty || !canSave"
              variant="outline"
            >
              <AppIcon name="save" />保存修改
            </Button>
            <Button
              v-if="activeTab === 'audio'"
              type="button"
              size="sm"
              class="px-5"
              :disabled="busy || revisionLocked"
              @click="router.push({ path: `/projects/${id}/video`, query: chapterQuery(chapterId) })"
            >
              下一步：制作视频<AppIcon name="arrow" />
            </Button>
            <Button
              v-else
              type="button"
              size="sm"
              class="px-5"
              :disabled="busy || revisionLocked || !canSave || !draft.coverTitle.trim() || !draft.coverSubtitle.trim()"
              @click="makeCover"
            >
              {{ dirty ? '保存并制作封面' : '使用这些内容制作封面' }}<AppIcon name="arrow" />
            </Button>
          </div>
        </div>
      </form>
      <WritingCandidatePanel
        :visible="candidateVisible"
        :generating="generating"
        :revising="revising"
        :revision-fields="revisionFields"
        :candidate-status="candidateStatus"
        :candidate-version="candidateVersion"
        :candidate-content="candidateContent"
        :waiting-seconds="waitingSeconds"
        @view-candidate="viewCandidate"
      />
      <WritingHistoryPanel
        :open="historyOpen"
        :versions="versions"
        :selected="selected"
        :history-version-id="historyVersionId"
        :history-version="historyVersion"
        :history-fields="historyFields"
        :history-audio-compatible="historyAudioCompatible"
        :active-tab="activeTab"
        :draft="draft"
        :busy="busy"
        :has-preview="!!preview"
        :revision-locked="revisionLocked"
        @update:history-version-id="historyVersionId = $event"
        @switch-version="switchVersion"
        @take-field="takeHistoryField"
      />
    </Collapsible>
    <span
      class="sr-only"
      role="status"
      aria-live="polite"
    >{{ copiedField ? `已复制${copyLabel}` : '' }}</span>
  </template>
</template>
