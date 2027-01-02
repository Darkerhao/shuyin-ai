<script setup lang="ts">
import { releaseObjectUrl } from '../../lib/objectUrl'
import { chapterIdFromQuery, chapterOwner, chapterQuery } from '../../types/chapter'
import { displayPath } from '@/lib/displayPath'
import { Badge } from '@/components/ui/badge'
import { Card } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Slider } from '@/components/ui/slider'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch, type ComponentPublicInstance } from 'vue'
import { RouterLink, onBeforeRouteLeave, onBeforeRouteUpdate, useRoute } from 'vue-router'
import * as api from '../../services/covers'
import { listProviders, listVersions } from '../../services/ai'
import { generationJobs, generationKey, isGenerating, startBackgroundGeneration, cancelGenerationJob, dismissGeneration } from '../../services/generation'
import { emptyPublishing, type ModelProvider, type PublishingContent } from '../../types/ai'
import { getChapter, getProject, isDesktop, linkAsset, listAssets, openProjectDirectory } from '../../services/projects'
import { backgroundRect, coverPng, decodeBackground, renderCover, type CoverTextBounds } from '../../services/coverRenderer'
import { applyCoverTemplate, coverLayout, blueGoldLayout, coverSizes, coverTemplates, newCover, coverWorkspace, recoverCoverWorkspace, normalizeCover, coverSizeIndex, type CoverWorkspace, type CoverConfig, type CoverVersion, type CoverPreset } from '../../types/cover'
import type { Asset } from '../../types/project'
import { useOperation } from '../../composables/useOperation'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { readDraft } from '../../services/drafts'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import OperationFeedback from '../../components/OperationFeedback.vue'
import ConfirmAction from '../../components/ConfirmAction.vue'
import { requestConfirmation } from '../../composables/useConfirmation'
import { useQueryState } from '../../composables/useQueryState'
import CoverDesignPreview from '../../components/CoverDesignPreview.vue'
import CoverThumbnail from '../../components/CoverThumbnail.vue'
import CoverTextFields from '../../components/CoverTextFields.vue'
import BlueGoldPreview from '../../components/BlueGoldPreview.vue'

const props = defineProps<{ id: string }>()
const route = useRoute()
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const desktop = isDesktop()
const ready = ref(false)
const bookTitle = ref('')
const projectTitle = ref('')
const writingBlueGold = ref(false)
const showGuides = ref(false)
const workspace = ref('')
const editor = ref(coverWorkspace([]))
const draft = computed(() => editor.value.covers[editor.value.activeSize]!)
const isBlueGold = computed(() => draft.value.templateId === 'blueGold')
const layout = computed(() => blueGoldLayout(draft.value.width))
const embeddedText = computed(() => draft.value.textMode === 'embedded')
const generationMode = ref<'background' | 'complete'>('background')
const currentSize = computed(() => coverSizes[editor.value.activeSize]!)
const original = ref(JSON.stringify(editor.value.covers))
const dirty = computed(() => original.value !== JSON.stringify(editor.value.covers))
const versions = ref<CoverVersion[]>([])
const historyOpen = ref(false)
const recentExports = computed(() => versions.value.filter(version => version.exportedPath).slice(0, 6))
const linkedCover = computed(() => versions.value.find(version => version.id === route.query.coverVersion))
const selected = ref<CoverVersion | null>(null)
const images = ref<Asset[]>([])
const canvas = ref<globalThis.HTMLCanvasElement | null>(null)
const previewCanvases: (globalThis.HTMLCanvasElement | null)[] = []
const presets = ref<CoverPreset[]>([])
const presetId = ref<string | null>(null)
const presetName = ref('')
const deletingPreset = ref(false)
const selectedPreset = computed(() => presets.value.find(p => p.id === presetId.value))
const backgrounds = shallowRef<Record<string, { image: globalThis.HTMLImageElement | null; error: string }>>({})
const backgroundTasks = new Map<string, Promise<void>>()
const background = computed(() => backgrounds.value[draft.value.backgroundAssetId ?? '']?.image ?? null)
const backgroundLoading = computed(() => !!draft.value.backgroundAssetId && !backgrounds.value[draft.value.backgroundAssetId])
const backgroundError = computed(() => backgrounds.value[draft.value.backgroundAssetId ?? '']?.error ?? '')
const exportIndexes = ref(coverSizes.map((_, index) => index))
const exportReady = computed(() => exportIndexes.value.length > 0 && exportIndexes.value.every(index => {
  const config = editor.value.covers[index]!
  return !config.backgroundAssetId || backgrounds.value[config.backgroundAssetId]?.image
}))
function selectExport(index: number, checked: boolean) {
  exportIndexes.value = checked ? [...exportIndexes.value, index] : exportIndexes.value.filter(value => value !== index)
}
const previewError = ref('')
const actualSizes = ref<{ titleSize: number; subtitleSize: number; bounds: Record<'title' | 'subtitle', CoverTextBounds> | null }>({ titleSize: 112, subtitleSize: 44, bounds: null })
const inlineField = ref<'title' | 'subtitle' | null>(null)
const inlineStyle = ref({ left: '0px', top: '0px', width: '160px' })
let inlineOriginal = ''
let resizeObserver: globalThis.ResizeObserver | undefined
let previewAnimation: globalThis.Animation | undefined
function positionInline() {
  if (!inlineField.value || !canvas.value) return
  const rect = canvas.value.getBoundingClientRect()
  const stage = canvas.value.parentElement!.getBoundingClientRect()
  const bounds = actualSizes.value.bounds?.[inlineField.value]
  if (!bounds) return
  const width = Math.min(stage.width - 16, Math.max(130, (bounds.width || draft.value.width * .82) * rect.width / draft.value.width))
  const left = Math.max(8, Math.min(rect.left - stage.left + bounds.x * rect.width / draft.value.width, stage.width - width - 8))
  inlineStyle.value = { left: `${left}px`, top: `${rect.top - stage.top + bounds.y * rect.height / draft.value.height}px`, width: `${width}px` }
}
async function editInline(field: 'title' | 'subtitle') {
  if (busy.value || embeddedText.value) return
  inlineField.value = field; inlineOriginal = draft.value[field]; drag = null
  positionInline()
  await nextTick()
  canvas.value?.parentElement?.querySelector<globalThis.HTMLInputElement>('#cover-inline-text')?.focus()
}
function endInline(cancel = false) {
  if (cancel && inlineField.value) draft.value[inlineField.value] = inlineOriginal
  inlineField.value = null
}
function inlineKey(event: globalThis.KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229) return
  if (event.key === 'Enter' || event.key === 'Escape') { event.preventDefault(); endInline(event.key === 'Escape') }
}
function textAtPointer(event: globalThis.MouseEvent) {
  if (!canvas.value || !actualSizes.value.bounds) return
  const rect = canvas.value.getBoundingClientRect()
  const x = (event.clientX - rect.left) * draft.value.width / rect.width
  const y = (event.clientY - rect.top) * draft.value.height / rect.height
  return (['title', 'subtitle'] as const).find(key => {
    const bounds = actualSizes.value.bounds![key]
    return x >= bounds.x && x <= bounds.x + bounds.width && y >= bounds.y && y <= bounds.y + bounds.height
  })
}
function editAtPointer(event: globalThis.MouseEvent) {
  const field = textAtPointer(event)
  if (field) void editInline(field)
}
function fadePreview() {
  previewAnimation?.cancel()
  if (!globalThis.matchMedia('(prefers-reduced-motion: reduce)').matches) previewAnimation = canvas.value?.animate?.([{ opacity: .45 }, { opacity: 1 }], { duration: 160 })
}
const jumpBar = ref<globalThis.HTMLElement>()
watch(jumpBar, (bar, _, onCleanup) => {
  if (!bar) return
  const observer = new globalThis.ResizeObserver(() => {
    bar.parentElement?.style.setProperty('--cover-jump-height', `${bar.offsetHeight}px`)
  })
  observer.observe(bar)
  onCleanup(() => observer.disconnect())
}, { flush: 'post' })
watch(canvas, element => {
  resizeObserver?.disconnect()
  if (element) { resizeObserver = new globalThis.ResizeObserver(positionInline); resizeObserver.observe(element) }
}, { flush: 'post' })
onBeforeUnmount(() => { resizeObserver?.disconnect(); previewAnimation?.cancel() })
const { busy: operationBusy, error, message, operation, run } = useOperation()
const generation = computed(() => generationJobs.get(generationKey(props.id, 'cover', chapterId.value)))
const generating = computed(() => isGenerating(generation.value))
const busy = computed(() => operationBusy.value || generating.value)
const generatedImage = computed(() => {
  const result = generation.value?.result
  return result && 'assetType' in result ? result : null
})
const activeTab = useQueryState('tab', 'background', ['text', 'style', 'background'])
watch(() => [draft.value, draft.value.textMode], () => {
  generationMode.value = embeddedText.value ? 'complete' : 'background'
  if (embeddedText.value && activeTab.value === 'style') activeTab.value = 'background'
})
const useAi = ref(activeTab.value === 'background')
const coverView = ref('edit')
const tabs = [{ value: 'text', label: '文字内容' }, { value: 'style', label: '排版样式' }, { value: 'background', label: '背景图片' }]
const imageModels = ref<ModelProvider[]>([])
const providerId = ref('')
const selectedImageModel = computed(() => imageModels.value.find(model => model.id === providerId.value))
const previewWidth = computed(() => [480, 300, 520][editor.value.activeSize]!)
const backgroundOffset = computed(() => {
  if (!background.value) return { x: 0, y: 0 }
  const rect = backgroundRect(draft.value, background.value)
  const scale = previewWidth.value / draft.value.width
  return { x: Math.round((rect.x - (draft.value.width - rect.width) / 2) * scale), y: Math.round((rect.y - (draft.value.height - rect.height) / 2) * scale) }
})
const promptPreview = ref('')
const description = computed({ get: () => draft.value.backgroundPrompt, set: value => { draft.value.backgroundPrompt = value } })
const writing = ref<PublishingContent | null>(null)
const writingError = ref('')
const suggestedPrompt = computed(() => writing.value?.[currentSize.value.promptField] ?? '')
const taskId = computed(() => generating.value ? generation.value?.id ?? '' : '')
const cancelling = computed(() => generation.value?.cancelling ?? false)
let disposed = false
let fontsReady = false
const canDiscard = () => !dirty.value || requestConfirmation('封面尚未保存，确定放弃修改？', 'cover-history')
// A saved version contains one size; retain the workspace to recover all sizes and the active selection.
const autosave = useEditorDraft(() => chapterOwner(props.id, chapterId.value), 'cover', editor, () => selected.value?.id ?? null, dirty, ready, () => !operationBusy.value, true)
const canLeave = async () => {
  if (operationBusy.value) return false
  try { if (ready.value) await autosave.flush(); return true } catch { return false }
}
onBeforeRouteLeave(canLeave)
onBeforeRouteUpdate((to, from) => (to.params.id === from.params.id && to.query.chapter === from.query.chapter) || canLeave())
function beforeUnload(event: globalThis.BeforeUnloadEvent) { if (dirty.value || busy.value) event.preventDefault() }
globalThis.addEventListener('beforeunload', beforeUnload)
onBeforeUnmount(() => {
  disposed = true
  if (dragFrame) globalThis.cancelAnimationFrame(dragFrame)
  for (const item of Object.values(backgrounds.value)) releaseObjectUrl(item.image?.src)
  globalThis.removeEventListener('beforeunload', beforeUnload)
})

