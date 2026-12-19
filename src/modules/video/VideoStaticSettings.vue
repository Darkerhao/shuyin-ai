<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import VideoSubtitleSettings from '../../components/VideoSubtitleSettings.vue'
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
const selectImage = (value: unknown) => run(async () => {
  const asset = images.value.find(image => image.id === String(value))
  if (!asset) return
  const id = asset.assetType === 'cover' ? await api.importImage(props.projectId, asset.filePath, props.chapterId ?? null) : asset.id
  updateBackground({ assetId: id, sha256: '' })
  if (asset.assetType === 'cover') emit('refresh-assets')
})
const importImage = () => run(async () => {
  const path = await api.chooseImage()
  if (typeof path !== 'string') return
  const id = await api.importImage(props.projectId, path, props.chapterId ?? null)
  updateBackground({ assetId: id, sha256: '' })
  emit('refresh-assets')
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
    <p class="muted">
      仅选用你有权使用的图片。背景全程静止，图片中的文字会保留。使用带字封面时，请检查多行字幕是否遮住标题或页脚。
    </p>
    <VideoSubtitleSettings
      :model-value="modelValue.subtitle"
      :disabled="disabled || busy"
      :prefix="prefix"
      :text="text"
      :background-url="imageUrl"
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
