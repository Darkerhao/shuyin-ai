<script setup lang="ts">
import { computed, ref } from 'vue'
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle, DialogTrigger } from 'reka-ui'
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
  <DialogRoot v-model:open="open">
    <div
      v-if="!compact"
      class="theme-picker"
    >
      <div class="theme-picker-row">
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
            class="theme-browse-trigger"
            :disabled="disabled"
          >
            <AppIcon name="palette" />浏览风格
          </Button>
        </DialogTrigger>
      </div>
      <div
        v-if="!displayLabel || displayLabel === videoThemes[theme]"
        class="theme-selected-preview"
      >
        <span
          class="theme-swatches"
          aria-hidden="true"
        >
          <i
            v-for="(color, index) in currentMeta.palette"
            :key="index"
            :style="{ backgroundColor: color }"
          />
        </span>
        <span class="theme-category-pill">{{ videoThemeCategoryLabels[currentMeta.category] }}</span>
        <span
          v-if="currentMeta.badge"
          class="theme-capability-pill"
        >{{ currentMeta.badge }}</span>
        <span class="theme-selected-summary">{{ currentMeta.summary }}</span>
      </div>
    </div>
    <DialogTrigger
      v-else
      as-child
    >
      <Button
        type="button"
        variant="outline"
        class="theme-compact-trigger"
        :disabled="disabled"
      >
        <AppIcon name="palette" />{{ compactLabel }}
      </Button>
    </DialogTrigger>
    <DialogPortal>
      <DialogOverlay class="theme-dialog-overlay" />
      <DialogContent class="theme-dialog">
        <div class="theme-dialog-header">
          <div>
            <DialogTitle class="theme-dialog-title">
              选择视频画面风格（42 套）
            </DialogTitle>
            <DialogDescription class="theme-dialog-description">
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
        <div class="theme-dialog-toolbar">
          <div class="theme-search-box">
            <AppIcon name="search" />
            <Input
              v-model="keyword"
              type="search"
              placeholder="搜索风格名称、类型或特性（如：3D、漫画、水墨、黑板）"
              aria-label="搜索视频画面风格"
            />
          </div>
          <div
            class="theme-categories"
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
        <div class="theme-grid-wrap">
          <div
            v-if="filtered.length"
            class="theme-grid"
          >
            <button
              v-for="item in filtered"
              :key="item.key"
              type="button"
              class="theme-card"
              :class="{ 'is-selected': theme === item.key }"
              :aria-pressed="theme === item.key"
              @click="pick(item.key)"
            >
              <div
                class="theme-card-stage"
                :style="{ background: `linear-gradient(135deg, ${item.meta.palette[0]} 0%, ${item.meta.palette[0]} 58%, ${item.meta.palette[1]} 100%)` }"
                aria-hidden="true"
              >
                <span
                  class="theme-card-accent"
                  :style="{ backgroundColor: item.meta.palette[2] }"
                />
                <span
                  class="theme-card-ink"
                  :style="{ backgroundColor: item.meta.palette[1] }"
                />
                <span
                  v-if="item.meta.badge"
                  class="theme-card-badge"
                >{{ item.meta.badge }}</span>
                <span
                  v-if="theme === item.key"
                  class="theme-card-check"
                ><AppIcon name="check" /></span>
              </div>
              <div class="theme-card-body">
                <div class="theme-card-heading">
                  <strong>{{ item.name }}</strong>
                  <span>{{ videoThemeCategoryLabels[item.meta.category] }}</span>
                </div>
                <p>{{ item.meta.summary }}</p>
              </div>
            </button>
          </div>
          <p
            v-else
            class="theme-empty"
          >
            没有匹配的画面风格，换个关键词或切换「全部」查看。
          </p>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style scoped>