function accept(version: CoverVersion | null) {
  selected.value = version
  const config = version?.config ?? newCover(bookTitle.value)
  const index = coverSizeIndex(config)
  const size = coverSizes[index]!
  if (size.width !== config.width || size.height !== config.height) message.value = `历史封面为 ${config.width} × ${config.height}，当前按${size.label}继续编辑，原版本和文件保留。`
  editor.value.activeSize = index
  editor.value.covers[index] = normalizeCover(config)
}
async function loadWriting() {
  writingError.value = ''
  try {
    const textVersions = await listVersions(props.id, 'publishing', chapterId.value)
    const textVersion = route.query.writingVersion ? textVersions.find(v => v.id === route.query.writingVersion) : textVersions[0]
    if (route.query.writingVersion && !textVersion) throw new Error('文案版本不属于当前章节。')
    writingBlueGold.value = (route.query.coverLayout ?? textVersion?.coverTemplateId) === 'blueGold'
    writing.value = textVersion ? { ...emptyPublishing(), ...textVersion.content } : null
  } catch {
    writingError.value = '封面文案读取失败，可重新读取；仍可使用本地模板。'
  }
}
const load = () => run(async () => {
  const [project, saved, assets, recovery, styles, , chapter] = await Promise.all([getProject(props.id), api.listCovers(props.id, chapterId.value), listAssets(props.id, chapterId.value), readDraft<CoverWorkspace | CoverConfig>(chapterOwner(props.id, chapterId.value), 'cover'), api.listPresets(), loadWriting(), chapterId.value ? getChapter(props.id, chapterId.value) : null])
  if (route.query.coverVersion && !saved.some(version => version.id === route.query.coverVersion)) throw new Error('封面版本不属于当前书籍或章节，请从对应成果入口打开。')
  projectTitle.value = project.title
  bookTitle.value = chapter ? `${project.title} · ${chapter.title}` : project.title; workspace.value = project.workspacePath
  versions.value = saved; images.value = assets.filter(a => a.assetType === 'image')
  presets.value = styles
  editor.value = coverWorkspace(saved, newCover(bookTitle.value))
  accept(saved[0] ?? null)
  original.value = JSON.stringify(editor.value.covers)
  if (recovery) {
    selected.value = saved.find(v => v.id === recovery.basedOn) ?? null
    editor.value = recoverCoverWorkspace(recovery.content)
    if (dirty.value) message.value = '已恢复各尺寸封面编辑配置，未新增历史版本。'
  }
  else if (!saved.length) {
    if (writing.value?.coverTitle) applyWritingTitles()
    if (writingBlueGold.value) {
      applyCoverTemplate(draft.value, 'blueGold', projectTitle.value)
      editor.value.covers = coverSizes.map((size, index) => ({ ...normalizeCover(draft.value, index), backgroundPrompt: writing.value?.[size.promptField] || blueGoldLayout(size.width).scene }))
    } else if (writing.value?.coverTitle) {
      if (writing.value.coverDesign) applyWritingDesign()
      editor.value.covers = coverSizes.map((_, index) => normalizeCover(draft.value, index))
    }
  }
  ready.value = true
  await nextTick(); paint(true)
})
function applyWritingTitles() {
  if (!writing.value) return
  draft.value.title = writing.value.coverTitle
  draft.value.subtitle = writing.value.coverSubtitle
  message.value = '已带入封面主副标题，确认预览后保存或导出。'
}
function applyWritingDesign() {
  if (!writing.value?.coverDesign) return
  if (isBlueGold.value) applyCoverTemplate(draft.value, 'spotlight', projectTitle.value)
  Object.assign(draft.value, writing.value.coverDesign)
  presetId.value = null
  message.value = '已应用 AI 推荐字号、主副标题配色、点缀色和蒙层。可继续调整，确认预览后保存或导出。'
}
async function copyText(text: string, label: string) {
  error.value = ''; message.value = ''
  try { await globalThis.navigator.clipboard.writeText(text); message.value = `已复制${label}。`; error.value = '' }
  catch { error.value = '复制失败，请选中文本后手动复制。' }
}
function usePrompt() {
  description.value = suggestedPrompt.value
  activeTab.value = 'background'
  useAi.value = true
  void loadImageModels()
}
async function loadBackground(id: string | null) {
  if (!id) return
  if (backgroundTasks.has(id)) return backgroundTasks.get(id)
  const task = (async () => {
    try {
      const image = await decodeBackground(await api.readBackground(props.id, id))
      if (!disposed) backgrounds.value = { ...backgrounds.value, [id]: { image, error: '' } }
    } catch (cause) {
      if (!disposed) backgrounds.value = { ...backgrounds.value, [id]: { image: null, error: cause instanceof Error ? cause.message : String(cause) } }
    } finally {
      backgroundTasks.delete(id)
      paint(true)
    }
  })()
  backgroundTasks.set(id, task)
  await task
}
function paintPreview(index: number, fromMain = false) {
  const target = previewCanvases[index]
  const config = editor.value.covers[index]
  if (!target || !config) return
  if (fromMain && canvas.value && !previewError.value && !backgroundLoading.value && !showGuides.value) {
    const ctx = target.getContext('2d')
    if (ctx && typeof ctx.drawImage === 'function') {
      const w = Math.round(config.width / 3)
      const h = Math.round(config.height / 3)
      if (target.width !== w || target.height !== h) { target.width = w; target.height = h }
      else ctx.clearRect?.(0, 0, w, h)
      try {
        ctx.drawImage(canvas.value, 0, 0, w, h)
        return
      } catch { /* fall back to direct render below */ }
    }
  }
  try { renderCover(target, config, backgrounds.value[config.backgroundAssetId ?? '']?.image ?? null) }
  catch { target.width = config.width; target.height = config.height }
}
function paint(allPreviews = false) {
  if (!canvas.value || !fontsReady || disposed) return
  previewError.value = ''
  try {
    if (backgroundLoading.value) {
      if (canvas.value.width !== draft.value.width || canvas.value.height !== draft.value.height) {
        canvas.value.width = draft.value.width; canvas.value.height = draft.value.height
      }
      actualSizes.value.bounds = null
    } else {
      actualSizes.value = renderCover(canvas.value, draft.value, background.value)
      if (isBlueGold.value && showGuides.value) {
        const ctx = canvas.value.getContext('2d')!
        const { width, height } = draft.value
        const { left, top, bottom, focusX, focusY } = layout.value
        ctx.lineWidth = 3
        ctx.setLineDash([14, 10])
        ctx.strokeStyle = '#87e9dc'
        ctx.strokeRect(width * .08, height * .08, width * .84, height * .84)
        ctx.strokeStyle = '#ffce74'
        ctx.strokeRect(width * left / 100, height * top / 100, width * (1 - left / 50), height * (bottom - top) / 100)
        ctx.setLineDash([])
        ctx.strokeStyle = '#ffac84'
        ctx.beginPath()
        ctx.arc(width * focusX / 100, height * focusY / 100, Math.min(width, height) * .062, 0, Math.PI * 2)
        ctx.stroke()
      }
      positionInline()
    }
  }
  catch (cause) { actualSizes.value.bounds = null; previewError.value = cause instanceof Error ? cause.message : String(cause) }
  if (allPreviews) {
    editor.value.covers.forEach((_, index) => paintPreview(index, index === editor.value.activeSize))
  } else {
    paintPreview(editor.value.activeSize, true)
  }
}
function setPreviewCanvas(el: globalThis.Element | ComponentPublicInstance | null, index: number) {
  previewCanvases[index] = el instanceof globalThis.HTMLCanvasElement ? el : null
}
let drag: { x: number; y: number; positionX: number; positionY: number; overflowX: number; overflowY: number } | null = null
let dragFrame = 0
let dragClient: { x: number; y: number } | null = null
function startDrag(event: globalThis.PointerEvent) {
  if (busy.value || embeddedText.value || inlineField.value || textAtPointer(event) || !background.value || !canvas.value || event.button !== 0) return
  const rect = backgroundRect(draft.value, background.value)
  const bounds = canvas.value.getBoundingClientRect()
  drag = { x: event.clientX, y: event.clientY, positionX: draft.value.backgroundX, positionY: draft.value.backgroundY, overflowX: (rect.width - draft.value.width) * bounds.width / draft.value.width, overflowY: (rect.height - draft.value.height) * bounds.height / draft.value.height }
  canvas.value.setPointerCapture(event.pointerId)
  event.preventDefault()
}
function applyDrag() {
  dragFrame = 0
  if (!drag || !dragClient) return
  const { x, y } = dragClient
  dragClient = null
  const clamp = (value: number) => Math.min(1, Math.max(0, value))
  if (drag.overflowX > 0) draft.value.backgroundX = clamp(drag.positionX - (x - drag.x) / drag.overflowX)
  if (drag.overflowY > 0) draft.value.backgroundY = clamp(drag.positionY - (y - drag.y) / drag.overflowY)
}
function moveDrag(event: globalThis.PointerEvent) {
  if (!drag) return
  dragClient = { x: event.clientX, y: event.clientY }
  if (!dragFrame) dragFrame = globalThis.requestAnimationFrame(applyDrag)
}
function applyPreset(id: string | null) {
  const preset = presets.value.find(p => p.id === id)
  if (!preset) return
  applyCoverTemplate(draft.value, preset.style.templateId, projectTitle.value)
  Object.assign(draft.value, preset.style, { subtitleColor: preset.style.subtitleColor ?? preset.style.textColor }); presetId.value = id
  fadePreview()
  message.value = `已应用「${preset.name}」，可继续为本书调整。`
}
const savePreset = () => run(async () => {
  await api.savePreset(presetName.value.trim(), { ...draft.value })
  presets.value = await api.listPresets(); presetName.value = ''; message.value = '已保存到我的封面样式。'
})
const deletePreset = () => run(async () => {
  if (!presetId.value) return
  await api.deletePreset(presetId.value)
  presets.value = presets.value.filter(p => p.id !== presetId.value); presetId.value = null; deletingPreset.value = false; message.value = '已删除个人样式，当前封面保持原样。'
})
watch(() => editor.value.covers.map(config => config.backgroundAssetId), ids => {
  for (const id of new Set(ids)) if (id && !backgrounds.value[id]) void loadBackground(id)
})
watch([editor, showGuides], () => paint(false), { deep: true, flush: 'post' })

