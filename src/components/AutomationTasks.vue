<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { isDesktop } from '../services/projects'
import { automationRuns, automationError, refreshAutomation, renderAutomationCover, controlAutomation, stages, type AutomationRun } from '../services/automation'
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

const active = computed(() => automationRuns.value.filter(run => !['completed', 'cancelled'].includes(run.status)))
const queued = computed(() => active.value.filter(run => run.status === 'queued'))
const queuePosition = (run: AutomationRun) => queued.value.findIndex(item => item.id === run.id) + 1
const working = computed(() => active.value.some(run => run.status === 'running'))
const runningStage = computed(() => {
  const run = active.value.find(item => item.status === 'running')
  return run ? run.stage === 'storyboard' && run.input.selection.videoMode === 'static' ? '准备背景图文画面' : stages[run.stage] ?? run.stage : ''
})
const busy = ref(false)
const error = ref('')
const needsAttention = computed(() => active.value.some(run => ['paused', 'waiting_user', 'awaiting_publish'].includes(run.status) || !!run.error || run.contentCheckWarnings.length > 0) || !!automationError.value || !!error.value)
const summaryStatus = computed(() => needsAttention.value ? '需要处理' : working.value ? `进行中 · ${runningStage.value}` : queued.value.length ? `${queued.value.length} 项排队中` : '等待发布确认')
const expanded = ref(false)
watch(needsAttention, value => { if (value) expanded.value = true }, { immediate: true })
function audioDuration(run: AutomationRun) {
  const seconds = Math.round(run.actualDurationSeconds ?? 0)
  return `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`
}
useWindowCloseGuard(() => working.value, () => !working.value || requestConfirmation('自动制作仍在进行。退出会中断本地执行，重开后可核对并继续。确定退出？'))
let disposed = false
let timer: ReturnType<typeof globalThis.setTimeout> | undefined
async function poll() {
  if (disposed) return
  await refreshAutomation()
  if (disposed) return
  for (const run of active.value) void renderAutomationCover(run)
  timer = globalThis.setTimeout(() => { void poll() }, 1500)
}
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
onMounted(() => { if (isDesktop()) void poll() })
onBeforeUnmount(() => { disposed = true; globalThis.clearTimeout(timer) })
</script>

