<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import VideoSubtitleSettings from '../../components/VideoSubtitleSettings.vue'
import CoverTextFields from '../../components/CoverTextFields.vue'
import type { CoverText } from '../../types/cover'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useOperation } from '../../composables/useOperation'
import OperationFeedback from '../../components/OperationFeedback.vue'
import type { Asset } from '../../types/project'
import type { StaticVideoConfig } from '../../types/video'
import * as api from '../../services/video'

const props = defineProps<{ modelValue: StaticVideoConfig; projectId: string; chapterId?: string | null; assets: Asset[]; disabled: boolean; prefix: string; text?: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: StaticVideoConfig]; 'refresh-assets': []; working: [value: boolean] }>()
const { busy, error, message, run } = useOperation()
const images = computed(() => props.assets.filter(asset => ['image', 'cover'].includes(asset.assetType) && asset.existsStatus === 'available'))
const imageUrl = ref('')
watch(busy, value => emit('working', value), { flush: 'sync' })
function updateBackground(value: Partial<StaticVideoConfig['background']>) {
  emit('update:modelValue', { ...props.modelValue, background: { ...props.modelValue.background, ...value } })
}
const readLayout = (assetId: string) => api.videoCoverText(props.projectId, assetId, props.chapterId ?? null)
async function useImage(assetId: string, exported = false) {
  const coverText = exported ? undefined : (await readLayout(assetId) ?? undefined)
  emit('update:modelValue', { ...props.modelValue, background: { ...props.modelValue.background, assetId, sha256: '' }, coverText })
}
function updateText(change: Partial<CoverText>) {
  if (props.modelValue.coverText) emit('update:modelValue', { ...props.modelValue, coverText: { ...props.modelValue.coverText, ...change } })
}
const toggleLayout = () => run(async () => {
  const { background, coverText } = props.modelValue
  if (coverText) {
    emit('update:modelValue', { ...props.modelValue, coverText: undefined })
    return
  }
  const text = await readLayout(background.assetId)
  if (!text) throw new Error('这张封面已带文字，请选用无字背景图。')
  emit('update:modelValue', { ...props.modelValue, coverText: text })
})
const selectImage = (value: unknown) => run(async () => {
  const asset = images.value.find(image => image.id === String(value))
  if (!asset) return
  const id = asset.assetType === 'cover' ? await api.importImage(props.projectId, asset.filePath, props.chapterId ?? null) : asset.id
  if (asset.assetType === 'cover') emit('refresh-assets')
  await useImage(id, asset.assetType === 'cover')
})
const importImage = () => run(async () => {
  const path = await api.chooseImage()
  if (typeof path !== 'string') return
  const id = await api.importImage(props.projectId, path, props.chapterId ?? null)
  emit('refresh-assets')
  await useImage(id)
  message.value = '背景图已选用，原文件保留。请检查裁切和字幕位置。'
})
watch(() => [props.projectId, props.modelValue.background.assetId, props.modelValue.background.sha256], async (_value, _old, onCleanup) => {
  imageUrl.value = ''
  error.value = ''
  if (!props.modelValue.background.assetId) return
  let current = true
  let url = ''
  onCleanup(() => { current = false; if (url) globalThis.URL.revokeObjectURL(url) })
  try {
    const bytes = await api.readImage(props.projectId, props.modelValue.background.assetId)
    if (current) { url = globalThis.URL.createObjectURL(new globalThis.Blob([bytes])); imageUrl.value = url }
  } catch (cause) { if (current) error.value = `背景图无法读取：${String(cause)}` }
}, { immediate: true })
onBeforeUnmount(() => emit('working', false))
</script>

<template>
  <div class="static-settings">
    <OperationFeedback
      :error="error"
      :message="message"
    />
    <div class="static-controls">
      <div>
        <label :for="`${prefix}-background`">背景图</label>
        <Select
          :model-value="modelValue.background.assetId || undefined"
          :disabled="disabled || busy"
          @update:model-value="selectImage"
        >
          <SelectTrigger :id="`${prefix}-background`">
            <SelectValue placeholder="选择本范围已有图片" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="asset in images"
              :key="asset.id"
              :value="asset.id"
            >
              {{ asset.originalName }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <Button
        variant="outline"
        :disabled="disabled || busy"
        @click="importImage"
      >
        选择本地背景图
      </Button>
      <div>
        <label :for="`${prefix}-fit`">图片适配</label>
        <Select
          :model-value="modelValue.background.fit"
          :disabled="disabled || busy"
          @update:model-value="updateBackground({ fit: $event as 'cover' | 'contain' })"
        >
          <SelectTrigger :id="`${prefix}-fit`">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="cover">
              铺满画面（居中裁切）
            </SelectItem><SelectItem value="contain">
              完整显示（黑边）
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>
    <div v-if="modelValue.background.assetId">
      <label class="flex items-center gap-2">
        <Checkbox
          :id="`${prefix}-reading`"
          :model-value="!!modelValue.coverText"
          :disabled="disabled || busy"
          @update:model-value="toggleLayout"
        />
        典藏蓝金 · 标题与播放进度线
      </label>
      <details v-if="modelValue.coverText">
        <summary class="cursor-pointer py-2 text-sm">
          编辑视频标题与栏目
        </summary>
        <fieldset :disabled="disabled || busy">
          <CoverTextFields
            :id-prefix="prefix"
            blue-gold
            v-bind="modelValue.coverText"
            @update:title="updateText({ title: $event })"
            @update:subtitle="updateText({ subtitle: $event })"
            @update:brand="updateText({ brand: $event })"
            @update:book-label="updateText({ bookLabel: $event })"
            @update:footer="updateText({ footer: $event })"
          />
        </fieldset>
      </details>
      <p
        v-if="modelValue.coverText && !modelValue.coverText.title.trim()"
        class="notice"
      >
        请填写视频主标题。
      </p>
    </div>
    <p class="muted">
      仅选用你有权使用的图片。带字图片请关闭典藏蓝金，避免重复排字。铺满画面时，蓝金背景会缓慢推近和拉远。
    </p>
    <VideoSubtitleSettings
      :model-value="modelValue.subtitle"
      :disabled="disabled || busy"
      :prefix="prefix"
      :text="text"
      :background-url="imageUrl"
      :cover-text="modelValue.coverText"
      :fit="modelValue.background.fit"
      @update:model-value="emit('update:modelValue', { ...modelValue, subtitle: $event })"
    />
  </div>
</template>

<style scoped>
.static-settings { display: grid; gap: 14px; }
.static-controls { display: flex; flex-wrap: wrap; align-items: end; gap: 16px; }
.static-controls > div { min-width: 180px; flex: 1; }
.static-controls label { display: block; margin: 0 0 8px; }
</style>
