<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import OperationFeedback from './OperationFeedback.vue'
import { useOperation } from '../composables/useOperation'
import { chooseAudio, linkAsset, mediaSource } from '../services/projects'
import type { Asset } from '../types/project'
import type { BackgroundMusic } from '../types/video'

const props = defineProps<{ modelValue: BackgroundMusic | null; projectId: string; chapterId?: string | null; assets: Asset[]; disabled: boolean; prefix: string; defaultVolume?: number }>()
const emit = defineEmits<{ 'update:modelValue': [value: BackgroundMusic | null]; 'refresh-assets': []; working: [value: boolean] }>()
const { busy, error, message, run } = useOperation()
const music = computed(() => props.assets.filter(asset => asset.assetType === 'audio' && asset.existsStatus === 'available'))
const source = ref('')
const player = ref<globalThis.HTMLAudioElement>()
watch(busy, value => emit('working', value), { flush: 'sync' })
function select(value: unknown) {
  emit('update:modelValue', value === 'none' ? null : { assetId: String(value), sha256: '', volume: props.modelValue?.volume ?? props.defaultVolume ?? 0.12 })
}
const importMusic = () => run(async () => {
  const path = await chooseAudio()
  if (typeof path !== 'string') return
  const id = await linkAsset(props.projectId, path, null, props.chapterId ?? null)
  select(id)
  emit('refresh-assets')
})
watch(() => [props.projectId, props.modelValue?.assetId], async (_value, _old, onCleanup) => {
  player.value?.pause()
  source.value = ''; error.value = ''
  let current = true
  onCleanup(() => { current = false })
  if (!props.modelValue) return
  try {
    const url = await mediaSource(props.projectId, props.modelValue.assetId)
    if (current) source.value = url
  } catch (cause) { if (current) error.value = `音乐无法读取：${String(cause)}` }
}, { immediate: true })
watch(() => props.disabled, value => { if (value) player.value?.pause() })
function exclusivePlayback(event: globalThis.Event) {
  if (event.target instanceof globalThis.HTMLMediaElement && event.target !== player.value && !event.target.paused) player.value?.pause()
}
onMounted(() => globalThis.document.addEventListener('play', exclusivePlayback, true))
onBeforeUnmount(() => { player.value?.pause(); emit('working', false); globalThis.document.removeEventListener('play', exclusivePlayback, true) })
</script>

<template>
  <section
    class="music-settings"
    aria-label="背景音乐设置"
  >
    <div class="music-controls">
      <div class="music-choice">
        <label :for="`${prefix}-music`">背景音乐</label>
        <Select
          :model-value="modelValue?.assetId ?? 'none'"
          :disabled="disabled || busy"
          @update:model-value="select"
        >
          <SelectTrigger :id="`${prefix}-music`">
            <SelectValue placeholder="选择音乐" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="none">
              不使用背景音乐
            </SelectItem>
            <SelectItem
              v-for="asset in music"
              :key="asset.id"
              :value="asset.id"
            >
              {{ asset.originalName }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <Button
        variant="outline"
        :disabled="disabled || busy"
        @click="importMusic"
      >
        选择本地音乐
      </Button>
      <div
        v-if="modelValue"
        class="music-volume"
      >
        <label :for="`${prefix}-music-volume`">配乐音量 · {{ Math.round(modelValue.volume * 100) }}%</label>
        <input
          :id="`${prefix}-music-volume`"
          type="range"
          min="0"
          max="50"
          step="1"
          :value="Math.round(modelValue.volume * 100)"
          :disabled="disabled || busy"
          @input="emit('update:modelValue', { ...modelValue, volume: Number(($event.target as HTMLInputElement).value) / 100 })"
        >
      </div>
    </div>
    <p class="muted">
      推荐舒缓古琴、古筝等无人声国风音乐，音量从 12% 开始。请使用有授权的曲目；导出自动循环并淡入淡出。
    </p>
    <template v-if="modelValue && source && !disabled">
      <audio
        ref="player"
        :src="source"
        :volume="modelValue.volume"
        controls
        preload="metadata"
        aria-label="背景音乐原曲试听"
        @error="error = '音乐无法试听，请检查文件或更换音频格式。'"
      />
      <p class="muted">
        这里试听原曲；保存设置后生成试片，可检查配乐与旁白的实际混合效果。
      </p>
    </template>
    <OperationFeedback
      :error="error"
      :message="message"
    />
  </section>
</template>

<style scoped>
.music-settings { display: grid; gap: 12px; min-width: 0; }
.music-controls { display: flex; align-items: end; flex-wrap: wrap; gap: 16px; }
.music-choice { flex: 1; min-width: 180px; }
.music-volume { min-width: 180px; }
.music-controls label { display: block; margin: 0 0 8px; }
.music-volume input { width: 100%; min-height: 36px; accent-color: var(--primary); }
audio { width: 100%; max-width: 480px; }
</style>
