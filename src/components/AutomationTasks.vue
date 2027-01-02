<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { RouterLink } from 'vue-router'
import { isDesktop } from '../services/projects'
import { automationRuns, automationError, isActiveAutomationRun, isAwaitingPublishRun, occupiesProductionSlot, refreshAutomation, renderAutomationCover, controlAutomation, stages, type AutomationRun } from '../services/automation'
import { useWindowCloseGuard } from '../composables/useWindowCloseGuard'
import { requestConfirmation } from '../composables/useConfirmation'
import { openDouyinWindow } from '../services/douyin'
import { Button } from '@/components/ui/button'
import AppIcon from './AppIcon.vue'
import { chapterQuery } from '../types/chapter'
import { coverTemplates } from '../types/cover'

const phases = [
  { label: '创作方案', icon: 'pen', stages: ['duration', 'writing'] },
  { label: '原声音频', icon: 'headphones', stages: ['audio'] },
  { label: '字幕与校核', icon: 'shield', stages: ['transcript', 'content_check'] },
  { label: '三尺寸封面', icon: 'image', stages: ['landscape_image', 'landscape_cover', 'portrait_image', 'portrait_cover', 'widescreen_image', 'widescreen_cover'] },
  { label: '分镜与成片', icon: 'video', stages: ['storyboard', 'render'] },
  { label: '发布准备', icon: 'upload', stages: ['publishing'] },
] as const
const phaseIndex = (run: AutomationRun) => run.input.workflowVersion === 2 ? phases.findIndex(phase => (phase.stages as readonly string[]).includes(run.stage)) : -1
const imageCount = (run: AutomationRun) => run.coverImages?.filter(image => image.status === 'succeeded').length ?? 0
const coverCount = (run: AutomationRun) => [run.landscapeCoverId, run.portraitCoverId, run.widescreenCoverId].filter(Boolean).length
function phaseState(run: AutomationRun, index: number) {
  if (index === 3 && run.coverImages) {
    if (coverCount(run) === 3) return 'done'
    if (run.coverImages.length) return 'current'
  }
  return index < phaseIndex(run) ? 'done' : index === phaseIndex(run) ? 'current' : 'pending'
}
function phaseLabel(run: AutomationRun, index: number) {
  if (index === 3 && run.coverImages?.length && phaseIndex(run) < 3) {
    if (run.coverImages.some(image => ['failed', 'cancelled'].includes(image.status))) return '图片待处理'
    return imageCount(run) === 3 ? '图片待核对' : '并行生图中'
  }
  const state = phaseState(run, index)
  return state === 'done' ? '已完成' : state === 'pending' ? '待开始' : run.status === 'running' ? '进行中' : run.status === 'paused' ? '已暂停' : '待确认'
}
function outputs(run: AutomationRun) {
  const project = `/projects/${run.projectId}`
  const entries = [
    { key: 'writing', id: run.writingVersionId, label: '本次创作方案', icon: 'pen', to: `${project}/writing?writingVersion=${run.writingVersionId}` },
    { key: 'checked-writing', id: run.finalWritingVersionId, label: '已校核发布材料', icon: 'shield', to: `${project}/writing?writingVersion=${run.finalWritingVersionId}` },
    { key: 'audio', id: run.audioJobId, label: '音频任务', icon: 'headphones', to: `${project}/writing?tab=audio&audioJob=${run.audioJobId}` },
    { key: 'video', id: run.videoJobId, label: '视频任务', icon: 'video', to: `${project}/video?job=${run.videoJobId}` },
    ...[{ id: run.landscapeCoverId, label: '4:3' }, { id: run.portraitCoverId, label: '3:4' }, { id: run.widescreenCoverId, label: '16:9' }].map(cover => ({ key: `cover-${cover.label}`, id: cover.id, label: `${cover.label} 成品封面`, icon: 'image' as const, to: `${project}/covers?coverVersion=${cover.id}` })),
    { key: 'publishing', id: run.publishTaskId, label: '发布详情与结果记录', icon: 'upload', to: `${project}/publishing?task=${run.publishTaskId}` },
  ] as const
  return entries.filter(output => output.id).map(output => ({ ...output, to: output.to + (run.chapterId ? `&chapter=${encodeURIComponent(run.chapterId)}` : '') }))
}

