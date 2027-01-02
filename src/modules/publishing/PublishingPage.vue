<script setup lang="ts">
import { listReturn } from '../../app/router/listReturn'
import { chapterIdFromQuery, chapterOwner, chapterQuery } from '../../types/chapter'
import { displayPath } from '@/lib/displayPath'
import { isAssistedPublishSupported } from '@/lib/platform'
import { Alert } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { DateTimePicker } from '@/components/ui/date-time-picker'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, onBeforeRouteLeave, onBeforeRouteUpdate, useRoute, useRouter } from 'vue-router'
import * as api from '../../services/publishing'
import { getChapter, getProject, isDesktop, listAssets, openAsset, videoAssetMetadata, type VideoMetadata } from '../../services/projects'
import { listVersions } from '../../services/ai'
import { listCovers, readCoverExport } from '../../services/covers'
import { listJobs as listVideoJobs } from '../../services/video'
import { nextKuaishouScheduledAt, publishInput, publishScheduleDateRange, publishScheduleError, publishTagsError, publishDisplayStatus, publishStatuses, publishPlatforms, type KuaishouPublishPreset, type PublishInput, type PublishQueueItem, type PublishTask } from '../../types/publishing'
import type { Asset } from '../../types/project'
import type { CoverVersion } from '../../types/cover'
import type { WritingVersion } from '../../types/ai'
import { useOperation } from '../../composables/useOperation'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { useSaveShortcut } from '../../composables/useSaveShortcut'
import { countChars } from '../../lib/text'
import { readDraft } from '../../services/drafts'
import ProjectAssets from '../projects/ProjectAssets.vue'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import OperationFeedback from '../../components/OperationFeedback.vue'
import CoverThumbnail from '../../components/CoverThumbnail.vue'
import AutomationAccountPreference from '../../components/AutomationAccountPreference.vue'
import DouyinVerification from './DouyinVerification.vue'
import ConfirmAction from '../../components/ConfirmAction.vue'
import { requestConfirmation } from '../../composables/useConfirmation'
import { useCopyFeedback } from '../../composables/useCopyFeedback'
import CopyButton from '../../components/CopyButton.vue'
const clipboard = useCopyFeedback()
const copiedField = clipboard.copied

const shelfLink = listReturn('/projects')
const queueLink = listReturn('/publishing')
const props = defineProps<{ id: string; taskId?: string }>()
const router = useRouter()
const route = useRoute()
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const scopeInput = computed(() => chapterId.value ? { chapterId: chapterId.value } : {})
const assistant = ref<InstanceType<typeof DouyinVerification> | null>(null)
const nextTasks = ref<PublishQueueItem[]>([])
const nextTaskId = ref<string | null>(null)
const desktop = isDesktop()
const assistedSupported = isAssistedPublishSupported(desktop)
const title = ref('')
const loaded = ref(false)
const tasks = ref<PublishTask[]>([])
const selected = ref<PublishTask | null>(null)
const assets = ref<Asset[]>([])
const covers = ref<CoverVersion[]>([])
const writing = ref<WritingVersion[]>([])
const draft = ref<PublishInput>({ projectId: props.id, ...scopeInput.value, writingVersionId: null, title: '', description: '', tags: '', videoAssetId: null, audioAssetId: null, landscapeCoverId: null, portraitCoverId: null, titleConfirmed: false, coversConfirmed: false, allowDownload: true, kuaishouAllowDuet: true, kuaishouShowNearby: true, scheduledAt: null, kuaishouCollection: null })
const original = ref(JSON.stringify(draft.value))
const dirty = computed(() => JSON.stringify(draft.value) !== original.value)
const platform = computed(() => draft.value.platform ?? 'douyin')
const platformLabel = computed(() => publishPlatforms[platform.value])
const isKuaishou = computed(() => platform.value === 'kuaishou')
const taskLocked = computed(() => selected.value?.status === 'published' || !!selected.value?.douyinSubmission)
const kuaishouPreset = ref<KuaishouPublishPreset | null>(null)
const kuaishouLastScheduledAt = ref<string | null>(null)
async function loadKuaishouDefaults() {
  try {
    const data = await api.kuaishouPublishDefaults()
    if (!data) return
    kuaishouPreset.value = data.preset ?? null
    kuaishouLastScheduledAt.value = data.lastScheduledAt ?? null
  } catch { /* keep existing preset state when unavailable */ }
}
function kuaishouNewTaskFields(now = Date.now()) {
  const preset = kuaishouPreset.value
  if (!preset) {
    return { visibility: 'public' as const, allowDownload: true, kuaishouAllowDuet: true, kuaishouShowNearby: true, kuaishouCollection: null, scheduledAt: null }
  }
  return {
    visibility: preset.visibility,
    allowDownload: preset.allowDownload,
    kuaishouAllowDuet: preset.kuaishouAllowDuet,
    kuaishouShowNearby: preset.kuaishouShowNearby,
    kuaishouCollection: preset.kuaishouCollection,
    scheduledAt: preset.publishMode === 'scheduled'
      ? nextKuaishouScheduledAt({ scheduledTime: preset.scheduledTime, lastScheduledAt: kuaishouLastScheduledAt.value }, now)
      : null,
  }
}
const defaultScheduledAt = (targetPlatform = platform.value) => {
  if (targetPlatform === 'kuaishou') {
    return nextKuaishouScheduledAt({ scheduledTime: kuaishouPreset.value?.scheduledTime ?? null, lastScheduledAt: kuaishouLastScheduledAt.value })
  }
  return new Date(Date.now() + (2 * 60 + 5) * 60_000 + 8 * 3600000).toISOString().slice(0, 16) + ':00+08:00'
}
const publishMode = computed({
  get: () => draft.value.scheduledAt === null ? 'immediate' : 'scheduled',
  set: (mode: string) => { draft.value.scheduledAt = mode === 'scheduled' ? defaultScheduledAt() : null },
})
const scheduledTime = computed({
  get: () => draft.value.scheduledAt?.slice(0, 16) ?? '',
  set: (value: string | number) => { draft.value.scheduledAt = value ? `${value}:00+08:00` : '' },
})
const scheduleError = computed(() => taskLocked.value ? '' : publishScheduleError(draft.value.scheduledAt, Date.now(), platform.value))
const scheduleDateRange = computed(() => {
  void publishMode.value
  void draft.value.scheduledAt
  return taskLocked.value ? { minDate: undefined, maxDate: undefined } : publishScheduleDateRange(platform.value, Date.now())
})
const recordTimeZone = Intl.DateTimeFormat().resolvedOptions().timeZone || 'Asia/Shanghai'
const tagsError = computed(() => taskLocked.value ? '' : publishTagsError(draft.value.tags))
const videos = computed(() => assets.value.filter(a => a.assetType === 'video'))
const audios = computed(() => assets.value.filter(a => a.assetType === 'audio'))
const landscape = computed(() => covers.value.filter(c => c.exportedPath && c.config.width === 1440 && c.config.height === 1080))
const portrait = computed(() => covers.value.filter(c => c.exportedPath && c.config.width === 1080 && c.config.height === 1440))
const video = computed(() => videos.value.find(a => a.id === draft.value.videoAssetId))
const audio = computed(() => audios.value.find(a => a.id === draft.value.audioAssetId))
const selectedLandscape = computed(() => landscape.value.find(c => c.id === draft.value.landscapeCoverId))
const selectedPortrait = computed(() => portrait.value.find(c => c.id === draft.value.portraitCoverId))
const automaticCoversChecked = computed(() => !dirty.value && selected.value?.checklist.some(item => item.key === 'covers' && item.passed && item.label.includes('自动流程')))
const automaticMaterialsChecked = computed(() => automaticCoversChecked.value && selected.value?.checklist.some(item => item.key === 'title' && item.passed && item.label.includes('自动流程')))
const videoInfo = ref<VideoMetadata | null>(null)
const videoInfoError = ref('')
let videoInfoRequest = Promise.resolve()
watch(() => [draft.value.videoAssetId, video.value?.filePath, video.value?.modifiedAt, video.value?.fileSize] as const, ([id], _, onCleanup) => {
  let stale = false
  onCleanup(() => { stale = true })
  videoInfo.value = null; videoInfoError.value = ''
  videoInfoRequest = id ? videoAssetMetadata(props.id, id).then(
    info => { if (!stale) videoInfo.value = info },
    () => { if (!stale) videoInfoError.value = '成片无法读取，请重新关联有效的视频。' },
  ) : Promise.resolve()
})
const titleCount = computed(() => countChars(draft.value.title))
const descriptionCount = computed(() => countChars(draft.value.description))
const savedChecksPassed = computed(() => !!selected.value?.checklist.length && selected.value.checklist.every(item => item.passed))
const videoReady = computed(() => video.value?.existsStatus === 'available' && !!videoInfo.value?.hasAudio && videoInfo.value.width > 0 && videoInfo.value.height > 0 && videoInfo.value.durationSeconds > 0)
const coverIds = computed(() => [draft.value.landscapeCoverId, draft.value.portraitCoverId].filter((id): id is string => !!id))
const canReview = computed(() => {
  if (scheduleError.value || tagsError.value || !videoReady.value || !draft.value.description.trim() || descriptionCount.value > 1000 || titleCount.value > 30) return false
  if (isKuaishou.value) return (!draft.value.audioAssetId || audio.value?.existsStatus === 'available') && (!draft.value.landscapeCoverId || !!selectedLandscape.value) && (!draft.value.portraitCoverId || !!selectedPortrait.value)
  return !!draft.value.title.trim() && audio.value?.existsStatus === 'available' && !!selectedLandscape.value && !!selectedPortrait.value
})
const materialsHelp = computed(() => isKuaishou.value ? '请填写作品描述，选择含音轨的成片，并检查已选素材。' : '请补齐文案、有效音视频与双封面，再开始发布准备。')
const kuaishouAccount = ref<api.KuaishouAccount | null>(null)
const kuaishouStatus = ref('')
const kuaishouCover = ref<api.KuaishouCover>('frame')
const kuaishouAllowDuet = computed({
  get: () => draft.value.kuaishouAllowDuet ?? true,
  set: (value: boolean) => { draft.value.kuaishouAllowDuet = value },
})
const kuaishouShowNearby = computed({
  get: () => draft.value.kuaishouShowNearby ?? true,
  set: (value: boolean) => { draft.value.kuaishouShowNearby = value },
})
const kuaishouCollection = computed({
  get: () => draft.value.kuaishouCollection ?? '',
  set: (value: string) => { draft.value.kuaishouCollection = value === '' ? null : value },
})
function normalizeKuaishouCollection() {
  const trimmed = draft.value.kuaishouCollection?.trim() ?? ''
  draft.value.kuaishouCollection = trimmed || null
}
const collectionOptions = ref<string[]>([])
async function loadCollectionOptions() {
  try { collectionOptions.value = (await api.douyinCollectionOptions()) ?? [] }
  catch { collectionOptions.value = [] }
}
watch(isKuaishou, value => {
  if (value && assistedSupported) void loadCollectionOptions()
}, { immediate: true })
watch([draft, () => selected.value?.id], () => {
  kuaishouAccount.value = null
  kuaishouStatus.value = ''
}, { deep: true })
function changePlatform(next: NonNullable<PublishInput['platform']>) {
  if (selected.value || next === platform.value) return
  if (next === 'kuaishou') {
    Object.assign(draft.value, { platform: next, ...kuaishouNewTaskFields() })
  } else {
    Object.assign(draft.value, { platform: next, scheduledAt: null, kuaishouCollection: null, visibility: 'public', allowDownload: true, kuaishouAllowDuet: true, kuaishouShowNearby: true })
  }
  resetReview()
}
const saveKuaishouPreset = () => run(async () => {
  normalizeKuaishouCollection()
  const mode = draft.value.scheduledAt === null ? 'immediate' : 'scheduled'
  const presetTime = mode === 'scheduled' && /^\d{4}-\d{2}-\d{2}T(\d{2}:\d{2})/.test(draft.value.scheduledAt ?? '')
    ? draft.value.scheduledAt!.slice(11, 16)
    : null
  kuaishouPreset.value = await api.saveKuaishouPublishPreset({
    visibility: draft.value.visibility ?? 'public',
    allowDownload: draft.value.allowDownload,
    kuaishouAllowDuet: kuaishouAllowDuet.value,
    kuaishouShowNearby: kuaishouShowNearby.value,
    kuaishouCollection: draft.value.kuaishouCollection ?? null,
    publishMode: mode,
    scheduledTime: presetTime,
  })
  message.value = '已保存快手默认发布设置；后续新建快手任务将自动套用，定时发布自动顺延至上一篇的下一天。'
})
const clearKuaishouPreset = () => run(async () => {
  kuaishouPreset.value = await api.saveKuaishouPublishPreset(null)
  message.value = '已清除快手默认发布设置。'
})
const recordOpen = ref(false)
const assetsOpen = ref(false)
const record = ref({ publishedAt: '', postUrl: '', notes: '' })
const { busy: operationBusy, error, message, run } = useOperation()
const douyinBusy = ref(false)
const preferenceBusy = ref(false)
const busy = computed(() => operationBusy.value || douyinBusy.value || preferenceBusy.value)
const restoringDraft = ref(false)
const draftOwner = computed(() => selected.value ? `${props.id}:${selected.value.id}` : `${chapterOwner(props.id, chapterId.value)}:new`)
const draftReady = computed(() => loaded.value && !taskLocked.value && !restoringDraft.value)
const autosave = useEditorDraft(() => draftOwner.value, 'publishing', draft, () => selected.value?.updatedAt ?? null, dirty, draftReady, prepareLeave)

