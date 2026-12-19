<script setup lang="ts">
import { ref, watchEffect } from 'vue'
import { applyCoverTemplate, blueGoldLayout, newCover } from '../types/cover'
import { renderCover } from '../services/coverRenderer'

const props = defineProps<{ width: number; footer?: string }>()
const emit = defineEmits<{ 'layout-error': [message: string] }>()
const canvas = ref<globalThis.HTMLCanvasElement>()
watchEffect(() => {
  if (!canvas.value) return
  const config = newCover('真正的强者\n从不急于证明自己')
  config.width = props.width
  config.height = blueGoldLayout(props.width).height
  config.subtitle = '第三十八回 · 隆中对'
  config.footer = props.footer
  applyCoverTemplate(config, 'blueGold', '三国演义')
  try {
    renderCover(canvas.value, config, null)
    emit('layout-error', '')
  } catch (error) {
    emit('layout-error', error instanceof Error ? error.message : String(error))
  }
}, { flush: 'post' })
</script>

<template>
  <canvas
    ref="canvas"
    class="mx-auto max-h-48 max-w-full"
    aria-label="典藏蓝金排版预览"
  />
</template>
