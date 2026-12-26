<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiTableRow' })

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>

<template>
  <tr
    data-slot="table-row"
    :class="cn('border-b border-border transition-colors hover:bg-secondary/40', props.class)"
  >
    <slot />
  </tr>
</template>
