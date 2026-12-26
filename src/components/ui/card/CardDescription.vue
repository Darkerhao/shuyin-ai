<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiCardDescription' })

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>

<template>
  <p
    data-slot="card-description"
    :class="cn('text-xs leading-relaxed text-muted-foreground', props.class)"
  >
    <slot />
  </p>
</template>