const taskLabel = (task: PublishTask) => `${task.title || (task.platform === 'kuaishou' && task.description.slice(0, 30)) || '未填写标题'} · ${publishStatuses[publishDisplayStatus(task)]} · ${new Date(task.createdAt).toLocaleString()}` + ' · ' + publishPlatforms[task.platform ?? 'douyin']
const assetLabel = (asset: Asset) => `${asset.originalName}${asset.existsStatus !== 'available' ? '（文件不可用）' : ''}`

function defaults(): PublishInput {
  return { platform: 'douyin', visibility: 'public', projectId: props.id, ...scopeInput.value, writingVersionId: null, title: '', description: '', tags: '', videoAssetId: videos.value.find(v => v.existsStatus === 'available')?.id ?? null, audioAssetId: audios.value.find(v => v.existsStatus === 'available')?.id ?? null, landscapeCoverId: landscape.value[0]?.id ?? null, portraitCoverId: portrait.value[0]?.id ?? null, titleConfirmed: false, coversConfirmed: false, allowDownload: true, kuaishouAllowDuet: true, kuaishouShowNearby: true, scheduledAt: null, kuaishouCollection: null }
}
async function selectWriting(id: string | null) {
  if (id === draft.value.writingVersionId) return
  const version = writing.value.find(v => v.id === id)
  if (version && (draft.value.title || draft.value.description || draft.value.tags) && !await requestConfirmation('使用此版本将替换当前发布标题、内容和标签，确定继续？', 'publish-writing-version')) return
  draft.value.writingVersionId = id
  if (version) { draft.value.title = version.content.title; draft.value.description = version.content.description; draft.value.tags = version.content.tags }
  draft.value.titleConfirmed = false
}
function accept(task: PublishTask | null) {
  selected.value = task
  draft.value = task ? publishInput(task) : defaults()
  original.value = JSON.stringify(draft.value)
}
function update(task: PublishTask) {
  tasks.value = [task, ...tasks.value.filter(t => t.id !== task.id)]
  accept(task)
}
function prepareLeave() { return !busy.value && (!recordOpen.value || requestConfirmation('发布结果尚未记录，确定放弃本次结果填写？')) }
const canLeave = async () => {
  if (!await prepareLeave()) return false
  try { await autosave.flush(); return true } catch { return false }
}
async function restoreDraft(task: PublishTask | null) {
  restoringDraft.value = true
  accept(task)
  try {
    if (!taskLocked.value) {
      const recovery = await readDraft<PublishInput>(draftOwner.value, 'publishing')
      if (recovery) {
        draft.value = { ...draft.value, ...recovery.content, projectId: props.id, chapterId: chapterId.value }
        message.value = '已恢复本任务的编辑暂存；保存或确认后才更新发布准备。'
      }
    }
    autosave.reset()
  } catch (cause) {
    loaded.value = false
    throw cause
  } finally { restoringDraft.value = false }
}
onBeforeRouteLeave(canLeave)
let syncingTask = false
onBeforeRouteUpdate((to, from) => syncingTask || (to.params.id === from.params.id && to.query.task === from.query.task && to.query.chapter === from.query.chapter) || canLeave())
function beforeUnload(event: globalThis.BeforeUnloadEvent) { if (dirty.value || busy.value || recordOpen.value) event.preventDefault() }
globalThis.addEventListener('beforeunload', beforeUnload)
onBeforeUnmount(() => globalThis.removeEventListener('beforeunload', beforeUnload))

