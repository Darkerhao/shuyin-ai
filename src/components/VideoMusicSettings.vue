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
    class="grid min-w-0 gap-3"
    aria-label="背景音乐设置"
  >
    <div class="flex flex-wrap items-end gap-4">
      <span
        :id="`${prefix}-music-label`"
        class="flex-[1_0_180px]"
      >背景音乐 · 已关联 {{ music.length }} 首</span>
      <Button
        variant="outline"
        :disabled="disabled || busy"
        @click="importMusic"
      >
        选择本地音乐
      </Button>
      <div
        v-if="modelValue"
        class="min-w-[180px]"
      >
        <label
          :for="`${prefix}-music-volume`"
          class="mb-2 block"
        >配乐音量 · {{ Math.round(modelValue.volume * 100) }}%</label>
        <input
          :id="`${prefix}-music-volume`"
          type="range"
          min="0"
          max="50"
          step="1"
          class="min-h-9 w-full accent-primary"
          :value="Math.round(modelValue.volume * 100)"
          :disabled="disabled || busy"
          @input="emit('update:modelValue', { ...modelValue, volume: Number(($event.target as HTMLInputElement).value) / 100 })"
        >
      </div>
    </div>
    <fieldset
      :id="`${prefix}-music`"
      class="m-0 grid max-h-[240px] min-w-0 gap-2 overflow-y-auto border-0 p-0"
      :aria-labelledby="`${prefix}-music-label`"
      :disabled="disabled || busy"
    >
      <label class="m-0 flex min-h-11 cursor-pointer items-center gap-2.5 rounded-lg border border-border px-3 py-2.5 has-[input:checked]:border-primary has-[input:checked]:bg-primary/8 has-[input:disabled]:cursor-not-allowed has-[input:disabled]:opacity-60">
        <input
          type="radio"
          :name="`${prefix}-music`"
          value="none"
          class="shrink-0 accent-primary"
          :checked="!modelValue"
          @change="select('none')"
        >
        <span class="min-w-0 break-words">不使用背景音乐</span>
      </label>
      <label
        v-for="asset in music"
        :key="asset.id"
        class="m-0 flex min-h-11 cursor-pointer items-center gap-2.5 rounded-lg border border-border px-3 py-2.5 has-[input:checked]:border-primary has-[input:checked]:bg-primary/8 has-[input:disabled]:cursor-not-allowed has-[input:disabled]:opacity-60"
      >
        <input
          type="radio"
          :name="`${prefix}-music`"
          :value="asset.id"
          class="shrink-0 accent-primary"
          :checked="modelValue?.assetId === asset.id"
          :disabled="asset.existsStatus !== 'available'"
          @change="select(asset.id)"
        >
        <span class="min-w-0 break-words">{{ asset.originalName }}<small v-if="asset.existsStatus !== 'available'"> · 文件不可用，请在素材管理中重新定位</small></span>
      </label>
    </fieldset>
    <p
      v-if="!music.length"
      class="muted m-0"
    >
      本书还没有关联音乐，选择本地音乐后会显示在这里，整书和各章节均可复用。
    </p>
    <p class="muted m-0">
      推荐舒缓古琴、古筝等无人声国风音乐，音量从 12% 开始。请使用有授权的曲目；导出自动循环并淡入淡出。
    </p>
    <template v-if="modelValue && source && !disabled">
      <audio
        ref="player"
        :src="source"
        :volume="modelValue.volume"
        controls
        preload="metadata"
        class="w-full max-w-[480px]"
        aria-label="背景音乐原曲试听"
        @error="error = '音乐无法试听，请检查文件或更换音频格式。'"
      />
      <p class="muted m-0">
        这里试听原曲；保存设置后生成试片，可检查配乐与旁白的实际混合效果。
      </p>
    </template>
    <OperationFeedback
      :error="error"
      :message="message"
    />
  </section>
</template>
