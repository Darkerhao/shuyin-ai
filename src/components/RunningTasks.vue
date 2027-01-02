<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { RouterLink } from 'vue-router'
import { isDesktop } from '../services/projects'
import { useWorkflow } from '../composables/useWorkflow'
import { resumeLabel, resumeRoute } from '../services/workflow'
import { generationJobs, isGenerating } from '../services/generation'
import { chapterQuery } from '../types/chapter'
import { useWindowCloseGuard } from '../composables/useWindowCloseGuard'
import { requestConfirmation } from '../composables/useConfirmation'
import { Card } from '@/components/ui/card'
import AppIcon from './AppIcon.vue'
const { snapshot, error, refresh } = useWorkflow()
const jobs = computed(() => [...generationJobs.values()].filter(job => job.status !== 'cancelled'))
const running = computed(() => snapshot.value.running.filter(task => !jobs.value.some(job => job.id === task.taskId)))
const generating = computed(() => jobs.value.some(isGenerating))
const hasLiveWork = computed(() => running.value.length > 0 || generating.value)
const closeGuard = useWindowCloseGuard(() => generating.value, () => !generating.value || requestConfirmation('仍有 AI 生成任务。关闭应用会中断本地请求，已保存内容保留。确定关闭？'))
let disposed = false
let timer: ReturnType<typeof globalThis.setTimeout> | undefined
let unlistenEvent: (() => void) | undefined
function schedule(delay?: number) {
  globalThis.clearTimeout(timer)
  timer = undefined
  if (disposed || !isDesktop() || globalThis.document.hidden) return
  timer = globalThis.setTimeout(() => { void tick() }, delay ?? (hasLiveWork.value ? 3000 : 30_000))
}
async function tick() {
  if (disposed || globalThis.document.hidden) return
  await refresh()
  schedule()
}
function handleVisibility() {
  if (!globalThis.document.hidden && !disposed) schedule(0)
  else { globalThis.clearTimeout(timer); timer = undefined }
}
watch(hasLiveWork, active => { if (active && !globalThis.document.hidden) schedule(3000) })
onMounted(() => {
  if (!isDesktop()) return
  globalThis.document.addEventListener('visibilitychange', handleVisibility)
  if (isTauri()) {
    void Promise.resolve(listen('workflow-changed', () => { if (!disposed && !globalThis.document.hidden) schedule(0) })).then(stop => {
      if (disposed) stop?.()
      else unlistenEvent = stop
    }).catch(() => {})
  }
  void tick()
})
onBeforeUnmount(() => {
  disposed = true
  globalThis.document.removeEventListener('visibilitychange', handleVisibility)
  globalThis.clearTimeout(timer)
  unlistenEvent?.()
})
</script>
<template>
  <Card
    v-if="running.length || jobs.length || error || closeGuard.error.value"
    as="aside"
    class="mb-5 gap-3 p-4"
    aria-label="正在运行的任务"
  >
    <p
      v-if="error || closeGuard.error.value"
      role="status"
      class="m-0 text-xs text-destructive"
    >
      {{ error || closeGuard.error.value }}
    </p>
    <div class="flex flex-wrap items-center gap-2 text-xs">
      <AppIcon
        name="bolt"
        class="size-[15px] text-info"
      /><strong>创作任务</strong><span class="ml-auto text-muted-foreground">随时回来查看结果</span>
    </div>
    <TransitionGroup
      v-if="running.length || jobs.length"
      name="running-task"
      tag="ul"
      class="m-0 grid list-none grid-cols-[repeat(auto-fit,minmax(min(100%,240px),1fr))] gap-2 p-0"
    >
      <li
        v-for="task in running"
        :key="`${task.kind}:${task.taskId}`"
      >
        <RouterLink
          :to="resumeRoute(task)"
          class="flex h-full items-center gap-2.5 rounded-lg border border-border bg-input-surface px-3 py-2.5 no-underline transition-colors hover:border-info hover:bg-card"
        >
          <AppIcon
            name="clock"
            class="size-4 shrink-0 text-info"
          /><span class="min-w-0 flex-1 break-words"><strong class="text-xs font-semibold text-foreground">{{ task.title }}</strong><small class="mt-1 block text-xs text-muted-foreground">{{ resumeLabel(task) }}</small></span><AppIcon
            name="chevron"
            class="size-3 shrink-0 text-muted-foreground"
          />
        </RouterLink>
      </li>
      <li
        v-for="job in jobs"
        :key="`${job.projectId}:${job.chapterId ?? 'book'}:${job.kind}`"
      >
        <RouterLink
          :to="{ path: `/projects/${job.projectId}/${job.kind === 'cover' ? 'covers' : 'writing'}`, query: chapterQuery(job.chapterId ?? null) }"
          class="flex h-full items-center gap-2.5 rounded-lg border border-border bg-input-surface px-3 py-2.5 no-underline transition-colors hover:border-info hover:bg-card"
          :data-status="isGenerating(job) ? 'running' : job.status === 'failed' ? 'failed' : 'done'"
        >
          <AppIcon
            :name="isGenerating(job) ? 'clock' : job.status === 'failed' ? 'info' : 'check'"
            class="size-4 shrink-0"
            :class="isGenerating(job) ? 'text-info' : job.status === 'failed' ? 'text-warning' : 'text-primary'"
          />
          <span class="min-w-0 flex-1 break-words"><strong class="text-xs font-semibold text-foreground">{{ job.title }} · {{ job.kind === 'cover' ? '封面背景' : job.mode === 'revision' ? '按项调整' : '文案生成' }}</strong><small class="mt-1 block text-xs text-muted-foreground">{{ isGenerating(job) ? '生成中，可继续其他创作' : job.status === 'failed' ? '未完成，查看原因' : '已完成，查看结果' }}</small></span><AppIcon
            name="chevron"
            class="size-3 shrink-0 text-muted-foreground"
          />
        </RouterLink>
      </li>
    </TransitionGroup>
  </Card>
</template>

<style scoped>
.running-task-move, .running-task-enter-active { transition: transform 200ms, opacity 200ms; }
.running-task-enter-from { transform: translateY(5px); opacity: 0; }
@media (prefers-reduced-motion: reduce) { .running-task-enter-from { transform: none; opacity: 1; } }
</style>
