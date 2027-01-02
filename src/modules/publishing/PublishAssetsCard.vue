<script setup lang="ts">
import { RouterLink } from 'vue-router'
import { displayPath } from '@/lib/displayPath'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from '../../components/AppIcon.vue'
import CoverThumbnail from '../../components/CoverThumbnail.vue'
import type { VideoMetadata } from '../../services/projects'
import { chapterQuery } from '../../types/chapter'
import type { CoverVersion } from '../../types/cover'
import type { Asset } from '../../types/project'
import type { PublishInput } from '../../types/publishing'

defineProps<{
  projectId: string
  chapterId: string | null
  draft: PublishInput
  isKuaishou: boolean
  disabled: boolean
  busy: boolean
  taskLocked: boolean
  recordOpen: boolean
  audios: Asset[]
  videos: Asset[]
  audio?: Asset
  video?: Asset
  videoInfo: VideoMetadata | null
  videoInfoError: string
  videoReady: boolean
  landscape: CoverVersion[]
  portrait: CoverVersion[]
  selectedLandscape?: CoverVersion
  selectedPortrait?: CoverVersion
  coverCount: number
}>()

const emit = defineEmits<{
  patchDraft: [patch: Partial<PublishInput>]
  resetReview: []
  openAsset: [assetId: string]
  showAssets: []
}>()

const assetLabel = (asset: Asset) => `${asset.originalName}${asset.existsStatus !== 'available' ? '（文件不可用）' : ''}`
</script>