<template>
  <details
    v-if="active.length || automationError || error"
    class="automation-studio"
    aria-label="自动制作与发布"
    :open="expanded"
    @toggle="updateExpanded"
  >
    <summary class="automation-studio-trigger">
      <span class="automation-trigger-icon"><AppIcon name="bolt" /></span>
      <span class="automation-trigger-title">自动制作 <span>{{ active.length }}</span></span>
      <span
        class="automation-trigger-status"
        :data-tone="needsAttention ? 'attention' : working ? 'working' : 'neutral'"
      ><i aria-hidden="true" />{{ summaryStatus }}</span>
      <AppIcon
        name="chevron"
        class="automation-trigger-chevron"
      />
    </summary>
    <p
      v-if="automationError || error"
      role="alert"
    >
      {{ automationError || error }}
    </p>
    <article
      v-for="run in active"
      :key="run.id"
      class="automation-run"
      :data-status="run.status"
    >
      <div class="automation-heading">
        <span class="automation-emblem"><AppIcon name="sparkle" /></span>
        <RouterLink
          :to="{ path: `/projects/${run.projectId}`, query: chapterQuery(run.chapterId ?? null) }"
          class="automation-title"
        >
          {{ run.input.title }}{{ run.input.chapterSource ? ` · ${run.input.chapterSource.chapterTitle}` : '' }} · 自动制作
        </RouterLink>
        <span
          role="status"
          class="automation-status"
        ><span
          class="automation-status-dot"
          aria-hidden="true"
        />{{ run.status === 'queued' ? `排队中 · 第 ${queuePosition(run)} 位` : run.status === 'awaiting_publish' ? '等待最终发布' : `${run.status === 'running' ? '' : run.status === 'paused' ? '已暂停 · ' : '需要处理 · '}${run.stage === 'storyboard' && run.input.selection.videoMode === 'static' ? '准备背景图文画面' : stages[run.stage] ?? run.stage}` }}</span>
      </div>
      <ol
        v-if="run.status !== 'queued' && phaseIndex(run) >= 0"
        class="automation-phases"
        aria-label="自动制作阶段"
      >
        <li
          v-for="(phase, index) in phases"
          :key="phase.label"
          :data-state="phaseState(run, index)"
          :aria-current="index === phaseIndex(run) ? 'step' : undefined"
        >
          <span class="phase-marker"><AppIcon :name="phaseState(run, index) === 'done' ? 'check' : phase.icon" /></span>
          <span>{{ index === 4 && run.input.selection.videoMode === 'static' ? '图文与成片' : phase.label }}<small>{{ phaseLabel(run, index) }}</small></span>
        </li>
      </ol>
      <div class="automation-summary">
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
        <p v-if="run.input.account">
          发布账号：{{ run.input.account.name || '启动时已核对的账号' }}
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
        class="automation-note"
        role="status"
        :class="{ 'needs-attention': run.status === 'waiting_user' || run.status === 'paused' }"
      >
        <AppIcon :name="run.status === 'running' ? 'info' : 'pause'" />{{ run.error || (run.status === 'queued' ? '设置已保存，等待前面的流程完成或停止后自动开始。请保持应用运行。' : '保持应用运行，可切换页面。完成后请在抖音窗口检查并亲自发布、记录结果，队列才会继续。') }}
      </p>
      <div
        v-if="run.contentCheckWarnings.length"
        class="automation-note needs-attention"
        role="status"
        aria-label="音频内容提醒"
      >
        <AppIcon name="info" />
        <div>
          <p>{{ run.status === 'running' ? '音频内容有待确认，自动制作继续；发布前请试听确认。' : '音频内容有待确认，发布前请试听确认。' }}</p>
          <ul>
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
        class="automation-outputs"
        aria-label="本次任务与成果"
      >
        <RouterLink
          v-for="output in outputs(run)"
          :key="output.key"
          :to="output.to"
          class="automation-output"
        >
          <AppIcon :name="output.icon" />
          <span>{{ output.label }}</span><AppIcon name="chevron" />
        </RouterLink>
      </TransitionGroup>
      <div class="automation-actions">
        <Button
          v-if="run.status === 'running'"
          variant="outline"
          :disabled="busy"
          @click="act(run, 'pause')"
        >
          暂停后续步骤
        </Button>
        <Button
          v-else-if="['paused', 'waiting_user'].includes(run.status) && run.input.workflowVersion === 2"
          :disabled="busy"
          @click="act(run, 'resume')"
        >
          继续流程
        </Button>
        <Button
          v-if="run.input.workflowVersion === 2 && ['paused', 'waiting_user'].includes(run.status) && ['duration', 'writing', 'content_check', 'landscape_image', 'portrait_image', 'widescreen_image', 'transcript', 'storyboard', 'render'].includes(run.stage)"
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
.automation-studio { margin-bottom: 20px; border: 1px solid var(--border); border-radius: 8px; background: var(--card); box-shadow: var(--panel-shadow); overflow: hidden; }
.automation-studio:not([open]) { position: sticky; top: 72px; z-index: 25; }
.automation-studio[open] { border-color: color-mix(in srgb, var(--primary) 32%, var(--border)); }
.automation-studio-trigger { display: flex; align-items: center; gap: 10px; min-height: 50px; padding: 8px 14px; list-style: none; cursor: pointer; }
.automation-studio-trigger::-webkit-details-marker { display: none; }
.automation-trigger-icon { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 6px; background: var(--accent); color: var(--primary); }
.automation-trigger-title { color: var(--heading); font-size: 13px; font-weight: 650; }
.automation-trigger-title > span { display: inline-flex; align-items: center; justify-content: center; min-width: 20px; height: 20px; margin-left: 4px; padding-inline: 5px; border-radius: 10px; background: var(--secondary); color: var(--text-secondary); font-size: 11px; }
.automation-trigger-status { display: inline-flex; align-items: center; gap: 7px; margin-left: auto; color: var(--muted-foreground); font-size: 12px; }
.automation-trigger-status[data-tone='working'] { color: var(--info); }
.automation-trigger-status[data-tone='attention'] { color: var(--warning); }
.automation-trigger-status > i { width: 7px; height: 7px; border-radius: 50%; background: currentColor; }
.automation-trigger-status[data-tone='working'] > i { animation: task-breathe 2s ease-in-out infinite; }
.automation-trigger-chevron { width: 14px; height: 14px; color: var(--muted-foreground); transform: rotate(90deg); transition: transform 150ms ease-out; }
.automation-studio[open] .automation-trigger-chevron { transform: rotate(-90deg); }
.automation-studio > [role='alert'] { margin: 0; padding: 14px 18px; border-top: 1px solid var(--border); color: var(--destructive); }
.automation-run { --task-tone: var(--primary); min-width: 0; padding: 20px; }
.automation-run + .automation-run { border-top: 1px solid var(--border); }
.automation-run[data-status='paused'], .automation-run[data-status='waiting_user'] { --task-tone: var(--warning); }
.automation-run[data-status='awaiting_publish'] { --task-tone: var(--info); }
.automation-heading { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
.automation-emblem { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 12px; background: color-mix(in srgb, var(--task-tone) 10%, var(--card)); border: 1px solid color-mix(in srgb, var(--task-tone) 25%, var(--border)); color: var(--task-tone); }
.automation-emblem .app-icon { width: 20px; height: 20px; }
.automation-title { flex: 1; min-width: 130px; font-size: 15px; font-weight: 700; color: var(--heading); text-decoration: none; overflow-wrap: anywhere; }
.automation-title:hover { color: var(--task-tone); }
.automation-status { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--task-tone); }
.automation-status-dot { width: 6px; height: 6px; flex-shrink: 0; border-radius: 50%; background: currentColor; }
.automation-run[data-status='running'] .automation-status-dot { animation: task-breathe 2s ease-in-out infinite; }
.automation-phases { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 6px; margin: 20px 0 16px; padding: 0; list-style: none; }
.automation-phases li { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 10px 8px; border-top: 2px solid var(--border); color: var(--muted-foreground); font-size: 12px; transition: border-color 200ms, background-color 200ms; }
.phase-marker { display: grid; place-items: center; flex-shrink: 0; width: 28px; height: 28px; border-radius: 50%; background: var(--input-surface); }
.phase-marker .app-icon { width: 14px; height: 14px; }
.automation-phases small { display: block; margin-top: 3px; font-size: 11px; color: var(--muted-foreground); }
.automation-phases [data-state='done'] { border-color: color-mix(in srgb, var(--primary) 45%, var(--border)); }
.automation-phases [data-state='done'] .phase-marker { color: var(--primary); background: var(--accent); }
.automation-phases [data-state='current'] { border-color: var(--task-tone); background: color-mix(in srgb, var(--task-tone) 6%, transparent); border-radius: 0 0 8px 8px; color: var(--foreground); }
.automation-phases [data-state='current'] .phase-marker { color: var(--task-tone); box-shadow: inset 0 0 0 1px currentColor; }
.automation-summary { display: flex; flex-wrap: wrap; gap: 6px 24px; margin-top: 14px; color: var(--text-secondary); font-size: 12px; }
.automation-summary p { margin: 0; }
.automation-note { display: flex; align-items: flex-start; gap: 8px; margin: 10px 0 0; font-size: 12px; line-height: 1.7; color: var(--muted-foreground); overflow-wrap: anywhere; }
.automation-note .app-icon { flex-shrink: 0; width: 15px; height: 15px; margin-top: 3px; }
.automation-note.needs-attention { color: var(--warning); }
.automation-note p { margin: 0; }
.automation-note ul { margin: 4px 0 0; padding-left: 18px; }
.automation-outputs { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 8px; }
.automation-outputs:not(:empty) { margin-top: 16px; }
.automation-output { display: flex; align-items: center; gap: 9px; min-width: 0; padding: 12px; border: 1px solid var(--border); border-radius: 10px; background: var(--input-surface); color: var(--text-secondary); font-size: 12px; text-decoration: none; transition: border-color 180ms, background-color 180ms; }
.automation-output span { flex: 1; }
.automation-output .app-icon { width: 16px; height: 16px; flex-shrink: 0; color: var(--info); }
.automation-output .app-icon:last-child { width: 12px; color: var(--muted-foreground); }
.automation-output:hover { border-color: var(--info); background: var(--card); }
.automation-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-top: 16px; padding-top: 14px; border-top: 1px solid var(--border); }
.task-output-enter-active { transition: opacity 200ms, transform 200ms; }
.task-output-enter-from { opacity: 0; transform: translateY(6px); }
@keyframes task-breathe { 50% { opacity: .45; } }
@media (max-width: 1100px) { .automation-phases { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
@media (max-width: 560px) { .automation-run { padding: 16px; } .automation-phases { grid-template-columns: repeat(2, minmax(0, 1fr)); } .automation-status { flex-basis: 100%; } .automation-outputs { grid-template-columns: minmax(0, 1fr); } }
@media (prefers-reduced-motion: reduce) { .automation-status-dot { animation: none !important; } .task-output-enter-active { transition: none; } .task-output-enter-from { transform: none; opacity: 1; } }
</style>