const active = computed(() => automationRuns.value.filter(isActiveAutomationRun))
const queued = computed(() => active.value.filter(run => run.status === 'queued'))
const queuePosition = (run: AutomationRun) => queued.value.findIndex(item => item.id === run.id) + 1
const working = computed(() => active.value.some(run => run.status === 'running'))
function stageLabel(run: AutomationRun) {
  if (run.stage === 'publishing' && run.input.selection.publishDelivery === 'submit') return '自动上传并提交抖音'
  if (run.stage === 'storyboard' && run.input.selection.videoMode === 'static') return '准备背景图文画面'
  if (run.stage === 'publishing' && run.input.selection.publishDelivery === 'pool') return '生成待发布任务包'
  return stages[run.stage] ?? run.stage
}
const runningStage = computed(() => {
  const run = active.value.find(item => item.status === 'running')
  return run ? stageLabel(run) : ''
})
const busy = ref(false)
const error = ref('')
const needsIntervention = computed(() => active.value.some(run => ['paused', 'waiting_user'].includes(run.status) || run.contentCheckWarnings.length > 0) || !!automationError.value || !!error.value)
const needsAttention = computed(() => needsIntervention.value || active.value.some(isAwaitingPublishRun))
const summaryStatus = computed(() => needsIntervention.value ? '需要处理' : working.value ? `进行中 · ${runningStage.value}` : queued.value.length ? `${queued.value.length} 项排队中` : '等待发布确认')
const expanded = ref(false)
watch(needsAttention, value => { if (value) expanded.value = true }, { immediate: true })
function audioDuration(run: AutomationRun) {
  const seconds = Math.round(run.actualDurationSeconds ?? 0)
  return `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`
}
useWindowCloseGuard(() => working.value, () => !working.value || requestConfirmation('自动制作仍在进行。退出会中断本地执行，重开后可核对并继续。确定退出？'))
let disposed = false
let timer: ReturnType<typeof globalThis.setTimeout> | undefined
let unlistenEvent: (() => void) | undefined
function schedulePoll(delay?: number) {
  globalThis.clearTimeout(timer)
  timer = undefined
  if (disposed || !isDesktop()) return
  // Keep polling while automation is active (including minimized unattended runs so cover export runs).
  // Pause completely when idle and hidden; back off to 15s safety-net when idle and visible (backend emits automation-changed).
  if (globalThis.document.hidden && !active.value.length) return
  const wait = delay ?? (active.value.length ? 1500 : 15_000)
  timer = globalThis.setTimeout(() => { void poll() }, wait)
}
async function poll() {
  if (disposed) return
  if (globalThis.document.hidden && !active.value.length) { timer = undefined; return }
  await refreshAutomation()
  if (disposed) return
  for (const run of active.value) void renderAutomationCover(run)
  schedulePoll()
}
function handleVisibility() {
  if (!globalThis.document.hidden && !disposed) schedulePoll(0)
}
watch(() => active.value.length, (count, previous) => {
  if (count > 0 && previous === 0) schedulePoll(0)
})
async function act(run: AutomationRun, action: 'pause' | 'resume' | 'cancel' | 'retry') {
  if (action === 'retry' && !await requestConfirmation('重新尝试当前失败阶段：临时请求失败按各模型设置自动重试，仍失败则自动切换其他已启用的同类模型，可能产生额外费用。已有成功结果保留，确认重试？')) return
  if (action === 'cancel' && !await requestConfirmation(run.status === 'queued' ? '确定取消这项排队任务？其他任务顺序不变。' : '停止流程后保留全部成果，并继续队列中的下一项。已开始的音频、生成或上传可能仍会完成，停止不等于撤稿。确定停止？')) return
  busy.value = true; error.value = ''
  try { await controlAutomation(run.id, action); await refreshAutomation() }
  catch (cause) { error.value = String(cause) }
  finally { busy.value = false }
}
async function showPublishing() {
  try { await openDouyinWindow() } catch (cause) { error.value = String(cause) }
}
function updateExpanded(event: globalThis.Event) {
  expanded.value = (event.currentTarget as globalThis.HTMLDetailsElement).open
}
onMounted(() => {
  if (!isDesktop()) return
  globalThis.document.addEventListener('visibilitychange', handleVisibility)
  if (isTauri()) {
    void Promise.resolve(listen('automation-changed', () => { if (!disposed) schedulePoll(0) })).then(stop => {
      if (disposed) stop?.()
      else unlistenEvent = stop
    }).catch(() => {})
  }
  void poll()
})
onBeforeUnmount(() => {
  disposed = true
  globalThis.document.removeEventListener('visibilitychange', handleVisibility)
  globalThis.clearTimeout(timer)
  unlistenEvent?.()
})
</script>

