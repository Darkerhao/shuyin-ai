<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { TabsContent } from '@/components/ui/tabs'
import AppIcon from '../../components/AppIcon.vue'
import BlueGoldPreview from '../../components/BlueGoldPreview.vue'
import CoverDesignPreview from '../../components/CoverDesignPreview.vue'
import { coverTemplates, type CoverConfig, type CoverDesign, type CoverPreset } from '../../types/cover'

const props = defineProps<{
  draft: CoverConfig
  busy: boolean
  isBlueGold: boolean
  titleMinSize: number
  writingDesign?: CoverDesign | null
  presets: CoverPreset[]
  presetId: string | null
  presetName: string
}>()

const emit = defineEmits<{
  patchDraft: [patch: Partial<CoverConfig>]
  applyWritingDesign: []
  applyTemplate: [key: CoverConfig['templateId']]
  applyPreset: [id: string | null]
  'update:presetName': [value: string]
  savePreset: []
  deletePreset: []
}>()

function isTemplateApplied(key: CoverConfig['templateId']) {
  if (key === 'blueGold') return props.isBlueGold
  return props.draft.templateId === key && Object.entries(coverTemplates[key].style).every(([field, value]) => props.draft[field as keyof CoverConfig] === value)
}
</script>

<template>
  <TabsContent
    tabindex="-1"
    value="style"
    class="data-[state=active]:block"
  >
    <section
      v-if="writingDesign"
      class="rounded-lg border border-border bg-[var(--terminal)] p-4"
      aria-label="AI 推荐排版"
    >
      <h3 class="m-0 mb-3 flex items-center gap-1.5 font-sans text-xs font-semibold leading-4 text-primary">
        <AppIcon name="sparkle" />AI 为本书推荐排版方案
      </h3>
      <CoverDesignPreview
        :design="writingDesign"
        compact
      >
        <template #hint>
          <span class="sr-only">推荐底色蒙层 {{ Math.round(writingDesign.overlayOpacity * 100) }}%</span>
        </template>
      </CoverDesignPreview>
      <Button
        type="button"
        variant="outline"
        class="mt-3 w-full"
        :disabled="busy"
        @click="emit('applyWritingDesign')"
      >
        {{ isBlueGold ? '退出典藏蓝金，应用 AI 推荐排版' : '应用 AI 推荐排版' }}
      </Button>
    </section>
    <p
      v-else
      class="muted"
    >
      一键生成内容时会同时推荐字号与配色；也可直接选择下方样式。
    </p>
    <h3 class="mt-4 mb-2 font-sans text-xs font-semibold leading-4 text-[var(--text-secondary)]">
      精选推荐样式
    </h3>
    <div
      class="grid grid-cols-2 gap-2.5"
      aria-label="默认封面样式"
    >
      <Button
        v-for="(template, key) in coverTemplates"
        v-show="key !== 'ocean'"
        :key="key"
        type="button"
        variant="ghost"
        class="block h-auto min-w-0 whitespace-normal rounded-lg border border-transparent p-3 text-left font-sans transition-[border-color] duration-150 hover:border-primary aria-pressed:border-primary"
        :style="{ backgroundColor: template.style.backgroundColor, color: template.style.textColor }"
        :aria-label="template.label"
        :aria-pressed="isTemplateApplied(key)"
        :disabled="busy"
        @click="emit('applyTemplate', key)"
      >
        <BlueGoldPreview
          v-if="key === 'blueGold'"
          :width="1920"
        />
        <template v-else>
          <span
            class="mb-1.5 block h-0.5 w-5"
            :style="{ backgroundColor: template.style.accentColor }"
          />
          <strong class="block text-xs leading-4">故事有引力</strong><span
            class="block text-xs leading-[14px]"
            :style="{ color: template.style.subtitleColor }"
          >一本书，一种新视角</span>
        </template>
        <b class="mt-2 block text-[11px] leading-[18px]">{{ template.label }} · {{ template.description.split(' · ')[0] }}</b>
      </Button>
    </div>
    <div class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--input-surface)_80%,transparent)] p-4 font-sans text-xs leading-4 [&_input[type=color]]:h-[34px] [&_input[type=color]]:cursor-pointer [&_input[type=color]]:p-0.5 [&_input[type=number]]:text-center">
      <div class="grid grid-cols-2 gap-3 [&>*]:min-w-0 [&_label]:m-0 [&_label]:mb-1">
        <div>
          <label for="cover-font">字体</label><Select
            :model-value="draft.fontFamily"
            :disabled="busy"
            @update:model-value="emit('patchDraft', { fontFamily: $event as CoverConfig['fontFamily'] })"
          >
            <SelectTrigger
              id="cover-font"
              class="w-full min-w-0"
            >
              <SelectValue placeholder="请选择" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="serif">
                宋体 / 系统衬线
              </SelectItem><SelectItem value="sans">
                黑体 / 系统无衬线
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div v-if="!isBlueGold">
          <label for="cover-align">对齐方式</label><Select
            :model-value="draft.align"
            :disabled="busy"
            @update:model-value="emit('patchDraft', { align: $event as CoverConfig['align'] })"
          >
            <SelectTrigger
              id="cover-align"
              class="w-full min-w-0"
            >
              <SelectValue placeholder="请选择" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="left">
                左对齐
              </SelectItem><SelectItem value="center">
                居中
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div>
          <label for="cover-title-size">标题字号</label><Input
            id="cover-title-size"
            :model-value="draft.titleSize"
            type="number"
            :min="titleMinSize"
            max="160"
            required
            @update:model-value="emit('patchDraft', { titleSize: Number($event) })"
          />
        </div>
        <div>
          <label for="cover-subtitle-size">副标题字号</label><Input
            id="cover-subtitle-size"
            :model-value="draft.subtitleSize"
            type="number"
            :min="isBlueGold ? 30 : 24"
            max="80"
            required
            @update:model-value="emit('patchDraft', { subtitleSize: Number($event) })"
          />
        </div>
      </div>
      <div class="mt-3 grid grid-cols-2 gap-x-3 gap-y-4 border-t border-border pt-1 [&>*]:min-w-0 [&_label]:m-0 [&_label]:mb-1">
        <div>
          <label for="cover-text-color">主标题色</label><Input
            id="cover-text-color"
            :model-value="draft.textColor"
            type="color"
            class="cursor-pointer p-1"
            @update:model-value="emit('patchDraft', { textColor: String($event) })"
          />
        </div>
        <div>
          <label for="cover-subtitle-color">副标题色</label><Input
            id="cover-subtitle-color"
            :model-value="draft.subtitleColor"
            type="color"
            class="cursor-pointer p-1"
            @update:model-value="emit('patchDraft', { subtitleColor: String($event) })"
          />
        </div>
      </div>
    </div>
    <Collapsible
      class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_60%,transparent)] p-3 text-xs text-muted-foreground"
      :unmount-on-hide="false"
    >
      <CollapsibleTrigger class="disclosure-trigger">
        更多排版设置与个人样式
      </CollapsibleTrigger>
      <CollapsibleContent>
        <label
          v-if="!isBlueGold"
          for="cover-position"
        >文字位置</label><Select
          v-if="!isBlueGold"
          :model-value="draft.position"
          :disabled="busy"
          @update:model-value="emit('patchDraft', { position: $event as CoverConfig['position'] })"
        >
          <SelectTrigger
            id="cover-position"
            class="w-full min-w-0"
          >
            <SelectValue placeholder="请选择" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="top">
              靠上
            </SelectItem><SelectItem value="center">
              居中
            </SelectItem><SelectItem value="bottom">
              靠下
            </SelectItem>
          </SelectContent>
        </Select>
        <div class="mt-3 grid grid-cols-2 gap-x-3 gap-y-4 [&>*]:min-w-0 [&_label]:mt-4">
          <div>
            <label for="cover-bg-color">底色</label><Input
              id="cover-bg-color"
              :model-value="draft.backgroundColor"
              type="color"
              class="cursor-pointer p-1"
              @update:model-value="emit('patchDraft', { backgroundColor: String($event) })"
            />
          </div>
          <div>
            <label for="cover-accent-color">点缀色</label><Input
              id="cover-accent-color"
              :model-value="draft.accentColor"
              type="color"
              class="cursor-pointer p-1"
              @update:model-value="emit('patchDraft', { accentColor: String($event) })"
            />
          </div>
        </div>
        <label for="cover-preset">我的封面样式</label>
        <Select
          :model-value="presetId"
          :disabled="busy"
          @update:model-value="emit('applyPreset', $event == null ? null : String($event))"
        >
          <SelectTrigger
            id="cover-preset"
            class="w-full min-w-0"
          >
            <SelectValue placeholder="选择个人样式" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="preset in presets"
              :key="preset.id"
              :value="preset.id"
            >
              {{ preset.name }}
            </SelectItem>
          </SelectContent>
        </Select>
        <div class="mt-3 flex flex-wrap items-center gap-3">
          <Input
            :model-value="presetName"
            aria-label="新样式名称"
            placeholder="给当前样式起个名字"
            maxlength="60"
            class="min-w-0 flex-1 basis-40"
            @update:model-value="emit('update:presetName', String($event))"
          />
          <Button
            type="button"
            variant="outline"
            :disabled="busy || !presetName.trim()"
            @click="emit('savePreset')"
          >
            保存为我的样式
          </Button>
          <Button
            v-if="presetId"
            type="button"
            variant="outline"
            :disabled="busy"
            @click="emit('deletePreset')"
          >
            删除样式
          </Button>
        </div>
        <p class="muted">
          复用品牌文字、字体、字号、颜色和布局；每本书的标题、背景与裁切单独保留。
        </p>
        <Button
          type="button"
          variant="outline"
          :disabled="busy"
          @click="emit('applyTemplate', 'ocean')"
        >
          蓝调纪实
        </Button>
      </CollapsibleContent>
    </Collapsible>
  </TabsContent>
</template>
