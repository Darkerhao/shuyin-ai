<script lang="ts">
// The editor remounts on every step and chapter change. Keep one list and stale-while-revalidate progress per router.
let chapterList: { router: ReturnType<typeof useRouter>; id: string; request: Promise<ChapterSummary[]> } | undefined
const progressCache = new WeakMap<ReturnType<typeof useRouter>, Map<string, ProjectStage[]>>()
</script>

<script setup lang="ts">
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip'
import AppIcon from './AppIcon.vue'
import { isTauri } from '@tauri-apps/api/core'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { projectProgress, type ProjectStage } from '../services/workflow'
import { listChapters } from '../services/projects'
import { chapterIdFromQuery, chapterQuery, type ChapterSummary } from '../types/chapter'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
const props = defineProps<{ id: string; editing?: boolean; busy?: boolean; taskStatus?: string }>()
const route = useRoute()
const router = useRouter()
const chapterId = computed(() => chapterIdFromQuery(route.query.chapter))
const creatingChapter = computed(() => route.query.chapter === 'new')
const chapters = ref<ChapterSummary[]>([])
const sourceError = ref('')
const progressError = ref('')
const scopeSelection = computed({
  get: () => typeof route.query.chapter === 'string' ? route.query.chapter : 'book',
  set: (value: string) => {
    const query = { ...route.query }
    for (const key of ['writingVersion', 'audioJob', 'job', 'task', 'audio', 'videoJob', 'coverVersion', 'assist']) delete query[key]
    if (value === 'book') delete query.chapter
    else query.chapter = value
    void router.push({ path: value === 'new' ? `/projects/${props.id}` : route.path, query })
  },
})
const progress = ref<ProjectStage[]>([])
const progressKey = (id: string, chapter: string | null) => `${id}:${chapter ?? 'book'}`
function routerProgressMap() {
  let map = progressCache.get(router)
  if (!map) {
    map = new Map()
    progressCache.set(router, map)
  }
  return map
}
watch(() => props.id, async (id, _, onCleanup) => {
  let current = true
  onCleanup(() => { current = false })
  chapters.value = []
  sourceError.value = ''
  if (!isTauri()) return
  try {
    if (chapterList?.router !== router || chapterList.id !== id) chapterList = { router, id, request: listChapters(id) }
    const list = await chapterList.request
    if (current) chapters.value = list
  } catch {
    if (current) { chapterList = undefined; sourceError.value = '章节暂时读取失败，请刷新页面。' }
  }
}, { immediate: true })
watch([() => props.id, chapterId, () => props.busy, () => props.taskStatus], async ([id, chapter, busy], previous, onCleanup) => {
  const key = progressKey(id, chapter)
  const map = routerProgressMap()
  if (id !== previous[0] || chapter !== previous[1]) progress.value = map.get(key) ?? []
  if (busy || !isTauri()) return
  let current = true
  onCleanup(() => { current = false })
  try {
    const result = await projectProgress(id, chapter)
    if (current) {
      map.set(key, result)
      progress.value = result
      progressError.value = ''
    }
  } catch {
    if (current) {
      map.delete(key)
      progress.value = []
      progressError.value = '流程暂时读取失败，请刷新页面。'
    }
  }
}, { immediate: true })
onBeforeUnmount(() => {
  if (route.params.id !== props.id) chapterList = undefined
})
function updateChapter(chapter: ChapterSummary) {
  const saved = chapters.value.find(item => item.id === chapter.id)
  if (saved) saved.title = chapter.title
  else {
    chapters.value = [...chapters.value, chapter]
    chapterList = undefined
  }
}
function removeChapter(id: string) {
  chapters.value = chapters.value.filter(item => item.id !== id)
  chapterList = undefined
}
async function refreshChapters() {
  chapterList = undefined
  if (!isTauri()) return
  try {
    const request = listChapters(props.id)
    chapterList = { router, id: props.id, request }
    chapters.value = await request
    sourceError.value = ''
  } catch {
    chapterList = undefined
    sourceError.value = '章节暂时读取失败，请刷新页面。'
  }
}
defineExpose({ updateChapter, removeChapter, refreshChapters })
const currentPath = computed(() => route.path.slice(`/projects/${props.id}`.length).replace(/^\//, ''))
function state(path: string): ProjectStage {
  if (path === currentPath.value && props.editing) return { path, status: '编辑中', tone: 'attention' }
  return progress.value.find(value => value.path === path) ?? { path, status: '状态待同步', tone: 'neutral' }
}
const steps = [
  { path: '', label: '书籍资料', icon: 'book', description: '整理阅读素材' },
  { path: 'writing', label: '内容创作', icon: 'pen', description: '文案与音频制作' },
  { path: 'covers', label: '封面工坊', icon: 'image', description: '排版与比例导出' },
  { path: 'video', label: '视频制作', icon: 'video', description: '原声字幕与动画' },
  { path: 'publishing', label: '发布准备', icon: 'upload', description: '检查素材与发布' },
] as const
</script>

<template>
  <div class="mb-3 flex flex-wrap items-center gap-3">
    <label
      for="creation-scope"
      class="m-0 text-sm text-muted-foreground"
    >本次创作范围</label>
    <Select v-model="scopeSelection">
      <SelectTrigger
        id="creation-scope"
        class="w-full max-w-sm"
      >
        <SelectValue placeholder="整本书" />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value="book">
          整本书
        </SelectItem>
        <SelectItem
          v-for="chapter in chapters"
          :key="chapter.id"
          :value="chapter.id"
        >
          {{ chapter.title }}
        </SelectItem>
        <SelectItem value="new">
          新增章节内容…
        </SelectItem>
      </SelectContent>
    </Select>
    <p
      v-if="sourceError || progressError"
      role="alert"
      class="text-sm text-destructive"
    >
      {{ sourceError || progressError }}
    </p>
  </div>
  <TooltipProvider :delay-duration="200">
    <nav
      class="project-navigation"
      :data-stage="currentPath"
      aria-label="书籍创作流程"
    >
      <Tooltip
        v-for="(step, index) in steps"
        :key="step.path"
      >
        <TooltipTrigger as-child>
          <RouterLink
            :to="{ path: `/projects/${id}${step.path && !creatingChapter ? '/' + step.path : ''}`, query: creatingChapter ? { chapter: 'new' } : chapterQuery(chapterId) }"
            :exact-active-class="creatingChapter && step.path ? '' : 'is-current'"
            :aria-current-value="creatingChapter && step.path ? false : 'step'"
            :data-step="step.path"
            :aria-label="`${step.label} · ${creatingChapter && step.path ? '请先保存章节' : state(step.path).status}`"
            :aria-disabled="creatingChapter && !!step.path"
          >
            <AppIcon :name="step.icon" />
            <span class="step-copy"><span class="step-number">{{ index + 1 }}. </span>{{ step.label }}</span>
            <span
              class="step-state"
              :class="!(creatingChapter && step.path) && state(step.path).tone === 'ready' ? 'step-state-ready' : undefined"
              :data-tone="creatingChapter && step.path ? 'neutral' : state(step.path).tone"
              aria-hidden="true"
            >
              <AppIcon
                v-if="!(creatingChapter && step.path) && state(step.path).tone === 'ready'"
                name="check"
              />
              <span
                v-else-if="!(creatingChapter && step.path) && (state(step.path).tone === 'working' || state(step.path).tone === 'attention')"
                class="step-state-dot"
              />
            </span>
          </RouterLink>
        </TooltipTrigger>
        <TooltipContent :side-offset="8">
          {{ state(step.path).status }} · {{ step.description }} · Ctrl / ⌘ {{ index + 1 }}
        </TooltipContent>
      </Tooltip>
    </nav>
  </TooltipProvider>
</template>
