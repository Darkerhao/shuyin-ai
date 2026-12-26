<script setup lang="ts">
import type { DropdownMenuLabelProps } from 'reka-ui'
import type { HTMLAttributes } from 'vue'
import { reactiveOmit } from '@vueuse/core'
import { DropdownMenuLabel, useForwardProps } from 'reka-ui'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiDropdownMenuLabel' })

const props = defineProps<DropdownMenuLabelProps & { class?: HTMLAttributes['class'] }>()
const forwarded = useForwardProps(reactiveOmit(props, 'class'))
</script>

<template>
  <DropdownMenuLabel
    data-slot="dropdown-menu-label"
    v-bind="forwarded"
    :class="cn('px-2.5 py-1.5 text-xs font-medium text-muted-foreground break-words', props.class)"
  >
    <slot />
  </DropdownMenuLabel>
</template>