.theme-picker { display: grid; gap: 8px; min-width: 0; }
.theme-picker-row { display: flex; align-items: center; gap: 8px; min-width: 0; }
.theme-browse-trigger { flex-shrink: 0; height: 38px; padding-inline: 12px; }
.theme-selected-preview { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; padding: 8px 10px; border: 1px solid var(--border); border-radius: 10px; background: color-mix(in srgb, var(--input-surface) 72%, transparent); font-size: 12px; line-height: 1.5; }
.theme-swatches { display: inline-flex; align-items: center; gap: 3px; flex-shrink: 0; }
.theme-swatches i { display: inline-block; width: 11px; height: 11px; border-radius: 50%; border: 1px solid color-mix(in srgb, var(--foreground) 20%, transparent); }
.theme-category-pill { padding: 1px 7px; border-radius: 999px; background: var(--secondary); color: var(--text-secondary); font-size: 11px; font-weight: 500; }
.theme-capability-pill { padding: 1px 7px; border-radius: 999px; border: 1px solid var(--video-border); background: var(--video-surface); color: var(--video-accent); font-size: 11px; font-weight: 600; }
.theme-selected-summary { color: var(--muted-foreground); min-width: 0; flex: 1 1 180px; }
.theme-dialog-overlay { position: fixed; inset: 0; z-index: 50; background: #020617b3; backdrop-filter: blur(4px); }
.theme-dialog { position: fixed; z-index: 50; left: 50%; top: 50%; transform: translate(-50%, -50%); display: flex; flex-direction: column; gap: 16px; width: min(920px, calc(100vw - 32px)); max-height: calc(100dvh - 48px); padding: 20px; border: 1px solid var(--input-border); border-radius: 16px; background: var(--card); color: var(--foreground); box-shadow: var(--overlay-shadow); }
.theme-dialog-header { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; }
.theme-dialog-title { margin: 0; font-size: 18px; font-weight: 700; color: var(--heading); }
.theme-dialog-description { margin: 4px 0 0; font-size: 12px; color: var(--muted-foreground); }
.theme-dialog-toolbar { display: grid; gap: 12px; }
.theme-search-box { position: relative; display: flex; align-items: center; }
.theme-search-box > .app-icon { position: absolute; left: 12px; width: 15px; height: 15px; color: var(--muted-foreground); pointer-events: none; }
.theme-search-box :deep(input) { padding-left: 36px; }
.theme-categories { display: flex; flex-wrap: wrap; gap: 8px; }
.theme-grid-wrap { min-height: 0; overflow-y: auto; padding: 2px; }
.theme-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
.theme-card { display: grid; align-content: start; padding: 0; border: 1px solid var(--border); border-radius: 12px; background: var(--input-surface); color: inherit; text-align: left; overflow: hidden; transition: border-color 160ms, transform 160ms, box-shadow 160ms; }
.theme-card:hover { border-color: var(--video-border); transform: translateY(-1px); }
.theme-card.is-selected { border-color: var(--video-accent); box-shadow: var(--video-glow); background: color-mix(in srgb, var(--video-surface) 55%, var(--card)); }
.theme-card:focus-visible { outline: 2px solid var(--info); outline-offset: 2px; }
.theme-card-stage { position: relative; height: 54px; border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent); overflow: hidden; }
.theme-card-accent { position: absolute; left: 12px; bottom: 10px; width: 34px; height: 8px; border-radius: 999px; box-shadow: 0 2px 6px #00000033; }
.theme-card-ink { position: absolute; left: 52px; bottom: 10px; width: 18px; height: 8px; border-radius: 999px; opacity: .75; }
.theme-card-badge { position: absolute; left: 10px; top: 8px; padding: 1px 7px; border-radius: 999px; background: #020617cc; color: #f8fafc; font-size: 10px; font-weight: 600; }
.theme-card-check { position: absolute; right: 8px; top: 8px; display: grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; background: var(--video-accent); color: #020617; }
.theme-card-check .app-icon { width: 13px; height: 13px; stroke-width: 2.5; }
.theme-card-body { display: grid; gap: 4px; padding: 10px 12px 12px; }
.theme-card-heading { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
.theme-card-heading strong { font-size: 13px; font-weight: 700; color: var(--heading); }
.theme-card-heading span { font-size: 11px; color: var(--muted-foreground); white-space: nowrap; }
.theme-card-body p { margin: 0; font-size: 12px; line-height: 1.55; color: var(--muted-foreground); }
.theme-empty { padding: 36px 16px; text-align: center; color: var(--muted-foreground); font-size: 13px; }
@media (max-width: 780px) { .theme-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
@media (max-width: 520px) { .theme-picker-row { flex-direction: column; align-items: stretch; } .theme-grid { grid-template-columns: minmax(0, 1fr); } .theme-dialog { padding: 16px; } }
@media (prefers-reduced-motion: reduce) { .theme-card { transition: none; } .theme-card:hover { transform: none; } }
</style>
