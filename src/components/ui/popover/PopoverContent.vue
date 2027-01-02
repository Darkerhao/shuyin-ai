<script setup lang="ts">
import type { PopoverContentEmits, PopoverContentProps } from 'reka-ui'
import type { HTMLAttributes } from 'vue'
import { reactiveOmit } from '@vueuse/core'
import { PopoverContent, PopoverPortal, useForwardPropsEmits } from 'reka-ui'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiPopoverContent', inheritAttrs: false })

const props = withDefaults(
  defineProps<PopoverContentProps & { class?: HTMLAttributes['class'] }>(),
  { align: 'center', sideOffset: 6, collisionPadding: 12, class: undefined },
)
const emits = defineEmits<PopoverContentEmits>()
const forwarded = useForwardPropsEmits(reactiveOmit(props, 'class'), emits)
</script>

<template>
  <PopoverPortal>
    <PopoverContent
      v-bind="{ ...$attrs, ...forwarded }"
      data-slot="popover-content"
      :class="cn(
        'z-50 w-72 max-w-[calc(100vw-24px)] max-h-(--reka-popover-content-available-height) origin-(--reka-popover-content-transform-origin) overflow-y-auto rounded-lg border border-border bg-popover p-4 text-popover-foreground shadow-[var(--overlay-shadow)] outline-none',
        props.class,
      )"
    >
      <slot />
    </PopoverContent>
  </PopoverPortal>
</template>
