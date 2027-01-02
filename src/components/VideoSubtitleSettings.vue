<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watchEffect } from 'vue'
import { drawReadingLayout, readingTrack, layoutCaption, wrapStaticSubtitle } from '../../src-tauri/video/reading-layout.mjs'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { warmWhite, type StaticVideoConfig } from '../types/video'

const props = withDefaults(defineProps<{
  modelValue: StaticVideoConfig['subtitle']; disabled: boolean; prefix: string; text?: string
  coverText?: StaticVideoConfig['coverText']
  backgroundUrl?: string; fit?: 'cover' | 'contain'; placeholder?: string
}>(), { backgroundUrl: '', fit: 'cover', placeholder: '选择背景图后预览', text: undefined, coverText: undefined })
const emit = defineEmits<{ 'update:modelValue': [value: StaticVideoConfig['subtitle']] }>()
const previewText = computed(() => props.text ?? '在这里预览字幕的大小与位置')
const subtitle = computed(() => ({ textColor: '#ffffff', effectColor: '#000000', style: 'outline' as const, bold: false, ...props.modelValue }))
const canvas = ref<globalThis.HTMLCanvasElement>()
const caption = ref<{ lines: string[]; center: number }>()
let paintFrame = 0
function drawCanvas(coverText: NonNullable<StaticVideoConfig['coverText']>, style: ReturnType<() => typeof subtitle.value>, text: string) {
  const ctx = canvas.value?.getContext('2d')
  if (!ctx) return
  ctx.clearRect(0, 0, 1920, 1080)
  drawReadingLayout(ctx, coverText, style, readingTrack)
  ctx.font = (style.bold ? '700 ' : '400 ') + style.fontSize + 'px "LXGW WenKai", "Microsoft YaHei", sans-serif'
  caption.value = layoutCaption(text, value => ctx.measureText(value).width, style, true, wrapStaticSubtitle)
}
watchEffect(() => {
  const coverText = props.coverText
  const style = subtitle.value
  const text = previewText.value
  if (paintFrame) { globalThis.cancelAnimationFrame(paintFrame); paintFrame = 0 }
  if (!canvas.value || !coverText || !Number.isInteger(style.fontSize) || style.fontSize < 48 || style.fontSize > 120) {
    caption.value = undefined
    return
  }
  if (typeof globalThis.requestAnimationFrame === 'function') {
    paintFrame = globalThis.requestAnimationFrame(() => { paintFrame = 0; drawCanvas(coverText, style, text) })
  } else {
    drawCanvas(coverText, style, text)
  }
}, { flush: 'post' })
onBeforeUnmount(() => { if (paintFrame) globalThis.cancelAnimationFrame(paintFrame) })
const subtitleStyles = { outline: '描边', shadow: '投影', box: '底板', plain: '纯文字' } as const
const colors = [{ name: '暖白', value: warmWhite }, { name: '白色', value: '#ffffff' }, { name: '暖黄', value: '#ffd166' }, { name: '天蓝', value: '#7dd3fc' }, { name: '薄荷绿', value: '#86efac' }, { name: '柔粉', value: '#f9a8d4' }, { name: '黑色', value: '#000000' }]
const captionStyle = computed(() => ({
  fontSize: `${subtitle.value.fontSize / 19.2}cqw`,
  color: subtitle.value.textColor,
  fontWeight: subtitle.value.bold ? 700 : 400,
  WebkitTextStroke: subtitle.value.style === 'outline' ? `.26cqw ${subtitle.value.effectColor}` : '0 transparent',
  textShadow: subtitle.value.style === 'shadow' ? `.15625cqw .15625cqw .41667cqw ${subtitle.value.effectColor}` : 'none',
  backgroundColor: subtitle.value.style === 'box' ? `${subtitle.value.effectColor}b8` : 'transparent',
}))
function updateSubtitle(value: Partial<StaticVideoConfig['subtitle']>) {
  emit('update:modelValue', { ...props.modelValue, ...value })
}
</script>

