<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui'
import type { HTMLAttributes } from 'vue'
import { reactiveOmit } from '@vueuse/core'
import { Primitive } from 'reka-ui'
import { cn } from '@/lib/utils'

defineOptions({ name: 'UiCard' })

const props = withDefaults(defineProps<PrimitiveProps & { class?: HTMLAttributes['class'] }>(), {
  as: 'div',
  class: undefined,
})

const delegatedProps = reactiveOmit(props, 'class')
</script>

<template>
  <Primitive
    data-slot="card"
    v-bind="delegatedProps"
    :class="cn('flex flex-col gap-4 rounded-lg border border-border bg-card py-5 text-card-foreground shadow-[var(--panel-shadow)]', props.class)"
  >
    <slot />
  </Primitive>
</template>
