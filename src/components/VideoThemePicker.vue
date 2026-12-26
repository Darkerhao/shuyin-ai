<script setup lang="ts">
import { computed, ref } from 'vue'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from './AppIcon.vue'
import { videoThemes } from '../types/video'
import { filterVideoThemes, videoThemeCatalog, videoThemeCategories, videoThemeCategoryLabels, type VideoThemeCategory, type VideoThemeKey } from '../modules/video/themeCatalog'

withDefaults(defineProps<{
  id?: string
  disabled?: boolean
  displayLabel?: string
  compact?: boolean
  compactLabel?: string
}>(), { id: undefined, disabled: false, displayLabel: undefined, compact: false, compactLabel: '选择风格' })

const theme = defineModel<VideoThemeKey>({ required: true })
const open = ref(false)
const category = ref<'all' | VideoThemeCategory>('all')
const keyword = ref('')

const currentMeta = computed(() => videoThemeCatalog[theme.value])
const filtered = computed(() => filterVideoThemes(category.value, keyword.value))
const categoryCounts = computed(() => {
  const counts: Record<VideoThemeCategory, number> = { 'hand-drawn': 0, 'eastern-art': 0, 'three-d': 0, 'comic-pixel': 0, 'diagram-tech': 0 }
  for (const key of Object.keys(videoThemes) as VideoThemeKey[]) counts[videoThemeCatalog[key].category]++
  return counts
})

function pick(key: VideoThemeKey) {
  theme.value = key
  open.value = false
}
</script>