const load = () => run(async () => {
  loaded.value = false
  const [project, saved, files, exported, versions, chapter] = await Promise.all([getProject(props.id), api.listPublishTasks(props.id, chapterId.value), listAssets(props.id, chapterId.value), listCovers(props.id, chapterId.value), listVersions(props.id, 'publishing', chapterId.value), chapterId.value ? getChapter(props.id, chapterId.value) : null])
  const target = props.taskId === 'new' ? null : props.taskId ? saved.find(task => task.id === props.taskId) : saved[0] ?? null
  if (props.taskId && props.taskId !== 'new' && !target) throw new Error('此任务不属于当前书籍或已不存在，请返回发布任务列表。')
  title.value = chapter ? `${project.title} · ${chapter.title}` : project.title; tasks.value = saved; assets.value = files; covers.value = exported; writing.value = versions
  await loadKuaishouDefaults()
  await restoreDraft(target ?? null)
  if (props.taskId === 'new' && typeof route.query.videoJob === 'string') {
    const job = (await listVideoJobs(props.id, chapterId.value)).find(job => job.id === route.query.videoJob && job.status === 'succeeded')
    if (!job || !files.some(asset => asset.id === job.videoAssetId && asset.assetType === 'video' && asset.existsStatus === 'available') || !files.some(asset => asset.id === job.audioAssetId && asset.assetType === 'audio' && asset.existsStatus === 'available')) throw new Error('所选视频任务或原音频不可用，请回到视频制作检查素材。')
    draft.value.videoAssetId = job.videoAssetId
    draft.value.audioAssetId = job.audioAssetId
    draft.value.titleConfirmed = false
  }
  loaded.value = true
})
async function loadTask() {
  await load()
  if (loaded.value && route.query.assist === '1') {
    // Consume the explicit next-task action before running, so refresh cannot replay it.
    const query = { ...route.query }
    delete query.assist
    await router.replace({ path: route.path, query })
    await nextTick()
    if (!assistedSupported) {
      message.value = '应用内辅助发布目前仅支持 Windows，请导出任务包并在官方页面手动上传。'
      return
    }
    if (isKuaishou.value) await startKuaishou()
    else await assistant.value?.start()
  }
}
watch(() => props.taskId, () => {
  if (!desktop || syncingTask || (loaded.value && (props.taskId === selected.value?.id || (props.taskId === 'new' && !selected.value)))) return
  void loadTask()
})
const refresh = () => run(async () => {
  const [files, exported, saved] = await Promise.all([listAssets(props.id, chapterId.value), listCovers(props.id, chapterId.value), api.listPublishTasks(props.id, chapterId.value)])
  assets.value = files; covers.value = exported; tasks.value = saved
  if (selected.value) {
    const current = saved.find(t => t.id === selected.value?.id)
    if (!current) { error.value = '此任务已不存在，请重新打开这本书。'; return }
    if (dirty.value) selected.value = current
    else accept(current)
  }
  message.value = '素材与任务状态已刷新。'
})
async function syncTaskUrl(id: string | null) {
  if (route.query.task === (id ?? 'new')) return
  syncingTask = true
  try { await router.replace({ query: { ...route.query, task: id ?? 'new' } }) }
  finally { syncingTask = false }
}
function newTask() { void switchTask(null) }
async function newPlatformTask() {
  if (!await canLeave()) return
  const source = { ...draft.value }
  await run(async () => {
    const pending = await readDraft<PublishInput>(chapterOwner(props.id, chapterId.value) + ':new', 'publishing')
    if (pending && !await requestConfirmation('已有未保存的新任务，使用当前素材替换这份暂存？', 'replace-new-publish-draft')) return
    accept(null)
    autosave.reset()
    const nextPlatform = source.platform === 'kuaishou' ? 'douyin' : 'kuaishou'
    if (nextPlatform === 'kuaishou') {
      await loadKuaishouDefaults()
      draft.value = { ...source, platform: nextPlatform, ...kuaishouNewTaskFields(), titleConfirmed: false, coversConfirmed: false }
    } else {
      draft.value = { ...source, allowDownload: true, kuaishouAllowDuet: true, kuaishouShowNearby: true, platform: nextPlatform, kuaishouCollection: null, visibility: 'public', scheduledAt: null, titleConfirmed: false, coversConfirmed: false }
    }
    await syncTaskUrl(null)
  })
}
async function switchTask(id: string | null) {
  if (!await canLeave()) return
  await run(async () => {
    await restoreDraft(tasks.value.find(t => t.id === id) ?? null)
    recordOpen.value = false
    await syncTaskUrl(id)
  })
}
async function persist() {
  const invalid = publishScheduleError(draft.value.scheduledAt, Date.now(), platform.value)
  if (invalid) throw new Error(invalid)
  const invalidTags = publishTagsError(draft.value.tags)
  if (invalidTags) throw new Error(invalidTags)
  normalizeKuaishouCollection()
  if (!selected.value || dirty.value) {
    await autosave.flush()
    const saved = await api.savePublishTask(selected.value?.id ?? null, { ...draft.value })
    if (saved.platform === 'kuaishou' && saved.scheduledAt && (!kuaishouLastScheduledAt.value || saved.scheduledAt > kuaishouLastScheduledAt.value)) {
      kuaishouLastScheduledAt.value = saved.scheduledAt
    }
    autosave.reset()
    update(saved)
  }
  await syncTaskUrl(selected.value!.id)
  return selected.value!.id
}
async function persistReviewed() {
  await videoInfoRequest
  const invalid = publishScheduleError(draft.value.scheduledAt, Date.now(), platform.value)
  if (invalid) throw new Error(invalid)
  const invalidTags = publishTagsError(draft.value.tags)
  if (invalidTags) throw new Error(invalidTags)
  if (!canReview.value) throw new Error(materialsHelp.value)
  const snapshot = JSON.stringify(draft.value)
  await Promise.all(coverIds.value.map(id => readCoverExport(props.id, id, true)))
  if (JSON.stringify(draft.value) !== snapshot) throw new Error('本次文字或素材已变化，请重新核对后开始。')
  draft.value.titleConfirmed = true; draft.value.coversConfirmed = true
  return persist()
}
function isConfirmationCheck(key: string) { return key === 'covers' || (key === 'title' && (isKuaishou.value || !!draft.value.title.trim())) }
function locateMissing(key: string) {
  const fields: Record<string, string> = { title: 'publish-title', description: 'publish-description', tags: 'publish-tags', audio: 'publish-audio', video: 'publish-video', landscape: 'publish-landscape', portrait: 'publish-portrait', package: 'publish-export', schedule: 'publish-scheduled-at' }
  const confirmation = isConfirmationCheck(key)
  const target = confirmation ? 'publish-confirm' : fields[key] ?? 'publish-title'
  const action = confirmation || key === 'package'
  if (action) globalThis.document.getElementById('publish-preflight')?.scrollIntoView({ block: 'start' })
  globalThis.document.getElementById(action && !canReview.value ? 'publish-confirmation-help' : target)?.focus()
}
function resetReview() { draft.value.titleConfirmed = false; draft.value.coversConfirmed = false }
async function showAssets() {
  assetsOpen.value = true
  await nextTick()
  globalThis.document.getElementById('publish-assets')?.scrollIntoView({ block: 'start' })
  globalThis.document.querySelector<globalThis.HTMLButtonElement>('#publish-assets button')?.focus({ preventScroll: true })
}
async function prepareAssistantTask() {
  await videoInfoRequest
  if (!canReview.value) throw new Error(materialsHelp.value)
  if (selected.value && !dirty.value && (selected.value.status === 'ready' || automaticMaterialsChecked.value)) {
    if (selected.value.status !== 'ready') update(await api.preparePublishTask(selected.value.id))
    return selected.value!
  }
  const id = await persistReviewed()
  if (selected.value?.status !== 'ready') update(await api.preparePublishTask(id))
  return selected.value!
}
const startKuaishou = () => run(async () => {
  if (!assistedSupported) throw new Error('应用内快手辅助发布目前仅支持 Windows，请导出任务包并在官方页面手动发布。')
  kuaishouAccount.value = null
  void loadCollectionOptions()
  const task = await prepareAssistantTask()
  if (task.platform !== 'kuaishou') throw new Error('请先选择快手发布任务。')
  kuaishouStatus.value = '正在读取快手账号…'
  kuaishouCover.value = selectedLandscape.value ? 'landscape' : selectedPortrait.value ? 'portrait' : 'frame'
  try {
    kuaishouAccount.value = await api.openKuaishouWindow()
    kuaishouStatus.value = kuaishouAccount.value ? '' : '在快手窗口点「视频上传」并扫码登录，进入「上传视频」后重新读取账号。'
  } catch (cause) {
    kuaishouStatus.value = ''
    throw cause
  }
})
const uploadKuaishou = () => run(async () => {
  const account = kuaishouAccount.value
  const task = selected.value
  if (!account || task?.platform !== 'kuaishou' || task.status !== 'ready' || dirty.value) return
  kuaishouAccount.value = null
  kuaishouStatus.value = '正在上传并填写作品，请在快手窗口查看进度。关闭快手窗口可中止辅助操作。'
  try {
    const notice = await api.startKuaishouTask(task.id, account, kuaishouCover.value)
    kuaishouStatus.value = notice
      ? `${notice} 话题已按纯文本 #话题 填入，如需官方话题关联请在快手编辑器中选择。`
      : '填写完成。话题已按纯文本 #话题 填入，如需官方话题关联请在快手编辑器中选择；核对转码、封面、可见范围、发布时间及作者声明后亲自发布。'
  } catch (cause) {
    kuaishouStatus.value = '请在快手窗口检查当前作品。' + String(cause)
    throw cause
  }
})
const save = () => run(async () => { await persist(); message.value = '发布草稿已保存。' })
useSaveShortcut(() => {
  if (desktop && loaded.value && !busy.value && !taskLocked.value && !recordOpen.value && dirty.value) void save()
})
const prepare = () => run(async () => {
  const id = automaticMaterialsChecked.value && selected.value ? selected.value.id : await persistReviewed()
  update(await api.preparePublishTask(id))
  message.value = '任务包已生成。请检查平台预览并手动发布，成功后回来记录结果。'
})
const open = (item: Parameters<typeof api.openPublishItem>[1]) => run(async () => {
  if (selected.value) await api.openPublishItem(selected.value.id, item)
})
async function copy(field: 'title' | 'description' | 'tags' | 'all') {
  error.value = ''; message.value = ''
  const fields = isKuaishou.value ? [draft.value.description, draft.value.tags] : [draft.value.title, draft.value.description, draft.value.tags]
  const text = field === 'all' ? fields.filter(Boolean).join(isKuaishou.value ? '\n' : '\n\n') : draft.value[field]
  await clipboard.copy(text, field)
  error.value = clipboard.error.value
}
function confirmPublish() {
  const now = new Date()
  record.value = { publishedAt: new Date(now.getTime() - now.getTimezoneOffset() * 60000).toISOString().slice(0, 16), postUrl: '', notes: '' }
  recordOpen.value = true
  nextTaskId.value = null; nextTasks.value = []
  void api.listPublishQueue().then(tasks => { if (recordOpen.value) nextTasks.value = tasks.filter(task => publishDisplayStatus(task) === 'ready' && task.id !== selected.value?.id) }).catch(cause => { error.value = String(cause) })
}
async function recordSuccess(startNext = false) {
  const target = startNext ? nextTasks.value.find(task => task.id === nextTaskId.value) : null
  if (startNext && !target) return
  let recorded = false
  await run(async () => {
    if (!selected.value) return
    if (!record.value.publishedAt) throw new Error('请选择实际发布时间。')
    const saved = await api.recordPublishSuccess(selected.value.id, { ...record.value, publishedAt: new Date(record.value.publishedAt).toISOString(), confirmed: true })
    update(saved); recordOpen.value = false; message.value = '已记录发布成功。'; recorded = true
  })
  if (recorded && target) await router.push({ path: `/projects/${target.projectId}/publishing`, query: { ...chapterQuery(target.chapterId ?? null), task: target.id, assist: '1' } })
}
onMounted(() => { if (desktop) void loadTask() })
</script>