function applyTemplate(key: CoverConfig['templateId']) {
  endInline()
  applyCoverTemplate(draft.value, key, projectTitle.value)
  if (isBlueGold.value && (!description.value || description.value === defaultDescription.value)) description.value = suggestedPrompt.value || layout.value.scene
  presetId.value = null
  fadePreview()
}
function isTemplateApplied(key: CoverConfig['templateId']) {
  if (key === 'blueGold') return isBlueGold.value
  return draft.value.templateId === key && Object.entries(coverTemplates[key].style).every(([field, value]) => draft.value[field as keyof CoverConfig] === value)
}
function changeSize(index: number) {
  if (busy.value) return
  endInline()
  editor.value.activeSize = index
  presetId.value = null
  drag = null
}
async function shareCover(backgroundOnly: boolean) {
  if (embeddedText.value) return
  const source = draft.value
  const targets = editor.value.covers.filter(config => config !== source && config.textMode !== 'embedded')
  if (!targets.length) { message.value = '其他尺寸已采用整图，请为这些尺寸单独生成。'; return }
  const labels = targets.map(config => coverSizes[coverSizeIndex(config)]!.label.split(' · ')[0]).join('、')
  const action = backgroundOnly ? '共用当前背景和裁切，保留各自的文字、排版和画面描述'
    : isBlueGold.value ? '应用典藏蓝金版式、配色和文字，按比例调整字号，保留各自的背景、裁切和画面描述'
      : '应用当前封面的文字、排版、背景、裁切和画面描述，替换原有编辑'
  if (!await requestConfirmation('向 ' + labels + ' ' + action + '？已采用的整图和历史版本将保留。')) return
  for (const config of targets) {
    const index = coverSizeIndex(config)
    if (backgroundOnly) {
      const { backgroundAssetId, backgroundColor, overlayOpacity, backgroundX, backgroundY, backgroundZoom } = source
      Object.assign(config, { backgroundAssetId, backgroundColor, overlayOpacity, backgroundX, backgroundY, backgroundZoom })
    } else if (isBlueGold.value) {
      const { backgroundAssetId, backgroundX, backgroundY, backgroundZoom, backgroundPrompt } = config
      Object.assign(config, normalizeCover(source, index), { backgroundAssetId, backgroundX, backgroundY, backgroundZoom, backgroundPrompt })
    } else {
      editor.value.covers[index] = normalizeCover(source, index)
    }
  }
  message.value = '已应用到 ' + labels + '，可按尺寸检查预览。'
  await nextTick(); paint(true)
}
async function switchVersion(id: string | null) {
  if (await canDiscard()) accept(versions.value.find(v => v.id === id) ?? null)
}
const chooseImage = () => run(async () => {
  const path = await api.chooseBackground()
  if (!path) return
  const id = await linkAsset(props.id, path, null, chapterId.value)
  images.value = (await listAssets(props.id, chapterId.value)).filter(a => a.assetType === 'image')
  selectBackground(id)
})
function selectBackground(id: string | null) {
  endInline()
  Object.assign(draft.value, { backgroundAssetId: id, textMode: 'overlay', backgroundX: 0.5, backgroundY: 0.5, backgroundZoom: 1 })
}
function setEmbeddedText(checked: boolean) {
  endInline()
  if (!checked && isBlueGold.value) { selectBackground(null); message.value = '已切回纯色排字，可选择无字背景。'; return }
  draft.value.textMode = checked ? 'embedded' : 'overlay'
  if (checked) { generationMode.value = 'complete'; activeTab.value = 'background' }
}
const loadImageModels = () => run(async () => {
  imageModels.value = (await listProviders()).filter(p => p.isEnabled && p.modelKind === 'image')
  providerId.value = imageModels.value.find(p => p.id === providerId.value)?.id ?? imageModels.value.find(p => p.isDefault)?.id ?? imageModels.value[0]?.id ?? ''
})
const defaultDescription = computed(() => '为《' + bookTitle.value + '》设计简洁、有阅读氛围的封面背景，主体居中，四周留白。')
function toggleAi() {
  useAi.value = !useAi.value
  if (useAi.value) {
    if (!description.value) description.value = suggestedPrompt.value || (isBlueGold.value ? layout.value.scene : defaultDescription.value)
    void loadImageModels()
  }
}
const imageText = computed(() => {
  if (generationMode.value !== 'complete') return undefined
  const { title, subtitle, brand, bookLabel, footer } = draft.value
  return { title, subtitle, brand, ...(isBlueGold.value ? { bookLabel, footer } : {}) }
})
watch([draft, generationMode], () => { promptPreview.value = '' }, { deep: true })
const showPrompt = () => run(async () => {
  const { width, height } = draft.value
  promptPreview.value = await api.previewCoverPrompt({ projectId: props.id, chapterId: chapterId.value, providerId: providerId.value, width, height, description: description.value.trim(), layout: coverLayout(draft.value), coverText: imageText.value })
})
const generateBackground = () => run(async () => {
  const snapshot = { ...draft.value }
  const { title, width, height } = snapshot
  const coverText = imageText.value
  if (coverText && isBlueGold.value) {
    renderCover(globalThis.document.createElement('canvas'), { ...snapshot, textMode: 'overlay', backgroundAssetId: null }, null)
  }
  if (coverText && !title.trim()) throw new Error('请填写要生成在图片上的主标题。')
  await autosave.flush()
  await startBackgroundGeneration(props.id, bookTitle.value, providerId.value, description.value, width, height, chapterId.value, coverText, snapshot)
})
watch([ready, () => generation.value?.status], () => {
  const job = generation.value
  if (!ready.value || !job || isGenerating(job)) return
  if (job.error) { error.value = job.error; dismissGeneration(job) }
  if (generatedImage.value) {
    images.value = [generatedImage.value, ...images.value.filter(image => image.id !== generatedImage.value!.id)]
    void loadBackground(generatedImage.value.id)
  }
})
const applyGeneratedImage = () => run(async () => {
  const job = generation.value, asset = generatedImage.value
  if (!job?.size || !asset) return
  await loadBackground(asset.id)
  if (!backgrounds.value[asset.id]?.image) throw new Error('生成背景读取失败，请重试，当前封面保持不变。')
  const target = editor.value.covers.find(config => config.width === job.size!.width && config.height === job.size!.height)!
  const snapshot = job.coverSnapshot
  if (snapshot && (snapshot.templateId !== target.templateId || snapshot.backgroundAssetId !== target.backgroundAssetId ||
    (job.coverText && JSON.stringify(snapshot) !== JSON.stringify(target)))) {
    const action = job.coverText ? '采用整图会恢复请求时的版式和文字。' : '无字图片将采用当前文字和版式。'
    if (!await requestConfirmation('请求后编辑内容已变化。' + action + '继续采用？')) return
  }
  const index = coverSizeIndex(target)
  editor.value.covers[index] = {
    ...(job.coverText && snapshot ? snapshot : target), ...job.coverText,
    textMode: job.coverText ? 'embedded' : 'overlay', backgroundAssetId: asset.id,
    backgroundX: 0.5, backgroundY: 0.5, backgroundZoom: 1,
  }
  endInline()
  if (embeddedText.value) activeTab.value = 'background'
  await autosave.flush()
  dismissGeneration(job)
  message.value = job.coverText ? '已采用 AI 整图封面，文字已融入图片，可直接导出。' : '已采用生成背景到原请求尺寸，其他尺寸保持不变。'
})
async function cancelImage() {
  if (!generation.value) return
  try { await cancelGenerationJob(generation.value) }
  catch { error.value = '取消失败，请稍后重试。' }
}
const save = (exportPng = false, currentOnly = false) => run(async () => {
  if (exportPng && !currentOnly && !exportIndexes.value.length) return
  operation.value = '正在暂存编辑…'
  await autosave.flush()
  const source = { ...draft.value }
  const configs = (currentOnly ? [source] : editor.value.covers.filter((_, index) => !exportPng || exportIndexes.value.includes(index))).map(config => ({ ...config }))
  // Render all ratios before writing any file so layout failures keep the whole draft.
  operation.value = exportPng ? '正在读取背景并渲染…' : '正在保存全部编辑配置…'
  const outputs = await Promise.all(configs.map(async config => {
    if (exportPng && config.backgroundAssetId) {
      await loadBackground(config.backgroundAssetId)
      const loaded = backgrounds.value[config.backgroundAssetId]
      if (!loaded?.image) throw new Error(`${coverSizes[coverSizeIndex(config)]!.label}：${loaded?.error || '背景尚未读取'}`)
    }
    return { config, png: exportPng ? await coverPng(config, backgrounds.value[config.backgroundAssetId ?? '']?.image ?? null) : null }
  }))
  const saved: CoverVersion[] = []
  for (const { config, png } of outputs) {
    operation.value = exportPng ? `正在导出 ${saved.length + 1}/${outputs.length} 张封面…` : '正在保存编辑配置…'
    const version = await api.saveCover(props.id, config, png, chapterId.value)
    versions.value = [version, ...versions.value]; saved.push(version)
    if (exportPng) message.value = `已导出 ${saved.length}/${outputs.length} 张封面：${saved.map(v => v.exportedPath).join('；')}`
  }
  selected.value = saved.find(v => v.config.width === source.width && v.config.height === source.height) ?? saved[0]!
  const baseline = JSON.parse(original.value) as CoverConfig[]
  for (const config of configs) baseline[coverSizeIndex(config)] = config
  original.value = JSON.stringify(baseline)
  await autosave.flush()
  message.value = exportPng ? `已导出 ${saved.length} 张封面，可在本书目录查看。` : `全部尺寸编辑配置已保存，共 ${saved.length} 个版本。`
})
async function showPreview() {
  coverView.value = 'preview'; await nextTick()
  const preview = globalThis.document.getElementById('cover-preview')
  preview?.scrollIntoView({ block: 'start' }); preview?.focus({ preventScroll: true })
}
async function showEditor() {
  coverView.value = 'edit'; await nextTick()
  globalThis.document.querySelector('.cover-controls')?.scrollIntoView({ block: 'start' })
  globalThis.document.querySelector<globalThis.HTMLButtonElement>('[aria-label="封面编辑"] [data-state="active"]')?.focus({ preventScroll: true })
}
function saveShortcut(event: globalThis.KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
    event.preventDefault()
    if (globalThis.document.querySelector('[role="dialog"], [role="alertdialog"]')) return
    if (ready.value && !busy.value && !deletingPreset.value) void save(false)
  }
}
globalThis.addEventListener('keydown', saveShortcut)
onBeforeUnmount(() => globalThis.removeEventListener('keydown', saveShortcut))
onMounted(async () => {
  await globalThis.document.fonts.ready
  fontsReady = true
  if (desktop && !disposed) {
    await load()
    if (ready.value && useAi.value && !disposed) void loadImageModels()
  }
})
</script>

