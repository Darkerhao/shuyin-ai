<script setup lang="ts">
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from '../../components/AppIcon.vue'
import type { VideoPreview, VideoScene } from '../../types/video'

defineProps<{
  staticMode: boolean
  dirty: boolean
  busy: boolean
  running: boolean
  completePlan: boolean
  paintingsReady: boolean
  renderBlockReason: string
  previewKey: string
  preview?: VideoPreview | null
  previewUrl: string
  previewFrames: { sceneIndex: number; src: string }[]
  previewStarts: { value: string; label: string }[]
  previewFirstScene: string
  previewSeconds: string
  scenes: VideoScene[]
}>()

const emit = defineEmits<{
  activate: []
  'update:previewFirstScene': [value: string]
  'update:previewSeconds': [value: string]
  preview: []
  render: []
  focusScene: [index: number]
  mediaError: [message: string]
}>()
</script>

<template>
  <Card
    id="video-workbench-preview"
    as="section"
    class="grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+72px)] grid-cols-1 gap-5 p-6 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--video-accent)] max-[520px]:p-4"
    tabindex="-1"
    aria-labelledby="video-preview-heading"
    @focusin="emit('activate')"
  >
    <div class="grid gap-1.5">
      <h2
        id="video-preview-heading"
        class="m-0 flex items-center border-l-[3px] border-l-primary pl-3 text-base font-semibold leading-6 text-foreground"
      >
        试片与成片
      </h2>
      <p class="muted">
        使用当前保存的字幕和画面设置。试片不是正式成片，不会登记到发布素材。
      </p>
    </div>
    <div
      v-if="!previewKey"
      class="grid min-h-[200px] content-center justify-items-center gap-2.5 rounded-lg border border-dashed border-[var(--input-border)] bg-[var(--input-surface)] p-6 text-center"
    >
      <AppIcon
        name="video"
        class="size-7 text-[var(--video-accent)]"
      />
      <strong class="text-sm font-medium">{{ dirty ? '校对有修改，生成试片查看最新画面' : '先看一小段，再做整片' }}</strong>
      <p class="m-0 text-xs leading-[1.7] text-muted-foreground">
        {{ staticMode ? '选择开头或字幕起点，检查原声、字幕与背景。' : '选择起始分镜，先检查原声、字幕与画面是否合拍。' }}
      </p>
    </div>
    <div class="grid grid-cols-[minmax(0,2fr)_minmax(100px,1fr)_auto] items-end gap-4 max-[980px]:grid-cols-1">
      <div class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
        <label for="preview-first-scene">{{ staticMode ? '试片起点' : '从哪一镜开始' }}</label>
        <Select
          :model-value="previewFirstScene"
          :disabled="busy || running"
          @update:model-value="emit('update:previewFirstScene', String($event ?? '0'))"
        >
          <SelectTrigger id="preview-first-scene">
            <SelectValue>{{ previewStarts.find(item => item.value === previewFirstScene)?.label }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="item in previewStarts"
              :key="item.value"
              :value="item.value"
            >
              {{ item.label }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="grid min-w-0 content-start gap-1.5 [&_label]:font-sans [&_label]:text-[13px] [&_label]:font-medium [&_label]:leading-5 [&_label]:text-[var(--text-secondary)] [&_[role=combobox]]:w-full [&_[role=combobox]]:min-w-0 [&_.muted]:text-xs [&_.muted]:leading-[1.65]">
        <label for="preview-seconds">片段时长</label>
        <Select
          :model-value="previewSeconds"
          :disabled="busy || running"
          @update:model-value="emit('update:previewSeconds', String($event ?? '30'))"
        >
          <SelectTrigger id="preview-seconds">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="30">
              30秒
            </SelectItem><SelectItem value="60">
              60秒
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <Button
        data-test="preview-video"
        variant="outline"
        :disabled="busy || running || !paintingsReady"
        @click="emit('preview')"
      >
        <AppIcon name="video" />生成{{ previewSeconds }}秒试片
      </Button>
    </div>
    <p class="muted">
      从所选起点截取，片尾不足时使用剩余时长；原音频、字幕和已有成片保持不变。
    </p>
    <template v-if="previewKey && preview">
      <div class="grid gap-3 rounded-lg border border-info/35 bg-[var(--terminal)] p-4 shadow-[var(--panel-shadow)]">
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <Badge
            variant="outline"
            class="inline-flex items-center gap-1.5 rounded-full border-info/35 bg-info/12 px-2.5 py-[3px] text-xs font-semibold text-info [&_svg]:size-3.5"
          >
            <AppIcon name="video" />试片预览（非正式成片）
          </Badge>
          <span class="font-mono text-xs leading-[18px] tabular-nums text-muted-foreground">原声 {{ preview.start.toFixed(2) }}—{{ preview.end.toFixed(2) }} 秒 · 检查完仍需确认完整视频</span>
        </div>
        <video
          v-if="previewUrl"
          :src="previewUrl"
          controls
          preload="metadata"
          aria-label="原声试片（非正式成片）"
          @error="emit('mediaError', '试片无法播放，请重新生成试片。')"
        />
        <p
          v-else
          class="muted py-6 text-center"
          role="status"
        >
          正在读取本次试片…
        </p>
      </div>
      <div
        v-if="!staticMode"
        class="grid grid-cols-3 gap-3 max-[600px]:grid-cols-1"
      >
        <Button
          v-for="frame in previewFrames"
          :key="frame.sceneIndex"
          type="button"
          variant="outline"
          class="grid h-auto min-w-0 gap-2 whitespace-normal rounded-lg border-border bg-card p-2 text-left [&_img]:aspect-video [&_img]:h-auto [&_img]:w-full [&_img]:rounded [&_span]:text-xs [&_span]:[overflow-wrap:anywhere]"
          :aria-label="`查看第${frame.sceneIndex + 1}镜校对`"
          @click="emit('focusScene', frame.sceneIndex)"
        >
          <img
            :src="frame.src"
            :alt="`第${frame.sceneIndex + 1}镜渲染缩略图`"
            loading="lazy"
            width="1920"
            height="1080"
          >
          <span>第 {{ frame.sceneIndex + 1 }} 镜 · {{ scenes[frame.sceneIndex]?.title }}</span>
        </Button>
      </div>
      <p
        v-if="!staticMode"
        class="muted"
      >
        缩略图来自本次试片，最多展示12镜。点击可定位校对；修改后需重新生成试片。
      </p>
    </template>
    <div class="flex items-center justify-between gap-6 border-t border-border pt-4 max-[1100px]:flex-col max-[1100px]:items-stretch max-[1100px]:gap-3">
      <div>
        <h3 class="m-0 mb-1.5 text-[15px] font-semibold">
          画面确认后，制作完整视频
        </h3>
        <p class="muted max-w-[640px]">
          {{ renderBlockReason || '使用当前校对与完整原声，保留原音频和已有成片。' }}
        </p>
      </div>
      <Button
        data-test="render-video"
        class="video-primary-action h-9 min-h-9 shrink-0 rounded-md border-0 bg-primary px-5 font-semibold text-primary-foreground hover:enabled:brightness-95"
        :disabled="busy || running || !completePlan || !paintingsReady"
        @click="emit('render')"
      >
        <AppIcon name="video" />确认并生成视频
      </Button>
    </div>
  </Card>
</template>

<style scoped>
video { display: block; width: 100%; max-height: 640px; aspect-ratio: 16 / 9; background: #020617; border: 1px solid color-mix(in srgb, var(--input-border) 70%, transparent); border-radius: 12px; box-shadow: 0 18px 36px -14px #00000080; }
</style>
