<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiTableCell' })

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
</script>

<template>
  <td
    data-slot="table-cell"
    :class="cn('p-3 align-top text-xs text-foreground [&:has([role=checkbox])]:pr-0', props.class)"
  >
    <slot />
  </td>
</template>
