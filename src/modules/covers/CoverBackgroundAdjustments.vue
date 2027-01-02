<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { Slider } from '@/components/ui/slider'
import type { CoverConfig } from '../../types/cover'

defineProps<{
  draft: CoverConfig
  busy: boolean
  hasBackground: boolean
  backgroundOffset: { x: number; y: number }
}>()

const emit = defineEmits<{
  patchDraft: [patch: Partial<CoverConfig>]
}>()
</script>

<template>
  <div class="background-adjustments mt-5 rounded-lg border border-border bg-[color-mix(in_srgb,var(--input-surface)_60%,transparent)] p-4 font-sans text-xs leading-4">
    <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-[var(--text-secondary)]">
      <strong class="font-semibold">拖动画布调整背景，也可用下方滑块精确微调</strong><Button
        type="button"
        variant="ghost"
        class="h-auto border-0 bg-transparent p-0 font-sans text-xs font-medium leading-4 text-primary"
        :disabled="busy || !hasBackground"
        @click="emit('patchDraft', { backgroundX: 0.5, backgroundY: 0.5, backgroundZoom: 1 })"
      >
        重置背景位置
      </Button>
    </div>
    <div class="mt-3">
      <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
        <label
          for="background-zoom"
          class="m-0 font-inherit"
        >背景缩放</label><span>{{ draft.backgroundZoom.toFixed(2) }} 倍</span>
      </div>
      <Slider
        id="background-zoom"
        aria-label="背景缩放"
        :model-value="[draft.backgroundZoom]"
        :min="1"
        :max="3"
        :step="0.05"
        :disabled="busy || !hasBackground"
        @update:model-value="emit('patchDraft', { backgroundZoom: $event?.[0] ?? 1 })"
      />
    </div>
    <div class="mt-3">
      <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
        <label
          for="background-x"
          class="m-0 font-inherit"
        >背景水平位置</label><span>{{ backgroundOffset.x }} px</span>
      </div>
      <Slider
        id="background-x"
        aria-label="背景水平位置"
        :model-value="[draft.backgroundX]"
        :min="0"
        :max="1"
        :step="0.01"
        :disabled="busy || !hasBackground"
        @update:model-value="emit('patchDraft', { backgroundX: $event?.[0] ?? 0.5 })"
      />
    </div>
    <div class="mt-3">
      <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
        <label
          for="background-y"
          class="m-0 font-inherit"
        >背景垂直位置</label><span>{{ backgroundOffset.y }} px</span>
      </div>
      <Slider
        id="background-y"
        aria-label="背景垂直位置"
        :model-value="[draft.backgroundY]"
        :min="0"
        :max="1"
        :step="0.01"
        :disabled="busy || !hasBackground"
        @update:model-value="emit('patchDraft', { backgroundY: $event?.[0] ?? 0.5 })"
      />
    </div>
  </div>
</template>
