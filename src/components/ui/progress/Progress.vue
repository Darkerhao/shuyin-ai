<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { ProgressIndicator, ProgressRoot } from 'reka-ui'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiProgress' })
const props = defineProps<{ modelValue?: number | null; class?: HTMLAttributes['class'] }>()
</script>

<template>
  <ProgressRoot
    data-slot="progress"
    :model-value="modelValue ?? null"
    :class="cn('relative h-2 w-full overflow-hidden rounded-full bg-primary/20', props.class)"
  >
    <ProgressIndicator
      data-slot="progress-indicator"
      class="progress-indicator h-full w-full origin-left rounded-full bg-primary"
      :style="modelValue == null ? undefined : { transform: `scaleX(${Math.max(0, Math.min(100, modelValue)) / 100})` }"
    />
  </ProgressRoot>
</template>

<style scoped>
.progress-indicator { transition: transform 180ms cubic-bezier(.22, 1, .36, 1); will-change: transform; }
.progress-indicator[data-state='indeterminate'] { width: 30%; animation: processing 2.4s ease-in-out infinite; }
@keyframes processing { from { transform: translateX(-100%); } to { transform: translateX(440%); } }
@media (prefers-reduced-motion: reduce) { .progress-indicator { animation: none !important; transition: none; } }
</style>