<template>
  <details
    v-if="active.length || automationError || error"
    class="automation-studio mb-5 overflow-hidden rounded-lg border bg-card shadow-[var(--panel-shadow)] not-open:sticky not-open:top-[72px] not-open:z-[25]"
    :class="expanded ? 'border-[color-mix(in_srgb,var(--primary)_32%,var(--border))]' : 'border-border'"
    aria-label="自动制作与发布"
    :open="expanded"
    @toggle="updateExpanded"
  >
    <summary class="automation-studio-trigger flex min-h-[50px] cursor-pointer list-none items-center gap-2.5 px-3.5 py-2">
      <span class="grid size-7 place-items-center rounded-md bg-accent text-primary"><AppIcon name="bolt" /></span>
      <span class="text-[13px] font-semibold text-heading">自动制作 <span class="ml-1 inline-flex h-5 min-w-5 items-center justify-center rounded-full bg-secondary px-[5px] text-[11px] text-[var(--text-secondary)]">{{ active.length }}</span></span>
      <span
        class="automation-trigger-status ml-auto inline-flex items-center gap-[7px] text-xs"
        :class="needsAttention ? 'text-warning' : working ? 'text-info' : 'text-muted-foreground'"
        :data-tone="needsAttention ? 'attention' : working ? 'working' : 'neutral'"
      ><i
        class="size-[7px] rounded-full bg-current"
        aria-hidden="true"
      />{{ summaryStatus }}</span>
      <AppIcon
        name="chevron"
        class="automation-trigger-chevron size-3.5 rotate-90 text-muted-foreground transition-transform duration-150"
      />
    </summary>
    <p
      v-if="automationError || error"
      role="alert"
      class="m-0 border-t border-border px-[18px] py-3.5 text-destructive"
    >
      {{ automationError || error }}
    </p>
    <article
      v-for="run in active"
      :key="run.id"
      class="automation-run min-w-0 p-5 not-first:border-t not-first:border-border max-[560px]:p-4"
      :style="{ '--task-tone': ['paused', 'waiting_user'].includes(run.status) ? 'var(--warning)' : run.status === 'awaiting_publish' ? 'var(--info)' : 'var(--primary)' }"
      :data-status="run.status"
    >
      <div class="flex flex-wrap items-center gap-3">
        <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-[color-mix(in_srgb,var(--task-tone)_25%,var(--border))] bg-[color-mix(in_srgb,var(--task-tone)_10%,var(--card))] text-[var(--task-tone)]"><AppIcon
          name="sparkle"
          class="size-5"
        /></span>
        <RouterLink
          :to="{ path: `/projects/${run.projectId}`, query: chapterQuery(run.chapterId ?? null) }"
          class="automation-title min-w-[130px] flex-1 break-words text-[15px] font-bold text-heading no-underline hover:text-[var(--task-tone)]"
        >
          {{ run.input.title }}{{ run.input.chapterSource ? ` · ${run.input.chapterSource.chapterTitle}` : '' }} · 自动制作
        </RouterLink>
        <span
          role="status"
          class="flex items-center gap-2 text-xs text-[var(--task-tone)] max-[560px]:basis-full"
        ><span
          class="automation-status-dot size-1.5 shrink-0 rounded-full bg-current"
          aria-hidden="true"
        />{{ run.status === 'queued' ? `排队中 · 第 ${queuePosition(run)} 位` : run.status === 'awaiting_publish' ? (run.input.selection.publishDelivery === 'submit' ? '请核对抖音结果' : '等待最终发布') : `${run.status === 'running' ? '' : run.status === 'paused' ? '已暂停 · ' : '需要处理 · '}${stageLabel(run)}` }}</span>
      </div>
      <ol
        v-if="run.status !== 'queued' && phaseIndex(run) >= 0"
        class="m-0 my-4 mt-5 grid list-none grid-cols-2 gap-1.5 p-0 min-[561px]:grid-cols-3 min-[1101px]:grid-cols-6"
        aria-label="自动制作阶段"
      >
        <li
          v-for="(phase, index) in phases"
          :key="phase.label"
          :data-state="phaseState(run, index)"
          :aria-current="index === phaseIndex(run) ? 'step' : undefined"
          class="flex min-w-0 items-center gap-2 border-t-2 px-2 py-2.5 text-xs transition-colors"
          :class="phaseState(run, index) === 'done'
            ? 'border-[color-mix(in_srgb,var(--primary)_45%,var(--border))] text-muted-foreground'
            : phaseState(run, index) === 'current'
              ? 'rounded-b-lg border-[var(--task-tone)] bg-[color-mix(in_srgb,var(--task-tone)_6%,transparent)] text-foreground'
              : 'border-border text-muted-foreground'"
        >
          <span
            class="grid size-7 shrink-0 place-items-center rounded-full"
            :class="phaseState(run, index) === 'done'
              ? 'bg-accent text-primary'
              : phaseState(run, index) === 'current'
                ? 'bg-input-surface text-[var(--task-tone)] shadow-[inset_0_0_0_1px_currentColor]'
                : 'bg-input-surface'"
          ><AppIcon
            :name="phaseState(run, index) === 'done' ? 'check' : phase.icon"
            class="size-3.5"
          /></span>
          <span>{{ index === 4 && run.input.selection.videoMode === 'static' ? '图文与成片' : index === 5 && run.input.selection.publishDelivery === 'pool' ? '放入待发布池' : phase.label }}<small class="mt-[3px] block text-[11px] text-muted-foreground">{{ phaseLabel(run, index) }}</small></span>
        </li>
      </ol>
      <div class="automation-summary mt-3.5 flex flex-wrap gap-x-6 gap-y-1.5 text-xs text-[var(--text-secondary)] [&_p]:m-0">
        <p v-if="run.status !== 'queued' && run.coverImages?.length">
          封面图片：已生成 {{ imageCount(run) }} / 3{{ run.finalWritingVersionId ? '' : '，待内容校核' }}
          · 正式封面已导出 {{ coverCount(run) }} / 3
        </p>
        <p
          v-for="item in (run.coverImages ?? []).filter(image => ['failed', 'cancelled'].includes(image.status))"
          :key="item.stage"
          role="status"
        >
          {{ stages[item.stage] }}：{{ item.error || '等待处理' }}
        </p>
        <p>封面生成：{{ run.input.selection.coverTextMode === 'embedded' ? 'AI 整图封面 · 发布前请核对图片中的文字' : 'AI 背景 + 本地排字' }}</p>
        <p v-if="run.input.selection.coverTextMode !== 'embedded' || run.input.selection.coverTemplateId === 'blueGold'">
          封面排版：{{ run.input.selection.coverTemplateId ? coverTemplates[run.input.selection.coverTemplateId].label : 'AI 推荐排版' }}
        </p>
        <p v-if="run.input.account || run.input.selection.collectionName">
          发布账号：{{ run.input.account?.name || (run.input.selection.publishDelivery === 'pool' ? '未绑定（待发布时核对）' : '启动时已核对的账号') }}
          · 合集：{{ run.input.selection.collectionName ?? '不加入合集' }}
        </p>
        <p v-if="run.input.textProvider && run.input.imageProvider">
          当前文本模型：{{ run.input.textProvider.name }} · {{ run.input.textProvider.modelName }}
          · 当前图片模型：{{ run.input.imageProvider.name }} · {{ run.input.imageProvider.modelName }}
        </p>
        <p
          v-if="run.actualDurationSeconds"
        >
          实际音频 {{ audioDuration(run) }}
          · 封面已导出 {{ [run.landscapeCoverId, run.portraitCoverId, run.widescreenCoverId].filter(Boolean).length }} / {{ run.input.workflowVersion === 2 ? 3 : 2 }}
        </p>
      </div>
      <p
        class="automation-note m-0 mt-2.5 flex items-start gap-2 break-words text-xs leading-[1.7]"
        role="status"
        :class="run.status === 'waiting_user' || run.status === 'paused' ? 'text-warning' : 'text-muted-foreground'"
      >
        <AppIcon
          :name="run.status === 'running' ? 'info' : 'pause'"
          class="mt-[3px] size-[15px] shrink-0"
        />{{ run.error || (run.status === 'queued' ? '设置已保存，等待当前制作任务完成后自动开始（不等待人工点击发布）。请保持应用运行。' : run.status === 'awaiting_publish' ? '发布材料已准备好，请在抖音窗口检查并亲自发布、记录结果；后续制作队列不受阻塞。' : run.input.selection.publishDelivery === 'pool' ? '保持应用运行，可切换页面。本条制作完成后会自动生成任务包放入「发布任务 · 待发布」，并立即继续队列下一项。' : run.input.selection.publishDelivery === 'submit' ? '本次已授权全自动投稿。请保持应用运行，抖音受理后会继续队列下一项。' : '保持应用运行，可切换页面。上传填写完成后进入等待发布，不会阻塞后续制作队列。') }}
      </p>
      <div
        v-if="run.contentCheckWarnings.length"
        class="automation-note m-0 mt-2.5 flex items-start gap-2 break-words text-xs leading-[1.7] text-warning"
        role="status"
        aria-label="音频内容提醒"
      >
        <AppIcon
          name="info"
          class="mt-[3px] size-[15px] shrink-0"
        />
        <div>
          <p class="m-0">
            {{ run.status === 'running' ? '音频内容有待确认，自动制作继续；发布前请试听确认。' : '音频内容有待确认，发布前请试听确认。' }}
          </p>
          <ul class="m-0 mt-1 pl-[18px]">
            <li
              v-for="(warning, index) in run.contentCheckWarnings"
              :key="index"
            >
              {{ warning }}
            </li>
          </ul>
        </div>
      </div>
      <TransitionGroup
        name="task-output"
        tag="div"
        class="grid grid-cols-1 gap-2 not-empty:mt-4 min-[561px]:grid-cols-[repeat(auto-fit,minmax(170px,1fr))]"
        aria-label="本次任务与成果"
      >
        <RouterLink
          v-for="output in outputs(run)"
          :key="output.key"
          :to="output.to"
          class="automation-output flex min-w-0 items-center gap-[9px] rounded-lg border border-border bg-input-surface px-3 py-2.5 text-xs text-[var(--text-secondary)] no-underline transition-colors hover:border-info hover:bg-card"
        >
          <AppIcon
            :name="output.icon"
            class="size-4 shrink-0 text-info"
          />
          <span class="flex-1">{{ output.label }}</span><AppIcon
            name="chevron"
            class="size-3 shrink-0 text-muted-foreground"
          />
        </RouterLink>
      </TransitionGroup>
      <div class="mt-4 flex flex-wrap items-center gap-2 border-t border-border pt-3.5">
        <Button
          v-if="run.status === 'running'"
          variant="outline"
          :disabled="busy"
          @click="act(run, 'pause')"
        >
          暂停后续步骤
        </Button>
        <Button
          v-else-if="occupiesProductionSlot(run) && run.input.workflowVersion === 2"
          :disabled="busy"
          @click="act(run, 'resume')"
        >
          继续流程
        </Button>
        <Button
          v-if="run.input.workflowVersion === 2 && occupiesProductionSlot(run) && run.status !== 'running' && ['duration', 'writing', 'content_check', 'landscape_image', 'portrait_image', 'widescreen_image', 'transcript', 'storyboard', 'render'].includes(run.stage)"
          variant="outline"
          :disabled="busy"
          @click="act(run, 'retry')"
        >
          重试当前阶段
        </Button>
        <Button
          v-if="run.publishTaskId"
          variant="outline"
          @click="showPublishing"
        >
          显示抖音窗口
        </Button>
        <RouterLink
          v-if="run.status === 'awaiting_publish' || queued.length > 0"
          to="/publishing?status=ready"
          class="inline-flex h-9 items-center justify-center rounded-md border border-border bg-card px-3 text-sm font-medium text-foreground no-underline hover:border-info/40 hover:text-info"
        >
          前往待发布池
        </RouterLink>
        <Button
          variant="ghost"
          :disabled="busy"
          @click="act(run, 'cancel')"
        >
          {{ run.status === 'queued' ? '取消排队' : '停止流程' }}
        </Button>
      </div>
    </article>
  </details>
</template>

<style scoped>
.automation-studio-trigger::-webkit-details-marker { display: none; }
.automation-studio[open] .automation-trigger-chevron { transform: rotate(-90deg); }
.automation-trigger-status[data-tone='working'] > i, .automation-run[data-status='running'] .automation-status-dot { animation: task-breathe 2s ease-in-out infinite; }
.task-output-enter-active { transition: opacity 200ms, transform 200ms; }
.task-output-enter-from { opacity: 0; transform: translateY(6px); }
@keyframes task-breathe { 50% { opacity: .45; } }
@media (prefers-reduced-motion: reduce) { .automation-status-dot { animation: none !important; } .task-output-enter-active { transition: none; } .task-output-enter-from { transform: none; opacity: 1; } }
</style>
