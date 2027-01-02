<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { Button } from '@/components/ui/button'
import AppIcon from './AppIcon.vue'
import OperationFeedback from './OperationFeedback.vue'
import { activateVoiceReminders, initializeVoiceReminders, previewVoiceReminder, receiveWorkflowCompletion, setVoiceReminders, stopVoiceReminders, voiceReminders, type WorkflowCompletion } from '../services/voiceReminders'

const { enabled, playing, error } = voiceReminders
const listenerError = ref('')
let unlisten: UnlistenFn | undefined
let disposed = false
initializeVoiceReminders()
onMounted(async () => {
  globalThis.addEventListener('pointerdown', activateVoiceReminders)
  globalThis.addEventListener('click', activateVoiceReminders)
  globalThis.addEventListener('keydown', activateVoiceReminders)
  if (!isTauri()) return
  try {
    const stop = await listen<WorkflowCompletion>('workflow-completed', event => receiveWorkflowCompletion(event.payload))
    if (disposed) stop()
    else unlisten = stop
  } catch { listenerError.value = '语音提醒连接失败，请重新打开应用；任务结果仍可在原页面查看。' }
})
onBeforeUnmount(() => {
  disposed = true
  unlisten?.()
  globalThis.removeEventListener('pointerdown', activateVoiceReminders)
  globalThis.removeEventListener('click', activateVoiceReminders)
  globalThis.removeEventListener('keydown', activateVoiceReminders)
  stopVoiceReminders()
})
</script>

<template>
  <div
    class="voice-control"
    :class="{ 'is-enabled': enabled, 'is-playing': playing }"
  >
    <Button
      variant="ghost"
      class="voice-toggle"
      :class="{ 'is-playing': playing }"
      role="switch"
      aria-label="语音提醒"
      :aria-checked="enabled"
      :title="playing ? '正在播放语音提醒，点击关闭并停止' : enabled ? '语音提醒已开启，点击关闭' : '语音提醒已关闭，点击开启'"
      @click="setVoiceReminders(!enabled)"
    >
      <span
        :key="playing ? 'playing' : enabled ? 'enabled' : 'disabled'"
        class="voice-icon"
        aria-hidden="true"
      >
        <span
          v-if="playing"
          class="voice-wave"
        ><i /><i /><i /><i /></span>
        <AppIcon
          v-else
          :name="enabled ? 'volume' : 'volumeOff'"
        />
      </span>
      <span class="voice-label">语音提醒{{ enabled ? '开' : '关' }}</span>
    </Button>
    <Button
      v-if="enabled"
      variant="ghost"
      size="icon-sm"
      class="voice-preview"
      :class="{ 'is-playing': playing }"
      :aria-label="playing ? '停止语音播放' : '试听语音提醒'"
      :title="playing ? '停止本轮语音，保留提醒开关' : '试听语音提醒'"
      @click="playing ? stopVoiceReminders() : previewVoiceReminder()"
    >
      <span
        :key="String(playing)"
        class="voice-icon"
        aria-hidden="true"
      ><AppIcon :name="playing ? 'stop' : 'play'" /></span>
    </Button>
    <span
      class="sr-only"
      role="status"
    >{{ playing ? '正在播放语音提醒' : '' }}</span>
    <OperationFeedback
      :error="listenerError || error"
      :announce="false"
    />
  </div>
</template>

