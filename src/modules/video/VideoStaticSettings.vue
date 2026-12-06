<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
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
const previewText = computed(() => props.text ?? '在这里预览字幕的大小与位置')
const subtitle = computed(() => ({ textColor: '#ffffff', effectColor: '#000000', style: 'outline' as const, bold: false, ...props.modelValue.subtitle }))
const subtitleStyles = { outline: '描边', shadow: '投影', box: '底板', plain: '纯文字' } as const
const colors = [{ name: '白色', value: '#ffffff' }, { name: '暖黄', value: '#ffd166' }, { name: '天蓝', value: '#7dd3fc' }, { name: '薄荷绿', value: '#86efac' }, { name: '柔粉', value: '#f9a8d4' }, { name: '黑色', value: '#000000' }]
const captionStyle = computed(() => ({
  fontSize: `${subtitle.value.fontSize / 19.2}cqw`,
  color: subtitle.value.textColor,
  fontWeight: subtitle.value.bold ? 700 : 400,
  WebkitTextStroke: subtitle.value.style === 'outline' ? `.26cqw ${subtitle.value.effectColor}` : '0 transparent',
  textShadow: subtitle.value.style === 'shadow' ? `.15625cqw .15625cqw .41667cqw ${subtitle.value.effectColor}` : 'none',
  backgroundColor: subtitle.value.style === 'box' ? `${subtitle.value.effectColor}b8` : 'transparent',
}))
watch(busy, value => emit('working', value), { flush: 'sync' })
function updateBackground(value: Partial<StaticVideoConfig['background']>) {
  emit('update:modelValue', { ...props.modelValue, background: { ...props.modelValue.background, ...value } })
}
function updateSubtitle(value: Partial<StaticVideoConfig['subtitle']>) {
  emit('update:modelValue', { ...props.modelValue, subtitle: { ...props.modelValue.subtitle, ...value } })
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
      仅选用你有权使用的图片。背景全程静止，图片中的文字会保留。
    </p>
    <div
      class="static-preview"
      aria-label="静态图文排版预览"
    >
      <img
        v-if="imageUrl"
        :src="imageUrl"
        alt="视频背景图"
        :style="{ objectFit: modelValue.background.fit }"
      >
      <span
        v-else
        class="static-placeholder"
      >选择背景图后预览</span>
      <div
        class="static-caption"
        :class="{ centered: modelValue.subtitle.position === 'center' }"
      >
        <span
          class="static-caption-text"
          :class="{ 'with-box': subtitle.style === 'box' }"
          :style="captionStyle"
        >{{ previewText }}</span>
      </div>
    </div>
    <p class="muted">
      排版预览 · 1920 × 1080。正式导出前会检查全部字幕是否能放入两行；最终效果请查看试片。
    </p>
    <div class="static-controls">
      <div class="static-size">
        <label :for="`${prefix}-font-size`">字幕字号（48—120 px）</label>
        <div class="static-size-inputs">
          <input
            :id="`${prefix}-font-slider`"
            type="range"
            min="48"
            max="120"
            step="1"
            :aria-label="'字幕字号滑块'"
            :value="modelValue.subtitle.fontSize"
            :disabled="disabled || busy"
            @input="updateSubtitle({ fontSize: Number(($event.target as HTMLInputElement).value) })"
          >
          <Input
            :id="`${prefix}-font-size`"
            type="number"
            min="48"
            max="120"
            step="1"
            :model-value="modelValue.subtitle.fontSize"
            :disabled="disabled || busy"
            @update:model-value="updateSubtitle({ fontSize: Number($event) })"
          />
        </div>
      </div>
      <div>
        <label :for="`${prefix}-position`">字幕位置</label>
        <Select
          :model-value="modelValue.subtitle.position"
          :disabled="disabled || busy"
          @update:model-value="updateSubtitle({ position: $event as 'bottom' | 'center' })"
        >
          <SelectTrigger :id="`${prefix}-position`">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="bottom">
              靠下
            </SelectItem><SelectItem value="center">
              居中
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div>
        <label :for="`${prefix}-subtitle-style`">字幕样式</label>
        <Select
          :model-value="subtitle.style"
          :disabled="disabled || busy"
          @update:model-value="updateSubtitle({ style: $event as NonNullable<StaticVideoConfig['subtitle']['style']> })"
        >
          <SelectTrigger :id="`${prefix}-subtitle-style`">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(label, value) in subtitleStyles"
              :key="value"
              :value="value"
            >
              {{ label }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>
    <div class="static-controls subtitle-appearance">
      <div>
        <label :for="`${prefix}-text-color`">文字颜色</label>
        <div class="subtitle-color-control">
          <input
            :id="`${prefix}-text-color`"
            type="color"
            :value="subtitle.textColor"
            :disabled="disabled || busy"
            @input="updateSubtitle({ textColor: ($event.target as HTMLInputElement).value })"
          >
          <span class="subtitle-color-value">{{ subtitle.textColor.toUpperCase() }}</span>
          <div class="subtitle-swatches">
            <button
              v-for="color in colors"
              :key="color.value"
              type="button"
              :aria-label="`字幕文字：${color.name}`"
              :aria-pressed="subtitle.textColor.toLowerCase() === color.value"
              :title="color.name"
              :disabled="disabled || busy"
              @click="updateSubtitle({ textColor: color.value })"
            >
              <span :style="{ backgroundColor: color.value }" />
            </button>
          </div>
        </div>
      </div>
      <div v-if="subtitle.style !== 'plain'">
        <label :for="`${prefix}-effect-color`">{{ subtitleStyles[subtitle.style] }}颜色</label>
        <div class="subtitle-color-control">
          <input
            :id="`${prefix}-effect-color`"
            type="color"
            :value="subtitle.effectColor"
            :disabled="disabled || busy"
            @input="updateSubtitle({ effectColor: ($event.target as HTMLInputElement).value })"
          >
          <span class="subtitle-color-value">{{ subtitle.effectColor.toUpperCase() }}</span>
        </div>
      </div>
      <Button
        :id="`${prefix}-bold`"
        type="button"
        variant="outline"
        :aria-pressed="subtitle.bold"
        :disabled="disabled || busy"
        @click="updateSubtitle({ bold: !subtitle.bold })"
      >
        {{ subtitle.bold ? '已加粗' : '加粗字幕' }}
      </Button>
    </div>
    <p
      v-if="!Number.isInteger(modelValue.subtitle.fontSize) || modelValue.subtitle.fontSize < 48 || modelValue.subtitle.fontSize > 120"
      class="notice"
      role="alert"
    >
      字幕字号须为 48—120 之间的整数。
    </p>
  </div>
</template>

<style scoped>
.static-settings { display: grid; gap: 14px; }
.static-controls { display: flex; flex-wrap: wrap; align-items: end; gap: 16px; }
.static-controls > div { min-width: 180px; flex: 1; }
.static-controls label { display: block; margin: 0 0 8px; }
.static-preview { container-type: inline-size; position: relative; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border-radius: 12px; }
.static-preview img { width: 100%; height: 100%; }
.static-placeholder { position: absolute; inset: 20% 0 auto; color: #aaa; text-align: center; }
.static-caption { position: absolute; left: 8%; width: 84%; bottom: 10%; text-align: center; font-family: 'LXGW WenKai', 'Microsoft YaHei', sans-serif; line-height: 1.35; overflow-wrap: anywhere; white-space: pre-wrap; }
.static-caption-text { display: inline-block; max-width: 100%; line-height: 1.35; paint-order: stroke fill; vertical-align: bottom; }
.static-caption-text.with-box { padding: .625cqw 1.25cqw; border-radius: .625cqw; }
.static-caption.centered { bottom: auto; top: 50%; transform: translateY(-50%); }
.static-size-inputs { display: flex; gap: 12px; align-items: center; }
.static-size-inputs input[type='range'] { flex: 1; min-width: 100px; }
.static-size-inputs input[type='number'] { width: 88px; }
.subtitle-color-control { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; min-height: 44px; }
.subtitle-color-control input[type='color'] { width: 44px; height: 44px; padding: 4px; cursor: pointer; border: 1px solid var(--border); border-radius: 8px; background: transparent; }
.subtitle-color-value { font-size: 12px; color: var(--muted-foreground); }
.subtitle-swatches { display: flex; flex-wrap: wrap; gap: 2px; }
.subtitle-swatches button { display: grid; place-items: center; width: 32px; height: 36px; border: 1px solid transparent; border-radius: 8px; background: transparent; cursor: pointer; }
.subtitle-swatches button span { width: 18px; height: 18px; border: 1px solid var(--border); border-radius: 50%; }
.subtitle-swatches button[aria-pressed='true'] { border-color: var(--primary); background: var(--accent); }
.subtitle-swatches button:focus-visible { outline: 2px solid var(--ring); outline-offset: 2px; }
.subtitle-appearance > div:first-child { flex: 2; }
.subtitle-appearance :disabled { cursor: not-allowed; opacity: .5; }
</style>