<template>
  <div class="covers-page text-foreground [&_.project-navigation]:m-0 [&_.project-navigation]:mb-6 [&_label]:m-0 [&_label]:mb-1.5 [&_label]:font-sans [&_label]:text-xs [&_label]:font-medium [&_label]:leading-[18px]">
    <div class="page-return-row m-0 mb-6">
      <RouterLink
        class="back-link"
        :to="{ path: `/projects/${id}/writing`, query: chapterQuery(chapterId) }"
      >
        <AppIcon name="back" />返回内容创作 · {{ bookTitle || '书籍内容' }}
      </RouterLink>
      <Button
        variant="outline"
        class="border-[var(--input-border)]/80 px-4 py-2 text-[var(--cover-accent)]"
        as-child
      >
        <RouterLink :to="{ path: `/projects/${id}/video`, query: chapterQuery(chapterId) }">
          视频制作<AppIcon name="arrow" />
        </RouterLink>
      </Button>
    </div>
    <header class="page-heading m-0 mb-6">
      <div class="w-full">
        <div class="cover-page-title flex flex-wrap items-center gap-3 max-[600px]:gap-2">
          <h1>封面工坊</h1><Badge
            variant="outline"
            class="rounded-full border-[var(--cover-accent)]/30 bg-[var(--cover-accent)]/15 px-2.5 py-0.5 font-mono text-xs font-normal leading-4 tracking-[-0.75px] text-[var(--cover-accent)]"
          >
            {{ !ready || previewError || backgroundError || backgroundLoading ? '排版待核对' : '当前尺寸排版就绪' }}
          </Badge>
        </div><p class="muted">
          让故事的第一眼，在全网信息流中拥有强烈的视觉抓力。
        </p>
      </div>
    </header>
    <ProjectNavigation
      :id="id"
      :editing="dirty"
      :busy="!ready || generating || !!operation"
    />
    <p
      v-if="!desktop"
      class="notice"
    >
      请在桌面应用中制作封面。
    </p>
    <OperationFeedback
      :error="error"
      :message="message"
      @dismiss="message = ''"
    />
    <OperationFeedback :error="autosave.error.value" />
    <section
      v-if="linkedCover"
      class="mb-4 rounded-lg border bg-card p-4"
      aria-label="本次流程成品封面"
    >
      <p class="text-sm text-muted-foreground">
        本次流程已导出的封面 · 下方编辑草稿保留
      </p>
      <CoverThumbnail
        :cover="linkedCover"
        expandable
      />
    </section>
    <OperationFeedback
      v-else-if="ready && route.query.coverVersion"
      error="指定封面版本不存在，请核对原流程。"
    />
    <Card
      v-if="generatedImage && generation"
      as="section"
      class="gap-0 p-6"
      aria-label="生成的封面背景"
    >
      <h2>{{ generation.coverText ? 'AI 整图封面已生成' : '背景已生成' }} · {{ generation.size?.width }} × {{ generation.size?.height }}</h2>
      <p class="muted">
        当前封面保持原样，采用后只修改本次请求的尺寸。生成图片已保存在本书素材中。
        <template v-if="generation.coverText">
          请核对图片中的标题、副标题和品牌文字，确认无错字后采用。
          <span class="block whitespace-pre-line">{{ [generation.coverText.brand, generation.coverText.bookLabel, generation.coverText.title, generation.coverText.subtitle, generation.coverText.footer].filter(Boolean).join(' / ') }}</span>
        </template>
      </p>
      <p
        v-if="generation.coverSnapshot?.templateId === 'blueGold'"
        class="muted"
      >
        典藏蓝金 · 请检查书名、标题和栏目区域的留白
      </p>
      <img
        v-if="backgrounds[generatedImage.id]?.image"
        :src="backgrounds[generatedImage.id]!.image!.src"
        :alt="generation.coverText ? 'AI 整图封面候选' : '生成的封面背景候选'"
        class="my-3 max-h-48 max-w-full rounded-lg object-contain"
      >
      <div class="actions">
        <Button
          :disabled="busy"
          @click="applyGeneratedImage"
        >
          采用到该尺寸
        </Button>
        <Button
          variant="outline"
          :disabled="busy"
          @click="dismissGeneration(generation)"
        >
          保留当前封面
        </Button>
      </div>
    </Card>
    <p
      v-if="generating"
      class="notice"
      role="status"
    >
      {{ generation?.coverText ? '整图封面' : '背景' }}正在生成，可切换页面继续创作，请保持应用运行。完成后可在此核对并采用。
    </p>
    <OperationFeedback
      :message="writingError"
      variant="warning"
    />
    <PageLoading
      :open="!ready && desktop && busy"
      label="正在读取封面工坊…"
    />
    <Button
      v-if="!ready && desktop && !busy"
      type="button"
      @click="load"
    >
      <AppIcon name="refresh" />重新读取
    </Button>
    <ConfirmAction
      v-if="deletingPreset && selectedPreset"
      :title="`删除个人样式「${selectedPreset.name}」？`"
      :busy="busy"
      @confirm="deletePreset"
      @cancel="deletingPreset = false"
    >
      <p>删除后无法恢复此个人样式，当前封面和已保存的封面历史保持原样。</p>
    </ConfirmAction>
    <template v-if="ready">
      <Card
        as="section"
        class="m-0 mb-6 flex-row items-center justify-between gap-4 p-5 max-[1279px]:flex-wrap max-[600px]:p-4"
        aria-label="封面尺寸设置"
      >
        <div class="min-w-0 max-[1279px]:basis-full [&_svg]:text-[var(--cover-accent)]">
          <label
            for="cover-size"
          >当前编辑尺寸</label><Select
            :model-value="editor.activeSize"
            :disabled="busy"
            @update:model-value="changeSize"
          >
            <SelectTrigger
              id="cover-size"
              class="w-full min-w-0 font-bold text-[var(--cover-accent)] sm:w-64"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem
                v-for="(size, index) in coverSizes"
                :key="index"
                :value="index"
              >
                {{ size.label }}
              </SelectItem>
            </SelectContent>
          </Select>

          <p class="muted m-0 mt-1.5 font-sans text-xs leading-[18px]">
            {{ embeddedText ? '当前为整图封面，文字已融入图片。其他比例请分别生成，确保文字完整。' : '文字、排版、背景和画面描述只修改当前尺寸。需要共用时主动应用，之后仍可分别调整。' }}
          </p>
        </div>
        <div class="actions wrap m-0 shrink-0 gap-3 max-[600px]:shrink max-[600px]:flex-wrap">
          <Button
            type="button"
            variant="outline"
            class="px-4 py-2.5 max-[600px]:whitespace-normal"
            :disabled="busy || embeddedText"
            @click="shareCover(true)"
          >
            仅共用当前背景
          </Button>
          <Button
            type="button"
            variant="outline"
            class="border-[var(--cover-accent)]/50 px-4 py-2.5 text-[var(--cover-accent)] max-[600px]:whitespace-normal"
            :disabled="busy || embeddedText"
            @click="shareCover(false)"
          >
            {{ isBlueGold ? '应用版式与文字到三尺寸' : '将当前封面应用到全部尺寸' }}
          </Button>
        </div>
      </Card>
      <div
        ref="jumpBar"
        class="cover-jump actions"
      >
        <Button
          variant="outline"
          :aria-pressed="coverView === 'preview'"
          @click="showPreview"
        >
          查看实时预览
        </Button>
        <Button
          variant="ghost"
          :aria-pressed="coverView === 'edit'"
          @click="showEditor"
        >
          返回编辑
        </Button>
      </div>
      <p
        v-if="writingError"
        class="notice"
      >
        {{ writingError }}<Button
          :disabled="busy"
          variant="outline"
          type="button"
          @click="loadWriting"
        >
          重新读取
        </Button>
      </p>
      <div
        class="cover-workbench grid grid-cols-12 items-start gap-6 max-[1023px]:grid-cols-1"
        :data-view="coverView"
      >
        <Card class="cover-controls col-span-5 m-0 gap-0 p-5 max-[1023px]:col-auto max-[600px]:p-4 [&_.muted]:font-sans [&_.muted]:text-xs [&_.muted]:leading-[18px]">
          <div class="mb-5 flex items-center justify-between border-b border-border pb-3">
            <h2 class="m-0 flex items-center gap-2 font-sans text-xs font-bold leading-4 tracking-[0.6px] text-heading [&_svg]:text-[var(--cover-accent)]">
              <AppIcon name="sliders" /> 编辑封面
            </h2><Badge
              class="rounded px-2 py-0.5 font-sans text-[11px] font-medium leading-4"
              :class="dirty ? 'border-warning/35 bg-[var(--warning-surface)] text-warning' : 'border-[var(--active-border)] bg-accent text-primary'"
              :data-dirty="dirty"
              variant="secondary"
            >
              {{ dirty ? '未保存' : '已保存' }}
            </Badge>
          </div>
          <Tabs
            v-model="activeTab"
            class="gap-0"
            :unmount-on-hide="false"
          >
            <TabsList
              class="m-0 mb-5 flex w-full"
              aria-label="封面编辑"
            >
              <TabsTrigger
                v-for="tab in tabs"
                :key="tab.value"
                :value="tab.value"
                :disabled="embeddedText && tab.value === 'style'"
              >
                {{ tab.label }}
              </TabsTrigger>
            </TabsList>
            <form
              id="cover-edit-form"
              @submit.prevent="save(false)"
            >
              <fieldset :disabled="busy">
                <TabsContent
                  tabindex="-1"
                  value="text"
                  class="data-[state=active]:block [&_#cover-title]:font-semibold [&_#cover-title]:text-heading [&_textarea]:min-h-0"
                >
                  <p
                    v-if="embeddedText"
                    class="notice"
                  >
                    当前文字已融入图片。下方修改用于下一次 AI 整图生成，已有图片不会随文字输入改变。
                  </p>
                  <CoverTextFields
                    v-model:title="draft.title"
                    v-model:subtitle="draft.subtitle"
                    v-model:brand="draft.brand"
                    v-model:book-label="draft.bookLabel"
                    v-model:footer="draft.footer"
                    :blue-gold="isBlueGold"
                    id-prefix="cover"
                  />
                  <Collapsible
                    class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_60%,transparent)] p-3 text-xs text-muted-foreground"
                    :unmount-on-hide="false"
                  >
                    <CollapsibleTrigger class="disclosure-trigger">
                      <AppIcon name="sparkle" /> 使用本书生成的封面文案
                    </CollapsibleTrigger>
                    <CollapsibleContent>
                      <section aria-label="本书封面素材">
                        <template v-if="writing?.coverTitle">
                          <p>{{ writing.coverTitle }}</p><p class="muted">
                            {{ writing.coverSubtitle }}
                          </p><Button
                            type="button"
                            :disabled="busy"
                            variant="outline"
                            @click="applyWritingTitles"
                          >
                            使用这组主副标题
                          </Button>
                        </template>
                        <p
                          v-else
                          class="muted"
                        >
                          还没有封面文案，可前往 <RouterLink :to="{ path: `/projects/${id}/writing`, query: chapterQuery(chapterId) }">
                            书籍内容
                          </RouterLink> 一键生成，也可以直接填写。
                        </p>
                      </section>
                    </CollapsibleContent>
                  </Collapsible>
                </TabsContent>
                <TabsContent
                  tabindex="-1"
                  value="style"
                  class="data-[state=active]:block"
                >
                  <section
                    v-if="writing?.coverDesign"
                    class="rounded-lg border border-border bg-[var(--terminal)] p-4"
                    aria-label="AI 推荐排版"
                  >
                    <h3 class="m-0 mb-3 flex items-center gap-1.5 font-sans text-xs font-semibold leading-4 text-primary">
                      <AppIcon name="sparkle" />AI 为本书推荐排版方案
                    </h3>
                    <CoverDesignPreview
                      :design="writing.coverDesign"
                      compact
                    >
                      <template #hint>
                        <span class="sr-only">推荐底色蒙层 {{ Math.round(writing.coverDesign.overlayOpacity * 100) }}%</span>
                      </template>
                    </CoverDesignPreview>
                    <Button
                      type="button"
                      variant="outline"
                      class="mt-3 w-full"
                      :disabled="busy"
                      @click="applyWritingDesign"
                    >
                      {{ isBlueGold ? '退出典藏蓝金，应用 AI 推荐排版' : '应用 AI 推荐排版' }}
                    </Button>
                  </section>
                  <p
                    v-else
                    class="muted"
                  >
                    一键生成内容时会同时推荐字号与配色；也可直接选择下方样式。
                  </p>
                  <h3 class="mt-4 mb-2 font-sans text-xs font-semibold leading-4 text-[var(--text-secondary)]">
                    精选推荐样式
                  </h3>
                  <div
                    class="grid grid-cols-2 gap-2.5"
                    aria-label="默认封面样式"
                  >
                    <Button
                      v-for="(template, key) in coverTemplates"
                      v-show="key !== 'ocean'"
                      :key="key"
                      type="button"
                      variant="ghost"
                      class="block h-auto min-w-0 whitespace-normal rounded-lg border border-transparent p-3 text-left font-sans transition-[border-color] duration-150 hover:border-primary aria-pressed:border-primary"
                      :style="{ backgroundColor: template.style.backgroundColor, color: template.style.textColor }"
                      :aria-label="template.label"
                      :aria-pressed="isTemplateApplied(key)"
                      :disabled="busy"
                      @click="applyTemplate(key)"
                    >
                      <BlueGoldPreview
                        v-if="key === 'blueGold'"
                        :width="1920"
                      />
                      <template v-else>
                        <span
                          class="mb-1.5 block h-0.5 w-5"
                          :style="{ backgroundColor: template.style.accentColor }"
                        />
                        <strong class="block text-xs leading-4">故事有引力</strong><span
                          class="block text-xs leading-[14px]"
                          :style="{ color: template.style.subtitleColor }"
                        >一本书，一种新视角</span>
                      </template>
                      <b class="mt-2 block text-[11px] leading-[18px]">{{ template.label }} · {{ template.description.split(' · ')[0] }}</b>
                    </Button>
                  </div>
                  <div class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--input-surface)_80%,transparent)] p-4 font-sans text-xs leading-4 [&_input[type=color]]:h-[34px] [&_input[type=color]]:cursor-pointer [&_input[type=color]]:p-0.5 [&_input[type=number]]:text-center">
                    <div class="grid grid-cols-2 gap-3 [&>*]:min-w-0 [&_label]:m-0 [&_label]:mb-1">
                      <div>
                        <label for="cover-font">字体</label><Select
                          v-model="draft.fontFamily"
                          :disabled="busy"
                        >
                          <SelectTrigger
                            id="cover-font"
                            class="w-full min-w-0"
                          >
                            <SelectValue placeholder="请选择" />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectItem value="serif">
                              宋体 / 系统衬线
                            </SelectItem><SelectItem value="sans">
                              黑体 / 系统无衬线
                            </SelectItem>
                          </SelectContent>
                        </Select>
                      </div>
                      <div v-if="!isBlueGold">
                        <label for="cover-align">对齐方式</label><Select
                          v-model="draft.align"
                          :disabled="busy"
                        >
                          <SelectTrigger
                            id="cover-align"
                            class="w-full min-w-0"
                          >
                            <SelectValue placeholder="请选择" />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectItem value="left">
                              左对齐
                            </SelectItem><SelectItem value="center">
                              居中
                            </SelectItem>
                          </SelectContent>
                        </Select>
                      </div>
                      <div>
                        <label for="cover-title-size">标题字号</label><Input
                          id="cover-title-size"
                          v-model.number="draft.titleSize"
                          type="number"
                          :min="isBlueGold ? Math.round(layout.titleSize * .67) : 40"
                          max="160"
                          required
                        />
                      </div>
                      <div>
                        <label for="cover-subtitle-size">副标题字号</label><Input
                          id="cover-subtitle-size"
                          v-model.number="draft.subtitleSize"
                          type="number"
                          :min="isBlueGold ? 30 : 24"
                          max="80"
                          required
                        />
                      </div>
                    </div>
                    <div class="mt-3 grid grid-cols-2 gap-x-3 gap-y-4 border-t border-border pt-1 [&>*]:min-w-0 [&_label]:m-0 [&_label]:mb-1">
                      <div>
                        <label for="cover-text-color">主标题色</label><Input
                          id="cover-text-color"
                          v-model="draft.textColor"
                          type="color"
                          class="cursor-pointer p-1"
                        />
                      </div>
                      <div>
                        <label for="cover-subtitle-color">副标题色</label><Input
                          id="cover-subtitle-color"
                          v-model="draft.subtitleColor"
                          type="color"
                          class="cursor-pointer p-1"
                        />
                      </div>
                    </div>
                  </div>
                  <Collapsible
                    class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_60%,transparent)] p-3 text-xs text-muted-foreground"
                    :unmount-on-hide="false"
                  >
                    <CollapsibleTrigger class="disclosure-trigger">
                      更多排版设置与个人样式
                    </CollapsibleTrigger>
                    <CollapsibleContent>
                      <label
                        v-if="!isBlueGold"
                        for="cover-position"
                      >文字位置</label><Select
                        v-if="!isBlueGold"
                        v-model="draft.position"
                        :disabled="busy"
                      >
                        <SelectTrigger
                          id="cover-position"
                          class="w-full min-w-0"
                        >
                          <SelectValue placeholder="请选择" />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem value="top">
                            靠上
                          </SelectItem><SelectItem value="center">
                            居中
                          </SelectItem><SelectItem value="bottom">
                            靠下
                          </SelectItem>
                        </SelectContent>
                      </Select>
                      <div class="mt-3 grid grid-cols-2 gap-x-3 gap-y-4 [&>*]:min-w-0 [&_label]:mt-4">
                        <div>
                          <label for="cover-bg-color">底色</label><Input
                            id="cover-bg-color"
                            v-model="draft.backgroundColor"
                            type="color"
                            class="cursor-pointer p-1"
                          />
                        </div>
                        <div>
                          <label for="cover-accent-color">点缀色</label><Input
                            id="cover-accent-color"
                            v-model="draft.accentColor"
                            type="color"
                            class="cursor-pointer p-1"
                          />
                        </div>
                      </div>
                      <label for="cover-preset">我的封面样式</label>
                      <Select
                        :model-value="presetId"
                        :disabled="busy"
                        @update:model-value="applyPreset"
                      >
                        <SelectTrigger
                          id="cover-preset"
                          class="w-full min-w-0"
                        >
                          <SelectValue placeholder="选择个人样式" />
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem
                            v-for="preset in presets"
                            :key="preset.id"
                            :value="preset.id"
                          >
                            {{ preset.name }}
                          </SelectItem>
                        </SelectContent>
                      </Select>
                      <div class="mt-3 flex flex-wrap items-center gap-3">
                        <Input
                          v-model="presetName"
                          aria-label="新样式名称"
                          placeholder="给当前样式起个名字"
                          maxlength="60"
                          class="min-w-0 flex-1 basis-40"
                        />
                        <Button
                          type="button"
                          variant="outline"
                          :disabled="busy || !presetName.trim()"
                          @click="savePreset"
                        >
                          保存为我的样式
                        </Button>
                        <Button
                          v-if="presetId"
                          type="button"
                          variant="outline"
                          :disabled="busy"
                          @click="deletingPreset = true"
                        >
                          删除样式
                        </Button>
                      </div>
                      <p class="muted">
                        复用品牌文字、字体、字号、颜色和布局；每本书的标题、背景与裁切单独保留。
                      </p>
                      <Button
                        type="button"
                        variant="outline"
                        :disabled="busy"
                        @click="applyTemplate('ocean')"
                      >
                        蓝调纪实
                      </Button>
                    </CollapsibleContent>
                  </Collapsible>
                </TabsContent>
              </fieldset>
            </form>
            <TabsContent
              tabindex="-1"
              value="background"
              class="space-y-4 data-[state=active]:block"
            >
              <div>
                <label for="cover-background">背景来源</label>
                <Select
                  :model-value="draft.backgroundAssetId"
                  :disabled="busy"
                  @update:model-value="selectBackground"
                >
                  <SelectTrigger
                    id="cover-background"
                    class="w-full"
                    :title="images.find(image => image.id === draft.backgroundAssetId)?.originalName"
                  >
                    <SelectValue placeholder="纯色背景" />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem :value="null">
                      纯色背景
                    </SelectItem>
                    <SelectItem
                      v-if="draft.backgroundAssetId && !images.some(image => image.id === draft.backgroundAssetId)"
                      :value="draft.backgroundAssetId"
                    >
                      背景关联已失效，请重新选择
                    </SelectItem>
                    <SelectItem
                      v-for="asset in images"
                      :key="asset.id"
                      :value="asset.id"
                    >
                      {{ asset.originalName }}{{ asset.existsStatus !== 'available' ? '（文件不可用）' : '' }}
                    </SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <Button
                type="button"
                variant="outline"
                class="flex w-full py-2.5 text-[var(--text-secondary)] [&_svg]:text-[var(--cover-accent)]"
                :disabled="busy"
                title="支持 PNG、JPEG、WebP"
                @click="chooseImage"
              >
                <AppIcon name="download" />选择本地图片替换
              </Button>
              <label
                v-if="draft.backgroundAssetId"
                class="flex items-center gap-2 text-sm"
              >
                <Checkbox
                  aria-label="图片已包含文字，直接作为完整封面"
                  :model-value="embeddedText"
                  :disabled="busy"
                  @update:model-value="setEmbeddedText($event === true)"
                />
                图片已包含文字，直接作为完整封面
              </label>
              <div
                v-if="draft.backgroundAssetId && !embeddedText"
                class="cover-mask rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_70%,transparent)] p-3.5"
              >
                <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                  <label
                    for="cover-overlay"
                    class="m-0 font-inherit"
                  >底色蒙层遮罩</label><strong class="font-bold text-primary">{{ Math.round(draft.overlayOpacity * 100) }}%</strong>
                </div>
                <Slider
                  id="cover-overlay"
                  aria-label="底色蒙层"
                  :model-value="[draft.overlayOpacity]"
                  :min="0"
                  :max="0.85"
                  :step="0.05"
                  :disabled="busy"
                  @update:model-value="draft.overlayOpacity = $event![0]!"
                />
              </div>
              <div class="flex gap-2">
                <Button
                  type="button"
                  variant="outline"
                  class="min-w-0 flex-1 py-2 text-[var(--text-secondary)]"
                  :disabled="busy || backgroundLoading || !draft.backgroundAssetId"
                  @click="loadBackground(draft.backgroundAssetId)"
                >
                  重新读取背景
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  class="min-w-0 flex-1 gap-1.5 border-[var(--active-border)] bg-[var(--input-surface)] py-2 font-semibold text-primary aria-[expanded=false]:bg-primary aria-[expanded=false]:text-primary-foreground"
                  :disabled="busy"
                  :aria-expanded="useAi"
                  @click="toggleAi"
                >
                  <AppIcon name="sparkle" />{{ useAi ? '收起 AI 生图' : '使用 AI 生成封面' }}
                </Button>
              </div>
              <section
                v-if="useAi"
                class="relative rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_80%,transparent)] p-4 [&_label]:m-0 [&_label]:mb-1.5 [&_label]:font-sans [&_label]:text-xs [&_label]:font-medium [&_label]:leading-[18px]"
                aria-label="可选 AI 背景"
              >
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <h3 class="m-0 flex items-center gap-2 font-sans text-xs font-semibold leading-4 text-primary">
                    <i
                      class="status-dot size-1.5 bg-primary"
                      aria-hidden="true"
                    />AI 封面生成
                  </h3>
                  <Button
                    type="button"
                    variant="outline"
                    class="h-auto gap-1.5 rounded-md border-border bg-card px-2.5 py-1 font-medium text-[var(--text-secondary)] [&_svg]:size-3 [&_svg]:text-primary"
                    aria-label="收起 AI 生图面板"
                    :disabled="busy"
                    @click="useAi = false"
                  >
                    <AppIcon name="sparkle" />收起 AI 生图
                  </Button>
                </div>
                <p
                  v-if="!imageModels.length"
                  class="notice"
                >
                  尚无已启用的图片模型。可继续使用本地模板，或前往 <RouterLink to="/settings/models">
                    模型设置
                  </RouterLink> 添加。
                </p>
                <form
                  class="mt-3.5"
                  @submit.prevent="generateBackground"
                >
                  <fieldset
                    class="space-y-3.5"
                    :disabled="busy || !imageModels.length"
                  >
                    <div class="mb-4 space-y-2">
                      <label class="flex items-center gap-2">
                        <Checkbox
                          :model-value="isBlueGold"
                          aria-label="典藏蓝金构图"
                          @update:model-value="applyTemplate($event === true ? 'blueGold' : 'spotlight')"
                        />
                        典藏蓝金构图
                      </label>
                      <p
                        v-if="isBlueGold"
                        class="muted"
                      >
                        {{ layout.scene }}横向 {{ layout.left }}%–{{ 100 - layout.left }}%、纵向 {{ layout.top }}%–{{ layout.bottom }}% 为文字区，顶底各留 18%。
                        {{ generationMode === 'complete' ? '仅绘制下方非空文字，位置以版式为准。' : '仅生成无字背景，留白和配色优先于旧描述。' }}
                      </p>
                      <p
                        v-if="isBlueGold && /主体居中|人物居中|正中央|亮黄底/.test(description)"
                        class="notice"
                      >
                        画面描述与蓝金留白或配色有冲突，请核对实际提示词。
                      </p>
                      <span class="text-sm font-medium">生成方式</span>
                      <div
                        class="grid grid-cols-2 gap-2"
                        role="group"
                        aria-label="AI 封面生成方式"
                      >
                        <Button
                          type="button"
                          class="aria-pressed:border-[var(--cover-accent)] aria-pressed:bg-[var(--cover-accent)]/12 aria-pressed:text-[var(--cover-accent)]"
                          :variant="generationMode === 'background' ? 'secondary' : 'outline'"
                          :aria-pressed="generationMode === 'background'"
                          @click="generationMode = 'background'"
                        >
                          仅生成背景
                        </Button>
                        <Button
                          type="button"
                          class="aria-pressed:border-[var(--cover-accent)] aria-pressed:bg-[var(--cover-accent)]/12 aria-pressed:text-[var(--cover-accent)]"
                          :variant="generationMode === 'complete' ? 'secondary' : 'outline'"
                          :aria-pressed="generationMode === 'complete'"
                          @click="generationMode = 'complete'"
                        >
                          AI 整图封面
                        </Button>
                      </div>
                      <p class="muted text-sm">
                        {{ generationMode === 'complete' ? '背景、标题、副标题和品牌文字一起设计，无需再设置字体和排版。' : '生成无文字背景，标题和品牌文字由本地叠加，可随时调整。' }}
                      </p>
                    </div>
                    <div
                      v-if="generationMode === 'complete'"
                      class="mb-4 rounded-lg border p-3"
                    >
                      <p class="muted text-sm">
                        已带入当前封面文案，可直接生成；副标题和品牌可留空。
                      </p>
                      <CoverTextFields
                        v-model:title="draft.title"
                        v-model:subtitle="draft.subtitle"
                        v-model:brand="draft.brand"
                        v-model:book-label="draft.bookLabel"
                        v-model:footer="draft.footer"
                        :blue-gold="isBlueGold"
                        id-prefix="cover-ai"
                      />
                      <p
                        v-if="embeddedText"
                        class="muted text-sm"
                      >
                        修改文字后需要重新生成，当前图片保持原样。
                      </p>
                    </div>
                    <div class="[&_[data-slot=select-value]]:font-medium">
                      <label for="cover-model">图片模型</label>
                      <Select
                        v-model="providerId"
                        required
                        :disabled="busy || !imageModels.length"
                      >
                        <SelectTrigger
                          id="cover-model"
                          class="w-full"
                        >
                          <SelectValue placeholder="请选择图片模型">
                            <i
                              v-if="selectedImageModel"
                              class="status-dot size-1.5 bg-primary"
                            /><span>{{ selectedImageModel ? `${selectedImageModel.name} (${selectedImageModel.modelName})` : '请选择图片模型' }}</span>
                          </SelectValue>
                        </SelectTrigger>
                        <SelectContent>
                          <SelectItem
                            v-for="model in imageModels"
                            :key="model.id"
                            :value="model.id"
                          >
                            {{ model.name }} ({{ model.modelName }})
                          </SelectItem>
                        </SelectContent>
                      </Select>
                    </div>
                    <div class="pb-1.5 [&_textarea]:block [&_textarea]:border-[var(--input-border)]/80 [&_textarea]:p-3 [&_textarea]:font-sans [&_textarea]:text-[13px] [&_textarea]:leading-[1.7]">
                      <div class="mb-1.5 flex h-[16.5px] items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                        <label
                          for="cover-description"
                          class="m-0 text-[var(--text-secondary)]"
                        >画面描述</label><Button
                          type="button"
                          variant="ghost"
                          class="h-auto border-0 bg-transparent p-0 font-mono text-xs leading-[15px] text-inherit"
                          :disabled="!description.trim()"
                          @click="copyText(description, '画面描述')"
                        >
                          复制描述
                        </Button>
                      </div>
                      <Textarea
                        id="cover-description"
                        v-model="description"
                        class="min-h-44"
                        rows="7"
                        maxlength="2000"
                        required
                        :placeholder="suggestedPrompt || (generationMode === 'complete' ? '描述画面主题、风格与希望的文字视觉效果' : '描述画面主体、场景、氛围和文字留白区域')"
                      />
                    </div>
                    <div
                      v-if="isBlueGold"
                      class="my-3"
                    >
                      <Button
                        type="button"
                        variant="outline"
                        @click="showPrompt"
                      >
                        查看实际生图提示词
                      </Button>
                      <Button
                        v-if="promptPreview"
                        type="button"
                        variant="ghost"
                        @click="copyText(promptPreview, '实际生图提示词')"
                      >
                        复制提示词
                      </Button>
                      <pre
                        v-if="promptPreview"
                        class="mt-2 max-h-64 overflow-y-auto whitespace-pre-wrap break-all text-xs"
                      >{{ promptPreview }}</pre>
                    </div>
                    <p class="m-0 font-sans text-xs leading-[1.7] text-muted-foreground [&_strong]:text-[var(--cover-accent)]">
                      按 <strong>{{ currentSize.label }}</strong> {{ generationMode === 'complete' ? '生成完整封面，文字直接融入图片。采用前请核对中文是否准确；修改图片内的文字需要重新生成。' : '请求无文字背景，中文由本地排版。' }}
                      服务返回尺寸不符时保留原封面并提示错误。书名、作者、画面描述{{ generationMode === 'complete' ? '及上方封面文字' : '' }}会发送至所选服务，可能产生模型费用。
                    </p>
                    <div class="pt-1">
                      <Button
                        type="submit"
                        class="flex w-full gap-2 bg-[var(--action-gradient)] py-2.5 font-bold text-primary-foreground shadow-[var(--primary-glow)]"
                        :disabled="!description.trim() || !providerId || (generationMode === 'complete' && !draft.title.trim())"
                      >
                        <AppIcon name="bolt" />{{ generationMode === 'complete' ? '生成当前尺寸整图封面' : '生成当前尺寸背景' }}
                      </Button>
                    </div>
                  </fieldset>
                </form>
                <Button
                  type="button"
                  variant="outline"
                  class="mt-2 flex w-full gap-1.5 py-2 text-[var(--text-secondary)] [&_svg]:size-3.5 [&_svg]:text-[var(--cover-accent)]"
                  :disabled="busy"
                  @click="loadImageModels"
                >
                  <AppIcon name="refresh" />刷新图片模型
                </Button>
                <div
                  v-if="taskId"
                  class="notice"
                  role="status"
                >
                  正在生成{{ generation?.coverText ? '整图封面' : '背景' }}，最多等待 180 秒…<Button
                    type="button"
                    :disabled="cancelling"
                    variant="outline"
                    @click="cancelImage"
                  >
                    {{ cancelling ? '正在取消…' : '取消生成' }}
                  </Button>
                </div>
              </section>
              <section
                class="rounded-lg border border-border bg-[var(--terminal)] p-3.5 font-sans text-xs leading-4"
                aria-label="本书的画面提示词"
              >
                <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                  <strong class="font-bold text-heading">{{ currentSize.label.split(' · ')[0] }} · 专属画面提示词</strong><Button
                    type="button"
                    variant="ghost"
                    class="h-auto border-0 bg-transparent p-0 font-inherit text-muted-foreground"
                    aria-label="复制封面提示词"
                    :disabled="!suggestedPrompt.trim()"
                    @click="copyText(suggestedPrompt, '封面提示词')"
                  >
                    复制
                  </Button>
                </div>
                <p
                  v-if="!suggestedPrompt"
                  class="muted"
                >
                  该尺寸暂无提示词，可在 <RouterLink :to="{ path: `/projects/${id}/writing`, query: { ...chapterQuery(chapterId), tab: 'cover', ...(isBlueGold ? { coverLayout: 'blueGold' } : {}) } }">
                    内容创作的按项调整
                  </RouterLink> 中单独生成，或自行填写画面描述。
                </p>
                <Textarea
                  id="cover-suggested-prompt"
                  aria-label="书籍专属画面提示词"
                  class="mt-2 block min-h-36 rounded-md border-border p-2.5 font-sans text-xs leading-[1.6] text-[var(--text-secondary)]"
                  :model-value="suggestedPrompt"
                  rows="6"
                  readonly
                />
                <Button
                  type="button"
                  variant="secondary"
                  class="mt-3 rounded-md px-3 py-1.5 font-sans text-xs font-medium leading-4 text-primary"
                  :disabled="busy || !suggestedPrompt.trim()"
                  @click="usePrompt"
                >
                  用于 AI 生图
                </Button>
              </section>
            </TabsContent>
          </Tabs>
        </Card>
        <Card
          id="cover-preview"
          as="section"
          tabindex="-1"
          class="cover-preview relative col-span-7 m-0 scroll-mt-[var(--workspace-sticky-top)] gap-0 overflow-visible p-6 max-[1023px]:col-auto max-[600px]:p-4"
          aria-label="封面预览"
        >
          <div class="section-heading m-0 mb-5">
            <h2 class="flex items-center gap-2 font-sans text-[13px] font-semibold leading-[18px]">
              <i
                class="status-dot size-1.5 bg-primary"
                aria-hidden="true"
              /> 封面展示台
            </h2>
            <label
              v-if="isBlueGold"
              class="flex items-center gap-2"
            >
              <Checkbox v-model="showGuides" />显示安全区
            </label>
            <span class="font-mono text-xs leading-4 text-muted-foreground">{{ draft.width }} × {{ draft.height }}</span>
          </div>
          <p
            v-if="backgroundLoading"
            class="muted"
            role="status"
          >
            正在读取背景图…
          </p><OperationFeedback :error="backgroundError || previewError" />
          <details
            v-if="isBlueGold && background && !embeddedText"
            class="mb-3"
          >
            <summary class="cursor-pointer text-sm">
              查看无字原图
            </summary>
            <img
              :src="background.src"
              class="mx-auto mt-2 max-h-64 max-w-full"
              alt="当前无字原图"
            >
          </details>
          <p
            v-if="showGuides && isBlueGold"
            class="muted mb-2"
          >
            青框为边距，金框为文字区，橙圈为建议焦点。仅预览显示。
          </p>
          <div class="canvas-stage">
            <canvas
              ref="canvas"
              :style="{ width: `${previewWidth}px`, aspectRatio: `${draft.width} / ${draft.height}` }"
              aria-label="当前封面画布"
              role="img"
              :class="{ 'cursor-grab touch-none': !!background && !embeddedText && !busy && !inlineField }"
              @dblclick="editAtPointer"
              @pointerdown="startDrag"
              @pointermove="moveDrag"
              @pointerup="drag = null"
              @pointercancel="drag = null"
              @lostpointercapture="drag = null"
            />
            <Input
              v-if="inlineField"
              id="cover-inline-text"
              class="cover-inline-editor"
              :style="inlineStyle"
              :model-value="draft[inlineField]"
              :aria-label="inlineField === 'title' ? '画布主标题' : '画布副标题'"
              :maxlength="inlineField === 'title' ? 200 : 300"
              @update:model-value="draft[inlineField!] = String($event)"
              @keydown="inlineKey"
              @blur="endInline()"
            />
            <span
              v-if="!inlineField && !busy"
              class="canvas-hint"
              aria-hidden="true"
            >{{ embeddedText ? '整图封面 · 文字已融入图片' : `双击文字可直接在画布修改${background ? ' · 拖拽调整背景' : ''}` }}</span>
          </div>
          <p
            v-if="embeddedText"
            class="notice"
          >
            当前按完整图片预览和导出，不叠加本地文字或蒙层。调整文案后，请在 AI 生图中重新生成。
          </p>
          <div
            v-else
            class="cover-inline-actions mt-5 flex items-center justify-between gap-3 pt-1 font-mono text-xs leading-4 text-muted-foreground max-[1279px]:flex-wrap max-[600px]:text-[11px] [&>span]:text-[11px]"
          >
            <div class="flex items-center gap-3">
              <Button
                variant="ghost"
                class="h-auto border-0 bg-transparent p-0 font-inherit text-inherit hover:text-[var(--cover-accent)]"
                :disabled="busy"
                @click="editInline('title')"
              >
                在画布编辑主标题
              </Button><span>·</span><Button
                variant="ghost"
                class="h-auto border-0 bg-transparent p-0 font-inherit text-inherit hover:text-[var(--cover-accent)]"
                :disabled="busy"
                @click="editInline('subtitle')"
              >
                在画布编辑副标题
              </Button>
            </div>
            <span>可双击文字 · Enter 完成 · Esc 撤销</span>
          </div>
          <div
            v-if="!embeddedText"
            class="background-adjustments mt-5 rounded-lg border border-border bg-[color-mix(in_srgb,var(--input-surface)_60%,transparent)] p-4 font-sans text-xs leading-4"
          >
            <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-[var(--text-secondary)]">
              <strong class="font-semibold">拖动画布调整背景，也可用下方滑块精确微调</strong><Button
                type="button"
                variant="ghost"
                class="h-auto border-0 bg-transparent p-0 font-sans text-xs font-medium leading-4 text-primary"
                :disabled="busy || !background"
                @click="Object.assign(draft, { backgroundX: 0.5, backgroundY: 0.5, backgroundZoom: 1 })"
              >
                重置背景位置
              </Button>
            </div>
            <div class="mt-3">
              <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                <label
                  for="background-zoom"
                  class="m-0 font-inherit"
                >背景缩放</label><span>{{ draft.backgroundZoom.toFixed(2) }} 倍</span>
              </div>
              <Slider
                id="background-zoom"
                aria-label="背景缩放"
                :model-value="[draft.backgroundZoom]"
                :min="1"
                :max="3"
                :step="0.05"
                :disabled="busy || !background"
                @update:model-value="draft.backgroundZoom = $event?.[0] ?? 1"
              />
            </div>
            <div class="mt-3">
              <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                <label
                  for="background-x"
                  class="m-0 font-inherit"
                >背景水平位置</label><span>{{ backgroundOffset.x }} px</span>
              </div>
              <Slider
                id="background-x"
                aria-label="背景水平位置"
                :model-value="[draft.backgroundX]"
                :min="0"
                :max="1"
                :step="0.01"
                :disabled="busy || !background"
                @update:model-value="draft.backgroundX = $event?.[0] ?? 0.5"
              />
            </div>
            <div class="mt-3">
              <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
                <label
                  for="background-y"
                  class="m-0 font-inherit"
                >背景垂直位置</label><span>{{ backgroundOffset.y }} px</span>
              </div>
              <Slider
                id="background-y"
                aria-label="背景垂直位置"
                :model-value="[draft.backgroundY]"
                :min="0"
                :max="1"
                :step="0.01"
                :disabled="busy || !background"
                @update:model-value="draft.backgroundY = $event?.[0] ?? 0.5"
              />
            </div>
          </div>
          <div class="mt-5 border-t border-border pt-2">
            <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-[var(--text-secondary)]">
              <strong class="font-bold max-[600px]:text-[11px]">{{ coverSizes.length }} 个独立封面 · 点击缩略图切换编辑</strong><span class="inline-flex items-center gap-1 whitespace-nowrap font-bold text-primary"><i class="status-dot size-1.5" />高清 PNG 格式</span>
            </div>
            <div
              class="mt-3 grid grid-cols-3 gap-3"
              aria-label="三种比例并排预览"
            >
              <Button
                v-for="(size, index) in coverSizes"
                :key="size.label"
                type="button"
                variant="ghost"
                class="size-preview flex h-auto w-full min-w-0 flex-col items-stretch justify-start gap-0 whitespace-normal rounded-lg border border-border bg-[var(--input-surface)] p-2 text-center text-muted-foreground transition-[transform,border-color,background-color] duration-150 aria-pressed:border-primary aria-pressed:bg-accent aria-pressed:text-primary"
                :aria-label="`编辑${size.label}`"
                :aria-pressed="editor.activeSize === index"
                :disabled="busy"
                @click="changeSize(index)"
              >
                <span class="relative flex h-[clamp(88px,12vw,148px)] items-center justify-center rounded-md bg-[var(--terminal)] p-2.5 [&_canvas]:block [&_canvas]:h-auto [&_canvas]:max-h-full [&_canvas]:w-auto [&_canvas]:max-w-full [&_canvas]:rounded-[2px] [&_canvas]:object-contain [&_canvas]:shadow-[0_8px_12px_-5px_#00000066]">
                  <canvas
                    :ref="el => setPreviewCanvas(el, index)"
                    :style="{ aspectRatio: `${size.width}/${size.height}` }"
                    :aria-label="size.label"
                    role="img"
                  />
                  <span
                    v-if="editor.activeSize === index"
                    class="absolute right-1 bottom-1 grid size-5 place-items-center rounded-full bg-primary text-primary-foreground [&_svg]:size-[13px]"
                  ><AppIcon name="check" /><span class="sr-only">当前编辑</span></span>
                </span>
                <strong class="mt-2.5 block font-mono text-xs font-bold leading-[18px]">{{ size.label.split(' · ')[0] }}</strong><span class="block font-mono text-[11px] font-normal leading-4 text-muted-foreground">{{ size.width }} × {{ size.height }}</span>
                <span
                  v-if="editor.covers[index]!.backgroundAssetId && !backgrounds[editor.covers[index]!.backgroundAssetId!]?.image"
                  class="text-destructive"
                >背景待读取或不可用</span>
              </Button>
            </div>
            <div
              class="mt-3 flex flex-wrap items-center justify-between gap-3 pt-2 font-sans text-xs leading-4"
              aria-label="批量导出尺寸"
            >
              <div class="flex flex-wrap gap-4">
                <label
                  v-for="(size, index) in coverSizes"
                  :key="size.label"
                  class="m-0 flex cursor-pointer items-center gap-1.5 font-inherit text-[var(--text-secondary)]"
                  :for="`cover-export-${index}`"
                ><Checkbox
                  :id="`cover-export-${index}`"
                  :model-value="exportIndexes.includes(index)"
                  :disabled="busy"
                  @update:model-value="selectExport(index, $event === true)"
                />{{ size.label.split(' · ')[0] }}</label>
              </div>
              <span class="whitespace-nowrap text-[11px] text-muted-foreground">批量导出选中</span>
            </div>
          </div>
        </Card>
      </div>
      <Collapsible
        v-model:open="historyOpen"
        class="history-panel mt-6 rounded-lg border border-border bg-card p-4"
        :unmount-on-hide="false"
      >
        <CollapsibleTrigger class="disclosure-trigger flex w-full items-center gap-2 font-sans text-xs font-medium leading-4 after:ml-0 after:text-muted-foreground [&_svg]:text-primary">
          <AppIcon name="clock" /><span>封面历史 · {{ versions.length }} 个版本</span><span class="ml-auto text-xs text-primary">展开历史</span>
        </CollapsibleTrigger>
        <div
          v-if="selected"
          class="mt-3 flex items-center justify-between gap-3 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_70%,transparent)] p-3 font-sans text-xs leading-4"
        >
          <div class="min-w-0">
            <strong class="leading-[17px] text-[var(--editor-foreground)]">v{{ selected.versionNo }} · {{ selected.config.width }} × {{ selected.config.height }} · {{ selected.exportedPath ? '已导出' : '编辑配置' }} · {{ new Date(selected.createdAt).toLocaleString() }}</strong><p
              v-if="selected.exportedPath"
              class="file-path m-0 mt-0.5 truncate rounded-none bg-transparent p-0 text-[11px] text-muted-foreground"
              :title="displayPath(selected.exportedPath)"
            >
              {{ displayPath(selected.exportedPath) }}
            </p>
          </div>
          <Button
            type="button"
            variant="outline"
            class="h-auto shrink-0 rounded-md px-3 py-1.5 font-inherit text-primary"
            :disabled="busy"
            @click="switchVersion(selected.id)"
          >
            恢复此配置
          </Button>
        </div>
        <CollapsibleContent>
          <div
            v-if="historyOpen && recentExports.length"
            class="my-4"
            aria-label="最近导出的封面"
          >
            <p class="text-xs text-muted-foreground">
              最近导出 · 点击封面放大查看，恢复编辑请使用下方版本选择。
            </p>
            <div class="grid grid-cols-[repeat(auto-fit,minmax(180px,1fr))] gap-3 [&_figure]:m-0 [&_figure]:min-w-0">
              <CoverThumbnail
                v-for="version in recentExports"
                :key="version.id"
                :cover="version"
                expandable
              />
            </div>
          </div>
          <label for="cover-history">恢复编辑配置</label><Select
            :model-value="selected?.id ?? null"
            :disabled="busy"
            @update:model-value="switchVersion"
          >
            <SelectTrigger
              id="cover-history"
              class="w-full min-w-0"
            >
              <SelectValue placeholder="尚未保存" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem
                :value="null"
                disabled
              >
                尚未保存
              </SelectItem><SelectItem
                v-for="version in versions"
                :key="version.id"
                :value="version.id"
              >
                v{{ version.versionNo }} · {{ version.config.width }} × {{ version.config.height }} · {{ version.exportedPath ? '已导出' : '编辑配置' }} · {{ new Date(version.createdAt).toLocaleString() }}
              </SelectItem>
            </SelectContent>
          </Select>
          <Collapsible
            class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_60%,transparent)] p-3 text-xs text-muted-foreground"
            :unmount-on-hide="false"
          >
            <CollapsibleTrigger class="disclosure-trigger">
              排版与导出信息
            </CollapsibleTrigger>
            <CollapsibleContent>
              <p class="muted">
                <template v-if="embeddedText">
                  整图按当前尺寸完整导出，文字和版式以图片为准。
                </template>
                <template v-else>
                  文字自动换行，过长时缩小字号。当前标题 {{ actualSizes.titleSize }} px，副标题 {{ actualSizes.subtitleSize }} px。
                </template>
                每次保存或导出都会新建版本。
              </p><p class="file-path">
                导出目录：{{ displayPath(workspace) }} / covers
              </p><Button
                :disabled="busy"
                variant="outline"
                type="button"
                @click="run(() => openProjectDirectory(id))"
              >
                <AppIcon name="folder" />打开项目目录
              </Button>
            </CollapsibleContent>
          </Collapsible>
        </CollapsibleContent>
      </Collapsible>
      <div class="sticky-actions bottom-4 mt-6 border-border bg-card shadow-[var(--panel-shadow)]">
        <span
          class="save-status text-muted-foreground"
          :class="{ 'is-dirty': dirty }"
        ><i
          class="status-dot size-1.5 bg-primary"
          aria-hidden="true"
        />{{ operation || (dirty ? autosave.status.value || '有未保存修改' : '编辑配置已保存') }}</span>
        <div class="actions wrap gap-2.5">
          <Button
            type="submit"
            form="cover-edit-form"
            :disabled="busy"
            variant="outline"
          >
            <AppIcon name="save" />保存全部配置
          </Button><Button
            type="button"
            :disabled="busy || backgroundLoading || !!previewError || !!backgroundError"
            variant="outline"
            @click="save(true, true)"
          >
            导出当前封面
          </Button><Button
            type="button"
            :disabled="busy || !exportReady"
            @click="save(true)"
          >
            <AppIcon name="download" />导出 {{ exportIndexes.length }} 张封面
          </Button><Button
            variant="outline"
            as-child
          >
            <RouterLink :to="{ path: `/projects/${id}/video`, query: chapterQuery(chapterId) }">
              下一步：制作视频<AppIcon name="arrow" />
            </RouterLink>
          </Button>
        </div>
      </div>
    </template>
  </div>
