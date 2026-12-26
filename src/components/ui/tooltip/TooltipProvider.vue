<script setup lang="ts">
import type { TooltipProviderProps } from 'reka-ui'
import { TooltipProvider } from 'reka-ui'

defineOptions({ name: 'UiTooltipProvider' })

const props = withDefaults(defineProps<TooltipProviderProps>(), { delayDuration: 200 })
</script>

<template>
  <TooltipProvider v-bind="props">
    <slot />
  </TooltipProvider>
</template>
