<script setup lang="ts">
import type { DialogPortalProps } from 'reka-ui'
import { DialogPortal } from 'reka-ui'

defineOptions({ name: 'UiDialogPortal' })

const props = defineProps<DialogPortalProps>()
</script>

<template>
  <DialogPortal
    data-slot="dialog-portal"
    v-bind="props"
  >
    <slot />
  </DialogPortal>
</template>