<style scoped>
.voice-control {
  display: inline-flex;
  flex-shrink: 0;
  align-items: stretch;
  min-height: 36px;
  border: 1px solid var(--input-border);
  border-radius: 7px;
  background: var(--card);
  color: var(--text-secondary);
  box-shadow: 0 1px 2px 0 rgb(0 0 0 / 0.05);
  transition: color 180ms ease-out, background-color 180ms ease-out, border-color 180ms ease-out, box-shadow 180ms ease-out;
}
.voice-control:not(.is-enabled):hover {
  border-color: color-mix(in srgb, var(--muted-foreground) 60%, transparent);
  background: var(--secondary);
  color: var(--foreground);
}
.voice-control.is-enabled {
  border-color: var(--active-border);
  background: var(--accent);
  color: var(--primary);
}
.voice-control.is-playing {
  border-color: color-mix(in srgb, var(--primary) 55%, transparent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 12%, transparent);
}
.voice-toggle,
.voice-preview {
  height: auto;
  min-height: 34px;
  border: 0;
  background: transparent;
  color: inherit;
  box-shadow: none;
  font-family: var(--font-sans);
  transition: color 160ms ease-out, background-color 160ms ease-out;
}
.voice-toggle {
  padding: 6px 12px;
  border-radius: 6px;
}
.voice-control.is-enabled .voice-toggle {
  padding: 6px 10px 6px 12px;
  border-radius: 6px 0 0 6px;
}
.voice-preview {
  width: 32px;
  padding: 0;
  border-left: 1px solid color-mix(in srgb, var(--primary) 24%, transparent);
  border-radius: 0 6px 6px 0;
  color: color-mix(in srgb, var(--primary) 88%, transparent);
}
.voice-preview :deep(.app-icon) {
  width: 14px;
  height: 14px;
}
.voice-control:not(.is-enabled) .voice-toggle:hover {
  background: transparent;
  color: inherit;
}
.voice-control.is-enabled .voice-toggle:hover {
  background: color-mix(in srgb, var(--primary) 10%, transparent);
  color: var(--primary);
}
.voice-preview:hover {
  background: color-mix(in srgb, var(--primary) 14%, transparent);
  color: var(--primary);
}
.voice-preview.is-playing {
  background: color-mix(in srgb, var(--primary) 14%, transparent);
  color: var(--primary);
}
.voice-preview.is-playing:hover {
  background: color-mix(in srgb, var(--primary) 22%, transparent);
}
.voice-toggle:active,
.voice-preview:active {
  transform: none;
  translate: none;
}
.voice-control.is-enabled .voice-toggle:active,
.voice-preview:active {
  background: color-mix(in srgb, var(--primary) 18%, transparent);
}
.voice-toggle:active .voice-icon,
.voice-preview:active .voice-icon {
  transform: scale(0.9);
}
.voice-toggle:focus-visible,
.voice-preview:focus-visible {
  position: relative;
  z-index: 1;
  outline: 2px solid var(--info);
  outline-offset: 2px;
  box-shadow: none;
}
.voice-icon {
  display: inline-grid;
  place-items: center;
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  animation: voice-icon-in 180ms ease-out;
  transition: transform 90ms ease-out;
}
.voice-wave {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 2px;
  width: 16px;
  height: 16px;
}
.voice-wave i {
  width: 2px;
  height: 12px;
  border-radius: 2px;
  background: currentColor;
  animation: voice-wave 800ms ease-in-out infinite alternate;
}
.voice-wave i:nth-child(1) { height: 7px; animation-delay: -300ms; }
.voice-wave i:nth-child(2) { animation-delay: -600ms; }
.voice-wave i:nth-child(3) { height: 15px; animation-delay: -100ms; }
.voice-wave i:nth-child(4) { height: 9px; animation-delay: -450ms; }
@keyframes voice-icon-in {
  from { opacity: 0; transform: scale(0.8); }
  to { opacity: 1; transform: scale(1); }
}
@keyframes voice-wave {
  from { transform: scaleY(0.4); }
  to { transform: scaleY(1); }
}
@media (max-width: 479px) {
  .voice-toggle,
  .voice-control.is-enabled .voice-toggle {
    width: 34px;
    padding: 0;
  }
  .voice-label {
    display: none;
  }
}
@media (prefers-reduced-motion: reduce) {
  .voice-control,
  .voice-toggle,
  .voice-preview,
  .voice-icon {
    transition: none;
  }
  .voice-toggle:active .voice-icon,
  .voice-preview:active .voice-icon {
    transform: none;
  }
  .voice-icon,
  .voice-wave i {
    animation: none;
  }
}
</style>