<template>
  <div
    class="publishing-page grid min-w-0 gap-6 [&_.project-navigation]:mb-0 pb-12 max-[560px]:pb-8"
    :class="{ 'is-published': taskLocked }"
  >
    <div class="page-return-row mb-0 flex-wrap">
      <RouterLink
        class="back-link"
        :to="shelfLink"
      >
        <AppIcon name="back" />返回我的书籍
      </RouterLink>
      <div class="flex flex-wrap items-center gap-3 max-[560px]:w-full max-[560px]:justify-between">
        <RouterLink
          :to="taskLocked ? '/publishing' : queueLink"
          class="back-link text-xs max-[560px]:text-[11px]"
        >
          {{ taskLocked ? '继续处理下一篇' : '发布任务列表' }}
        </RouterLink>
        <Badge
          variant="success"
          class="gap-1.5 rounded-full px-3 py-1 font-normal max-[560px]:text-[11px]"
        >
          <AppIcon
            name="upload"
            class="size-3.5"
          />发布前的最后一步
        </Badge>
      </div>
    </div>
    <header class="page-heading mb-0">
      <div>
        <div class="flex flex-wrap items-center gap-3">
          <h1 class="max-[560px]:text-[26px] max-[560px]:leading-[1.4]">
            作品交付台
          </h1>
          <Badge
            variant="success"
            class="px-2.5 py-0.5 font-medium"
          >
            发布准备
          </Badge>
        </div>
        <p class="muted">
          {{ title || '书籍' }} · 查看发布材料、提交状态与实际发布记录。
        </p>
      </div>
    </header>
    <ProjectNavigation
      :id="id"
      :editing="dirty"
      :busy="!loaded || busy"
    />
    <Alert
      v-if="!desktop"
      variant="warning"
      role=""
      class="block"
    >
      请在桌面应用中准备发布。
    </Alert>
    <OperationFeedback
      :error="error || autosave.error.value"
      :message="message"
      @dismiss="message = ''"
    />
    <PageLoading
      :open="!loaded && desktop && busy"
      label="正在读取发布准备…"
    />
    <Button
      v-if="!loaded && !busy"
      :disabled="!desktop"
      type="button"
      @click="load"
    >
      <AppIcon name="refresh" />重新读取
    </Button>
    <template v-if="loaded">
      <Alert
        v-if="selected?.contentCheckWarnings?.length"
        variant="warning"
        role="status"
        aria-label="音频内容提醒"
        class="block px-4 py-3 text-xs leading-relaxed"
      >
        <p class="m-0 font-medium">
          音频内容提醒（发布前请试听确认）：
        </p>
        <ul class="m-0 mt-1 pl-[18px]">
          <li
            v-for="(warning, index) in selected.contentCheckWarnings"
            :key="index"
          >
            {{ warning }}
          </li>
        </ul>
      </Alert>
      <Card
        as="section"
        class="gap-0 p-6 max-[560px]:p-5"
      >
        <div class="result-heading mb-4">
          <h2 class="m-0 font-sans text-base font-semibold text-heading">
            本书发布任务
          </h2><Badge
            :variant="selected?.status === 'published' ? 'success' : selected?.status === 'ready' ? 'info' : 'warning'"
            class="px-2.5 py-0.5 font-medium"
            :data-status="selected?.status ?? 'draft'"
          >
            {{ selected ? publishStatuses[publishDisplayStatus(selected)] : '新任务' }}
          </Badge>
        </div>
        <div class="form-grid mb-4">
          <div>
            <label
              for="publish-platform"
              class="mb-1.5"
            >发布平台</label>
            <Select
              :model-value="platform"
              :disabled="busy || recordOpen || !!selected"
              @update:model-value="changePlatform"
            >
              <SelectTrigger id="publish-platform">
                <SelectValue>{{ platformLabel }}</SelectValue>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="douyin">
                  抖音
                </SelectItem>
                <SelectItem value="kuaishou">
                  快手
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <Button
            v-if="selected"
            variant="outline"
            :disabled="busy || recordOpen"
            @click="newPlatformTask"
          >
            用当前素材新建{{ isKuaishou ? '抖音' : '快手' }}任务
          </Button>
        </div>
        <label
          v-if="tasks.length"
          for="publish-task"
          class="mb-1.5"
        >选择任务</label>
        <Select
          v-if="tasks.length"
          :model-value="selected?.id ?? null"
          :disabled="busy || recordOpen"
          @update:model-value="switchTask($event)"
        >
          <SelectTrigger
            id="publish-task"
            class="w-full min-w-0"
          >
            <SelectValue>{{ selected ? taskLabel(selected) : '新任务' }}</SelectValue>
          </SelectTrigger>
          <SelectContent class="w-(--reka-select-trigger-width)">
            <SelectItem :value="null">
              新任务
            </SelectItem>
            <SelectItem
              v-for="task in tasks"
              :key="task.id"
              :value="task.id"
            >
              {{ taskLabel(task) }}
            </SelectItem>
          </SelectContent>
        </Select>
        <div class="actions mt-4 max-[560px]:[&>button]:flex-auto">
          <Button
            :disabled="busy || recordOpen"
            variant="outline"
            type="button"
            @click="newTask"
          >
            新建发布任务
          </Button><Button
            :disabled="busy || recordOpen"
            variant="outline"
            type="button"
            @click="refresh"
          >
            刷新素材与状态
          </Button>
        </div>
      </Card>
      <Alert
        v-if="selected?.douyinSubmission && !selected.record"
        :variant="selected.douyinSubmission === 'unknown' ? 'warning' : 'info'"
        class="block"
      >
        {{ selected.douyinSubmission === 'unknown' ? '自动提交结果未确认。请检查抖音窗口和作品管理，不要重复投稿。' : '抖音已受理本次投稿。审核或定时发布完成后，可以在下方记录实际发布时间。' }}
      </Alert>
      <Collapsible
        v-if="!taskLocked"
        v-show="assetsOpen"
        id="publish-assets"
        v-model:open="assetsOpen"
        class="rounded-lg border border-border bg-card p-6 shadow-[var(--panel-shadow)] max-[560px]:p-5"
        :unmount-on-hide="false"
      >
        <CollapsibleTrigger class="disclosure-trigger">
          关联视频 / 重新定位素材
        </CollapsibleTrigger>
        <CollapsibleContent>
          <fieldset :disabled="busy || recordOpen">
            <ProjectAssets
              :project-id="id"
              :chapter-id="chapterId"
              @changed="refresh"
            />
          </fieldset>
        </CollapsibleContent>
      </Collapsible>
      <form @submit.prevent="save">
        <div class="grid grid-cols-1 items-start gap-5 min-[1101px]:grid-cols-[minmax(0,1.08fr)_minmax(0,1fr)]">
          <Card
            as="section"
            class="gap-0 p-6 shadow-none max-[560px]:p-5"
          >
            <div class="mb-6 flex items-center gap-3">
              <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-info/30 bg-info/7 text-info"><AppIcon name="pen" /></span><div>
                <h2 class="m-0 font-sans text-base font-semibold text-heading">
                  发布文字
                </h2><p class="mt-1 mb-0 text-xs leading-[1.7] text-muted-foreground">
                  把这一期内容介绍给观众
                </p>
              </div>
            </div>
            <label
              for="publish-writing-version"
              class="mb-1.5"
            >文案来源版本</label>
            <Select
              :model-value="draft.writingVersionId"
              :disabled="busy || taskLocked || recordOpen"
              @update:model-value="selectWriting"
            >
              <SelectTrigger
                id="publish-writing-version"
                class="w-full min-w-0 text-info"
              >
                <SelectValue placeholder="请选择历史文案，或手动填写" />
              </SelectTrigger>
              <SelectContent class="w-(--reka-select-trigger-width)">
                <SelectItem :value="null">
                  手动填写 / 旧任务未记录来源
                </SelectItem>
                <SelectItem
                  v-for="version in writing"
                  :key="version.id"
                  :value="version.id"
                >
                  v{{ version.versionNo }} · {{ version.content.title }} · {{ new Date(version.createdAt).toLocaleString() }}
                </SelectItem>
              </SelectContent>
            </Select>
            <p class="muted mt-2 mb-0 font-sans text-xs leading-[1.8]">
              选择后带入标题、内容和标签，仍可编辑；保存任务后固定文字快照与来源版本。
            </p>
            <div class="mt-4 mb-1.5 flex items-baseline justify-between gap-3">
              <label
                for="publish-title"
                class="m-0 font-bold text-foreground"
              >{{ isKuaishou ? '任务标题（选填，仅书引显示）' : '发布标题' }}</label>
              <span
                id="publish-title-count"
                class="font-mono text-xs leading-[18px] text-muted-foreground"
              >{{ titleCount }} / 30</span>
            </div>
            <Input
              id="publish-title"
              v-model="draft.title"
              class="h-[42px] text-base font-semibold"
              :disabled="busy || taskLocked || recordOpen"
              maxlength="30"
              aria-describedby="publish-title-count"
              @input="draft.titleConfirmed = false"
            />
            <div class="mt-4 mb-1.5 flex items-baseline justify-between gap-3">
              <label
                for="publish-description"
                class="m-0 font-bold text-foreground"
              >{{ isKuaishou ? '作品描述' : '发布内容' }}</label>
              <span
                id="publish-description-count"
                class="font-mono text-xs leading-[18px] text-muted-foreground"
              >{{ descriptionCount }} / 1000</span>
            </div>
            <Textarea
              id="publish-description"
              v-model="draft.description"
              class="block min-h-[320px] px-3.5 py-3 text-sm leading-[1.8]"
              :disabled="busy || taskLocked || recordOpen"
              rows="10"
              maxlength="1000"
              aria-describedby="publish-description-count"
              @input="draft.titleConfirmed = false"
            />
            <label
              for="publish-tags"
              class="mt-4 mb-1.5 font-bold text-foreground"
            >发布标签（可编辑）</label>
            <Input
              id="publish-tags"
              v-model="draft.tags"
              class="text-sm font-normal text-primary"
              :disabled="busy || taskLocked || recordOpen"
              maxlength="500"
              placeholder="#读书 #好书分享"
              :aria-invalid="!!tagsError"
              aria-describedby="publish-tags-help publish-tags-error"
              @input="draft.titleConfirmed = false"
            />
            <p
              v-show="!!tagsError"
              id="publish-tags-error"
              class="error"
              role="status"
            >
              {{ tagsError }}
            </p>
            <p
              id="publish-tags-help"
              class="muted mt-2 mb-0 font-sans text-xs leading-[1.8]"
            >
              从所选文案版本带入，多个 #标签 用空格分隔。{{ isKuaishou ? '话题会追加到作品描述，建议选 1–3 个并在快手核对。' : '辅助发布时自动追加到抖音内容末尾。' }}也可留空。
            </p>
            <div
              class="mt-6 border-t border-border pt-2"
              aria-label="复制发布文字"
            >
              <div class="actions wrap mt-4 max-[560px]:[&>button]:flex-auto">
                <CopyButton
                  label="复制标题"
                  :copied="copiedField === 'title'"
                  :disabled="!draft.title"
                  @click="copy('title')"
                />
                <CopyButton
                  label="复制内容"
                  :copied="copiedField === 'description'"
                  :disabled="!draft.description"
                  @click="copy('description')"
                />
                <CopyButton
                  label="复制标签"
                  :copied="copiedField === 'tags'"
                  :disabled="!draft.tags"
                  @click="copy('tags')"
                />
                <CopyButton
                  label="一键复制全部"
                  class="border-transparent bg-primary font-semibold text-primary-foreground hover:bg-primary/90 hover:text-primary-foreground"
                  :copied="copiedField === 'all'"
                  :disabled="(!isKuaishou && !draft.title) || !draft.description"
                  @click="copy('all')"
                />
              </div>
              <span
                class="sr-only"
                role="status"
                aria-live="polite"
              >{{ copiedField ? '已复制' : '' }}</span>
            </div>
          </Card>
          <Card
            as="section"
            class="gap-0 p-6 shadow-none max-[560px]:p-5"
          >
            <div class="mb-6 flex items-center gap-3">
              <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-[var(--active-border)] bg-accent text-primary"><AppIcon name="video" /></span><div>
                <h2 class="m-0 font-sans text-base font-semibold text-heading">
                  作品素材
                </h2><p class="mt-1 mb-0 text-xs leading-[1.7] text-muted-foreground">
                  {{ isKuaishou ? '选择成片，封面可在快手截取' : '核对原声、最终成片与发布封面' }}
                </p>
              </div>
            </div>
            <div class="flex flex-wrap items-center gap-2 text-[13px] font-semibold">
              <AppIcon
                name="headphones"
                class="text-primary"
              /><span>制作原声{{ isKuaishou ? '（选填）' : '' }}</span><span
                class="ml-auto text-xs font-normal"
                :class="audio?.existsStatus === 'available' ? 'text-primary' : 'text-warning'"
              >{{ audio?.existsStatus === 'available' ? '文件可用' : audio ? '文件不可用' : isKuaishou ? '可省略' : '待选择' }}</span>
            </div>
            <label
              for="publish-audio"
              class="mt-4 mb-1.5"
            >音频成品</label>
            <Select
              v-model="draft.audioAssetId"
              :disabled="busy || taskLocked || recordOpen"
              @update:model-value="resetReview"
            >
              <SelectTrigger
                id="publish-audio"
                class="w-full min-w-0"
              >
                <SelectValue>{{ audio ? assetLabel(audio) : '请选择用于制作的音频' }}</SelectValue>
              </SelectTrigger>
              <SelectContent class="w-(--reka-select-trigger-width)">
                <SelectItem :value="null">
                  请选择用于制作的音频
                </SelectItem>
                <SelectItem
                  v-for="file in audios"
                  :key="file.id"
                  :value="file.id"
                >
                  {{ assetLabel(file) }}
                </SelectItem>
              </SelectContent>
            </Select>
            <p
              v-if="audio"
              class="file-path"
              :title="displayPath(audio.filePath)"
            >
              {{ displayPath(audio.filePath) }}
            </p>
            <Button
              v-if="audio"
              type="button"
              variant="ghost"
              size="sm"
              :disabled="busy || audio.existsStatus !== 'available'"
              @click="run(() => openAsset(audio!.id))"
            >
              <AppIcon name="play" />试听原声
            </Button>
            <p
              v-if="audio && audio.existsStatus !== 'available'"
              class="error"
            >
              音频文件不可用，请点击「关联或重新定位素材」。
            </p>
            <p
              v-if="!isKuaishou && !audios.length"
              class="muted"
            >
              先在 <RouterLink :to="{ path: `/projects/${id}/writing`, query: { ...chapterQuery(chapterId), tab: 'audio' } }">
                音频制作
              </RouterLink> 导入音频成品；音频仅用于制作记录，不会上传平台。
            </p>
            <div class="mt-6 flex flex-wrap items-center gap-2 border-t border-border pt-5 text-[13px] font-semibold">
              <AppIcon
                name="video"
                class="text-primary"
              /><span>最终成片</span><span
                class="ml-auto text-xs font-normal"
                :class="videoReady ? 'text-primary' : 'text-warning'"
              >{{ !video ? '待选择' : videoInfoError || video.existsStatus !== 'available' ? '文件不可用' : !videoInfo ? '读取中' : videoReady ? '已读取' : '需要更换' }}</span>
            </div>
            <label
              for="publish-video"
              class="mt-4 mb-1.5"
            >最终成片</label>
            <Select
              v-model="draft.videoAssetId"
              :disabled="busy || taskLocked || recordOpen"
              @update:model-value="resetReview"
            >
              <SelectTrigger
                id="publish-video"
                class="w-full min-w-0"
              >
                <SelectValue>{{ video ? assetLabel(video) : '请选择最终成片' }}</SelectValue>
              </SelectTrigger>
              <SelectContent class="w-(--reka-select-trigger-width)">
                <SelectItem :value="null">
                  请选择最终成片
                </SelectItem>
                <SelectItem
                  v-for="file in videos"
                  :key="file.id"
                  :value="file.id"
                >
                  {{ assetLabel(file) }}
                </SelectItem>
              </SelectContent>
            </Select>
            <p
              v-if="video"
              class="file-path"
              :title="displayPath(video.filePath)"
            >
              {{ displayPath(video.filePath) }}
            </p>
            <p
              v-if="videoInfo"
              class="mt-2.5 mb-0 flex flex-wrap gap-3 text-xs text-muted-foreground"
            >
              {{ videoInfo.width }} × {{ videoInfo.height }}<span>{{ Math.round(videoInfo.durationSeconds) }} 秒</span><span>{{ videoInfo.hasAudio ? '含音轨' : '缺少音轨' }}</span>
            </p>
            <p
              v-if="videoInfoError"
              class="error"
            >
              {{ videoInfoError }}
            </p>
            <Button
              v-if="video"
              type="button"
              variant="ghost"
              size="sm"
              :disabled="busy || video.existsStatus !== 'available'"
              @click="run(() => openAsset(video!.id))"
            >
              <AppIcon name="play" />预览成片
            </Button>
            <p
              v-if="video && video.existsStatus !== 'available'"
              class="error"
            >
              视频文件不可用，请点击「关联或重新定位素材」。
            </p>
            <p
              v-if="!videos.length"
              class="muted"
            >
              可在视频制作中生成并选用成片，也可关联外部成片。发布检查会验证 MP4/MOV 文件、可读取画面和音轨。
            </p>
            <Button
              v-if="!taskLocked"
              type="button"
              variant="outline"
              :disabled="busy || recordOpen"
              @click="showAssets"
            >
              关联或重新定位素材
            </Button>
            <div class="mt-6 flex flex-wrap items-center gap-2 border-t border-border pt-5 text-[13px] font-semibold">
              <AppIcon
                name="image"
                class="text-[var(--cover-accent)]"
              /><span>封面展示台</span><span class="ml-auto text-xs font-normal text-[var(--cover-accent)]">{{ isKuaishou ? '可选图片或视频帧' : '已选 ' + coverIds.length + ' / 2' }}</span>
            </div>
            <div
              class="mt-4 grid grid-cols-2 gap-3 rounded-lg border border-[var(--cover-border)] bg-[color-mix(in_srgb,var(--cover-accent)_3%,var(--terminal))] px-3 pt-4 pb-3 max-[560px]:gap-2 max-[560px]:px-2 max-[560px]:py-3"
              aria-label="本次发布封面"
            >
              <div
                v-for="(cover, index) in [selectedLandscape, selectedPortrait]"
                :key="index === 0 ? 'landscape' : 'portrait'"
                class="delivery-cover min-w-0"
              >
                <CoverThumbnail
                  v-if="cover"
                  :cover="cover"
                  expandable
                />
                <div
                  v-else
                  class="grid h-[188px] content-center justify-items-center gap-3 rounded-lg border border-dashed border-[var(--cover-border)] text-xs text-muted-foreground max-[560px]:h-[156px]"
                >
                  <AppIcon
                    name="image"
                    class="size-7 text-[var(--cover-accent)]"
                  /><span>待选择{{ index === 0 ? '横版' : '竖版' }}封面</span>
                </div>
                <p class="mt-2 mb-0 text-xs text-[var(--cover-accent)]">
                  {{ index === 0 ? '横版 4:3' : '竖版 3:4' }}
                </p>
              </div>
            </div>
            <div class="form-grid publish-cover-selects mt-1 max-[560px]:grid-cols-1">
              <div>
                <label for="publish-landscape">横版封面 · 4:3</label><Select
                  v-model="draft.landscapeCoverId"
                  :disabled="busy || taskLocked || recordOpen"
                  @update:model-value="draft.coversConfirmed = false"
                >
                  <SelectTrigger
                    id="publish-landscape"
                    class="w-full min-w-0"
                  >
                    <SelectValue placeholder="请选择" />
                  </SelectTrigger>
                  <SelectContent class="w-(--reka-select-trigger-width)">
                    <SelectItem :value="null">
                      请选择已导出封面
                    </SelectItem><SelectItem
                      v-for="cover in landscape"
                      :key="cover.id"
                      :value="cover.id"
                    >
                      v{{ cover.versionNo }} · {{ cover.config.title }}
                    </SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <div>
                <label for="publish-portrait">竖版封面 · 3:4</label><Select
                  v-model="draft.portraitCoverId"
                  :disabled="busy || taskLocked || recordOpen"
                  @update:model-value="draft.coversConfirmed = false"
                >
                  <SelectTrigger
                    id="publish-portrait"
                    class="w-full min-w-0"
                  >
                    <SelectValue placeholder="请选择" />
                  </SelectTrigger>
                  <SelectContent class="w-(--reka-select-trigger-width)">
                    <SelectItem :value="null">
                      请选择已导出封面
                    </SelectItem><SelectItem
                      v-for="cover in portrait"
                      :key="cover.id"
                      :value="cover.id"
                    >
                      v{{ cover.versionNo }} · {{ cover.config.title }}
                    </SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </div>
            <p
              v-if="!isKuaishou && (!landscape.length || !portrait.length)"
              class="muted"
            >
              请先在 <RouterLink :to="{ path: `/projects/${id}/covers`, query: chapterQuery(chapterId) }">
                封面工坊
              </RouterLink> 一次导出横版和竖版两张封面。
            </p>
          </Card>
          <Card
            as="section"
            class="gap-0 p-6 shadow-none min-[1101px]:col-span-2 max-[560px]:p-5"
            aria-labelledby="publish-settings-heading"
          >
            <div class="mb-[18px] flex flex-wrap items-center justify-between gap-3">
              <h2
                id="publish-settings-heading"
                class="m-0 font-sans text-base font-semibold text-heading"
              >
                {{ platformLabel }}发布设置
              </h2>
              <div
                v-if="isKuaishou && !taskLocked"
                class="flex flex-wrap items-center gap-2"
              >
                <Button
                  id="publish-kuaishou-save-preset"
                  type="button"
                  variant="outline"
                  size="sm"
                  :disabled="busy || recordOpen"
                  @click="saveKuaishouPreset"
                >
                  <AppIcon name="save" />{{ kuaishouPreset ? '更新默认设置' : '保存为默认设置' }}
                </Button>
                <Button
                  v-if="kuaishouPreset"
                  id="publish-kuaishou-clear-preset"
                  type="button"
                  variant="ghost"
                  size="sm"
                  :disabled="busy || recordOpen"
                  @click="clearKuaishouPreset"
                >
                  清除默认
                </Button>
              </div>
            </div>
            <p
              v-if="isKuaishou && kuaishouPreset && !taskLocked"
              class="muted -mt-2 mb-4"
            >
              已保存快手默认设置：新建快手任务自动套用当前配置{{ kuaishouPreset.publishMode === 'scheduled' ? `，定时时间自动顺延至上一篇的下一天${kuaishouPreset.scheduledTime ? ` ${kuaishouPreset.scheduledTime}` : ''}` : '' }}。
            </p>
            <div class="form-grid">
              <div v-if="isKuaishou">
                <label for="publish-visibility">可见范围</label>
                <Select
                  v-model="draft.visibility"
                  :disabled="busy || taskLocked || recordOpen"
                >
                  <SelectTrigger id="publish-visibility">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="public">
                      公开
                    </SelectItem>
                    <SelectItem value="friends">
                      好友可见
                    </SelectItem>
                    <SelectItem value="private">
                      私密
                    </SelectItem>
                  </SelectContent>
                </Select>
                <p class="muted">
                  私密对应快手的「仅自己可见」。正式发布前请核对查看权限。
                </p>
              </div>
              <div v-else>
                <label
                  class="check-label"
                  for="publish-allow-download"
                >
                  <Checkbox
                    id="publish-allow-download"
                    v-model="draft.allowDownload"
                    :disabled="busy || taskLocked || recordOpen"
                    aria-describedby="publish-download-help"
                  />允许保存视频
                </label>
                <p
                  id="publish-download-help"
                  class="muted"
                >
                  允许其他用户将本条作品保存到本地；取消后会在抖音设置为「不允许」。
                </p>
              </div>
              <div>
                <label for="publish-mode">发布时间</label>
                <Select
                  v-model="publishMode"
                  :disabled="busy || taskLocked || recordOpen"
                >
                  <SelectTrigger id="publish-mode">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="immediate">
                      立即发布
                    </SelectItem>
                    <SelectItem value="scheduled">
                      定时发布
                    </SelectItem>
                  </SelectContent>
                </Select>
                <template v-if="publishMode === 'scheduled'">
                  <label for="publish-scheduled-at">定时发布时间（北京时间）</label>
                  <DateTimePicker
                    id="publish-scheduled-at"
                    v-model="scheduledTime"
                    :min-date="scheduleDateRange.minDate"
                    :max-date="scheduleDateRange.maxDate"
                    :disabled="busy || taskLocked || recordOpen"
                    :aria-invalid="!!scheduleError"
                    aria-describedby="publish-schedule-help publish-schedule-error"
                  />
                  <p
                    v-show="!!scheduleError"
                    id="publish-schedule-error"
                    class="error"
                    role="status"
                  >
                    {{ scheduleError }}
                  </p>
                </template>
                <p
                  id="publish-schedule-help"
                  class="muted"
                >
                  {{ isKuaishou ? '快手定时发布支持北京时间 1 小时后至 12 天内；辅助上传后请在快手核对设置，定时作品实际发布后再记录成功。' : '设置随本次任务保存并填入官方页。定时范围以当前抖音账号为准；定时作品实际发布后再记录成功。' }}
                </p>
              </div>
              <div v-if="isKuaishou">
                <label for="publish-collection">加入合集 <span class="optional">选填</span></label>
                <Input
                  id="publish-collection"
                  v-model="kuaishouCollection"
                  list="publish-collection-options"
                  maxlength="200"
                  placeholder="填写快手账号已有合集完整名称，留空则不加入合集"
                  :disabled="busy || taskLocked || recordOpen"
                  aria-describedby="publish-collection-hint"
                  @blur="normalizeKuaishouCollection"
                />
                <datalist id="publish-collection-options">
                  <option
                    v-for="name in collectionOptions"
                    :key="name"
                    :value="name"
                  />
                </datalist>
                <p
                  id="publish-collection-hint"
                  class="muted"
                >
                  留空表示不加入合集；请填写当前快手账号已有的合集完整名称，辅助上传时按名选中，无法唯一匹配会提示人工核对。
                </p>
              </div>
              <div v-if="isKuaishou">
                <label class="mb-2">互动设置</label>
                <div class="flex flex-wrap items-center gap-x-5 gap-y-2.5">
                  <label
                    class="check-label m-0"
                    for="publish-kuaishou-duet"
                  >
                    <Checkbox
                      id="publish-kuaishou-duet"
                      v-model="kuaishouAllowDuet"
                      :disabled="busy || taskLocked || recordOpen"
                      aria-describedby="publish-kuaishou-interaction-help"
                    />允许别人跟我拍同框
                  </label>
                  <label
                    class="check-label m-0"
                    for="publish-kuaishou-download"
                  >
                    <Checkbox
                      id="publish-kuaishou-download"
                      v-model="draft.allowDownload"
                      :disabled="busy || taskLocked || recordOpen"
                      aria-describedby="publish-kuaishou-interaction-help"
                    />允许下载此作品
                  </label>
                  <label
                    class="check-label m-0"
                    for="publish-kuaishou-nearby"
                  >
                    <Checkbox
                      id="publish-kuaishou-nearby"
                      v-model="kuaishouShowNearby"
                      :disabled="busy || taskLocked || recordOpen"
                      aria-describedby="publish-kuaishou-interaction-help"
                    />作品展示在同城页
                  </label>
                </div>
                <p
                  id="publish-kuaishou-interaction-help"
                  class="muted"
                >
                  对应快手「互动设置」；若快手对超长视频禁用某项（如拍同框），辅助上传会自动跳过该项并提示核对。
                </p>
              </div>
            </div>
          </Card>
          <div
            v-if="!taskLocked"
            class="flex flex-wrap items-center justify-between gap-3 min-[1101px]:col-span-2 max-[560px]:[&>button]:flex-auto"
          >
            <Button
              type="submit"
              :disabled="busy || recordOpen || (!!selected && !dirty)"
              variant="outline"
            >
              <AppIcon name="save" />保存发布草稿
            </Button>
            <span
              class="muted"
              role="status"
            >{{ dirty ? autosave.error.value || autosave.status.value || '等待暂存…' : '每次生成都保留已有任务包' }}</span>
            <Button
              v-if="autosave.error.value"
              type="button"
              variant="outline"
              :disabled="busy || recordOpen"
              @click="run(() => autosave.flush())"
            >
              重试暂存
            </Button>
          </div>
        </div>
      </form>
      <Card
        id="publish-preflight"
        as="section"
        class="scroll-mt-[90px] gap-0 p-6 max-[560px]:p-5"
        aria-labelledby="publish-preflight-title"
      >
        <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
          <h2
            id="publish-preflight-title"
            class="m-0 flex items-center gap-2 font-sans text-base font-semibold text-heading"
          >
            <AppIcon
              name="shield"
              class="text-primary"
            />发布前自检
          </h2>
          <span
            class="preflight-status inline-flex items-center gap-1.5 font-sans text-xs leading-[18px] font-medium"
            :class="dirty || !savedChecksPassed ? 'text-warning' : 'text-primary'"
          >
            <AppIcon :name="!dirty && savedChecksPassed ? 'check' : 'info'" />
            {{ dirty ? '当前修改待保存' : savedChecksPassed ? '已保存检查全部通过' : canReview ? '素材已选齐，待确认' : '请补齐发布所需素材' }}
          </span>
        </div>
        <dl class="m-0 mt-5 grid grid-cols-1 gap-x-8 gap-y-3 font-sans text-[13px] leading-[1.8] min-[1101px]:grid-cols-2 [&_dd]:m-0 [&_dd]:min-w-0 [&_dd]:break-words [&_dd]:text-right [&_dd>button]:ml-auto [&_dd>button]:block [&_dd>span:first-child]:block [&_dt]:flex [&_dt]:shrink-0 [&_dt]:items-center [&_dt]:gap-2 [&_dt]:text-muted-foreground [&_button]:h-auto [&_button]:p-0 [&_button]:text-xs [&_button]:text-info [&>div]:flex [&>div]:min-w-0 [&>div]:items-baseline [&>div]:justify-between [&>div]:gap-4 [&>div]:border-b [&>div]:border-border/50 [&>div]:py-1 max-[560px]:[&>div]:gap-2.5">
          <div v-if="!isKuaishou">
            <dt><AppIcon name="pen" />发布标题</dt><dd>
              {{ titleCount }} / 30 字 · {{ draft.titleConfirmed ? '已核对' : automaticMaterialsChecked ? '自动流程已校验' : '待核对' }}<Button
                v-if="!draft.title.trim() && !taskLocked"
                variant="link"
                size="sm"
                :disabled="busy || recordOpen"
                @click="locateMissing('title')"
              >
                去填写
              </Button>
            </dd>
          </div>
          <div>
            <dt><AppIcon name="book" />发布内容</dt><dd>
              {{ descriptionCount }} / 1000 字<Button
                v-if="!draft.description.trim() && !taskLocked"
                variant="link"
                size="sm"
                :disabled="busy || recordOpen"
                @click="locateMissing('description')"
              >
                去填写
              </Button>
            </dd>
          </div>
          <div>
            <dt><AppIcon name="download" />{{ isKuaishou ? '可见范围' : '保存权限' }}</dt><dd v-if="isKuaishou">
              {{ draft.visibility === 'private' ? '私密' : draft.visibility === 'friends' ? '好友可见' : '公开' }}
            </dd><dd v-else>
              {{ draft.allowDownload ? '允许保存视频' : '不允许保存视频' }}
            </dd>
          </div>
          <div v-if="isKuaishou">
            <dt><AppIcon name="check" />互动设置</dt><dd>
              {{ kuaishouAllowDuet ? '允许拍同框' : '不允许拍同框' }} · {{ draft.allowDownload ? '允许下载' : '不允许下载' }} · {{ kuaishouShowNearby ? '展示在同城页' : '不展示同城页' }}
            </dd>
          </div>
          <div>
            <dt><AppIcon name="clock" />发布时间</dt><dd>{{ draft.scheduledAt ? `${scheduledTime.replace('T', ' ')}（北京时间）` : publishMode === 'scheduled' ? '待选择定时时间' : '立即发布' }}</dd>
          </div>
          <div v-if="!isKuaishou || draft.audioAssetId">
            <dt><AppIcon name="headphones" />制作原声</dt><dd>
              <span>{{ audio ? assetLabel(audio) : '尚未选择' }}</span><Button
                v-if="audio?.existsStatus !== 'available' && !taskLocked"
                variant="link"
                size="sm"
                :disabled="busy || recordOpen"
                @click="audio ? showAssets() : locateMissing('audio')"
              >
                {{ audio ? '重新定位' : '去选择原声' }}
              </Button>
            </dd>
          </div>
          <div>
            <dt><AppIcon name="video" />最终成片</dt><dd>
              <span>{{ video ? assetLabel(video) : '尚未选择' }}</span><span
                v-if="videoInfo"
                class="block"
              >{{ videoInfo.width }} × {{ videoInfo.height }} · {{ Math.round(videoInfo.durationSeconds) }} 秒 · {{ videoInfo.hasAudio ? '含音轨' : '缺少音轨' }}</span><span
                v-if="videoInfoError"
                class="block text-destructive"
              >{{ videoInfoError }}</span><Button
                v-if="video"
                variant="link"
                size="sm"
                :disabled="busy || video.existsStatus !== 'available'"
                @click="run(() => openAsset(video!.id, true))"
              >
                在文件夹中定位
              </Button>
              <Button
                v-if="video?.existsStatus !== 'available' && !taskLocked"
                variant="link"
                size="sm"
                :disabled="busy || recordOpen"
                @click="video ? showAssets() : locateMissing('video')"
              >
                {{ video ? '重新定位' : '去选择成片' }}
              </Button>
            </dd>
          </div>
          <div>
            <dt><AppIcon name="image" />发布封面</dt><dd :class="{ 'preflight-ready': draft.coversConfirmed || automaticCoversChecked }">
              <span v-if="isKuaishou">{{ coverIds.length ? '上传前选择一张封面或使用视频帧' : '在快手截取视频帧' }}</span>
              <span v-else>已选 {{ Number(!!selectedLandscape) + Number(!!selectedPortrait) }} / 2 · {{ draft.coversConfirmed ? '已核对' : automaticCoversChecked ? '自动流程已校验，发布前请检查' : '待核对横竖两张图' }}</span>
              <Button
                v-if="!isKuaishou && (!selectedLandscape || !selectedPortrait) && !taskLocked"
                variant="link"
                size="sm"
                :disabled="busy || recordOpen"
                @click="locateMissing(!selectedLandscape ? 'landscape' : 'portrait')"
              >
                去选择封面
              </Button>
            </dd>
          </div>
          <div>
            <dt><AppIcon name="folder" />任务包</dt><dd :class="{ 'preflight-ready': !dirty && selected?.status !== 'draft' && selected }">
              {{ dirty ? '修改后需重新准备' : selected?.status === 'ready' ? '已就绪' : selected?.status === 'published' ? '已归档发布记录' : '尚未准备' }}
            </dd>
          </div>
        </dl>
        <template v-if="!taskLocked">
          <AutomationAccountPreference
            v-if="desktop && automaticMaterialsChecked"
            :disabled="operationBusy || recordOpen"
            @busy="preferenceBusy = $event"
          />
          <p
            id="publish-confirmation-help"
            :class="automaticMaterialsChecked ? 'text-sm text-muted-foreground' : 'notice'"
            tabindex="-1"
          >
            <template v-if="isKuaishou">
              <strong class="block">快手辅助发布</strong>
              先核对账号，再上传成片并填写描述、纯文本话题（如需官方话题关联请在快手页选择）、查看权限与时间。请在快手核对预览和作者声明后亲自发布。
            </template>
            <template v-else-if="automaticMaterialsChecked">
              <strong class="block">发布材料已通过自动流程校验</strong>
              标题、内容、成片与横竖两张封面沿用本次自动任务，无需再次确认。完成上传和填写后，请在{{ platformLabel }}页面检查并发布。
            </template>
            <template v-else>
              <strong class="block">确认发布标题和两张封面</strong>
              核对本次标题、内容、成片与横竖两张封面后，点击「确认并开始辅助发布」或「确认并导出任务包」，即可一并确认并保存。
            </template>
          </p>
          <p
            v-if="!isKuaishou"
            class="muted"
          >
            应用辅助上传和填写，最终由你在抖音页面发布。
          </p>
          <p
            v-if="!canReview"
            class="text-sm text-muted-foreground"
          >
            {{ scheduleError || tagsError || materialsHelp }}
            <template v-if="scheduleError && selected?.status === 'ready'">
              若作品已经实际发布，可直接记录发布成功。
            </template>
          </p>
          <p
            v-if="desktop && !assistedSupported"
            id="publish-platform-notice"
            class="notice"
            role="status"
          >
            应用内辅助发布目前仅支持 Windows。请先点击「{{ automaticMaterialsChecked ? '导出任务包' : '确认并导出任务包' }}」，再打开{{ isKuaishou ? '快手创作者服务平台' : '抖音创作者中心' }}手动上传与发布。
          </p>
          <div class="actions">
            <Button
              id="publish-confirm"
              :class="{ 'publish-primary-action': assistedSupported }"
              aria-describedby="publish-confirmation-help"
              :disabled="!assistedSupported || busy || recordOpen || !canReview"
              @click="isKuaishou ? startKuaishou() : assistant?.start()"
            >
              <AppIcon name="upload" />{{ isKuaishou ? (kuaishouStatus || kuaishouAccount ? '重新读取快手账号' : '确认材料并打开快手发布') : automaticMaterialsChecked ? '继续辅助发布' : '确认并开始辅助发布' }}
            </Button>
            <Button
              id="publish-export"
              :class="{ 'publish-primary-action': desktop && !assistedSupported }"
              aria-describedby="publish-confirmation-help"
              variant="outline"
              :disabled="busy || recordOpen || !canReview"
              @click="prepare"
            >
              <AppIcon name="download" />{{ automaticMaterialsChecked ? '导出任务包' : '确认并导出任务包' }}
            </Button>
          </div>
          <div
            v-if="isKuaishou"
            class="notice mt-4"
          >
            <p
              v-if="kuaishouStatus"
              role="status"
            >
              {{ kuaishouStatus }}
            </p>
            <template v-if="kuaishouAccount">
              <strong>快手账号 · {{ kuaishouAccount.name }}</strong>
              <p class="break-all">
                {{ video?.originalName }}
              </p>
              <label for="kuaishou-cover">本次上传封面</label>
              <Select
                v-model="kuaishouCover"
                :disabled="busy || recordOpen"
              >
                <SelectTrigger id="kuaishou-cover">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-if="selectedLandscape"
                    value="landscape"
                  >
                    横版 4:3
                  </SelectItem>
                  <SelectItem
                    v-if="selectedPortrait"
                    value="portrait"
                  >
                    竖版 3:4
                  </SelectItem>
                  <SelectItem value="frame">
                    在快手截取视频帧
                  </SelectItem>
                </SelectContent>
              </Select>
              <Button
                id="kuaishou-upload"
                class="my-2"
                :disabled="busy || recordOpen || dirty || !canReview"
                @click="uploadKuaishou"
              >
                确认账号并上传到快手
              </Button>
            </template>
            <p>发布后到「内容管理 → 作品管理」回查。审核中请等待，不要重复上传。作品状态正常后再登记链接。</p>
          </div>
          <DouyinVerification
            v-else
            ref="assistant"
            class="publish-assistant mt-6 bg-input-surface p-5 shadow-none"
            :desktop="desktop"
            :supported="assistedSupported"
            :task="selected"
            :disabled="operationBusy || recordOpen || taskLocked"
            :prepare-task="prepareAssistantTask"
            :hide-start="true"
            @working="douyinBusy = $event"
          >
            <template #summary>
              <p class="muted">
                {{ title }} · 成片：{{ video?.originalName || '尚未选择' }}
              </p>
            </template>
          </DouyinVerification>
        </template>
        <p
          v-if="dirty && selected"
          class="notice"
        >
          当前修改尚未保存，下列检查对应已保存的任务。
        </p>
        <Collapsible
          v-if="selected"
          :key="`${selected.id}-${selected.status}`"
          :default-open="!savedChecksPassed"
          class="preflight-details mt-7"
        >
          <CollapsibleTrigger class="disclosure-trigger min-h-8">
            已保存任务检查 · {{ savedChecksPassed ? '已通过' : '有待处理项目' }}
          </CollapsibleTrigger>
          <CollapsibleContent>
            <ul class="publish-checklist m-0 mt-3 grid list-none grid-cols-1 gap-x-5 gap-y-2 p-0 font-sans text-xs leading-[1.8] min-[561px]:grid-cols-2">
              <li
                v-for="item in selected.checklist"
                :key="item.key"
                class="flex items-center gap-2 break-words py-2"
                :class="{ 'text-warning': !item.passed }"
              >
                <AppIcon
                  :name="item.passed ? 'check' : 'info'"
                  class="size-4 shrink-0"
                  :class="item.passed ? 'text-primary' : 'text-warning'"
                /><span>{{ item.label }}</span>
                <Button
                  v-if="!item.passed && !taskLocked"
                  variant="ghost"
                  size="sm"
                  class="ml-auto shrink-0"
                  :disabled="busy || recordOpen"
                  @click="locateMissing(item.key)"
                >
                  {{ isConfirmationCheck(item.key) ? '去确认' : item.key === 'package' ? '去准备任务包' : '去补齐' }}
                </Button>
              </li>
            </ul>
          </CollapsibleContent>
        </Collapsible>
        <p
          v-if="selected?.taskDirectory"
          class="file-path"
        >
          {{ displayPath(selected?.taskDirectory) }}
        </p>
        <div class="actions wrap">
          <Button
            v-if="selected?.taskDirectory"
            :disabled="busy"
            variant="outline"
            type="button"
            @click="open('directory')"
          >
            打开任务包
          </Button>
          <Button
            v-if="video"
            :disabled="busy || video.existsStatus !== 'available' || dirty"
            variant="outline"
            type="button"
            @click="open('video')"
          >
            打开视频
          </Button>
          <Button
            v-if="selected?.taskDirectory && selected.landscapeCoverId"
            :disabled="busy"
            variant="outline"
            type="button"
            @click="open('landscape')"
          >
            查看横版封面
          </Button>
          <Button
            v-if="selected?.taskDirectory && selected.portraitCoverId"
            :disabled="busy"
            variant="outline"
            type="button"
            @click="open('portrait')"
          >
            查看竖版封面
          </Button>
          <Button
            v-if="selected"
            :disabled="busy"
            variant="outline"
            class="publish-portal"
            type="button"
            @click="open('portal')"
          >
            {{ isKuaishou ? '打开快手创作者服务平台' : '打开抖音创作者中心' }}
          </Button>
        </div>
        <p
          v-if="!selected?.douyinSubmission"
          class="muted"
        >
          任务包保留视频原路径，上传和最终发布由你在平台完成。打开入口或生成任务包不会标记已发布。
        </p>
      </Card>
      <Card
        as="section"
        class="gap-0 border-l-2 border-l-primary p-6 max-[560px]:p-5"
        aria-labelledby="publish-record-heading"
      >
        <div class="mb-6 flex items-center gap-3">
          <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-[var(--active-border)] bg-accent text-primary"><AppIcon name="check" /></span><div>
            <h2
              id="publish-record-heading"
              class="m-0 font-sans text-base font-semibold text-heading"
            >
              实际发布记录
            </h2><p class="mt-1 mb-0 text-xs leading-[1.7] text-muted-foreground">
              在官方页面发布成功后，再回来归档结果。
            </p>
          </div>
        </div>
        <Button
          v-if="selected?.status !== 'published'"
          :disabled="busy || dirty || recordOpen || selected?.status !== 'ready'"
          type="button"
          variant="outline"
          @click="confirmPublish"
        >
          记录发布成功
        </Button>
        <Alert
          v-if="selected?.record"
          variant="success"
          role=""
          class="mt-6 block font-sans"
        >
          <strong class="flex items-center gap-2"><AppIcon name="check" />已记录发布成功</strong><p class="mt-1 mb-0 text-[11px]">
            {{ new Date(selected.record.publishedAt).toLocaleString() }}
          </p><p
            v-if="selected.record.postUrl"
            class="file-path mt-1 mb-0"
          >
            {{ selected.record.postUrl }}
          </p><p
            v-if="selected.record.notes"
            class="mt-1 mb-0 text-[11px]"
          >
            {{ selected.record.notes }}
          </p>
        </Alert>
      </Card>
      <ConfirmAction
        v-if="recordOpen"
        class="publish-record-dialog"
        title="记录发布成功"
        confirm-label="确认已发布并保存"
        form="publish-record-form"
        :destructive="false"
        :disabled="!record.publishedAt || (isKuaishou && !record.postUrl.trim())"
        :busy="busy"
        @cancel="recordOpen = false"
      >
        <p class="publish-record-description">
          请在{{ platformLabel }}看到作品发布成功后再保存。审核中或定时等待中，请等待实际发布；<template v-if="isKuaishou">
            快手任务需要填写作品链接。
          </template>
        </p>
        <form
          id="publish-record-form"
          @submit.prevent="recordSuccess()"
        >
          <fieldset
            class="publish-record-fields"
            :disabled="busy"
          >
            <div class="publish-record-field">
              <label for="published-at">实际发布时间</label>
              <DateTimePicker
                id="published-at"
                v-model="record.publishedAt"
                :time-zone="recordTimeZone"
                :disabled="busy"
              />
            </div>
            <div class="publish-record-field">
              <label for="post-url">作品链接 <span
                v-if="!isKuaishou"
                class="optional"
              >选填</span><span v-else>（必填）</span></label>
              <Input
                id="post-url"
                v-model="record.postUrl"
                type="url"
                maxlength="2048"
                placeholder="粘贴已发布作品的链接，如 https://…"
              />
            </div>
            <div class="publish-record-field">
              <label for="publish-notes">备注 <span class="optional">选填</span></label>
              <Textarea
                id="publish-notes"
                v-model="record.notes"
                class="min-h-28"
                rows="4"
                maxlength="2000"
                placeholder="补充本次发布的说明，方便以后回顾"
              />
            </div>
            <div
              v-if="nextTasks.length"
              class="publish-record-next publish-record-field"
            >
              <label for="publish-next-task">接下来处理的作品 <span class="optional">选填</span></label>
              <Select
                v-model="nextTaskId"
                :disabled="busy"
              >
                <SelectTrigger
                  id="publish-next-task"
                  class="w-full min-w-0"
                  aria-describedby="publish-next-help"
                >
                  <SelectValue placeholder="选择下一篇待发布作品" />
                </SelectTrigger>
                <SelectContent class="w-(--reka-select-trigger-width)">
                  <SelectItem
                    v-for="task in nextTasks"
                    :key="task.id"
                    :value="task.id"
                  >
                    {{ task.projectTitle }} · {{ task.title || task.description.slice(0, 30) }}{{ task.platform === 'kuaishou' ? ' · 快手' : '' }}
                  </SelectItem>
                </SelectContent>
              </Select>
              <p
                id="publish-next-help"
                class="publish-record-help"
              >
                {{ assistedSupported ? '先保存本次记录，再开始所选作品的辅助发布。' : '先保存本次记录，再打开所选作品的发布准备页导出任务包并手动发布。' }}
              </p>
            </div>
          </fieldset>
        </form>
        <template #actions>
          <Button
            v-if="nextTasks.length"
            id="publish-record-next"
            type="button"
            form="publish-record-form"
            variant="outline"
            :disabled="busy || !nextTaskId || !record.publishedAt || (isKuaishou && !record.postUrl.trim())"
            @click="($event.currentTarget as globalThis.HTMLButtonElement).form?.reportValidity() && recordSuccess(true)"
          >
            确认记录并准备下一篇
            <AppIcon name="arrow" />
          </Button>
        </template>
      </ConfirmAction>
    </template>
  </div>
