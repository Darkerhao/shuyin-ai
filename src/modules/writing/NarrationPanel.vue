<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, RouterLink } from 'vue-router'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import AudioPlayer from '../../components/AudioPlayer.vue'
import AppIcon from '../../components/AppIcon.vue'
import * as api from '../../services/narration'
import { readDraft } from '../../services/drafts'
import { requestConfirmation } from '../../composables/useConfirmation'
import { useWorkflow } from '../../composables/useWorkflow'
import { useEditorDraft } from '../../composables/useEditorDraft'
import { countChars } from '../../lib/text'
import { chapterOwner, chapterQuery } from '../../types/chapter'
import { errorMessage, isDesktop } from '../../services/verification'

const props = defineProps<{ projectId: string; chapterId: string | null; disabled?: boolean; visible?: boolean; generatedScript?: string; generatedTitle?: string }>()
const emit = defineEmits<{ completed: [] }>()
const desktop = isDesktop()
interface NarrationDraft { title: string; text: string; followScript?: boolean }
const form = ref<NarrationDraft>({ title: '单人科普讲解', text: '', followScript: true })
const length = computed(() => countChars(form.value.text))
const { snapshot } = useWorkflow()
const ready = ref(false)
const dirty = ref(false)
const busy = ref(false)
const error = ref('')
const view = ref<api.NarrationView | null>(null)
const owner = () => chapterOwner(props.projectId, props.chapterId)
const draft = useEditorDraft(owner, 'narration', form, () => null, dirty, ready, async () => { await draft.flush(); return true }, true)
function adoptScript() {
  form.value.followScript = true
  form.value.text = props.generatedScript ?? ''
  if (props.generatedTitle?.trim()) form.value.title = props.generatedTitle
  dirty.value = true
}
watch([ready, () => props.generatedScript], () => {
  if (!ready.value || !form.value.followScript) return
  const script = props.generatedScript ?? ''
  if (form.value.text === script) return
  if (!form.value.text && form.value.title === '单人科普讲解' && props.generatedTitle?.trim()) form.value.title = props.generatedTitle
  form.value.text = script
  dirty.value = true
})
function editText(text: string | number) {
  form.value.text = String(text)
  form.value.followScript = false
  dirty.value = true
}
const useGeneratedScript = () => perform(async () => {
  if (!props.generatedScript?.trim()) return
  if (form.value.text.trim() && !await requestConfirmation('用创作稿替换当前配音稿，并继续跟随创作稿修改？', 'use-generated-script')) return
  adoptScript()
  await draft.flush()
})
const running = computed(() => view.value?.jobs.find(job => job.status === 'running' || job.status === 'pending'))
const result = computed(() => view.value?.jobs.find(job => job.status === 'succeeded' && job.result))
const latest = computed(() => view.value?.jobs[0])
const progress = computed(() => {
  const p = view.value?.progress
  if (!running.value || !p) return '正在准备配音'
  return p.stage === 'loading' ? '正在加载我的声音' : p.stage === 'normalizing' ? '正在统一音量并归档' : `正在合成讲稿 · 已完成 ${p.completed}/${p.total} 段`
})
let timer: ReturnType<typeof globalThis.setInterval> | undefined
let disposed = false
let polling = false
async function refresh() {
  if (polling || disposed || !desktop) return
  polling = true
  try {
    const next = await api.snapshot(props.projectId, props.chapterId)
    if (disposed) return
    const previous = view.value?.jobs.find(job => job.status === 'succeeded')?.id
    view.value = next
    if (next.jobs.find(job => job.status === 'succeeded')?.id !== previous) emit('completed')
  } finally { polling = false }
}
async function load() {
  error.value = ''
  try {
    await refresh()
    const saved = await readDraft<NarrationDraft>(owner(), 'narration')
    if (disposed) return
    if (saved) form.value = { ...saved.content, followScript: saved.content.followScript ?? !saved.content.text }
    ready.value = true
  } catch (cause) { error.value = errorMessage(cause) }
}
async function perform(action: () => Promise<unknown>) {
  if (busy.value) return
  busy.value = true; error.value = ''
  try { await action() } catch (cause) { error.value = errorMessage(cause) }
  finally { busy.value = false }
}
const generate = () => perform(async () => {
  const input = { projectId: props.projectId, chapterId: props.chapterId, title: form.value.title, text: form.value.text }
  await draft.flush()
  await api.start(input)
  await refresh()
})
const configure = () => perform(async () => { if (await api.importSettings()) await refresh() })
const importText = () => perform(async () => { const text = await api.importText(); if (text !== null) { editText(text); await draft.flush() } })
const stop = () => perform(async () => { if (running.value) { await api.cancel(props.projectId, running.value.id); await refresh() } })
async function leave() { try { if (ready.value) await draft.flush(); return true } catch (cause) { error.value = errorMessage(cause); return false } }
onBeforeRouteLeave(leave)
onBeforeRouteUpdate(leave)
onMounted(() => {
  if (!desktop) return
  void load()
  globalThis.document.addEventListener('visibilitychange', syncVisible)
  timer = globalThis.setInterval(() => { if (running.value || view.value?.activeId) syncVisible() }, 2000)
})
function syncVisible() {
  if (ready.value && props.visible !== false && !globalThis.document.hidden) void refresh().catch(cause => { error.value = errorMessage(cause) })
}
watch([() => props.visible, () => snapshot.value.running.find(task => task.kind === 'narration')?.taskId], syncVisible)
onBeforeUnmount(() => {
  disposed = true
  globalThis.document.removeEventListener('visibilitychange', syncVisible)
  globalThis.clearInterval(timer)
  if (ready.value) void draft.flush().catch(() => {})
})
</script>