<template>
  <Card
    as="section"
    class="gap-0 p-6 shadow-none max-[560px]:p-5"
  >
    <div class="mb-6 flex items-center gap-3">
      <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-[var(--active-border)] bg-accent text-primary"><AppIcon name="video" /></span><div>
        <h2 class="m-0 font-sans text-base font-semibold text-heading">
          作品素材
        </h2><p class="mt-1 mb-0 text-xs leading-[1.7] text-muted-foreground">
          {{ isKuaishou ? '选择成片，封面可在快手截取' : '核对原声、最终成片与发布封面' }}
        </p>
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-2 text-[13px] font-semibold">
      <AppIcon
        name="headphones"
        class="text-primary"
      /><span>制作原声{{ isKuaishou ? '（选填）' : '' }}</span><span
        class="ml-auto text-xs font-normal"
        :class="audio?.existsStatus === 'available' ? 'text-primary' : 'text-warning'"
      >{{ audio?.existsStatus === 'available' ? '文件可用' : audio ? '文件不可用' : isKuaishou ? '可省略' : '待选择' }}</span>
    </div>
    <label
      for="publish-audio"
      class="mt-4 mb-1.5"
    >音频成品</label>
    <Select
      :model-value="draft.audioAssetId"
      :disabled="disabled"
      @update:model-value="emit('patchDraft', { audioAssetId: $event == null ? null : String($event) }); emit('resetReview')"
    >
      <SelectTrigger
        id="publish-audio"
        class="w-full min-w-0"
      >
        <SelectValue>{{ audio ? assetLabel(audio) : '请选择用于制作的音频' }}</SelectValue>
      </SelectTrigger>
      <SelectContent class="w-(--reka-select-trigger-width)">
        <SelectItem :value="null">
          请选择用于制作的音频
        </SelectItem>
        <SelectItem
          v-for="file in audios"
          :key="file.id"
          :value="file.id"
        >
          {{ assetLabel(file) }}
        </SelectItem>
      </SelectContent>
    </Select>
    <p
      v-if="audio"
      class="file-path"
      :title="displayPath(audio.filePath)"
    >
      {{ displayPath(audio.filePath) }}
    </p>
    <Button
      v-if="audio"
      type="button"
      variant="ghost"
      size="sm"
      :disabled="busy || audio.existsStatus !== 'available'"
      @click="emit('openAsset', audio.id)"
    >
      <AppIcon name="play" />试听原声
    </Button>
    <p
      v-if="audio && audio.existsStatus !== 'available'"
      class="error"
    >
      音频文件不可用，请点击「关联或重新定位素材」。
    </p>
    <p
      v-if="!isKuaishou && !audios.length"
      class="muted"
    >
      先在 <RouterLink :to="{ path: `/projects/${projectId}/writing`, query: { ...chapterQuery(chapterId), tab: 'audio' } }">
        音频制作
      </RouterLink> 导入音频成品；音频仅用于制作记录，不会上传平台。
    </p>
    <div class="mt-6 flex flex-wrap items-center gap-2 border-t border-border pt-5 text-[13px] font-semibold">
      <AppIcon
        name="video"
        class="text-primary"
      /><span>最终成片</span><span
        class="ml-auto text-xs font-normal"
        :class="videoReady ? 'text-primary' : 'text-warning'"
      >{{ !video ? '待选择' : videoInfoError || video.existsStatus !== 'available' ? '文件不可用' : !videoInfo ? '读取中' : videoReady ? '已读取' : '需要更换' }}</span>
    </div>
    <label
      for="publish-video"
      class="mt-4 mb-1.5"
    >最终成片</label>
    <Select
      :model-value="draft.videoAssetId"
      :disabled="disabled"
      @update:model-value="emit('patchDraft', { videoAssetId: $event == null ? null : String($event) }); emit('resetReview')"
    >
      <SelectTrigger
        id="publish-video"
        class="w-full min-w-0"
      >
        <SelectValue>{{ video ? assetLabel(video) : '请选择最终成片' }}</SelectValue>
      </SelectTrigger>
      <SelectContent class="w-(--reka-select-trigger-width)">
        <SelectItem :value="null">
          请选择最终成片
        </SelectItem>
        <SelectItem
          v-for="file in videos"
          :key="file.id"
          :value="file.id"
        >
          {{ assetLabel(file) }}
        </SelectItem>
      </SelectContent>
    </Select>
    <p
      v-if="video"
      class="file-path"
      :title="displayPath(video.filePath)"
    >
      {{ displayPath(video.filePath) }}
    </p>
    <p
      v-if="videoInfo"
      class="mt-2.5 mb-0 flex flex-wrap gap-3 text-xs text-muted-foreground"
    >
      {{ videoInfo.width }} × {{ videoInfo.height }}<span>{{ Math.round(videoInfo.durationSeconds) }} 秒</span><span>{{ videoInfo.hasAudio ? '含音轨' : '缺少音轨' }}</span>
    </p>
    <p
      v-if="videoInfoError"
      class="error"
    >
      {{ videoInfoError }}
    </p>
    <Button
      v-if="video"
      type="button"
      variant="ghost"
      size="sm"
      :disabled="busy || video.existsStatus !== 'available'"
      @click="emit('openAsset', video.id)"
    >
      <AppIcon name="play" />预览成片
    </Button>
    <p
      v-if="video && video.existsStatus !== 'available'"
      class="error"
    >
      视频文件不可用，请点击「关联或重新定位素材」。
    </p>
    <p
      v-if="!videos.length"
      class="muted"
    >
      可在视频制作中生成并选用成片，也可关联外部成片。发布检查会验证 MP4/MOV 文件、可读取画面和音轨。
    </p>
    <Button
      v-if="!taskLocked"
      type="button"
      variant="outline"
      :disabled="busy || recordOpen"
      @click="emit('showAssets')"
    >
      关联或重新定位素材
    </Button>
    <div class="mt-6 flex flex-wrap items-center gap-2 border-t border-border pt-5 text-[13px] font-semibold">
      <AppIcon
        name="image"
        class="text-[var(--cover-accent)]"
      /><span>封面展示台</span><span class="ml-auto text-xs font-normal text-[var(--cover-accent)]">{{ isKuaishou ? '可选图片或视频帧' : '已选 ' + coverCount + ' / 2' }}</span>
    </div>
    <div
      class="mt-4 grid grid-cols-2 gap-3 rounded-lg border border-[var(--cover-border)] bg-[color-mix(in_srgb,var(--cover-accent)_3%,var(--terminal))] px-3 pt-4 pb-3 max-[560px]:gap-2 max-[560px]:px-2 max-[560px]:py-3"
      aria-label="本次发布封面"
    >
      <div
        v-for="(cover, index) in [selectedLandscape, selectedPortrait]"
        :key="index === 0 ? 'landscape' : 'portrait'"
        class="delivery-cover min-w-0"
      >
        <CoverThumbnail
          v-if="cover"
          :cover="cover"
          expandable
        />
        <div
          v-else
          class="grid h-[188px] content-center justify-items-center gap-3 rounded-lg border border-dashed border-[var(--cover-border)] text-xs text-muted-foreground max-[560px]:h-[156px]"
        >
          <AppIcon
            name="image"
            class="size-7 text-[var(--cover-accent)]"
          /><span>待选择{{ index === 0 ? '横版' : '竖版' }}封面</span>
        </div>
        <p class="mt-2 mb-0 text-xs text-[var(--cover-accent)]">
          {{ index === 0 ? '横版 4:3' : '竖版 3:4' }}
        </p>
      </div>
    </div>
    <div class="form-grid publish-cover-selects mt-1 max-[560px]:grid-cols-1">
      <div>
        <label for="publish-landscape">横版封面 · 4:3</label><Select
          :model-value="draft.landscapeCoverId"
          :disabled="disabled"
          @update:model-value="emit('patchDraft', { landscapeCoverId: $event == null ? null : String($event), coversConfirmed: false })"
        >
          <SelectTrigger
            id="publish-landscape"
            class="w-full min-w-0"
          >
            <SelectValue placeholder="请选择" />
          </SelectTrigger>
          <SelectContent class="w-(--reka-select-trigger-width)">
            <SelectItem :value="null">
              请选择已导出封面
            </SelectItem><SelectItem
              v-for="cover in landscape"
              :key="cover.id"
              :value="cover.id"
            >
              v{{ cover.versionNo }} · {{ cover.config.title }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div>
        <label for="publish-portrait">竖版封面 · 3:4</label><Select
          :model-value="draft.portraitCoverId"
          :disabled="disabled"
          @update:model-value="emit('patchDraft', { portraitCoverId: $event == null ? null : String($event), coversConfirmed: false })"
        >
          <SelectTrigger
            id="publish-portrait"
            class="w-full min-w-0"
          >
            <SelectValue placeholder="请选择" />
          </SelectTrigger>
          <SelectContent class="w-(--reka-select-trigger-width)">
            <SelectItem :value="null">
              请选择已导出封面
            </SelectItem><SelectItem
              v-for="cover in portrait"
              :key="cover.id"
              :value="cover.id"
            >
              v{{ cover.versionNo }} · {{ cover.config.title }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>
    <p
      v-if="!isKuaishou && (!landscape.length || !portrait.length)"
      class="muted"
    >
      请先在 <RouterLink :to="{ path: `/projects/${projectId}/covers`, query: chapterQuery(chapterId) }">
        封面工坊
      </RouterLink> 一次导出横版和竖版两张封面。
    </p>
  </Card>
</template>

<style scoped>
.delivery-cover :deep(figure) { padding: 0; margin: 0; border: 0; background: transparent; }
.delivery-cover :deep(.cover-thumbnail-open) { height: 188px; padding: 8px; background: transparent; }
.delivery-cover :deep(.cover-thumbnail-open img) { width: auto; height: auto; max-height: 168px; max-width: 100%; }
.delivery-cover :deep(figcaption) { margin-top: 12px; font-size: 12px; line-height: 1.7; overflow-wrap: anywhere; }
.publish-cover-selects :deep([data-slot='select-trigger']) { color: var(--cover-accent); }
@media (max-width: 560px) {
  .delivery-cover :deep(.cover-thumbnail-open) { height: 156px; }
  .delivery-cover :deep(.cover-thumbnail-open img) { max-height: 136px; }
}
</style>