<template>
  <Dialog v-model:open="open">
    <div
      v-if="!compact"
      class="grid min-w-0 gap-2"
    >
      <div class="flex min-w-0 items-center gap-2 max-[520px]:flex-col max-[520px]:items-stretch">
        <Select
          v-model="theme"
          :disabled="disabled"
        >
          <SelectTrigger
            :id="id"
            class="w-full min-w-0 flex-1"
          >
            <SelectValue>{{ displayLabel ?? videoThemes[theme] }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(name, key) in videoThemes"
              :key="key"
              :value="key"
            >
              {{ name }}
            </SelectItem>
          </SelectContent>
        </Select>
        <DialogTrigger as-child>
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-9 shrink-0 px-3"
            :disabled="disabled"
          >
            <AppIcon name="palette" />浏览风格
          </Button>
        </DialogTrigger>
      </div>
      <div
        v-if="!displayLabel || displayLabel === videoThemes[theme]"
        class="flex flex-wrap items-center gap-x-2 gap-y-1.5 rounded-lg border border-border bg-input-surface/72 px-2.5 py-2 text-xs leading-normal"
      >
        <span
          class="inline-flex shrink-0 items-center gap-[3px]"
          aria-hidden="true"
        >
          <i
            v-for="(color, index) in currentMeta.palette"
            :key="index"
            class="inline-block size-[11px] rounded-full border border-foreground/20"
            :style="{ backgroundColor: color }"
          />
        </span>
        <Badge
          variant="secondary"
          class="rounded-full px-1.5 py-0 text-[11px] font-medium text-[var(--text-secondary)]"
        >
          {{ videoThemeCategoryLabels[currentMeta.category] }}
        </Badge>
        <Badge
          v-if="currentMeta.badge"
          variant="outline"
          class="rounded-full border-[var(--video-border)] bg-[var(--video-surface)] px-1.5 py-0 text-[11px] font-semibold text-[var(--video-accent)]"
        >
          {{ currentMeta.badge }}
        </Badge>
        <span class="min-w-0 flex-[1_1_180px] text-muted-foreground">{{ currentMeta.summary }}</span>
      </div>
    </div>
    <DialogTrigger
      v-else
      as-child
    >
      <Button
        type="button"
        variant="outline"
        :disabled="disabled"
      >
        <AppIcon name="palette" />{{ compactLabel }}
      </Button>
    </DialogTrigger>
    <DialogContent class="flex max-h-[calc(100dvh-3rem)] w-[min(920px,calc(100vw-2rem))] max-w-none flex-col gap-4 p-5 max-[520px]:p-4">
      <div class="flex items-start justify-between gap-4">
        <div>
          <DialogTitle class="text-lg font-semibold text-foreground">
            选择视频画面风格（42 套）
          </DialogTitle>
          <DialogDescription class="mt-1">
            按分类筛选或搜索关键词，点击卡片立即选中；试片与成片将固定使用所选风格。
          </DialogDescription>
        </div>
        <DialogClose as-child>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label="关闭风格选择"
          >
            <AppIcon name="close" />
          </Button>
        </DialogClose>
      </div>
      <div class="grid gap-3">
        <div class="relative flex items-center">
          <AppIcon
            name="search"
            class="pointer-events-none absolute left-3 size-[15px] text-muted-foreground"
          />
          <Input
            v-model="keyword"
            type="search"
            class="pl-9"
            placeholder="搜索风格名称、类型或特性（如：3D、漫画、水墨、黑板）"
            aria-label="搜索视频画面风格"
          />
        </div>
        <div
          class="flex flex-wrap gap-2"
          role="group"
          aria-label="按风格分类筛选"
        >
          <Button
            type="button"
            size="sm"
            :variant="category === 'all' ? 'default' : 'outline'"
            :aria-pressed="category === 'all'"
            @click="category = 'all'"
          >
            全部 ({{ Object.keys(videoThemes).length }})
          </Button>
          <Button
            v-for="item in videoThemeCategories"
            :key="item.key"
            type="button"
            size="sm"
            :variant="category === item.key ? 'default' : 'outline'"
            :aria-pressed="category === item.key"
            @click="category = item.key"
          >
            {{ item.label }} ({{ categoryCounts[item.key] }})
          </Button>
        </div>
      </div>
      <div class="min-h-0 overflow-y-auto p-0.5">
        <div
          v-if="filtered.length"
          class="grid grid-cols-1 gap-3 min-[521px]:grid-cols-2 min-[781px]:grid-cols-3"
        >
          <button
            v-for="item in filtered"
            :key="item.key"
            type="button"
            class="theme-card grid content-start overflow-hidden rounded-lg border p-0 text-left text-inherit transition-[border-color,transform] duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-info motion-safe:hover:-translate-y-px"
            :class="theme === item.key ? 'is-selected border-primary bg-accent' : 'border-border bg-input-surface hover:border-[var(--active-border)]'"
            :aria-pressed="theme === item.key"
            @click="pick(item.key)"
          >
            <div
              class="relative h-[54px] overflow-hidden border-b border-border/60"
              :style="{ background: `linear-gradient(135deg, ${item.meta.palette[0]} 0%, ${item.meta.palette[0]} 58%, ${item.meta.palette[1]} 100%)` }"
              aria-hidden="true"
            >
              <span
                class="absolute bottom-2.5 left-3 h-2 w-[34px] rounded-full shadow-[0_2px_6px_#00000033]"
                :style="{ backgroundColor: item.meta.palette[2] }"
              />
              <span
                class="absolute bottom-2.5 left-[52px] h-2 w-[18px] rounded-full opacity-75"
                :style="{ backgroundColor: item.meta.palette[1] }"
              />
              <span
                v-if="item.meta.badge"
                class="absolute top-2 left-2.5 rounded-full bg-slate-950/80 px-1.5 py-px text-[10px] font-semibold text-slate-50"
              >{{ item.meta.badge }}</span>
              <span
                v-if="theme === item.key"
                class="absolute top-2 right-2 grid size-[22px] place-items-center rounded-full bg-primary text-primary-foreground"
              ><AppIcon
                name="check"
                class="size-[13px] stroke-[2.5]"
              /></span>
            </div>
            <div class="grid gap-1 px-3 pt-2.5 pb-3">
              <div class="flex items-baseline justify-between gap-2">
                <strong class="text-[13px] font-bold text-heading">{{ item.name }}</strong>
                <span class="whitespace-nowrap text-[11px] text-muted-foreground">{{ videoThemeCategoryLabels[item.meta.category] }}</span>
              </div>
              <p class="m-0 text-xs leading-[1.55] text-muted-foreground">
                {{ item.meta.summary }}
              </p>
            </div>
          </button>
        </div>
        <p
          v-else
          class="m-0 px-4 py-9 text-center text-[13px] text-muted-foreground"
        >
          没有匹配的画面风格，换个关键词或切换「全部」查看。
        </p>
      </div>
    </DialogContent>
  </Dialog>
</template>
