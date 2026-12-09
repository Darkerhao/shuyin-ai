<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import OperationFeedback from './OperationFeedback.vue'
import { useOperation } from '../composables/useOperation'
import { chooseAudio, linkMusicAsset, mediaSource } from '../services/projects'
import type { Asset } from '../types/project'
import type { BackgroundMusic } from '../types/video'

const props = defineProps<{ modelValue: BackgroundMusic | null; projectId: string; chapterId?: string | null; assets: Asset[]; disabled: boolean; prefix: string; defaultVolume?: number }>()
const emit = defineEmits<{ 'update:modelValue': [value: BackgroundMusic | null]; 'refresh-assets': []; working: [value: boolean] }>()
const { busy, error, message, run } = useOperation()
const music = computed(() => props.assets.filter(asset => asset.assetType === 'audio'))
const source = ref('')
const player = ref<globalThis.HTMLAudioElement>()
watch(busy, value => emit('working', value), { flush: 'sync' })
function select(value: unknown) {
  emit('update:modelValue', value === 'none' ? null : { assetId: String(value), sha256: '', volume: props.modelValue?.volume ?? props.defaultVolume ?? 0.12 })
}
const importMusic = () => run(async () => {
  const path = await chooseAudio()
  if (typeof path !== 'string') return
  const id = await linkMusicAsset(props.projectId, path, props.chapterId ?? null)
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
      <span :id="`${prefix}-music-label`">背景音乐 · 已关联 {{ music.length }} 首</span>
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
    <fieldset
      :id="`${prefix}-music`"
      class="music-list"
      :aria-labelledby="`${prefix}-music-label`"
      :disabled="disabled || busy"
    >
      <label class="music-option">
        <input
          type="radio"
          :name="`${prefix}-music`"
          value="none"
          :checked="!modelValue"
          @change="select('none')"
        >
        <span>不使用背景音乐</span>
      </label>
      <label
        v-for="asset in music"
        :key="asset.id"
        class="music-option"
      >
        <input
          type="radio"
          :name="`${prefix}-music`"
          :value="asset.id"
          :checked="modelValue?.assetId === asset.id"
          :disabled="asset.existsStatus !== 'available'"
          @change="select(asset.id)"
        >
        <span>{{ asset.originalName }}<small v-if="asset.existsStatus !== 'available'"> · 文件不可用，请在素材管理中重新定位</small></span>
      </label>
    </fieldset>
    <p
      v-if="!music.length"
      class="muted"
    >
      本书还没有关联音乐，选择本地音乐后会显示在这里，整书和各章节均可复用。
    </p>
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
.music-controls > span { flex: 1 0 180px; }
.music-list { display: grid; gap: 8px; margin: 0; padding: 0; border: 0; min-width: 0; max-height: 240px; overflow-y: auto; }
.music-option { display: flex; align-items: center; gap: 10px; min-height: 44px; margin: 0; padding: 10px 12px; border: 1px solid var(--border); border-radius: 8px; cursor: pointer; }
.music-option:has(input:checked) { border-color: var(--primary); background: color-mix(in srgb, var(--primary) 8%, transparent); }
.music-option:has(input:disabled) { opacity: 0.6; cursor: not-allowed; }
.music-option input { flex-shrink: 0; accent-color: var(--primary); }
.music-option span { min-width: 0; overflow-wrap: anywhere; }
.music-volume { min-width: 180px; }
.music-controls label { display: block; margin: 0 0 8px; }
.music-volume input { width: 100%; min-height: 36px; accent-color: var(--primary); }
audio { width: 100%; max-width: 480px; }
</style>