</template>

<style scoped>
:global(.publish-record-dialog) { max-width: 600px; gap: 0; border-radius: 8px; background: var(--card); }
:global(.publish-record-dialog > h2) { margin: 0; font-size: 20px; line-height: 1.5; }
:global(.publish-record-dialog > .actions) { justify-content: flex-end; gap: 10px; margin-top: 24px; padding-top: 20px; border-top: 1px solid var(--border); }
.publish-record-description { margin: 8px 0 24px; color: var(--muted-foreground); font-size: 13px; line-height: 1.7; }
.publish-record-fields { display: grid; gap: 20px; }
.publish-record-field { display: grid; min-width: 0; gap: 8px; }
.publish-record-field label { display: flex; align-items: baseline; gap: 8px; margin: 0; color: var(--foreground); }
.publish-record-field .optional { margin-left: auto; }
.publish-record-next { padding: 16px; border: 1px solid var(--border); border-radius: 8px; background: var(--accent); }
.publish-record-help { margin: 0; color: var(--muted-foreground); font-size: 12px; line-height: 1.6; }
.delivery-cover :deep(figure) { padding: 0; margin: 0; border: 0; background: transparent; }
.delivery-cover :deep(.cover-thumbnail-open) { height: 188px; padding: 8px; background: transparent; }
.delivery-cover :deep(.cover-thumbnail-open img) { width: auto; height: auto; max-height: 168px; max-width: 100%; }
.delivery-cover :deep(figcaption) { margin-top: 12px; font-size: 12px; line-height: 1.7; overflow-wrap: anywhere; }
.is-published :deep(:disabled) { opacity: 1; }
.publish-cover-selects :deep([data-slot='select-trigger']) { color: var(--cover-accent); }
@media (max-width: 560px) {
  :global(.publish-record-dialog) { padding: 20px; }
  :global(.publish-record-dialog > .actions) { flex-direction: column; align-items: stretch; }
  .delivery-cover :deep(.cover-thumbnail-open) { height: 156px; }
  .delivery-cover :deep(.cover-thumbnail-open img) { max-height: 136px; }
}
</style>
