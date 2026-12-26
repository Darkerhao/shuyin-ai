<script setup lang="ts">
import { Progress } from '@/components/ui/progress'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import AppIcon from '../../components/AppIcon.vue'
import { videoStages, videoStatusLabel, type VideoJob } from '../../types/video'

const props = defineProps<{ job: VideoJob; syncError?: string }>()
const now = ref(Date.now())
let clock: ReturnType<typeof globalThis.setInterval> | undefined
const active = computed(() => props.job.status === 'running')
const staticMode = computed(() => props.job.plan.mode === 'static')
const stateLabel = computed(() => props.job.stage === 'transcript_ready' && props.job.status === 'draft' ? '字幕已就绪' : videoStatusLabel(props.job))
const progress = computed(() => active.value && props.job.progress?.stage === props.job.stage ? props.job.progress : null)
const rendering = computed(() => active.value && ['rendering', 'previewing'].includes(props.job.stage))
const renderSteps = computed(() => [
  ...(!staticMode.value ? [{ phase: 'rendering_frames', label: '绘制画面', unit: 'frames' }] : []),
  { phase: 'preparing_subtitles', label: '准备字幕', unit: 'cues' },
  { phase: 'rendering_subtitles', label: '合成字幕', unit: 'seconds' },
  { phase: 'muxing_audio', label: '合入原声', unit: 'seconds' },
])
const audioPhases: Record<string, string> = { measuring_music: '分析背景音乐响度', mixing_music: '混合背景音乐与旁白', measuring_audio: '分析', normalizing_audio: '调整', checking_audio: '核对' }
const renderStep = computed(() => progress.value?.phase === 'checking_video' ? renderSteps.value.length : renderSteps.value.findIndex(item => item.phase === (audioPhases[progress.value?.phase ?? ''] ? 'muxing_audio' : progress.value?.phase)))
const steps = computed(() => staticMode.value ? ['原声字幕', '背景与样式', '确认字幕', '合成视频', '成片归档'] : props.job.plan.imageProviderId
  ? ['原声字幕', '细致水墨画', '确认画面', '合成原声字幕', '成片归档']
  : ['原声字幕', '动画分镜', '确认分镜', '画面渲染', '成片归档'])
