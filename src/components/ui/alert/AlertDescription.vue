<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiAlertDescription' })

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>

<template>
  <div
    data-slot="alert-description"
    :class="cn('col-start-2 grid justify-items-start gap-1 text-xs leading-relaxed text-current/90 [&_p]:leading-relaxed', props.class)"
  >
    <slot />
  </div>
</template>
