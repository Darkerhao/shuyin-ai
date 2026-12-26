<script setup lang="ts">
import type { DropdownMenuItemProps } from 'reka-ui'
import type { HTMLAttributes } from 'vue'
import { reactiveOmit } from '@vueuse/core'
import { DropdownMenuItem, useForwardProps } from 'reka-ui'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiDropdownMenuItem' })

const props = withDefaults(
  defineProps<DropdownMenuItemProps & { class?: HTMLAttributes['class']; variant?: 'default' | 'destructive' }>(),
  { class: undefined, variant: 'default' },
)
const forwarded = useForwardProps(reactiveOmit(props, 'class', 'variant'))
</script>

<template>
  <DropdownMenuItem
    data-slot="dropdown-menu-item"
    :data-variant="variant"
    v-bind="forwarded"
    :class="cn(
      'relative flex cursor-pointer select-none items-center gap-2 rounded-sm px-2.5 py-2 text-sm outline-none transition-colors data-[highlighted]:bg-secondary data-[highlighted]:text-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*=\'size-\'])]:size-4',
      variant === 'destructive' && 'text-destructive data-[highlighted]:bg-[var(--error-surface)] data-[highlighted]:text-destructive',
      props.class,
    )"
  >
    <slot />
  </DropdownMenuItem>
</template>