const step = computed(() => {
  if (props.job.status === 'succeeded') return steps.value.length
  if (props.job.status === 'awaiting_confirmation') return 2
  return { preparing: 0, transcribing: 0, proofreading: 0, transcript_ready: 1, storyboard: 1, painting: 1, previewing: 2, rendering: 3, validating: 4, complete: 4 }[props.job.stage] ?? 0
})
const covered = computed(() => (props.job.plan.scenes.at(-1)?.last ?? -1) + 1)
const painted = computed(() => props.job.plan.scenes.filter(scene => scene.painting && scene.image).length)
const reviewed = computed(() => props.job.plan.subtitleReview?.completed ?? 0)
const percent = computed(() => {
  const p = progress.value
  const measured = p && rendering.value && ((audioPhases[p.phase] && p.unit === 'seconds') || renderSteps.value.some(item => item.phase === p.phase && (p.phase === 'rendering_frames' || item.unit === p.unit)))
  if (p && p.total > 0 && (props.job.stage === 'transcribing' || measured)) return Math.min(100, Math.max(0, Math.floor(p.completed / p.total * 100)))
  if (props.job.stage === 'storyboard' && props.job.plan.cues.length) return Math.min(100, Math.floor(covered.value / props.job.plan.cues.length * 100))
  if (props.job.stage === 'painting' && props.job.plan.scenes.length) return Math.floor(painted.value / props.job.plan.scenes.length * 100)
  if (props.job.stage === 'proofreading' && props.job.plan.cues.length) return Math.min(100, Math.floor(reviewed.value / props.job.plan.cues.length * 100))
  return null
})
const phaseCopy: Record<string, [string, string]> = {
  loading_model: ['正在唤醒本地语音模型', '模型在你的电脑上加载。准备好后，识别出的字幕会逐段出现在下方。'],
  decoding_audio: ['正在读取原声音频', '正在解码音频并定位人声，为逐句识别做准备。'],
  recognizing: ['正在听懂你的原声', '按原声时间轴逐段识别，字幕预览会随识别进展更新。'],
  finalizing_subtitles: ['正在整理字幕时间轴', '原声识别已结束，保存字幕后将由文本模型逐段校对，再编排动画分镜。'],
  checking_layout: ['正在检查每一镜的排版', '逐镜检查文字与图形，检查通过后开始绘制视频画面。'],
  rendering_thumbnails: ['正在生成分镜缩略图', '从本次真实绘图中截取，不使用另一套预览画面。'],
  rendering_frames: ['正在让分镜动起来', '按已完成的视频片段更新真实帧数，复用的缓存也会计入。画面就绪后，再合成字幕与原声。'],
  preparing_subtitles: ['正在准备每一句字幕', '画面已绘制完成，正在按原声时间轴生成字幕图层。下方显示已准备好的字幕数量。'],
  rendering_subtitles: ['正在把字幕放入画面', '正在逐帧合成字幕，进度跟随实际处理的视频位置更新。长视频需要一些时间，可在下方查看处理速度。'],
  measuring_music: ['正在分析背景音乐', '统一曲目响度，让配乐音量更容易控制。'],
  mixing_music: ['正在混合背景音乐与旁白', '按完整时间轴循环配乐并淡入淡出，试片与成片共用同一混音。'],
  measuring_audio: ['正在分析整段音量', '测量完整原声，为试片与成片确定一致的音量。原音频文件保持不变。'],
  normalizing_audio: ['正在调整人声音量', '自动提高偏轻的人声并控制峰值，保留语速和字幕时间轴。'],
  checking_audio: ['正在核对输出音量', '检查编码后的音轨，确认峰值合适后再合入画面。'],
  muxing_audio: ['正在把原声合入画面', '字幕已合成，正在合入原声音轨并写入视频文件。完成后还会检查并归档成片。'],
  checking_video: ['正在核对成片', '检查视频尺寸、时长与音轨，准备保存成片。'],
}
const copy = computed<[string, string]>(() => {
  const job = props.job
  if (staticMode.value) {
    if (job.status === 'awaiting_confirmation') return job.preview
      ? ['试片已就绪，完整视频尚未生成', '检查背景、字号与原声同步；修改后重新试片，再生成完整视频。']
      : ['字幕与画面设置已就绪', '检查字幕和背景，调整字号与位置后即可生成试片或完整视频，无需分镜。']
    if (job.status === 'failed') return ['这一步没有完成', `停在「${videoStages[job.stage] || job.stage}」。已保存的字幕与画面设置保留，可检查原因后继续。`]
    if (job.status === 'cancelled') return ['制作已停止', '已保存的字幕与画面设置保留，可继续准备或重新生成。']
    if (job.stage === 'transcribing' && job.sourceSubtitleId) return ['正在读取已有字幕', '校验字幕时间码，完成后即可调整背景与字号，不调用分镜模型。']
    if (job.stage === 'rendering' && !progress.value?.phase) return ['正在准备静态画面', '检查背景与全部字幕排版，然后合成视频和原声。']
    if (progress.value?.phase === 'checking_layout') return ['正在检查字幕排版', '使用实际字体检查全部字幕是否能放入两行，字号不会自动缩小。']
    if (progress.value?.phase === 'finalizing_subtitles') return ['正在整理字幕时间轴', '保存字幕后即可确认背景和字号；AI 校对由你主动选择。']
  }
  if (job.stage === 'transcript_ready' && job.status === 'draft') return ['字幕校对已完成', '自动流程将先校核发布材料、导出三尺寸封面，再继续本任务生成分镜，无需重复识别音频。']
  if (job.status === 'awaiting_confirmation' && job.preview) return ['试片已就绪，完整视频尚未生成', '请播放片段并检查分镜；修改后重新试片，最后再确认完整视频。']
  if (job.status === 'awaiting_confirmation' && job.plan.imageProviderId) return painted.value === job.plan.scenes.length && painted.value > 0
    ? ['水墨画作已就绪，等你过目', '本次字幕、画面描述与逐镜画作已保存。请检查画面、试听原声并生成试片，再确认成片。']
    : ['水墨画面需要继续准备', '保存画面修改后，点击继续准备，只绘制尚未完成的镜头。全部画作就绪后可以生成试片或成片。']
  if (job.status === 'awaiting_confirmation') return ['分镜已就绪，等你过目', '字幕与动画分镜已保存。向下校对，确认后再开始制作视频。']
  if (job.status === 'succeeded') return ['你的原声，已有了画面', '成片和字幕已保存，可在下方播放，或选用到发布准备。']
  if (job.status === 'failed') return ['这一步没有完成', `停在「${videoStages[job.stage] || job.stage}」。已保存的字幕与分镜保留，可检查原因后继续。`]
  if (job.status === 'cancelled') return ['制作已停止', '已保存的字幕与分镜保留，需要时可继续准备或重新确认制作。']
  if (job.status === 'draft') return ['准备好，再开始', '选好音频和字幕来源，即可开始制作。']
  if (job.stage === 'transcribing' && job.sourceSubtitleId) return ['正在读取已有字幕', '校验字幕内容与时间码后，将由文本模型逐段校对，再编排动画分镜。']
  if (job.stage === 'proofreading') return ['正在逐段校对原声字幕', '参考音频提示词的开场与结尾，结合上下文检查正文错别字、人名和术语。保留原时间码，不确定的文字留待试听。']
  const phase = progress.value?.phase
  if (job.stage === 'previewing') return ['正在制作原声试片', `${phase === 'checking_video' ? '正在核对试片' : phaseCopy[phase ?? '']?.[0] || '正在准备绘制环境'}。仅预览所选片段，不重新识别字幕，不登记为正式成片。`]
  if (phase && phaseCopy[phase]) return phaseCopy[phase]
  if (job.stage === 'transcribing') return ['正在准备原声识别', '本地语音模型正在准备，首段字幕返回后会在这里实时显示。']
  if (job.stage === 'storyboard') return ['正在把文字编排成画面', '按批次生成动画分镜，完成的分镜会持续保存。全部就绪后交给你确认。']
  if (job.stage === 'painting') return ['正在逐镜绘制精细水墨画', '依据实际旁白与画面描述生成完整画作。每完成一张立即保存，失败或停止后可以从未完成的画面继续。']
  if (job.stage === 'rendering') return ['正在准备视频画面', '正在启动绘制环境，随后逐镜检查排版、绘制画面并合入原声。']
  if (job.stage === 'validating') return ['正在为成片收尾', '核对视频与字幕，登记到本书素材后即可播放。']
  return ['正在准备这次创作', '检查原声音频与运行环境，随后开始制作。']
})
function time(seconds: number) {
  const value = Math.max(0, Math.floor(seconds))
  return `${String(Math.floor(value / 60)).padStart(2, '0')}:${String(value % 60).padStart(2, '0')}`
}
const elapsed = computed(() => progress.value?.startedAt ? time((now.value - progress.value.startedAt) / 1000) : '')
const feedbackAge = computed(() => progress.value?.updatedAt ? Math.max(0, Math.floor((now.value - progress.value.updatedAt) / 1000)) : null)
const feedbackTime = computed(() => feedbackAge.value === null ? '' : feedbackAge.value < 2 ? '刚刚更新' : feedbackAge.value < 60 ? `${feedbackAge.value} 秒前` : `${Math.floor(feedbackAge.value / 60)} 分钟前`)
const fresh = computed(() => !props.syncError && (feedbackAge.value === null || feedbackAge.value < 15))
const speed = computed(() => {
  const p = progress.value
  return fresh.value && p?.unit === 'seconds' && p.speed && Number.isFinite(p.speed) && p.speed > 0 ? `${p.speed.toFixed(2)}×` : ''
})
const cueCount = computed(() => progress.value?.cueCount || props.job.plan.cues.length)
const previewCues = computed(() => props.job.stage === 'proofreading' ? props.job.plan.cues.slice(Math.max(0, reviewed.value - 3), reviewed.value) : progress.value?.preview.length ? progress.value.preview : props.job.plan.cues.slice(-3))
const previewScenes = computed(() => props.job.plan.scenes.slice(-2))
const measure = computed(() => {
  if (props.job.stage === 'transcribing' && progress.value?.total) return `已识别 ${time(progress.value.completed)} / ${time(progress.value.total)}`
  if (['rendering', 'previewing'].includes(props.job.stage) && progress.value?.phase === 'rendering_frames' && progress.value.total) return `已绘制 ${progress.value.completed.toLocaleString('zh-CN')} / ${progress.value.total.toLocaleString('zh-CN')} 帧`
  if (rendering.value && progress.value?.total) {
    const p = progress.value
    if (p.phase === 'preparing_subtitles' && p.unit === 'cues') return `已准备 ${p.completed} / ${p.total} 条字幕`
    if (audioPhases[p.phase] && p.unit === 'seconds') return `已${audioPhases[p.phase]} ${time(p.completed)} / ${time(p.total)}`
    if (p.unit === 'seconds' && ['rendering_subtitles', 'muxing_audio'].includes(p.phase)) return `已${p.phase === 'rendering_subtitles' ? '合成' : '合入'} ${time(p.completed)} / ${time(p.total)}`
  }
  if (props.job.stage === 'storyboard' && props.job.plan.cues.length) return `已编排 ${covered.value} / ${props.job.plan.cues.length} 条字幕`
  if (props.job.stage === 'painting') return `已保存 ${painted.value} / ${props.job.plan.scenes.length} 张水墨画作`
  if (props.job.stage === 'proofreading' && props.job.plan.cues.length) return `已校对 ${reviewed.value} / ${props.job.plan.cues.length} 条字幕`
  return phaseCopy[progress.value?.phase ?? '']?.[0] ?? videoStages[props.job.stage] ?? props.job.stage
})
watch(active, value => {
  if (clock) globalThis.clearInterval(clock)
  now.value = Date.now()
  if (value) clock = globalThis.setInterval(() => { now.value = Date.now() }, 1000)
}, { immediate: true })
onBeforeUnmount(() => { if (clock) globalThis.clearInterval(clock) })
</script>

