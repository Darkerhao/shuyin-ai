<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'
import { toast } from 'vue-sonner'
import { displayPath } from '@/lib/displayPath'
import { playVoiceReminder } from '../services/voiceReminders'

const props = withDefaults(defineProps<{
  error?: string
  message?: string
  variant?: 'success' | 'info' | 'warning'
  announce?: boolean
}>(), { error: '', message: '', variant: 'success', announce: true })
const emit = defineEmits<{ dismiss: [] }>()
let errorId: string | number | undefined
let messageId: string | number | undefined

// Existing messages are rendered silently on mount; only new feedback is spoken.
watch(() => props.error, value => {
  if (value && props.announce) playVoiceReminder('error')
})
watch(() => [props.message, props.variant] as const, ([message, variant]) => {
  if (message && variant === 'warning' && props.announce) playVoiceReminder('attention')
})

watch(() => props.error, value => {
  if (errorId !== undefined) toast.dismiss(errorId)
  errorId = value ? toast.error(displayPath(value), { duration: Infinity }) : undefined
}, { immediate: true })

watch(() => props.message, value => {
  if (messageId !== undefined) toast.dismiss(messageId)
  messageId = value ? toast[props.variant](displayPath(value), {
    duration: props.variant === 'warning' ? 8000 : 5000,
    onDismiss: () => { if (props.message === value) emit('dismiss') },
    onAutoClose: () => { if (props.message === value) emit('dismiss') },
  }) : undefined
}, { immediate: true })

onBeforeUnmount(() => {
  if (errorId !== undefined) toast.dismiss(errorId)
})
</script>

<template>
  <slot />
</template>