</template>
<style scoped>
.canvas-stage { position: relative; display: flex; align-items: center; justify-content: center; padding: 28px 20px; background: radial-gradient(ellipse at 50% 0%, color-mix(in srgb, var(--cover-accent) 10%, transparent), transparent 70%), var(--terminal); border: 1px solid var(--border); border-radius: 8px; overflow: hidden; }
.canvas-stage > canvas { display: block; max-width: 100%; height: auto; border-radius: 4px; box-shadow: 0 22px 40px -16px #00000080, 0 0 0 1px #ffffff12; }
.canvas-hint { position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%); width: max-content; max-width: calc(100% - 24px); padding: 4px 12px; border: 1px solid color-mix(in srgb, var(--cover-accent) 30%, transparent); border-radius: 999px; background: #000000bf; color: #fcd34d; font: 400 12px/16px var(--font-mono); text-align: center; pointer-events: none; opacity: 0; transition: opacity 150ms; }
.canvas-stage:hover .canvas-hint, .canvas-stage:focus-within .canvas-hint { opacity: 1; }
.cover-inline-editor { position: absolute; z-index: 2; min-height: 38px; background: var(--card); color: var(--foreground); }
.cover-jump { display: none; }
@media (hover: hover) and (prefers-reduced-motion: no-preference) { .size-preview:hover:not(:disabled), .size-preview[aria-pressed='true'] { transform: translateY(-3px); } }
@media (max-width: 1023px) {
  .cover-jump { display: flex; margin: 0 0 16px; position: sticky; top: var(--workspace-sticky-top); z-index: 6; padding: 8px 12px; border: 1px solid var(--border); border-radius: 8px; background: var(--card); }
  .cover-workbench[data-view='edit'] .cover-preview, .cover-workbench[data-view='preview'] .cover-controls { display: none; }
  .cover-jump [aria-pressed='true'] { color: var(--cover-accent); background: color-mix(in srgb, var(--cover-accent) 15%, transparent); }
  .cover-controls, .cover-preview, .cover-workbench :deep(:focus) { scroll-margin-top: calc(var(--cover-jump-height, 0px) + 40px); }
}
@media (max-height: 740px), (max-width: 1023px) {
  .covers-page .sticky-actions { position: static; }
}
</style>
