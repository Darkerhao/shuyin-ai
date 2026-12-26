<script setup lang="ts">
import { computed } from 'vue'
import VideoImageEditor from './VideoImageEditor.vue'
import AppIcon from '../../components/AppIcon.vue'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import type { Asset } from '../../types/project'
import type { ModelProvider } from '../../types/ai'
import { visualCatalog, videoObjects, themeObjects, themeActions, type VideoTheme, type VideoCue, type VideoScene, type VideoSceneImage } from '../../types/video'

const props = withDefaults(defineProps<{
  projectId: string; chapterId?: string | null; sceneIndex: number; cues: VideoCue[]
  assets: Asset[]; providers: ModelProvider[]; disabled: boolean; imageDisabled: boolean
  revisionDisabled: boolean
  playing?: boolean; audioAvailable?: boolean
  theme?: VideoTheme
}>(), { theme: 'classic', chapterId: null })
const objects = computed(() => themeObjects(props.theme))
const scene = defineModel<VideoScene>('scene', { required: true })
const emit = defineEmits<{ 'refresh-assets': []; working: [value: boolean]; revise: []; play: [] }>()
const sceneCues = computed(() => props.cues.slice(scene.value.first, scene.value.last + 1).map((cue, offset) => ({ number: scene.value.first + offset + 1, text: cue.text })))
const sceneKindLabel = (kind: VideoScene['kind']) => Object.hasOwn(visualCatalog.kinds, kind) ? visualCatalog.kinds[kind as keyof typeof visualCatalog.kinds] : '旧版文字图解'
function setObject(index: number, value: string) {
  const beat = scene.value.beats![index]!
  beat.object = value as typeof beat.object
  if (!Object.hasOwn(themeActions(props.theme, beat.object), beat.action)) beat.action = 'draw'
}
function setSceneImage(image: VideoSceneImage | undefined) {
  if (image) { scene.value.image = image; scene.value.beats = [] }
  else { delete scene.value.image; scene.value.beats = scene.value.painting ? [] : [{ cue: scene.value.first, object: 'book', action: 'draw', label: '书籍' }] }
}
</script>

