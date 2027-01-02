<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { useRouter } from 'vue-router'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { displayPath } from '@/lib/displayPath'
import AppIcon from '../../components/AppIcon.vue'
import AudioPlayer from '../../components/AudioPlayer.vue'
import ConfirmAction from '../../components/ConfirmAction.vue'
import type { WritingVersion } from '../../types/ai'
import type { AudioFormat, AudioJob, AudioJobAction, AudioJobStatus, AudioJobView } from '../../types/audio'
import { chapterQuery, type Chapter } from '../../types/chapter'
import type { Asset } from '../../types/project'

const props = defineProps<{
  projectId: string
  chapterId: string | null
  title: string
  desktop: boolean
  busy: boolean
  operation: string
  activeTab: string
  audioMode: 'narration' | 'notebook'
  audioBrowser: AudioJobView['browser'] | null
  audioSourceKey: string
  audioFormat: AudioFormat
  documents: Asset[]
  selectedDocument: Asset | null
  sourceNotes: string
  chapter: Chapter | null
  selected: WritingVersion | null
  activeAudioJob: AudioJob | null
  otherActiveAudioJob: AudioJob | null
  shownAudioJob: AudioJob | null
  completedAudioId: string | null
  canStartAudio: boolean
  audioAssets: Asset[]
  clock: number
  audioConfirmation: { job: AudioJob; action: 'cancel' | 'confirm_notebook'; url?: string } | null
}>()

const emit = defineEmits<{
  'update:audioSourceKey': [value: string]
  'update:audioFormat': [value: AudioFormat]
  'update:audioMode': [value: 'narration' | 'notebook']
  addSourceDocument: []
  startAudio: []
  controlAudio: [job: AudioJob, action: AudioJobAction]
  confirmAudio: []
  cancelConfirmation: []
  importAudio: []
}>()

const router = useRouter()
const completedPlayer = ref<InstanceType<typeof AudioPlayer>>()

const liveAudioStatuses = new Set<AudioJobStatus>(['created', 'waiting_login', 'preparing', 'generating', 'downloading', 'importing'])
const audioStatusLabels: Record<AudioJobStatus, string> = {
  created: '等待接续', waiting_login: '等待 Google 登录', preparing: '准备 Notebook', generating: '正在生成',
  downloading: '正在下载', importing: '正在归档', succeeded: '音频已保存', waiting_user: '等待人工核对',
  paused: '已暂停跟进', failed: '任务失败', cancelled: '已停止跟进',
}
const audioStageLabels: Record<string, string> = {
  opening_site: '正在打开网站', awaiting_extension: '等待在应用内继续', login: '等待 Google 登录', creating_notebook: '正在创建笔记本',
  adding_source: '添加原书来源', source_processing: '等待来源处理', configuring_audio: '填写音频指导',
  submitting: '提交音频生成', generating: 'Gemini Notebook 正在生成音频', downloading: '获取音频下载',
  importing: '复制并登记音频', verify_remote: '等待人工核对远端任务', completed: '归档完成', error: '任务已停止',
}

