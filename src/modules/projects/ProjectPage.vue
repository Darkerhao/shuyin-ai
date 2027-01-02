<script setup lang="ts">
import { listReturn } from '../../app/router/listReturn'
import { displayPath } from '@/lib/displayPath'
import OperationFeedback from '../../components/OperationFeedback.vue'
import { confirmBookDeletion, requestConfirmation } from '../../composables/useConfirmation'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { useSaveShortcut } from '../../composables/useSaveShortcut'
import { MAX_CHAPTER_CONTENT, splitChaptersFromText, type SplitChapter } from '../../lib/chapterSplit'
import { readDraft } from '../../services/drafts'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { RouterLink, onBeforeRouteLeave, onBeforeRouteUpdate, useRouter, useRoute } from 'vue-router'
import * as api from '../../services/projects'
import { appendNote, chooseNote, importNote, type ImportedNote } from '../../services/notes'
import { emptyProject, projectInput, type Asset, type Project, type ProjectInput } from '../../types/project'
import { useOperation } from '../../composables/useOperation'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import ProjectNavigation from '../../components/ProjectNavigation.vue'
import AutomationSetup from '../../components/AutomationSetup.vue'
import ProjectChapters from './ProjectChapters.vue'
import { chapterIdFromQuery, chapterQuery, type Chapter, type ChapterSummary } from '../../types/chapter'
import { Button, buttonVariants } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
const shelfLink = listReturn('/projects')
const props = defineProps<{ id?: string }>()
const router = useRouter()
const route = useRoute()
const desktop = api.isDesktop()
const project = ref<Project | null>(null)
const form = ref(emptyProject())
const original = ref(emptyProject())
const sourcePaths = ref<string[]>([])
const sourceDropZone = ref<globalThis.HTMLElement | null>(null)
const sourceDragOver = ref(false)
const sourceError = ref('')
let unlistenSourceDrop: (() => void) | undefined
let disposed = false
if (!props.id && typeof route.query.source === 'string' && /\.(txt|md|epub|pdf|docx)$/i.test(route.query.source)) {
  sourcePaths.value = [route.query.source]
  form.value.title = route.query.source.split(/[\\/]/).pop()!.replace(/\.[^.]+$/, '')
}
const documents = ref<Asset[]>([])
const chapters = ref<ChapterSummary[]>([])
interface BatchSplitItem extends SplitChapter { selected: boolean }
const batchOpen = ref(false)
const batchSourceName = ref('')
const batchRawText = ref('')
const batchItems = ref<BatchSplitItem[]>([])
const batchNotice = ref('')
const batchError = ref('')
const batchImporting = ref(false)
const selectedBatchItems = computed(() => batchItems.value.filter(item => item.selected && !item.tooLong && item.title.trim().length > 0))
const allBatchSelected = computed(() => {
  const selectable = batchItems.value.filter(item => !item.tooLong)
  return selectable.length > 0 && selectable.every(item => item.selected)
})
const dirty = computed(() => (Object.keys(form.value) as (keyof ProjectInput)[]).some(key => form.value[key] !== original.value[key]) || sourcePaths.value.length > 0)
const ready = ref(false)
const automationBusy = ref(false)
const chapterEditor = ref<InstanceType<typeof ProjectChapters>>()
const pendingChapter = ref('')
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const navigation = ref<InstanceType<typeof ProjectNavigation>>()
function chapterSaved(chapter: Chapter, options?: { continueToWriting?: boolean }) {
  navigation.value?.updateChapter(chapter)
  const existing = chapters.value.find(item => item.id === chapter.id)
  if (existing) existing.title = chapter.title
  else chapters.value = [...chapters.value, chapter]
  if (automationBusy.value) { pendingChapter.value = chapter.id; return }
  if (options?.continueToWriting) return
  void router.replace({ path: `/projects/${chapter.projectId}`, query: chapterQuery(chapter.id) })
}
function applyBatchSplit(text: string, sourceLabel = '') {
  batchRawText.value = text
  batchSourceName.value = sourceLabel
  batchError.value = ''
  const parsed = splitChaptersFromText(text)
  batchItems.value = parsed.map(item => ({ ...item, selected: !item.tooLong }))
  if (parsed.length === 0) {
    batchNotice.value = text.trim()
      ? '未识别到常见章节标题（如「第一章」「第一回」「Chapter 1」或 Markdown「# 标题」）。请检查标题格式后重试。'
      : ''
  } else {
    const overLimit = parsed.filter(item => item.tooLong).length
    batchNotice.value = overLimit > 0
      ? `已识别 ${parsed.length} 章，其中 ${overLimit} 章超过 ${MAX_CHAPTER_CONTENT} 字上限，已自动取消勾选。`
      : `已识别 ${parsed.length} 章，可取消不需要导入的章节或直接修改章节名称。`
  }
}
function toggleAllBatch(checked: boolean) {
  for (const item of batchItems.value) {
    if (!item.tooLong) item.selected = checked
  }
}
const chooseBatchFile = () => run(async () => {
  const path = await chooseNote()
  if (!path) return
  const note = await importNote(path)
  batchOpen.value = true
  applyBatchSplit(note.text, note.sourceName)
}, '正在读取待拆分文本…')
async function importBatchChapters() {
  if (!project.value || batchImporting.value || selectedBatchItems.value.length === 0) return
  batchImporting.value = true
  batchError.value = ''
  let savedCount = 0
  const failedTitles: string[] = []
  try {
    const targets = [...selectedBatchItems.value]
    for (const item of targets) {
      try {
        await api.saveChapter(project.value.id, null, { title: item.title.trim(), content: item.content })
        savedCount += 1
        item.selected = false
      } catch {
        failedTitles.push(item.title)
      }
    }
    const refreshed = await api.listChapters?.(project.value.id).catch(() => null)
    if (Array.isArray(refreshed)) chapters.value = refreshed
    await navigation.value?.refreshChapters()
    if (failedTitles.length > 0) {
      batchError.value = `已导入 ${savedCount} 章，以下章节保存失败：${failedTitles.join('、')}。`
    } else {
      message.value = `已批量导入 ${savedCount} 个章节，可在下方列表或顶部「本次创作范围」切换开始制作。`
      batchOpen.value = false
      batchRawText.value = ''
      batchSourceName.value = ''
      batchItems.value = []
      batchNotice.value = ''
    }
  } finally {
    batchImporting.value = false
  }
}
async function requestChapterDeletion(chapter: ChapterSummary) {
  if (!project.value || busy.value || automationBusy.value) return
  const accepted = await requestConfirmation({
    title: `确认删除章节「${chapter.title}」？`,
    message: '仅当该章节尚无创作文案、音频、封面、视频或发布任务时可删除；已有成果会受保护。',
    confirmLabel: '确认删除章节',
    destructive: true,
  }, `delete-chapter-${chapter.id}`)
  if (!accepted) return
  await run(async () => {
    await api.deleteChapter(project.value!.id, chapter.id)
    chapters.value = chapters.value.filter(item => item.id !== chapter.id)
    navigation.value?.removeChapter(chapter.id)
    message.value = `已删除章节「${chapter.title}」。`
  }, '正在删除章节…')
}
watch(automationBusy, value => {
  if (value || !pendingChapter.value || !project.value) return
  const id = pendingChapter.value; pendingChapter.value = ''
  void router.replace({ path: `/projects/${project.value.id}`, query: chapterQuery(id) })
})
const imported = ref<ImportedNote | null>(null)
let leaving = false
const { busy, error, message, operation, run } = useOperation()
const draftContent = computed(() => ({ form: form.value, sourcePaths: sourcePaths.value }))
const autosave = useEditorDraft(() => project.value?.id ?? props.id ?? 'new', 'project', draftContent, () => project.value?.updatedAt ?? null, dirty, ready, () => !busy.value)
function accept(saved: Project) { project.value = saved; form.value = projectInput(saved); original.value = { ...form.value }; ready.value = true }
const load = () => run(async () => {
  ready.value = false
  if (props.id) {
    const [saved, assets, chapterRows] = await Promise.all([
      api.getProject(props.id),
      api.listAssets(props.id),
      Promise.resolve(api.listChapters?.(props.id)).catch(() => []),
    ])
    documents.value = assets.filter(asset => asset.assetType === 'document')
    chapters.value = Array.isArray(chapterRows) ? chapterRows : []
    accept(saved)
    ready.value = false
  }
  const recovery = await readDraft<{ form: ProjectInput; sourcePaths: string[] }>(props.id ?? 'new', 'project')
  if (recovery) {
    const dropped = sourcePaths.value
    const { title, author, sourceNotes } = recovery.content.form
    form.value = { ...form.value, title, author, sourceNotes }
    sourcePaths.value = [...new Set([...recovery.content.sourcePaths, ...dropped])]
    message.value = '已恢复书籍资料暂存。保存并继续后，资料与所选文件才正式生效。'
  }
  ready.value = true
}, '正在读取书籍资料…')
const sourceName = (path: string) => path.split(/[\\/]/).pop() ?? path
function stageSource(paths: string[]) {
  sourceError.value = ''
  if (paths.length !== 1) { sourceError.value = '请每次添加一个书籍文件。'; return }
  const path = paths[0]!
  if (!/\.(txt|md|epub|pdf|docx)$/i.test(path)) {
    sourceError.value = '暂不支持此格式，请选择 EPUB、PDF、TXT、Markdown 或 DOCX 文件。'
    return
  }
  if (sourcePaths.value.includes(path) || documents.value.some(asset => asset.filePath === path)) {
    message.value = '这份文件已在本书资料中。'
    return
  }
  sourcePaths.value.push(path)
  if (!form.value.title.trim()) form.value.title = sourceName(path).replace(/\.[^.]+$/, '')
  message.value = '已选择本地文件，保存并继续后可在音频制作中直接使用。'
}
const chooseSource = () => run(async () => {
  const path = await api.chooseSourceDocument()
  if (path) stageSource([path])
}, '正在选择书籍文件…')
const chooseImport = () => run(async () => { const path = await chooseNote(); if (path) imported.value = await importNote(path) }, '正在读取导入资料…')
const applyImport = () => run(async () => {
  if (!imported.value) return
  form.value.sourceNotes = appendNote(form.value.sourceNotes, imported.value)
  imported.value = null; message.value = '资料已追加，保留来源说明。点击保存并继续写入书籍资料。'
}, '正在追加资料…')
const save = () => run(async () => {
  await autosave.flush()
  const saved = await api.saveProject(project.value?.id ?? props.id ?? null, { ...form.value }, [...sourcePaths.value])
  autosave.reset()
  sourcePaths.value = []
  accept(saved)
  message.value = '项目已保存。'
  leaving = true; await router.replace(`/projects/${saved.id}/writing`)
}, '正在保存书籍资料…')
async function saveAutomaticSource() {
  if (project.value && route.query.chapter) {
    if (!chapterEditor.value) throw new Error('请先输入章节内容。')
    const chapter = await chapterEditor.value.save()
    return { projectId: project.value.id, source: { kind: 'chapter' as const, chapterId: chapter.id } }
  }
  if (!form.value.title.trim() || !form.value.author.trim()) throw new Error('自动制作请填写书名和作者。')
  if (documents.value.length + sourcePaths.value.length !== 1) throw new Error('自动制作每次需要且仅使用一个原书文件。请保留一份PDF、EPUB、TXT或Markdown。')
  await autosave.flush()
  const saved = await api.saveProject(project.value?.id ?? props.id ?? null, { ...form.value }, [...sourcePaths.value])
  autosave.reset(); sourcePaths.value = []; accept(saved)
  documents.value = (await api.listAssets(saved.id)).filter(asset => asset.assetType === 'document')
  const source = documents.value[0]
  if (!source || source.existsStatus !== 'available') throw new Error('原书文件不可读取。')
  return { projectId: saved.id, source: { kind: 'asset' as const, assetId: source.id } }
}
async function requestRemoval() {
  if (project.value && await confirmBookDeletion(project.value.title, 'delete-book')) await remove()
}
const remove = () => run(async () => {
  if (!project.value) return
  await autosave.flush()
  ready.value = false
  try { await api.deleteProject(project.value.id) }
  catch (cause) { ready.value = true; throw cause }
  original.value = { ...form.value }
  leaving = true
  await router.push(shelfLink)
}, '正在删除项目…')
const canLeave = async () => {
  if (leaving) return true
  if (busy.value || automationBusy.value) return false
  try { await autosave.flush(); return true } catch { return false }
}
onBeforeRouteLeave(canLeave)
onBeforeRouteUpdate(canLeave)
useSaveShortcut(() => {
  if (!route.query.chapter && desktop && ready.value && !busy.value && !automationBusy.value && form.value.title.trim()) void save()
})
onMounted(async () => {
  if (desktop) await load()
  if (disposed) return
  if (route.query.focus === 'title') globalThis.document.getElementById('title')?.focus()
  if (!desktop) return
  try {
    const unlisten = await getCurrentWindow().onDragDropEvent(({ payload }) => {
      sourceDragOver.value = false
      if (disposed || !ready.value || busy.value || automationBusy.value || payload.type === 'leave') return
      const bounds = sourceDropZone.value?.getBoundingClientRect()
      if (!bounds) return
      const position = payload.position.toLogical(globalThis.devicePixelRatio)
      const inside = position.x >= bounds.left && position.x <= bounds.right && position.y >= bounds.top && position.y <= bounds.bottom
      if (!inside) return
      if (payload.type === 'drop') stageSource(payload.paths)
      else sourceDragOver.value = true
    })
    if (disposed) unlisten()
    else unlistenSourceDrop = unlisten
  } catch { sourceError.value = '拖拽暂不可用，请点击「选择本地文件」添加。' }
})
onBeforeUnmount(() => { disposed = true; unlistenSourceDrop?.() })
</script>
<template>
  <div class="page-return-row">
    <RouterLink
      class="back-link"
      :to="shelfLink"
    >
      <AppIcon name="back" />返回我的书籍
    </RouterLink>
    <span class="text-xs font-mono text-muted-foreground"><i class="status-dot mr-2" />当前目标：{{ project?.title || '一本新书' }}</span>
  </div>
  <header class="page-heading">
    <div>
      <h1>{{ project ? route.query.chapter ? '章节资料' : '书籍资料' : '添加一本书' }}</h1>
      <p class="muted">
        {{ project ? '补充你的阅读理解，让 AI 创作成片更有专属的思考味道。' : '从一个书名开始，把读过的好故事分享出去。' }}
      </p>
    </div>
  </header>
  <ProjectNavigation
    v-if="project"
    :id="project.id"
    ref="navigation"
    :editing="dirty"
    :busy="busy || automationBusy"
  />
  <Button
    v-if="project && !route.query.chapter"
    variant="outline"
    class="mb-3"
    :disabled="busy || automationBusy"
    @click="router.push({ path: `/projects/${project!.id}`, query: { chapter: 'new' } })"
  >
    输入一个章节的内容
  </Button>
  <ProjectChapters
    v-if="project && route.query.chapter"
    ref="chapterEditor"
    :project-id="project.id"
    :chapter-id="chapterId"
    :disabled="automationBusy"
    @saved="chapterSaved"
  />
  <p
    v-if="!desktop"
    class="notice"
  >
    请在桌面应用中编辑书籍。
  </p>
  <OperationFeedback :error="autosave.error.value" />
  <OperationFeedback
    :error="error"
    :message="message"
  />
  <Button
    v-if="!ready && !busy"
    :disabled="!desktop"
    @click="load"
  >
    重新读取项目
  </Button>
  <PageLoading
    :open="!ready && busy"
    label="正在读取书籍资料…"
  />
  <div
    v-if="ready && !route.query.chapter"
    class="book-form-layout"
  >
    <form
      class="panel"
      @submit.prevent="save"
    >
      <fieldset :disabled="!desktop || busy || automationBusy">
        <div class="form-grid">
          <div>
            <label for="title">书名 *</label><Input
              id="title"
              v-model="form.title"
              required
              maxlength="200"
              placeholder="例如：生死疲劳"
            />
          </div>
          <div>
            <label for="author">作者 <span class="optional">(选填)</span></label><Input
              id="author"
              v-model="form.author"
              placeholder="同名书建议填写作者"
            />
          </div>
        </div>
        <section
          class="book-source-section"
          aria-labelledby="source-documents-title"
          aria-describedby="source-documents-help"
        >
          <div class="book-source-heading">
            <h2 id="source-documents-title">
              本地书籍文件
            </h2>
          </div>
          <div
            ref="sourceDropZone"
            class="book-source-dropzone"
            :class="{ 'is-drag-over': sourceDragOver && !busy && !automationBusy }"
          >
            <AppIcon
              name="upload"
              class="book-source-drop-icon"
            />
            <div class="book-source-drop-copy">
              <p
                class="book-source-drop-title"
                role="status"
              >
                {{ sourceDragOver && !busy && !automationBusy ? '松开鼠标，添加这本书' : '将书籍文件拖到这里' }}
              </p>
              <p>也可以点击按钮，从电脑中选择原书</p>
            </div>
            <Button
              type="button"
              class="book-source-select text-sm"
              aria-describedby="source-documents-help"
              @click="chooseSource"
            >
              <AppIcon name="folder" />选择本地文件
            </Button>
          </div>
          <p
            id="source-documents-help"
            class="book-source-help"
          >
            支持 EPUB、PDF、TXT、Markdown、DOCX，每次一个文件。仅关联本地路径，保存后可用于音频制作。
          </p>
          <p
            v-if="sourceError"
            class="error"
            role="alert"
          >
            {{ sourceError }}
          </p>
          <ul
            v-if="documents.length || sourcePaths.length"
            class="m-0 grid list-none gap-2 p-0"
            aria-label="本地书籍文件"
          >
            <li
              v-for="document in documents"
              :key="document.id"
              class="book-source-file"
            >
              <div class="flex items-center justify-between gap-2">
                <p class="book-source-name">
                  {{ document.originalName }}
                </p>
                <span class="book-source-status">{{ document.existsStatus === 'available' ? '已绑定生效' : '文件不可用' }}</span>
              </div>
              <p
                class="file-path"
                :title="displayPath(document.filePath)"
              >
                {{ displayPath(document.filePath) }}
              </p>
              <p
                v-if="document.existsStatus !== 'available'"
                class="error"
              >
                文件不可用，请到发布准备的素材管理中重新定位。
              </p>
            </li>
            <li
              v-for="(path, index) in sourcePaths"
              :key="path"
              class="book-source-file"
            >
              <div class="flex items-center justify-between gap-2">
                <p class="book-source-name">
                  {{ sourceName(path) }}
                </p>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  class="h-6 px-2"
                  :aria-label="`取消绑定 ${sourceName(path)}`"
                  @click="sourcePaths.splice(index, 1)"
                >
                  取消绑定
                </Button>
              </div>
              <p class="file-path">
                {{ displayPath(path) }}
              </p><p class="book-source-status">
                待保存
              </p>
            </li>
          </ul>
          <RouterLink
            v-if="documents.length && project"
            :to="`/projects/${project.id}/publishing`"
            class="mt-2 inline-block text-xs text-muted-foreground"
          >
            管理已绑定文件
          </RouterLink>
        </section>
        <label for="notes">这本书，你想聊什么？<span class="optional">(选填灵感提示)</span></label>
        <Textarea
          id="notes"
          v-model="form.sourceNotes"
          class="min-h-44"
          rows="7"
          placeholder="粘贴书籍简介、读书笔记，或写下这一期想重点讲的内容。"
        />
        <section
          v-if="imported"
          class="my-4 space-y-3 rounded-lg border p-4"
          aria-label="读书资料导入预览"
        >
          <p class="file-path">
            来源：{{ imported.sourceName }} · {{ displayPath(imported.sourcePath) }}
          </p>
          <Textarea
            :model-value="imported.text"
            class="min-h-56"
            rows="10"
            readonly
            aria-label="导入资料预览"
          />
          <div class="actions wrap">
            <Button
              type="button"
              @click="applyImport"
            >
              采用并追加到资料
            </Button><Button
              type="button"
              variant="outline"
              @click="imported = null"
            >
              取消导入
            </Button>
          </div>
        </section>
        <div class="book-form-footer">
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="font-mono"
            @click="chooseImport"
          >
            <AppIcon name="upload" />导入 TXT / Markdown 笔记
          </Button>
          <div class="actions wrap">
            <span
              v-if="dirty"
              class="save-status is-dirty"
              role="status"
            >{{ autosave.error.value || autosave.status.value || '等待暂存…' }}</span>
            <Button
              v-if="autosave.error.value"
              type="button"
              variant="outline"
              @click="run(() => autosave.flush())"
            >
              重试暂存
            </Button>
            <RouterLink
              :to="project ? `/projects/${project.id}/writing` : '/projects'"
              :class="buttonVariants({ variant: 'ghost', size: 'sm' })"
            >
              返回
            </RouterLink>
            <Button
              type="submit"
              size="sm"
            >
              {{ busy ? operation : '保存并继续' }}<AppIcon name="arrow" />
            </Button>
          </div>
        </div>
      </fieldset>
    </form>
    <aside class="book-form-aside">
      <h2><AppIcon name="bolt" />好内容，始于你的视角</h2>
      <p>一个打动你的片段、一个想讨论的问题，都能让 AI 生成的内容更贴近你的表达风格与人设立场。</p>
      <div class="book-form-guide">
        <strong>下一步创作建议：</strong><p>1. 准备发布文案</p><p>2. 制作读书音频</p><p>3. 准备多比例封面素材</p>
      </div>
      <RouterLink
        v-if="project"
        :to="`/projects/${project.id}/writing`"
        :class="[buttonVariants({ variant: 'outline' }), 'w-full font-mono text-info']"
      >
        快速进入内容制作
      </RouterLink>
    </aside>
  </div>
  <section
    v-if="project && ready && !route.query.chapter"
    class="panel my-5"
    aria-labelledby="chapters-overview-heading"
  >
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <h2 id="chapters-overview-heading">
          章节精讲管理（共 {{ chapters.length }} 章）
        </h2>
        <p class="mt-1 text-sm text-muted-foreground">
          支持单章录入或导入全书 TXT / Markdown 按标题自动拆分为多章；每章可独立进入内容创作与自动制作。
        </p>
      </div>
      <div class="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          :disabled="busy || automationBusy || batchImporting"
          @click="batchOpen = !batchOpen"
        >
          {{ batchOpen ? '收起批量拆分' : '批量拆分导入章节' }}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          :disabled="busy || automationBusy || batchImporting"
          @click="router.push({ path: `/projects/${project!.id}`, query: { chapter: 'new' } })"
        >
          新增单章
        </Button>
      </div>
    </div>
    <div
      v-if="batchOpen"
      class="mt-4 space-y-3 rounded-lg border border-border p-4"
      aria-label="批量拆分导入章节"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <p class="text-sm text-muted-foreground">
          {{ batchSourceName ? `当前来源：${batchSourceName}` : '选择 TXT / Markdown 文件，或直接粘贴带章节标题的全书文本自动识别拆章。' }}
        </p>
        <Button
          type="button"
          variant="outline"
          size="sm"
          :disabled="busy || automationBusy || batchImporting"
          @click="chooseBatchFile"
        >
          选择 TXT / Markdown 文件
        </Button>
      </div>
      <Textarea
        :model-value="batchRawText"
        rows="6"
        class="min-h-32 text-sm"
        placeholder="粘贴带「第一章 …」「第二章 …」或「# 章节标题」的全文内容"
        aria-label="批量拆章原文"
        :disabled="batchImporting"
        @update:model-value="applyBatchSplit(String($event), batchSourceName)"
      />
      <p
        v-if="batchError"
        role="alert"
        class="text-sm text-destructive"
      >
        {{ batchError }}
      </p>
      <p
        v-else-if="batchNotice"
        role="status"
        class="text-sm text-muted-foreground"
      >
        {{ batchNotice }}
      </p>
      <div
        v-if="batchItems.length"
        class="space-y-3"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <label class="m-0 inline-flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              :checked="allBatchSelected"
              :disabled="batchImporting"
              @change="toggleAllBatch(($event.target as HTMLInputElement).checked)"
            >
            全选可导入章节（已选 {{ selectedBatchItems.length }} / {{ batchItems.length }}）
          </label>
          <Button
            type="button"
            size="sm"
            :disabled="batchImporting || selectedBatchItems.length === 0"
            @click="importBatchChapters"
          >
            {{ batchImporting ? '正在批量导入…' : `导入选中章节（${selectedBatchItems.length}）` }}
          </Button>
        </div>
        <ul class="m-0 grid max-h-72 list-none gap-2 overflow-y-auto p-0">
          <li
            v-for="(item, index) in batchItems"
            :key="`${index}-${item.chars}`"
            class="flex flex-wrap items-center gap-3 rounded-md border border-border px-3 py-2"
          >
            <input
              v-model="item.selected"
              type="checkbox"
              :disabled="batchImporting || item.tooLong"
              :aria-label="`选择导入 ${item.title}`"
            >
            <Input
              v-model="item.title"
              maxlength="200"
              class="min-w-48 flex-1"
              :aria-label="`第 ${index + 1} 章名称`"
              :disabled="batchImporting"
            />
            <span
              class="text-xs font-mono"
              :class="item.tooLong ? 'text-destructive' : 'text-muted-foreground'"
            >
              {{ item.chars }} 字{{ item.tooLong ? '（超出10万字上限）' : '' }}
            </span>
          </li>
        </ul>
      </div>
    </div>
    <ul
      v-if="chapters.length"
      class="m-0 mt-4 grid list-none gap-2 p-0"
      aria-label="已保存章节列表"
    >
      <li
        v-for="chapter in chapters"
        :key="chapter.id"
        class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border px-3 py-2"
      >
        <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ chapter.title }}</span>
        <div class="flex flex-wrap items-center gap-2">
          <RouterLink
            :to="{ path: `/projects/${project.id}`, query: chapterQuery(chapter.id) }"
            :class="buttonVariants({ variant: 'outline', size: 'sm' })"
          >
            编辑章节
          </RouterLink>
          <RouterLink
            :to="{ path: `/projects/${project.id}/writing`, query: chapterQuery(chapter.id) }"
            :class="buttonVariants({ variant: 'outline', size: 'sm' })"
          >
            进入内容创作
          </RouterLink>
          <Button
            :id="`delete-chapter-${chapter.id}`"
            type="button"
            variant="ghost"
            size="sm"
            class="text-destructive hover:text-destructive"
            :disabled="busy || automationBusy || batchImporting"
            @click="requestChapterDeletion(chapter)"
          >
            删除
          </Button>
        </div>
      </li>
    </ul>
    <p
      v-else
      class="mt-3 text-sm text-muted-foreground"
    >
      当前尚未添加章节，可点击「新增单章」或「批量拆分导入章节」开始逐章精讲。
    </p>
  </section>
  <AutomationSetup
    :project-id="project?.id"
    :chapter-id="chapterId"
    :save-source="saveAutomaticSource"
    :disabled="busy"
    @busy="automationBusy = $event"
  />
  <Collapsible
    v-if="project"
    class="history-panel"
    :unmount-on-hide="false"
  >
    <CollapsibleTrigger class="disclosure-trigger">
      管理这本书
    </CollapsibleTrigger>
    <CollapsibleContent>
      <Button
        id="delete-book"
        variant="outline"
        class="mt-4 text-destructive hover:text-destructive"
        :disabled="busy"
        @click="requestRemoval"
      >
        删除项目
      </Button>
    </CollapsibleContent>
  </Collapsible>
</template>