<template>
  <div class="static-settings">
    <div
      class="static-preview"
      aria-label="静态图文排版预览"
    >
      <img
        v-if="backgroundUrl"
        :src="backgroundUrl"
        alt="视频背景图"
        :style="{ objectFit: fit }"
      >
      <slot v-else-if="!coverText">
        <span class="static-placeholder">{{ placeholder }}</span>
      </slot>
      <canvas
        v-if="coverText"
        ref="canvas"
        class="reading-layout"
        width="1920"
        height="1080"
        :aria-label="'典藏蓝金视频排版 · ' + coverText.title"
      />
      <div
        class="static-caption"
        :style="{ bottom: coverText && modelValue.position === 'bottom' ? (1080 - readingTrack.captionBottom) / 10.8 + '%' : undefined }"
        :class="{ centered: modelValue.position === 'center', 'reading-center': caption?.center === 640 }"
      >
        <span
          class="static-caption-text"
          :class="{ 'with-box': subtitle.style === 'box' }"
          :style="captionStyle"
        >{{ caption?.lines.join('\n') ?? previewText }}</span>
      </div>
    </div>
    <p class="muted">
      {{ coverText ? '正文预览 · 开场大标题在第 5 秒开始缩小。' : '排版预览 · 1920 × 1080。' }}{{ coverText && modelValue.position === 'center' ? '居中字幕优先放在左侧，较长的句子会扩展到全宽。' : '' }}导出前会检查全部字幕是否能放入两行，最终效果请查看试片。
    </p>
    <div class="static-controls">
      <div class="static-size">
        <label :for="`${prefix}-font-size`">字幕字号（48—120 px）</label>
        <div class="static-size-inputs">
          <Slider
            :id="`${prefix}-font-slider`"
            class="flex-1 min-w-[100px]"
            :model-value="[Math.max(48, Math.min(120, Number.isFinite(modelValue.fontSize) ? modelValue.fontSize : 72))]"
            :min="48"
            :max="120"
            :step="1"
            :disabled="disabled"
            aria-label="字幕字号滑块"
            @update:model-value="$event?.[0] !== undefined && updateSubtitle({ fontSize: $event[0] })"
          />
          <Input
            :id="`${prefix}-font-size`"
            type="number"
            min="48"
            max="120"
            step="1"
            :model-value="modelValue.fontSize"
            :disabled="disabled"
            @update:model-value="updateSubtitle({ fontSize: Number($event) })"
          />
        </div>
      </div>
      <div>
        <label :for="`${prefix}-position`">字幕位置</label>
        <Select
          :model-value="modelValue.position"
          :disabled="disabled"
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
          :disabled="disabled"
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
            :disabled="disabled"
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
              :disabled="disabled"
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
            :disabled="disabled"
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
        :disabled="disabled"
        @click="updateSubtitle({ bold: !subtitle.bold })"
      >
        {{ subtitle.bold ? '已加粗' : '加粗字幕' }}
      </Button>
    </div>
    <p
      v-if="!Number.isInteger(modelValue.fontSize) || modelValue.fontSize < 48 || modelValue.fontSize > 120"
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
.static-preview { container-type: inline-size; position: relative; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border-radius: 8px; }
.static-preview img { width: 100%; height: 100%; }
.static-preview :deep(canvas) { width: 100%; height: 100%; max-height: none; }
.reading-layout { position: absolute; inset: 0; }
.reading-layout:first-child { background: #18293b; }
.static-placeholder { position: absolute; inset: 20% 0 auto; color: #aaa; text-align: center; }
.static-caption { position: absolute; left: 8%; width: 84%; bottom: 10%; text-align: center; font-family: 'LXGW WenKai', 'Microsoft YaHei', sans-serif; line-height: 1.35; overflow-wrap: anywhere; white-space: pre-wrap; }
.static-caption-text { display: inline-block; max-width: 100%; line-height: 1.35; paint-order: stroke fill; vertical-align: bottom; }
.static-caption-text.with-box { padding: .625cqw 1.25cqw; border-radius: .625cqw; }
.static-caption.centered { bottom: auto; top: 50%; transform: translateY(-50%); }
.static-caption.reading-center { left: 4.16667%; width: 58.33333%; }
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