function audioStatusLabel(job: AudioJob) { return audioStatusLabels[job.status] }
function audioStageLabel(job: AudioJob) { return audioStageLabels[job.stage] ?? job.stage }
function audioElapsed(job: AudioJob) {
  const started = Date.parse(job.submittedAt ?? job.createdAt)
  if (!Number.isFinite(started)) return '等待时间未知'
  const seconds = Math.max(0, Math.floor((props.clock - started) / 1000))
  if (seconds < 60) return `${seconds} 秒`
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} 分钟`
  return `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分钟`
}
function audioCheckedAt(job: AudioJob) { return job.lastCheckedAt ? new Date(job.lastCheckedAt).toLocaleString() : '尚未检查' }
function isLiveAudio(job: AudioJob) { return liveAudioStatuses.has(job.status) }
function canResumeAudio(job: AudioJob) {
  return ['paused', 'waiting_user', 'failed', 'cancelled'].includes(job.status)
    && (!props.activeAudioJob || props.activeAudioJob.id === job.id)
}
function needsDownloadRetry(job: AudioJob) { return job.status === 'waiting_user' && !!job.errorCode?.includes('download') }
async function playCompletedAudio() {
  emit('update:audioMode', 'notebook')
  await nextTick()
  completedPlayer.value?.$el.scrollIntoView?.({ block: 'center' })
  void completedPlayer.value?.play()
}
</script>

<template>
  <section
    v-show="audioMode === 'notebook'"
    class="panel editor-section"
    aria-labelledby="audio-automation-title"
  >
    <div class="result-heading">
      <h2 id="audio-automation-title">
        自动生成音频
      </h2>
      <Badge variant="secondary">
        Gemini Notebook
      </Badge>
    </div>
    <p class="muted">
      书引 AI 将在应用内打开网站，自动添加所选来源、填写指导、生成并下载音频。首次使用需完成 Google 登录，请保持应用运行。
    </p>
    <div
      v-if="audioBrowser && !audioBrowser.supported"
      class="error"
      role="alert"
    >
      <AppIcon name="info" />{{ audioBrowser.message || '当前平台暂不支持自动音频，请使用手动导入。' }}
    </div>
    <template v-else>
      <div class="audio-setup-grid">
        <div class="audio-setup-field">
          <label for="audio-source">本次原书来源</label>
          <Select
            :model-value="audioSourceKey"
            :disabled="busy || !!activeAudioJob"
            @update:model-value="emit('update:audioSourceKey', String($event ?? ''))"
          >
            <SelectTrigger
              id="audio-source"
              class="w-full bg-card *:data-[slot=select-value]:block *:data-[slot=select-value]:truncate"
              :title="selectedDocument?.originalName"
              aria-describedby="audio-source-hint"
            >
              <SelectValue placeholder="选择原书文件或资料文本" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem
                v-for="document in chapterId ? [] : documents"
                :key="document.id"
                :value="`asset:${document.id}`"
                :disabled="document.existsStatus !== 'available'"
              >
                {{ document.originalName }} · {{ document.existsStatus === 'available' ? '文件可用' : '文件已丢失' }}
              </SelectItem>
              <SelectItem
                v-if="!chapterId"
                value="text"
                :disabled="!sourceNotes.trim()"
              >
                书籍资料文本（用户提供，不标为完整原著）
              </SelectItem>
              <SelectItem
                v-if="chapterId"
                value="chapter"
              >
                {{ chapter?.title }} · 完整章节正文
              </SelectItem>
            </SelectContent>
          </Select>
          <p
            v-if="chapterId"
            id="audio-source-hint"
            class="muted"
          >
            将通过“复制的文字”上传本章。{{ selected?.sourceSnapshot?.content !== chapter?.content ? '所选版本使用此前保存的章节内容。' : '音频提示词与正文来自同一次章节创作。' }}
          </p>
          <p
            v-else-if="selectedDocument"
            id="audio-source-hint"
            class="muted file-path"
          >
            {{ displayPath(selectedDocument.filePath) }}
          </p>
          <p
            v-else-if="audioSourceKey === 'text' && sourceNotes.trim()"
            id="audio-source-hint"
            class="muted"
          >
            将使用「修改书籍资料」中保存的资料文本，不会标记为完整原著。
          </p>
          <p
            v-else
            id="audio-source-hint"
            class="muted"
          >
            还没有可选来源。请添加原书文件，或先在书籍资料中填写资料文本。
          </p>
          <Button
            v-if="!chapterId"
            type="button"
            variant="outline"
            :disabled="busy || !!activeAudioJob"
            @click="emit('addSourceDocument')"
          >
            <AppIcon name="plus" />添加原书文件
          </Button>
        </div>
        <div class="audio-setup-field">
          <label for="audio-format">Gemini Notebook 音频格式</label>
          <Select
            :model-value="audioFormat"
            :disabled="busy || !!activeAudioJob"
            @update:model-value="emit('update:audioFormat', $event as AudioFormat)"
          >
            <SelectTrigger
              id="audio-format"
              class="w-full bg-card"
              aria-describedby="audio-format-hint"
            >
              <SelectValue placeholder="选择格式" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="deep_dive">
                深入探索
              </SelectItem>
              <SelectItem value="brief">
                简报
              </SelectItem>
            </SelectContent>
          </Select>
          <p
            id="audio-format-hint"
            class="muted"
          >
            「深入探索」通常是双主持人；「简报」较短。网站实际档位和提示词只影响创作要求，不保证精确分钟或单人效果。
          </p>
        </div>
      </div>
      <div class="actions audio-start-actions">
        <Button
          id="start-audio-job"
          type="button"
          :disabled="!canStartAudio"
          @click="emit('startAudio')"
        >
          <AppIcon name="headphones" />开始生成音频
        </Button>
        <span class="muted">启动前会保存当前提示词，再冻结来源与版本。</span>
      </div>
    </template>
    <div
      v-if="otherActiveAudioJob"
      class="error"
      role="alert"
    >
      当前已有《{{ otherActiveAudioJob.projectTitle }}》的音频任务。完成或停止该任务后才能开始本书任务。
    </div>
  </section>
  <section class="panel editor-section audio-output">
    <article
      v-if="shownAudioJob"
      v-show="audioMode === 'notebook'"
      class="audio-task"
      aria-labelledby="audio-job-title"
    >
      <div class="audio-task-meta">
        <div>
          <div class="result-heading">
            <h3 id="audio-job-title">
              自动任务 · {{ shownAudioJob.projectTitle }}
            </h3>
            <Badge variant="secondary">
              {{ audioStatusLabel(shownAudioJob) }}
            </Badge>
          </div>
          <p class="muted">
            停留阶段：{{ audioStageLabel(shownAudioJob) }} · 任务创建于 {{ new Date(shownAudioJob.createdAt).toLocaleString() }}<span v-if="shownAudioJob.outputSize"> · 大小：{{ (shownAudioJob.outputSize / 1024 / 1024).toFixed(2) }} MB</span><span v-if="isLiveAudio(shownAudioJob)"> · 已等待 {{ audioElapsed(shownAudioJob) }} · 上次检查 {{ audioCheckedAt(shownAudioJob) }}</span>
          </p>
        </div>
        <div class="flex items-start gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            :disabled="busy"
            @click="emit('controlAudio', shownAudioJob, 'open_browser')"
          >
            查看网站
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            :disabled="busy || !audioBrowser?.supported"
            @click="emit('controlAudio', shownAudioJob, 'refresh_browser')"
          >
            刷新网站
          </Button>
        </div>
      </div>
      <p
        v-if="audioBrowser?.url && shownAudioJob.status !== 'succeeded'"
        class="muted break-all"
      >
        当前网站：{{ audioBrowser.url }}
      </p>
      <p
        v-if="shownAudioJob.status === 'waiting_login'"
        class="notice"
      >
        请在应用内网站窗口完成 Google 登录。完成后无需在网站手动点击生成，书引 AI 会继续跟进。
      </p>
      <p
        v-if="shownAudioJob.errorMessage"
        class="error"
        role="alert"
      >
        {{ displayPath(shownAudioJob.errorMessage) }}
      </p>
      <p
        v-if="shownAudioJob.status === 'waiting_user'"
        class="notice"
      >
        {{ needsDownloadRetry(shownAudioJob) ? '音频已生成，但下载或归档未完成。继续后会只重试当前任务的下载和归档。' : '远端状态需要人工核对。确认原笔记本后继续跟进，不会自动重复点击生成。' }}
      </p>
      <AudioPlayer
        v-if="completedAudioId"
        ref="completedPlayer"
        :project-id="projectId"
        :asset-id="completedAudioId"
        :title="shownAudioJob.projectTitle"
        :format="audioAssets.find(asset => asset.id === completedAudioId)?.originalName.split('.').pop()?.toUpperCase()"
        subtitle="已归档音频 · 本地原声"
        aria-label="已下载音频播放器"
        :disabled="activeTab !== 'audio' || audioMode !== 'notebook'"
      />
      <p
        v-if="shownAudioJob.status === 'cancelled'"
        class="notice"
      >
        已停止本地跟进，可点击“继续跟进”恢复原任务。Gemini Notebook 中已经提交的生成可能仍在继续。
      </p>
      <p
        v-if="shownAudioJob.status !== 'succeeded'"
        class="muted"
      >
        页面空白或报错时可刷新网站；仍无法加载可重新打开原笔记本（尚未创建时打开首页）。刷新会暂停正在执行的任务，核对页面后继续跟进。登录、验证码及地区限制请按网站提示处理。
      </p>
      <ConfirmAction
        v-if="audioConfirmation && audioConfirmation.job.id === shownAudioJob.id"
        :title="audioConfirmation.action === 'cancel' ? '确认停止跟进？' : '确认关联当前笔记本？'"
        :confirm-label="audioConfirmation.action === 'cancel' ? '确认停止跟进' : '确认关联并继续'"
        :destructive="false"
        :busy="busy"
        @confirm="emit('confirmAudio')"
        @cancel="emit('cancelConfirmation')"
      >
        <p v-if="audioConfirmation.action === 'cancel'">
          停止后可点击“继续跟进”恢复原任务。停止跟进不等于取消 Google 生成。
        </p>
        <template v-else>
          <p>原任务未保存笔记本地址。请确认此网站是要用于《{{ audioConfirmation.job.projectTitle }}》的空白笔记本。</p>
          <p class="muted break-all">
            {{ audioConfirmation.url }}
          </p>
          <p>确认后继续命名、添加来源和生成。网站必须明确显示 0 个来源且没有音频生成结果。</p>
        </template>
      </ConfirmAction>
      <div
        v-else-if="shownAudioJob.status !== 'succeeded'"
        class="actions wrap"
      >
        <Button
          v-if="canResumeAudio(shownAudioJob)"
          type="button"
          :disabled="busy"
          :aria-busy="busy && operation === 'resumeAudio'"
          @click="emit('controlAudio', shownAudioJob, 'resume')"
        >
          {{ busy && operation === 'resumeAudio' ? '正在继续…' : needsDownloadRetry(shownAudioJob) ? '重试下载并归档' : '继续跟进' }}
        </Button>
        <Button
          type="button"
          variant="outline"
          :disabled="busy || !audioBrowser?.supported"
          @click="emit('controlAudio', shownAudioJob, 'reopen_browser')"
        >
          重新打开
        </Button>
        <Button
          v-if="isLiveAudio(shownAudioJob)"
          type="button"
          variant="outline"
          :disabled="busy"
          @click="emit('controlAudio', shownAudioJob, 'pause')"
        >
          暂停跟进
        </Button>
        <Button
          v-if="shownAudioJob.status === 'failed'"
          type="button"
          variant="outline"
          :disabled="busy"
          @click="emit('controlAudio', shownAudioJob, 'cancel')"
        >
          停止跟进以允许新任务
        </Button>
        <Button
          v-else-if="shownAudioJob.status !== 'cancelled'"
          type="button"
          variant="outline"
          :disabled="busy"
          @click="emit('controlAudio', shownAudioJob, 'cancel')"
        >
          停止跟进
        </Button>
      </div>
    </article>
    <section
      class="audio-assets"
      aria-labelledby="audio-assets-title"
    >
      <div class="result-heading">
        <h2 id="audio-assets-title">
          音频成品与视频制作
        </h2>
        <Badge variant="secondary">
          {{ audioAssets.length }} 个音频
        </Badge>
      </div>
      <p class="muted">
        自动任务成功后，音频会出现在这里。也可手动导入外部音频，选择「制作 MG 视频」生成字幕与动画；外部剪辑工具导出的成片仍可在发布准备中关联。
      </p>
      <div class="actions wrap">
        <Button
          type="button"
          :disabled="!desktop || busy"
          @click="emit('importAudio')"
        >
          <AppIcon name="upload" />导入音频成品
        </Button>
      </div>
      <p
        v-if="!audioAssets.length"
        class="muted"
      >
        还没有音频成品。支持 MP3、M4A、WAV、AAC、FLAC 和 OGG。
      </p>
      <article
        v-for="asset in audioAssets"
        :key="asset.id"
        class="asset-row"
      >
        <h3>
          {{ asset.originalName }} <Badge variant="secondary">
            音频
          </Badge>
        </h3>
        <p class="file-path">
          {{ displayPath(asset.filePath) }}
        </p>
        <p :class="asset.existsStatus === 'available' ? 'muted' : 'error'">
          {{ asset.existsStatus === 'available' ? '文件可用' : '文件已丢失，请到发布准备页重新定位' }} · {{ (asset.fileSize / 1024 / 1024).toFixed(2) }} MB
        </p>
        <AudioPlayer
          v-if="asset.existsStatus === 'available' && asset.id !== completedAudioId"
          :project-id="projectId"
          :asset-id="asset.id"
          :title="title"
          :format="asset.originalName.split('.').pop()?.toUpperCase()"
          :subtitle="`${asset.originalName.split('.').pop()?.toUpperCase()} · ${(asset.fileSize / 1024 / 1024).toFixed(2)} MB · 本地原声`"
          :aria-label="`音频成品播放器：${asset.originalName}`"
          :disabled="activeTab !== 'audio'"
        />
        <div class="actions">
          <Button
            v-if="asset.id === completedAudioId"
            type="button"
            variant="outline"
            :disabled="asset.existsStatus !== 'available'"
            @click="playCompletedAudio"
          >
            <AppIcon name="headphones" />试听音频
          </Button>
          <Button
            type="button"
            variant="outline"
            :disabled="busy || asset.existsStatus !== 'available'"
            @click="router.push({ path: `/projects/${projectId}/video`, query: { ...chapterQuery(chapterId), audio: asset.id } })"
          >
            <AppIcon name="video" />制作 MG 视频
          </Button>
        </div>
      </article>
    </section>
  </section>
</template>
