<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from '../../components/AppIcon.vue'
import AudioPlayer from '../../components/AudioPlayer.vue'
import VideoMusicSettings from '../../components/VideoMusicSettings.vue'
import VideoThemePicker from '../../components/VideoThemePicker.vue'
import type { ModelProvider } from '../../types/ai'
import type { Asset } from '../../types/project'
import type { BackgroundMusic, StaticVideoConfig, VideoMode, VideoSettings, videoThemes } from '../../types/video'
import VideoEnvironmentCheck from './VideoEnvironmentCheck.vue'
import VideoStaticSettings from './VideoStaticSettings.vue'

const runtimeFields: { key: keyof VideoSettings; label: string; directory: boolean; hint: string }[] = [
  { key: 'engineRoot', label: 'Frametell 引擎目录', directory: true, hint: '选择 whiteboard-teacher-video 内的 engine，当前适配 0.7.3。' },
  { key: 'nodePath', label: 'Node 程序', directory: false, hint: '选择 Node.js 24.13.1 或更新的 24.x LTS（推荐 24.22.2）的 node.exe，避免旧版中文路径崩溃。' },
  { key: 'pythonPath', label: '字幕识别程序', directory: false, hint: '选择已安装 faster-whisper 1.2.1 的环境内 python.exe。使用已有 SRT 时不需要。' },
  { key: 'modelPath', label: '本地语音模型目录', directory: true, hint: '选择包含 model.bin 的多语言 small 模型。不会隐式下载模型。' },
]

defineProps<{
  projectId: string
  chapterId: string | null
  title: string
  hasJobs: boolean
  busy: boolean
  running: boolean
  mode: VideoMode
  audioId: string
  providerId: string
  theme: keyof typeof videoThemes
  subtitleId: string
  audios: Asset[]
  providers: ModelProvider[]
  subtitles: Asset[]
  assets: Asset[]
  musicAssets: Asset[]
  newStaticConfig: StaticVideoConfig
  newBackgroundMusic: BackgroundMusic | null
  createBlockReason: string
  config: VideoSettings
  configDirty: boolean
  hasExistingSubtitles: boolean
}>()

const emit = defineEmits<{
  'update:mode': [value: VideoMode]
  'update:audioId': [value: string]
  'update:providerId': [value: string]
  'update:theme': [value: keyof typeof videoThemes]
  'update:subtitleId': [value: string]
  'update:newStaticConfig': [value: StaticVideoConfig]
  'update:newBackgroundMusic': [value: BackgroundMusic | null]
  importSubtitle: []
  refreshImages: []
  refreshMusic: []
  imageWorking: [value: boolean]
  musicWorking: [value: boolean]
  environmentWorking: [value: boolean]
  create: []
  patchConfig: [patch: Partial<VideoSettings>]
  applyConfig: [value: VideoSettings]
  choosePath: [key: keyof VideoSettings, directory: boolean]
  saveConfig: []
  resetConfig: []
}>()
</script>

