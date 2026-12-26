<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import type { AlertVariants } from '.'
import { cn } from '@/lib/utils'
import { alertVariants } from '.'

defineOptions({ name: 'UiAlert' })

const props = withDefaults(defineProps<{
  class?: HTMLAttributes['class']
  variant?: AlertVariants['variant']
  role?: string
}>(), {
  class: undefined,
  variant: undefined,
  role: 'alert',
})
</script>

<template>
  <div
    data-slot="alert"
    :role="role || undefined"
    :class="cn(alertVariants({ variant }), props.class)"
  >
    <slot />
  </div>
</template>