<template>
  <section
    class="panel editor-section space-y-4"
    aria-labelledby="narration-heading"
  >
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 id="narration-heading">
          我的声音 · 单人配音
        </h2>
        <p class="muted mt-1">
          用自己的音色朗读正式讲稿，适合单人科普、知识讲解和读书分享。
        </p>
      </div>
      <span
        class="inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium"
        :class="view?.configured ? 'border-primary/35 bg-primary/12 text-primary' : 'border-border bg-secondary text-muted-foreground'"
      >
        <i
          v-if="view?.configured"
          class="status-dot"
          aria-hidden="true"
        />{{ view?.configured ? '我的声音已就绪' : '本地配音' }}
      </span>
    </div>
    <p
      v-if="!desktop"
      class="muted"
    >
      请在桌面应用中使用已配置的个人音色。
    </p>
    <template v-else>
      <div
        v-if="!view?.configured"
        class="space-y-2 rounded-lg border p-4"
      >
        <p>{{ view?.settingsError || '首次使用，请导入已准备好的本机配音配置，连接你的音色与本地模型。' }}</p>
        <Button
          type="button"
          variant="outline"
          :disabled="busy || !!view?.activeId"
          @click="configure"
        >
          导入配音配置
        </Button>
      </div>
      <div class="space-y-2">
        <label
          for="narration-title"
          class="m-0"
        >配音标题</label>
        <Input
          id="narration-title"
          v-model="form.title"
          :maxlength="100"
          :disabled="!ready || busy || !!running || disabled"
          @update:model-value="dirty = true"
        />
      </div>
      <div class="space-y-2">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <label
            for="narration-text"
            class="m-0"
          >实际配音稿</label>
          <Button
            v-if="generatedScript?.trim() && !form.followScript"
            id="use-generated-script"
            type="button"
            size="sm"
            variant="outline"
            :disabled="!ready || busy || !!running || disabled"
            @click="useGeneratedScript"
          >
            采用创作稿
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            :disabled="!ready || busy || !!running || disabled"
            @click="importText"
          >
            导入 TXT / Markdown
          </Button>
        </div>
        <Textarea
          id="narration-text"
          :model-value="form.text"
          class="min-h-80 leading-relaxed"
          rows="12"
          :maxlength="30000"
          :disabled="!ready || busy || !!running || disabled"
          placeholder="填写要逐字朗读的内容，建议用句号、逗号安排自然停顿。"
          aria-describedby="narration-hint"
          @update:model-value="editText"
        />
        <div class="flex flex-wrap justify-between gap-2 text-sm text-muted-foreground">
          <p id="narration-hint">
            {{ form.followScript ? '配音稿随创作稿同步。' : form.text === generatedScript ? '已独立编辑，内容与创作稿一致。' : '配音稿与创作稿不同，将朗读这里的内容。' }}
          </p>
        </div>
      </div>
      <div class="flex flex-wrap items-center gap-3">
        <Button
          type="button"
          :disabled="!ready || busy || !view?.configured || !!view?.activeId || !form.text.trim() || length > 30000 || !form.title.trim() || disabled"
          @click="generate"
        >
          <AppIcon name="headphones" />用我的声音生成
        </Button>
        <span class="muted">实际配音 {{ length }} / 30000 字</span>
        <Button
          v-if="running"
          type="button"
          variant="outline"
          :disabled="busy"
          @click="stop"
        >
          停止生成
        </Button>
        <Button
          v-else
          type="button"
          variant="outline"
          :disabled="!ready || busy"
          @click="perform(() => draft.flush())"
        >
          保存讲稿
        </Button>
        <span
          class="muted"
          role="status"
        >{{ draft.status.value }}</span>
      </div>
      <p
        v-if="view?.activeId && !running"
        class="muted"
      >
        另一篇单人配音正在处理，完成后即可开始。
      </p>
      <div
        v-if="running"
        class="rounded-lg border p-4"
        role="status"
        aria-live="polite"
      >
        <p>{{ progress }}</p><p class="muted mt-1">
          可切换页面，任务会继续。CPU 合成耗时取决于讲稿长度。
        </p>
      </div>
      <p
        v-if="latest?.status === 'failed' || latest?.status === 'cancelled'"
        :class="latest.status === 'failed' ? 'error' : 'notice'"
        role="status"
      >
        {{ latest.error || '本次配音未完成，讲稿已保留，可以重新生成。' }}
      </p>
      <div
        v-if="result?.result"
        class="space-y-3"
      >
        <AudioPlayer
          :project-id="projectId"
          :asset-id="result.result.assetId"
          :title="result.title"
          subtitle="我的声音 · 单人配音"
        />
        <Button
          variant="outline"
          size="sm"
          as-child
        >
          <RouterLink
            :to="{ path: `/projects/${projectId}/video`, query: { ...chapterQuery(chapterId), audio: result.result.assetId } }"
          >
            <AppIcon name="video" />用这段配音制作视频<AppIcon name="arrow" />
          </RouterLink>
        </Button>
      </div>
      <p
        v-if="error || draft.error.value"
        class="error"
        role="alert"
      >
        {{ error || draft.error.value }}
      </p>
      <Button
        v-if="!ready && error"
        type="button"
        variant="outline"
        @click="load"
      >
        重新加载
      </Button>
      <details
        v-if="view?.configured"
        class="text-sm text-muted-foreground"
      >
        <summary class="cursor-pointer">
          配音设置
        </summary>
        <p class="my-2">
          音色保存在本机，生成音频自动加入当前项目素材。更换电脑时需要重新配置本地运行环境。
        </p>
        <Button
          type="button"
          size="sm"
          variant="outline"
          :disabled="busy || !!view.activeId"
          @click="configure"
        >
          重新导入配音配置
        </Button>
      </details>
    </template>
  </section>
</template>