<template>
  <article
    :id="`video-scene-${sceneIndex}`"
    class="grid min-w-0 scroll-my-4 content-start gap-3.5 rounded-lg border p-5 font-sans text-sm leading-[1.75] max-[520px]:p-3"
    :class="playing ? 'border-info bg-info/5' : 'border-border bg-card'"
  >
    <div class="flex flex-wrap items-center justify-between gap-2">
      <Button
        variant="ghost"
        size="sm"
        class="h-8 px-0 text-xs font-bold text-info"
        :disabled="disabled || !audioAvailable"
        :aria-label="`试听第${sceneIndex + 1}镜`"
        @click="emit('play')"
      >
        <AppIcon name="play" />{{ playing ? '正在播放这一镜' : '试听这一镜' }}
      </Button>
      <Button
        variant="outline"
        class="h-8 px-2 text-xs text-[var(--text-secondary)]"
        :disabled="disabled || revisionDisabled || !!scene.painting"
        :aria-label="`重新生成第${sceneIndex + 1}镜`"
        @click="emit('revise')"
      >
        <AppIcon name="refresh" />重新生成这一镜
      </Button>
    </div>
    <p class="muted m-0 -mb-1.5 text-xs">
      第 {{ sceneIndex + 1 }} 镜 · 字幕 {{ scene.first + 1 }}—{{ scene.last + 1 }} · {{ sceneKindLabel(scene.kind) }}
    </p><Input
      v-model="scene.title"
      class="h-[42px] px-3 font-bold text-foreground"
      :disabled="disabled || (!scene.beats?.length && !scene.image && !scene.painting)"
      :aria-label="`第${sceneIndex + 1}镜标题`"
      maxlength="20"
    />
    <ol
      v-if="sceneCues.length"
      class="video-scene-cues m-0 grid max-h-[116px] list-none gap-1.5 overflow-y-auto rounded-r-lg border-l-2 border-info/55 bg-input-surface/75 px-3 py-2.5"
      :aria-label="`第${sceneIndex + 1}镜对应字幕`"
    >
      <li
        v-for="cue in sceneCues"
        :key="cue.number"
        class="flex min-w-0 items-baseline gap-2 text-xs leading-[1.6] text-[var(--text-secondary)]"
      >
        <span class="min-w-5 shrink-0 rounded bg-secondary px-1.5 text-center font-mono text-[11px] leading-[18px] font-semibold tabular-nums text-info">{{ cue.number }}</span><p class="m-0 min-w-0 break-words">
          {{ cue.text }}
        </p>
      </li>
    </ol>
    <div
      v-if="scene.beats?.length"
      class="grid grid-cols-1 gap-3 min-[521px]:grid-cols-2"
    >
      <div class="grid min-w-0 content-start gap-1.5 min-[521px]:col-span-2">
        <label
          :for="`scene-${sceneIndex}-kind`"
          class="m-0 text-xs text-muted-foreground"
        >叙事构图</label>
        <Select
          v-model="scene.kind"
          :disabled="disabled"
        >
          <SelectTrigger
            :id="`scene-${sceneIndex}-kind`"
            class="h-auto min-h-[34px] w-full min-w-0 border-[var(--video-border)] text-xs text-[var(--video-accent)]"
            :aria-label="`第${sceneIndex + 1}镜构图`"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(name, key) in visualCatalog.kinds"
              :key="key"
              :value="key"
            >
              {{ name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="grid min-w-0 content-start gap-1.5">
        <label
          :for="`scene-${sceneIndex}-environment`"
          class="m-0 text-xs text-muted-foreground"
        >环境场景</label>
        <Select
          :model-value="scene.environment ?? 'plain'"
          :disabled="disabled"
          @update:model-value="scene.environment = $event as NonNullable<VideoScene['environment']>"
        >
          <SelectTrigger
            :id="`scene-${sceneIndex}-environment`"
            class="h-auto min-h-[34px] w-full min-w-0 text-xs"
            :aria-label="`第${sceneIndex + 1}镜场景`"
          >
            <SelectValue>{{ visualCatalog.environments[scene.environment ?? 'plain'] }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(name, key) in visualCatalog.environments"
              :key="key"
              :value="key"
            >
              {{ name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="grid min-w-0 content-start gap-1.5">
        <label
          :for="`scene-${sceneIndex}-framing`"
          class="m-0 text-xs text-muted-foreground"
        >画面景别</label>
        <Select
          :model-value="scene.framing ?? 'reference'"
          :disabled="disabled"
          @update:model-value="scene.framing = $event as NonNullable<VideoScene['framing']>"
        >
          <SelectTrigger
            :id="`scene-${sceneIndex}-framing`"
            class="h-auto min-h-[34px] w-full min-w-0 text-xs"
            :aria-label="`第${sceneIndex + 1}镜景别`"
          >
            <SelectValue>{{ visualCatalog.framings[scene.framing ?? 'reference'] }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(name, key) in visualCatalog.framings"
              :key="key"
              :value="key"
            >
              {{ name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>
    <div
      v-if="scene.painting"
      class="grid min-w-0 content-start gap-1.5"
    >
      <label
        :for="`scene-${sceneIndex}-painting`"
        class="m-0 text-xs text-muted-foreground"
      >水墨画面描述 · {{ scene.image ? '画作已保存' : '等待绘制' }}</label>
      <Textarea
        :id="`scene-${sceneIndex}-painting`"
        v-model="scene.painting.description"
        class="min-h-36"
        :disabled="disabled"
        :aria-label="`第${sceneIndex + 1}镜水墨画面描述`"
        maxlength="1200"
        rows="6"
      />
      <p class="muted m-0 mt-1">
        修改画面描述后保存，再点击继续准备，只重新绘制发生变化的镜头。单镜手绘调整不适用于水墨画作。
      </p>
      <label
        :for="`scene-${sceneIndex}-motion`"
        class="m-0 text-xs text-muted-foreground"
      >画面运镜</label>
      <Select
        v-model="scene.painting.motion"
        :disabled="disabled"
      >
        <SelectTrigger
          :id="`scene-${sceneIndex}-motion`"
          class="h-auto min-h-[34px] w-full min-w-0 text-xs"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="static">
            静止欣赏
          </SelectItem><SelectItem value="push_in">
            缓慢推近
          </SelectItem><SelectItem value="pull_out">
            缓慢拉远
          </SelectItem><SelectItem value="pan_left">
            轻移向左
          </SelectItem><SelectItem value="pan_right">
            轻移向右
          </SelectItem>
        </SelectContent>
      </Select>
    </div>
    <VideoImageEditor
      :project-id="projectId"
      :chapter-id="chapterId"
      :scene-index="sceneIndex"
      :image="scene.image"
      :painting="!!scene.painting"
      :assets="assets"
      :providers="providers"
      :disabled="imageDisabled"
      @update:image="setSceneImage($event)"
      @refresh-assets="emit('refresh-assets')"
      @working="emit('working', $event)"
    />
    <div
      v-for="(beat, i) in scene.beats"
      :key="i"
      class="grid min-w-0 gap-1.5 border-t border-border pt-3"
    >
      <label
        :for="`scene-${sceneIndex}-beat-${i}`"
        class="m-0 break-words text-xs text-muted-foreground"
      >字幕 {{ beat.cue + 1 }} · {{ videoObjects[beat.object] }} · {{ visualCatalog.actions[beat.action] }}</label>
      <Input
        :id="`scene-${sceneIndex}-beat-${i}`"
        v-model="beat.label"
        class="text-xs"
        :disabled="disabled"
        :aria-label="`第${sceneIndex + 1}镜物体${i + 1}标签`"
        maxlength="8"
      />
      <Collapsible class="video-beat-settings">
        <CollapsibleTrigger class="disclosure-trigger py-1.5 text-xs font-normal text-info">
          调整物体、动作与字幕锚点
        </CollapsibleTrigger>
        <CollapsibleContent>
          <div class="grid grid-cols-1 gap-3 py-2.5 min-[521px]:grid-cols-2">
            <div class="grid min-w-0 content-start gap-1.5">
              <label
                :for="`scene-${sceneIndex}-object-${i}`"
                class="m-0 text-xs text-muted-foreground"
              >具体物体</label>
              <Select
                :model-value="beat.object"
                :disabled="disabled"
                @update:model-value="setObject(i, String($event))"
              >
                <SelectTrigger
                  :id="`scene-${sceneIndex}-object-${i}`"
                  class="h-auto min-h-[34px] w-full min-w-0 text-xs"
                  :aria-label="`第${sceneIndex + 1}镜物体${i + 1}`"
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="(name, key) in objects"
                    :key="key"
                    :value="key"
                  >
                    {{ name }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="grid min-w-0 content-start gap-1.5">
              <label
                :for="`scene-${sceneIndex}-action-${i}`"
                class="m-0 text-xs text-muted-foreground"
              >语义动作</label>
              <Select
                v-model="beat.action"
                :disabled="disabled"
              >
                <SelectTrigger
                  :id="`scene-${sceneIndex}-action-${i}`"
                  class="h-auto min-h-[34px] w-full min-w-0 text-xs"
                  :aria-label="`第${sceneIndex + 1}镜物体${i + 1}动作`"
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="(name, key) in themeActions(theme, beat.object)"
                    :key="key"
                    :value="key"
                  >
                    {{ name }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
            <div class="grid min-w-0 content-start gap-1.5 min-[521px]:col-span-2">
              <label
                :for="`scene-${sceneIndex}-cue-${i}`"
                class="m-0 text-xs text-muted-foreground"
              >在哪句开始出现</label>
              <Select
                :model-value="String(beat.cue)"
                :disabled="disabled"
                @update:model-value="beat.cue = Number($event)"
              >
                <SelectTrigger
                  :id="`scene-${sceneIndex}-cue-${i}`"
                  class="h-auto min-h-[34px] w-full min-w-0 text-xs"
                  :aria-label="`第${sceneIndex + 1}镜物体${i + 1}字幕锚点`"
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="(cue, offset) in cues.slice(scene.first, scene.last + 1)"
                    :key="offset"
                    :value="String(scene.first + offset)"
                  >
                    {{ scene.first + offset + 1 }} · {{ cue.text }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
        </CollapsibleContent>
      </Collapsible>
    </div>
    <p
      v-if="!scene.beats?.length"
      class="muted"
    >
      {{ scene.labels?.join(' · ') }}
    </p>
  </article>
</template>