<template>
  <Collapsible
    v-slot="{ open: setupOpen }"
    class="rounded-lg border border-border bg-card p-0 shadow-[var(--panel-shadow)]"
    :default-open="!hasJobs"
    :disabled="busy"
    :unmount-on-hide="false"
  >
    <CollapsibleTrigger class="disclosure-trigger video-setup-trigger flex w-full items-center gap-3.5 px-6 py-[18px] text-left hover:bg-accent max-[520px]:p-4">
      <AppIcon
        name="headphones"
        class="size-[22px] text-[var(--video-accent)]"
      />
      <span class="grid min-w-0 flex-1 gap-1">
        <span class="flex items-center border-0 p-0 text-base font-semibold leading-6 text-foreground">制作设置</span>
        <span class="muted">{{ hasJobs ? '音频、制作方式与运行环境；从原声制作另一版视频。' : '选择原声与制作方式，开始制作第一支视频。' }}</span>
      </span>
      <AppIcon name="chevron" />
    </CollapsibleTrigger>
    <CollapsibleContent class="video-inputs grid min-w-0 grid-cols-1 gap-5 border-t border-border p-6 data-[state=closed]:border-0 data-[state=closed]:p-0 max-[520px]:p-4">
      <p class="muted leading-4">
        横屏 1920 × 1080 · 24 fps · {{ mode === 'static' ? '单张背景图配原声和字幕，可套用典藏蓝金版式。' : '按实际字幕编排分镜，以所选画面风格绘制，全程使用原声音频与字幕时间轴。' }}
      </p>
      <div class="grid grid-cols-2 gap-x-4 gap-y-5 max-[980px]:grid-cols-1">
        <div class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
          <label for="video-mode">制作方式</label>
          <Select
            :model-value="mode"
            :disabled="running || busy"
            @update:model-value="emit('update:mode', $event as VideoMode)"
          >
            <SelectTrigger id="video-mode">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="animation">
                动画视频
              </SelectItem><SelectItem value="static">
                静态图文
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
          <label for="video-audio">制作音频</label><Select
            :model-value="audioId"
            :disabled="running || busy"
            @update:model-value="emit('update:audioId', String($event ?? ''))"
          >
            <SelectTrigger
              id="video-audio"
              class="w-full min-w-0"
            >
              <SelectValue placeholder="选择本书音频" />
            </SelectTrigger><SelectContent>
              <SelectItem
                v-for="asset in audios"
                :key="asset.id"
                :value="asset.id"
              >
                {{ asset.originalName }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
          <label for="video-provider">{{ mode === 'static' ? 'AI 字幕校对模型（可选）' : '字幕校对与分镜模型' }}</label><Select
            :model-value="providerId"
            :disabled="running || busy"
            @update:model-value="emit('update:providerId', String($event ?? ''))"
          >
            <SelectTrigger
              id="video-provider"
              class="w-full min-w-0"
            >
              <SelectValue placeholder="选择已启用的文本模型" />
            </SelectTrigger><SelectContent>
              <SelectItem
                v-for="provider in providers"
                :key="provider.id"
                :value="provider.id"
              >
                {{ provider.name }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div
          v-if="mode !== 'static'"
          class="col-span-full grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]"
        >
          <label for="video-theme">新视频主题</label>
          <VideoThemePicker
            id="video-theme"
            :model-value="theme"
            :disabled="running || busy"
            @update:model-value="emit('update:theme', $event)"
          />
        </div>
        <div class="col-span-full grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
          <label for="video-subtitle-source">字幕来源</label><Select
            :model-value="subtitleId"
            :disabled="running || busy"
            @update:model-value="emit('update:subtitleId', String($event ?? 'auto'))"
          >
            <SelectTrigger
              id="video-subtitle-source"
              class="w-full min-w-0"
            >
              <SelectValue />
            </SelectTrigger><SelectContent>
              <SelectItem value="auto">
                从原声自动识别
              </SelectItem><SelectItem
                v-for="asset in subtitles"
                :key="asset.id"
                :value="asset.id"
              >
                {{ asset.originalName }}
              </SelectItem>
            </SelectContent>
          </Select><p class="muted">
            使用已有字幕不需要语音模型；导入后会按完整音频时间轴校验。
          </p>
          <Button
            variant="outline"
            :disabled="running || busy"
            @click="emit('importSubtitle')"
          >
            导入 SRT 字幕
          </Button>
        </div>
      </div>
      <VideoStaticSettings
        v-if="mode === 'static'"
        :model-value="newStaticConfig"
        prefix="new-static"
        :project-id="projectId"
        :chapter-id="chapterId"
        :assets="assets"
        :disabled="running || busy"
        @update:model-value="emit('update:newStaticConfig', $event)"
        @refresh-assets="emit('refreshImages')"
        @working="emit('imageWorking', $event)"
      />
      <VideoMusicSettings
        :model-value="newBackgroundMusic"
        prefix="new"
        :project-id="projectId"
        :chapter-id="chapterId"
        :assets="musicAssets"
        :disabled="running || busy"
        @update:model-value="emit('update:newBackgroundMusic', $event)"
        @refresh-assets="emit('refreshMusic')"
        @working="emit('musicWorking', $event)"
      />
      <AudioPlayer
        v-if="audioId && setupOpen"
        :project-id="projectId"
        :asset-id="audioId"
        :title="title"
        :format="audios.find(asset => asset.id === audioId)?.originalName.split('.').pop()?.toUpperCase()"
        subtitle="制作原声 · 本地音频"
        aria-label="所选原声音频"
      />
      <p
        v-if="!audios.length"
        class="notice"
      >
        尚无可用音频。请先在音频制作中生成或导入成品。
      </p>
      <p
        v-if="!providers.length && mode !== 'static'"
        class="notice"
      >
        请先在模型设置中配置可用的文本模型，用于字幕校对和生成分镜。
      </p>
      <Button
        class="video-primary-action h-9 min-h-9 w-full rounded-md border-0 bg-primary px-5 font-semibold text-primary-foreground hover:enabled:brightness-95"
        :disabled="busy || !!createBlockReason"
        @click="emit('create')"
      >
        <AppIcon name="bolt" />{{ mode === 'static' ? '准备字幕' : '生成字幕与分镜' }}
      </Button>
      <p
        v-if="createBlockReason"
        class="muted video-block-reason -mt-3 text-warning"
      >
        {{ createBlockReason }}
      </p>
      <Collapsible
        class="overflow-hidden rounded-lg border border-border bg-[color-mix(in_srgb,var(--input-surface)_75%,transparent)] p-0"
        :default-open="!config.engineRoot || !config.nodePath"
        :unmount-on-hide="false"
      >
        <CollapsibleTrigger class="disclosure-trigger video-runtime-trigger flex w-full items-center justify-between gap-4 p-5 text-left hover:bg-secondary/40 max-[520px]:p-4">
          <span class="grid min-w-0 gap-1">
            <span class="flex items-center border-l-[3px] border-l-info pl-3 text-sm font-semibold leading-6 text-foreground">视频运行环境 · 首次使用时配置</span>
            <span class="muted pl-[15px] text-xs max-[520px]:hidden">配置本机引擎、Node、字幕识别程序与语音模型路径，保存后可一键检查。</span>
          </span>
          <AppIcon name="chevron" />
        </CollapsibleTrigger>
        <CollapsibleContent class="grid gap-5 border-t border-border px-6 pt-5 pb-6 data-[state=closed]:border-0 data-[state=closed]:p-0 max-[520px]:p-4">
          <div class="grid grid-cols-2 gap-x-4 gap-y-5 max-[980px]:grid-cols-1">
            <div
              v-for="field in runtimeFields"
              :key="field.key"
              class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_.muted]:text-xs [&_.muted]:leading-[1.65]"
            >
              <label :for="`video-${field.key}`">{{ field.label }}</label><div class="flex min-w-0 gap-2">
                <Input
                  :id="`video-${field.key}`"
                  :model-value="config[field.key]"
                  class="min-w-0"
                  :disabled="busy || running"
                  :aria-describedby="`hint-${field.key}`"
                  @update:model-value="emit('patchConfig', { [field.key]: String($event) })"
                /><Button
                  variant="outline"
                  :disabled="busy || running"
                  :aria-label="`选择${field.label}`"
                  @click="emit('choosePath', field.key, field.directory)"
                >
                  选择
                </Button>
              </div><p
                :id="`hint-${field.key}`"
                class="muted"
              >
                {{ field.hint }}
              </p>
            </div>
          </div>
          <div class="actions">
            <Button
              :disabled="busy || running"
              @click="emit('saveConfig')"
            >
              保存运行环境
            </Button><Button
              variant="ghost"
              :disabled="busy || !configDirty"
              @click="emit('resetConfig')"
            >
              还原配置
            </Button>
          </div>
          <VideoEnvironmentCheck
            :settings="config"
            :video-mode="mode"
            :has-subtitles="hasExistingSubtitles"
            :disabled="busy || running"
            @working="emit('environmentWorking', $event)"
            @apply="emit('applyConfig', $event)"
            @choose="emit('choosePath', $event, $event === 'engineRoot' || $event === 'modelPath')"
          />
          <details class="text-xs text-muted-foreground">
            <summary class="cursor-pointer font-medium text-[var(--text-secondary)]">
              查看引擎依赖、许可与隐私说明
            </summary>
            <p class="muted mt-2">
              独立安装的引擎还需要 Chrome/Edge、FFmpeg 和字体。转写在本地 CPU 运行，模型建议放 D 盘，不自动下载。动画模式会校对字幕并生成分镜；静态图文仅在主动 AI 校对时发送字幕、书名及首尾参考，不发送音频。Frametell 为 AGPL-3.0 引擎，当前不随书引捆绑分发。
            </p>
          </details>
        </CollapsibleContent>
      </Collapsible>
    </CollapsibleContent>
  </Collapsible>
</template>

<style scoped>
.video-setup-trigger > .app-icon:last-child, .video-runtime-trigger > .app-icon { transform: rotate(90deg); transition: transform 180ms; }
.video-setup-trigger[data-state='open'] > .app-icon:last-child, .video-runtime-trigger[data-state='open'] > .app-icon { transform: rotate(-90deg); }
.video-setup-trigger::after, .video-runtime-trigger::after { display: none; }
.video-inputs :deep(.audio-player:not([data-theme='oled'])) { background: var(--player-surface); border-color: var(--player-line); }
@media (prefers-reduced-motion: reduce) { .video-setup-trigger > .app-icon, .video-runtime-trigger > .app-icon { transition: none; } }
</style>
