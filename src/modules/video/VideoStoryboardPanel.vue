<script setup lang="ts">
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import type { ModelProvider } from '../../types/ai'
import type { Asset } from '../../types/project'
import { visualCatalog, type StaticVideoConfig, type VideoCue, type VideoScene, type VideoTheme } from '../../types/video'
import type { StoryboardNote } from './storyboard'
import VideoSceneEditor from './VideoSceneEditor.vue'
import VideoStaticSettings from './VideoStaticSettings.vue'

defineProps<{
  projectId: string
  chapterId: string | null
  staticMode: boolean
  staticConfig: StaticVideoConfig
  previewSubtitleText?: string
  selectedTheme: string
  planTheme: VideoTheme
  cues: VideoCue[]
  hasImageProvider: boolean
  scenes: VideoScene[]
  storyboardNotes: StoryboardNote[]
  assets: Asset[]
  imageProviders: ModelProvider[]
  busy: boolean
  running: boolean
  completePlan: boolean
  providerId: string
  playbackScene: number
  audioAvailable: boolean
}>()

const emit = defineEmits<{
  'update:staticConfig': [value: StaticVideoConfig]
  activate: []
  focusScene: [index: number]
  playCue: [cueIndex: number]
  reviseScene: [index: number]
  sceneFocus: [index: number]
  updateScene: [index: number, scene: VideoScene]
  refreshImages: []
  imageWorking: [value: boolean]
}>()
</script>

<template>
  <Card
    v-if="staticMode"
    id="video-workbench-storyboard"
    as="section"
    class="grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+72px)] grid-cols-1 gap-5 p-6 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--video-accent)] max-[520px]:p-4"
    tabindex="-1"
    aria-label="静态画面设置"
    @focusin="emit('activate')"
  >
    <h2 class="m-0 flex items-center border-l-[3px] border-l-[var(--video-accent)] pl-3 text-base font-semibold leading-6 text-foreground">
      画面设置
    </h2>
    <VideoStaticSettings
      :model-value="staticConfig"
      prefix="edit-static"
      :project-id="projectId"
      :chapter-id="chapterId"
      :assets="assets"
      :disabled="busy || running"
      :text="previewSubtitleText"
      @update:model-value="emit('update:staticConfig', $event)"
      @refresh-assets="emit('refreshImages')"
      @working="emit('imageWorking', $event)"
    />
  </Card>
  <Card
    v-else
    id="video-workbench-storyboard"
    as="section"
    class="grid min-w-0 scroll-mt-[calc(var(--workspace-sticky-top)+72px)] grid-cols-1 gap-5 p-6 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--video-accent)] max-[520px]:p-4"
    tabindex="-1"
    aria-labelledby="video-storyboard-heading"
  >
    <header class="flex items-center justify-between gap-5 border-b border-border pb-4 max-[1100px]:flex-col max-[1100px]:items-stretch max-[1100px]:gap-3">
      <div class="grid gap-1.5">
        <h2
          id="video-storyboard-heading"
          class="m-0 flex items-center border-l-[3px] border-l-[var(--video-accent)] pl-3 text-base font-semibold leading-6 text-foreground"
        >
          分镜精修
        </h2>
        <p class="muted">
          按原声时间码逐镜调整，试听后再决定画面与文字。
        </p>
      </div>
      <Badge
        variant="secondary"
        class="self-start whitespace-nowrap rounded-md bg-[var(--video-surface)] px-3 py-1 font-mono text-xs font-medium leading-5 text-[var(--video-accent)]"
      >
        {{ selectedTheme }} · {{ scenes.length }} 镜
      </Badge>
    </header>
    <aside
      v-if="storyboardNotes.length"
      class="grid gap-2 rounded-r-lg border-l-[3px] border-l-warning bg-[var(--warning-surface)] p-4"
      aria-label="分镜观看提醒"
    >
      <h3 class="m-0 text-sm font-semibold text-warning">
        观看提醒
      </h3>
      <p class="muted">
        请结合原声判断，必要的停留和回扣可以保留；不会自动改稿。
      </p>
      <ul class="m-0 mt-2 max-h-[220px] overflow-y-auto p-0">
        <li
          v-for="note in storyboardNotes"
          :key="`${note.sceneIndex}-${note.code}`"
          class="mt-1.5 flex items-baseline gap-2.5 font-sans text-[13px] leading-[1.7]"
        >
          <Button
            variant="link"
            class="h-auto shrink-0 p-0 text-primary"
            @click="emit('focusScene', note.sceneIndex)"
          >
            第{{ note.sceneIndex + 1 }}镜
          </Button>
          <span>{{ note.message }}</span>
        </li>
      </ul>
    </aside>
    <div class="video-scenes grid max-h-[760px] grid-cols-2 items-start gap-5 overflow-auto p-[3px] max-[980px]:grid-cols-1">
      <VideoSceneEditor
        v-for="(scene, index) in scenes"
        :key="index"
        :project-id="projectId"
        :chapter-id="chapterId"
        :scene-index="index"
        :scene="scene"
        :theme="planTheme"
        :cues="cues"
        :assets="assets"
        :providers="imageProviders"
        :disabled="busy"
        :image-disabled="busy || running || !completePlan"
        :revision-disabled="running || !completePlan || !providerId"
        :playing="playbackScene === index"
        :audio-available="audioAvailable"
        @play="emit('playCue', scene.first)"
        @revise="emit('reviseScene', index)"
        @focusin="emit('sceneFocus', index)"
        @update:scene="emit('updateScene', index, $event)"
        @refresh-assets="emit('refreshImages')"
        @working="emit('imageWorking', $event)"
      />
    </div>
    <p
      v-if="!hasImageProvider"
      class="muted"
    >
      共{{ Object.keys(visualCatalog.objects).length }}种通用物体，主题专属主体列在物体目录中，每镜最多3个。三维主题的普通物体保留原图解；天体、分子、产品与城市场景只作示意，不代表真实比例或历史复原。
    </p>
  </Card>
</template>
