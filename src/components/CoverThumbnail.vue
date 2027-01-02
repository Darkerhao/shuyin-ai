<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { releaseObjectUrl } from '../lib/objectUrl'
import { readCoverExport } from '../services/covers'
import { decodeBackground } from '../services/coverRenderer'
import type { CoverVersion } from '../types/cover'
import { Button } from './ui/button'
import AppIcon from './AppIcon.vue'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
const props = defineProps<{ cover: CoverVersion; expandable?: boolean }>()
const url = ref('')
const error = ref('')
const preview = ref(false)
let request = 0
watch(() => props.cover, async cover => {
  const current = ++request
  preview.value = false
  releaseObjectUrl(url.value)
  url.value = ''; error.value = ''
  try {
    const image = await decodeBackground(await readCoverExport(cover.projectId, cover.id))
    if (current === request) url.value = image.src
    else releaseObjectUrl(image.src)
  } catch { if (current === request) error.value = '封面文件不可用，请重新导出或选择。' }
}, { immediate: true })
onBeforeUnmount(() => { request++; releaseObjectUrl(url.value) })
</script>
<template>
  <figure class="mt-3 space-y-2 rounded-lg border bg-muted/30 p-3">
    <Dialog
      v-if="url && expandable"
      v-model:open="preview"
    >
      <DialogTrigger as-child>
        <button
          type="button"
          class="cover-thumbnail-open"
          :aria-label="`放大查看封面 v${cover.versionNo}`"
        >
          <img
            :src="url"
            :alt="`封面 v${cover.versionNo}：${cover.config.title}`"
            @error="error = '封面图片无法显示，请重新导出。'"
          >
          <span><AppIcon name="eye" />放大查看</span>
        </button>
      </DialogTrigger>
      <DialogContent class="max-w-[min(880px,calc(100vw-2rem))] gap-3 p-4">
        <DialogTitle class="sr-only">
          封面 v{{ cover.versionNo }} 放大预览
        </DialogTitle>
        <div class="flex items-center justify-between gap-3 text-sm">
          <span>v{{ cover.versionNo }} · {{ cover.config.width }} × {{ cover.config.height }}</span>
          <DialogClose as-child>
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label="关闭封面预览"
            >
              <AppIcon name="close" />
            </Button>
          </DialogClose>
        </div>
        <img
          :src="url"
          :alt="`封面 v${cover.versionNo}：${cover.config.title}`"
          class="mx-auto block max-h-[calc(100dvh-180px)] max-w-full object-contain"
        >
        <DialogDescription>仅查看已导出封面，当前编辑保持不变。</DialogDescription>
      </DialogContent>
    </Dialog>
    <img
      v-else-if="url"
      :src="url"
      :alt="`封面 v${cover.versionNo}：${cover.config.title}`"
      class="mx-auto max-h-44 max-w-full rounded object-contain"
      @error="error = '封面图片无法显示，请重新导出。'"
    >
    <p
      v-if="error"
      class="error"
      role="alert"
    >
      {{ error }}
    </p>
    <figcaption class="text-sm">
      v{{ cover.versionNo }} · {{ cover.config.title }}<span class="block text-xs text-muted-foreground">{{ cover.config.width }} × {{ cover.config.height }}</span>
    </figcaption>
  </figure>
</template>

<style scoped>
.cover-thumbnail-open { display: grid; place-items: center; position: relative; width: 100%; height: 184px; padding: 12px; border: 0; border-radius: 8px; background: var(--terminal); cursor: zoom-in; }
.cover-thumbnail-open img { max-height: 160px; max-width: 100%; object-fit: contain; border-radius: 3px; box-shadow: 0 8px 18px #00000026; transition: transform 200ms; }
.cover-thumbnail-open > span { display: flex; align-items: center; gap: 5px; position: absolute; bottom: 8px; padding: 4px 8px; border-radius: 6px; background: var(--popover); color: var(--foreground); font-size: 11px; }
.cover-thumbnail-open .app-icon { width: 13px; height: 13px; }
.cover-thumbnail-open:focus-visible { outline: 2px solid var(--info); outline-offset: 3px; }
@media (hover: hover) and (prefers-reduced-motion: no-preference) { .cover-thumbnail-open:hover img { transform: translateY(-3px) scale(1.03); } }
</style>