<template>
  <div
    class="creation-progress grid min-w-0 grid-cols-1 gap-5 font-sans"
    :class="{ 'is-animating': active && fresh }"
    :style="{ '--progress-tone': ['succeeded', 'awaiting_confirmation'].includes(job.status) ? 'var(--primary)' : job.status === 'failed' ? 'var(--destructive)' : ['cancelled', 'draft'].includes(job.status) ? 'var(--muted-foreground)' : 'var(--video-accent)' }"
    :data-status="job.status"
  >
    <div class="flex flex-wrap items-center gap-4 min-w-0 max-[520px]:grid max-[520px]:grid-cols-[48px_minmax(0,1fr)] max-[520px]:gap-3">
      <div
        class="grid size-12 shrink-0 place-items-center rounded-lg border border-[color-mix(in_srgb,var(--progress-tone)_35%,transparent)] bg-[color-mix(in_srgb,var(--progress-tone)_10%,transparent)] text-[var(--progress-tone)] max-[520px]:col-start-1 max-[520px]:row-start-1"
        aria-hidden="true"
      >
        <strong
          v-if="active && percent !== null"
          class="emblem-value text-base font-extrabold tabular-nums"
        >{{ percent }}<small class="text-[length:inherit]">%</small></strong>
        <AppIcon
          v-else
          class="size-6"
          :name="job.status === 'succeeded' ? 'check' : job.status === 'failed' ? 'info' : job.status === 'awaiting_confirmation' ? 'pen' : ['rendering', 'previewing'].includes(job.stage) ? 'video' : 'headphones'"
        />
      </div>
      <div class="min-w-0 flex-1 max-[520px]:col-span-full max-[520px]:row-start-2">
        <span class="inline-flex items-center gap-2 text-xs font-bold text-[var(--progress-tone)]"><span
          class="size-2 rounded-full bg-current"
          :class="{ 'progress-dot': active && fresh }"
        />{{ stateLabel }}</span>
        <div
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          <h3 class="mt-1 mb-0.5 font-sans text-xl leading-7 font-bold text-foreground">
            {{ copy[0] }}
          </h3>
          <p class="m-0 text-xs leading-[1.65] text-muted-foreground">
            {{ copy[1] }}
          </p>
        </div>
      </div>
      <span
        v-if="active && elapsed"
        class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-md border border-border bg-input-surface px-3 py-1.5 text-xs text-muted-foreground max-[1100px]:ml-16 max-[520px]:col-start-2 max-[520px]:row-start-1 max-[520px]:m-0 max-[520px]:justify-self-end max-[520px]:p-2"
        aria-label="本次执行已用时间"
      ><AppIcon
        name="clock"
        class="size-3.5 max-[520px]:hidden"
      />已用 <strong class="font-bold tabular-nums text-foreground">{{ elapsed }}</strong></span>
    </div>

    <ol
      class="m-0 grid list-none grid-cols-2 gap-2 border-t border-border p-0 pt-2 min-[701px]:grid-cols-5"
      aria-label="视频制作流程"
    >
      <li
        v-for="(label, index) in steps"
        :key="label"
        class="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] content-start items-center gap-x-2 gap-y-1 rounded-t-md border-b-2 p-2.5 text-xs font-semibold max-[520px]:p-2"
        :class="index < step
          ? 'is-done border-[color-mix(in_srgb,var(--primary)_30%,transparent)] bg-accent text-primary'
          : index === step
            ? 'is-current border-[color-mix(in_srgb,var(--progress-tone)_40%,transparent)] bg-[color-mix(in_srgb,var(--progress-tone)_10%,var(--card))] text-[var(--progress-tone)]'
            : 'border-border text-muted-foreground'"
        :aria-current="index === step ? 'step' : undefined"
      >
        <span class="flex items-center text-[11px] tabular-nums"><AppIcon
          v-if="index < step"
          name="check"
          class="size-3.5"
        /><span v-else>{{ String(index + 1).padStart(2, '0') }}</span></span>
        <span>{{ label }}</span><small
          class="col-span-full text-xs font-normal"
          :class="index === step ? 'text-[var(--progress-tone)]' : 'text-muted-foreground'"
        >{{ index < step ? '已完成' : index === step ? (job.status === 'awaiting_confirmation' ? '待你确认' : active ? '进行中' : stateLabel) : '待进行' }}</small>
      </li>
    </ol>

    <div
      v-if="active"
      :class="rendering ? 'rounded-lg border border-border bg-terminal/70 p-4' : undefined"
    >
      <div class="mb-2 flex flex-wrap justify-between gap-x-3 gap-y-1.5 text-xs tabular-nums text-[var(--text-secondary)]">
        <span>{{ measure }}</span><strong class="font-bold text-[var(--progress-tone)]">{{ percent === null ? '正在进行' : `本阶段 ${percent}%` }}</strong>
      </div>
      <Progress
        :key="progress?.phase || job.stage"
        :model-value="percent"
        class="stage-progress-track h-2 border border-border bg-terminal"
        :aria-label="videoStages[job.stage] || '视频制作'"
        :aria-valuetext="percent === null ? '正在进行，暂无可量化进度' : measure"
      />
      <template v-if="rendering">
        <div class="mt-3 flex flex-wrap items-center gap-x-6 gap-y-2 text-xs text-muted-foreground">
          <span
            v-if="speed"
            class="render-speed inline-flex items-center gap-1.5"
          ><AppIcon
            name="video"
            class="size-3.5"
          />处理速度 <strong class="font-semibold tabular-nums text-foreground">{{ speed }}</strong><small class="text-[length:inherit]">倍速</small></span>
          <span
            v-if="feedbackTime"
            class="inline-flex items-center gap-1.5"
          ><span
            class="size-[5px] rounded-full"
            :class="fresh ? 'bg-primary' : 'bg-muted-foreground'"
          />进度更新 <strong class="font-semibold tabular-nums text-foreground">{{ feedbackTime }}</strong></span>
          <span
            v-if="feedbackAge !== null && feedbackAge >= 15 && !syncError"
            class="inline-flex items-center gap-1.5 text-warning"
          >等待新的进度反馈</span>
          <span
            v-if="!speed && !feedbackTime"
            class="inline-flex items-center gap-1.5"
          >进度随实际处理更新</span>
        </div>
        <ol
          class="m-0 mt-4 grid list-none grid-cols-1 gap-3 border-t border-border p-0 pt-4 min-[521px]:grid-cols-2 min-[701px]:grid-cols-4"
          aria-label="渲染步骤"
        >
          <li
            v-for="(item, index) in renderSteps"
            :key="item.phase"
            class="flex min-w-0 items-center gap-2 text-xs"
            :class="index < renderStep ? 'text-primary' : index === renderStep ? 'text-[var(--progress-tone)]' : 'text-muted-foreground'"
            :data-state="index < renderStep ? 'done' : index === renderStep ? 'current' : 'pending'"
            :aria-current="index === renderStep ? 'step' : undefined"
          >
            <span
              class="grid size-6 shrink-0 place-items-center rounded-md border text-[10px]"
              :class="index === renderStep ? 'border-[var(--progress-tone)] bg-[var(--video-surface)]' : 'border-input'"
            ><AppIcon
              v-if="index < renderStep"
              name="check"
              class="size-[13px]"
            /><span v-else>{{ index + 1 }}</span></span>
            <span>{{ item.label }}<small class="mt-0.5 block text-xs">{{ index < renderStep ? '已完成' : index === renderStep ? '进行中' : '待进行' }}</small></span>
          </li>
        </ol>
      </template>
    </div>

    <slot />
    <div class="grid grid-cols-1 gap-3">
      <div class="output-summary grid min-w-0 grid-cols-1 items-center gap-3 rounded-lg border border-border bg-input-surface/70 px-4 py-3.5 min-[521px]:grid-cols-3 min-[701px]:grid-cols-[auto_repeat(3,minmax(0,1fr))] min-[701px]:gap-4">
        <span class="text-xs font-bold text-muted-foreground max-[700px]:col-span-full">这次创作</span>
        <div class="flex flex-wrap items-baseline gap-x-2 gap-y-1">
          <strong class="text-base font-semibold tabular-nums">{{ job.plan.duration ? time(job.plan.duration) : '读取中' }}</strong><span class="text-xs text-muted-foreground">原声时长</span>
        </div>
        <div class="flex flex-wrap items-baseline gap-x-2 gap-y-1">
          <strong class="text-base font-semibold tabular-nums text-info">{{ cueCount || '待识别' }}<small
            v-if="cueCount"
            class="text-xs font-normal"
          > 条</small></strong><span class="text-xs text-muted-foreground">{{ progress?.cueCount ? '已识别字幕' : '已保存字幕' }}</span>
        </div>
        <div
          v-if="!staticMode"
          class="flex flex-wrap items-baseline gap-x-2 gap-y-1"
        >
          <strong class="text-base font-semibold tabular-nums text-primary">{{ job.plan.scenes.length || '待编排' }}<small
            v-if="job.plan.scenes.length"
            class="text-xs font-normal"
          > 镜</small></strong><span class="text-xs text-muted-foreground">已保存分镜</span>
        </div>
      </div>
      <div
        v-if="job.status !== 'succeeded'"
        class="output-preview min-w-0 rounded-lg border border-border bg-input-surface/70 px-4 py-3.5"
      >
        <template v-if="previewScenes.length">
          <div class="mb-2.5 flex flex-wrap items-center gap-1.5 border-b border-border pb-2 text-xs font-bold text-info">
            <AppIcon
              name="video"
              class="size-[15px]"
            /><span>最近完成的分镜</span><small class="ml-auto text-xs font-normal text-muted-foreground">已保存</small>
          </div>
          <div class="grid grid-cols-1 gap-2 min-[701px]:grid-cols-2">
            <article
              v-for="(scene, index) in previewScenes"
              :key="scene.first"
              class="flex min-w-0 items-start gap-3 rounded-lg border border-border bg-card/70 px-3 py-2.5"
            >
              <span class="shrink-0 rounded bg-secondary px-2 py-0.5 text-xs font-bold text-[var(--video-accent)]">{{ String(job.plan.scenes.length - previewScenes.length + index + 1).padStart(2, '0') }}</span>
              <div class="min-w-0">
                <strong class="break-words text-xs font-bold">{{ scene.title }}</strong><p class="m-0 mt-1 break-words text-xs text-muted-foreground">
                  {{ scene.beats?.map(beat => beat.label).join(' · ') || scene.labels?.join(' · ') }}
                </p>
              </div>
            </article>
          </div>
        </template>
        <template v-else-if="previewCues.length">
          <div class="mb-2.5 flex flex-wrap items-center gap-1.5 border-b border-border pb-2 text-xs font-bold text-info">
            <AppIcon
              name="headphones"
              class="size-[15px]"
            /><span>{{ job.stage === 'proofreading' ? '最近校对的字幕' : progress?.preview.length ? '实时字幕预览' : '已保存字幕预览' }}</span><small class="ml-auto text-xs font-normal text-muted-foreground">{{ job.plan.subtitleReview ? '仍需试听核对' : '待校对' }}</small>
          </div>
          <ol class="m-0 grid list-none gap-2 p-0">
            <li
              v-for="cue in previewCues"
              :key="`${cue.start}-${cue.end}`"
              class="flex gap-2.5 rounded-md border border-border bg-input-surface/60 p-1.5 text-xs leading-[1.65]"
            >
              <time class="shrink-0 font-bold tabular-nums text-[var(--video-accent)]">{{ time(cue.start) }}</time><span class="break-words">{{ cue.text }}</span>
            </li>
          </ol>
        </template>
        <div
          v-else
          class="grid min-h-[125px] content-center justify-items-center gap-2 text-center text-muted-foreground"
        >
          <AppIcon
            name="headphones"
            class="size-6"
          /><strong class="text-xs font-medium">让每一句原声，慢慢成为画面</strong><p class="m-0 text-xs">
            {{ job.stage === 'proofreading' ? '首批校对完成并保存后，将在这里展示。' : '首段字幕识别出来后，将在这里实时呈现。' }}
          </p>
        </div>
      </div>
    </div>
    <p
      v-if="syncError"
      class="m-0 flex items-start gap-2 text-xs leading-[1.7] text-warning"
      role="status"
    >
      <AppIcon
        name="info"
        class="mt-0.5 size-3.5"
      />进度暂未同步，正在重试连接。当前展示上次读取的进度。
    </p>
    <p
      v-else-if="active"
      class="m-0 flex items-start gap-2 text-xs leading-[1.7] text-muted-foreground"
    >
      <AppIcon
        name="shield"
        class="mt-0.5 size-3.5"
      />可离开本页，任务会在后台继续。请保持应用开启；关闭后需手动重试。
    </p>
    <div
      v-if="job.error"
      class="rounded-lg border border-destructive/30 bg-[var(--error-surface)] px-4 py-3.5 text-xs text-destructive"
      role="alert"
    >
      <strong class="flex items-center gap-2"><AppIcon name="info" />错误详情</strong>
      <p class="m-0 mt-2.5 whitespace-pre-wrap break-words">
        {{ job.error }}
      </p>
    </div>
    <div
      v-if="$slots.actions"
      class="border-t border-border pt-4"
    >
      <slot name="actions" />
    </div>
  </div>
</template>

<style scoped>
.is-animating .progress-dot { animation: progress-pulse 2s ease-in-out infinite; }
.creation-progress:not(.is-animating) .stage-progress-track :deep([data-state='indeterminate']) { animation-play-state: paused; }
@keyframes progress-pulse { 50% { opacity: .4; } }
@media (prefers-reduced-motion: reduce) { .progress-dot { animation: none; } }
</style>
