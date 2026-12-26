<script setup lang="ts">
import { Button } from '@/components/ui/button'
import AppIcon from './AppIcon.vue'
defineProps<{ label: string; copied: boolean; disabled?: boolean; compact?: boolean }>()
const emit = defineEmits<{ click: [] }>()
</script>

<template>
  <Button
    type="button"
    :variant="compact ? 'ghost' : 'outline'"
    :size="compact ? 'sm' : 'default'"
    :disabled="disabled"
    :aria-label="label"
    :class="[
      { 'bg-accent text-primary': copied },
      compact ? 'h-4 p-0 font-mono text-xs leading-4 font-normal text-muted-foreground hover:bg-transparent hover:text-info' : '',
    ]"
    @click="emit('click')"
  >
    <AppIcon :name="copied ? 'check' : 'copy'" />
    <span
      class="inline-grid"
      aria-hidden="true"
    >
      <span
        class="[grid-area:1/1]"
        :style="{ visibility: copied ? 'hidden' : 'visible' }"
      >{{ label }}</span>
      <span
        v-if="copied"
        class="[grid-area:1/1]"
      >已复制</span>
    </span>
  </Button>
</template>
