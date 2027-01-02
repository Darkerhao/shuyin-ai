<script setup lang="ts">
import { Card } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import AppIcon from '../../components/AppIcon.vue'
import CopyButton from '../../components/CopyButton.vue'
import type { WritingVersion } from '../../types/ai'
import type { PublishInput } from '../../types/publishing'

defineProps<{
  draft: PublishInput
  writing: WritingVersion[]
  isKuaishou: boolean
  disabled: boolean
  titleCount: number
  descriptionCount: number
  tagsError: string
  copiedField: string
}>()

const emit = defineEmits<{
  selectWriting: [id: string | null]
  patchDraft: [patch: Partial<PublishInput>]
  copy: [field: 'title' | 'description' | 'tags' | 'all']
}>()
</script>

<template>
  <Card
    as="section"
    class="gap-0 p-6 shadow-none max-[560px]:p-5"
  >
    <div class="mb-6 flex items-center gap-3">
      <span class="grid size-[38px] shrink-0 place-items-center rounded-lg border border-info/30 bg-info/7 text-info"><AppIcon name="pen" /></span><div>
        <h2 class="m-0 font-sans text-base font-semibold text-heading">
          发布文字
        </h2><p class="mt-1 mb-0 text-xs leading-[1.7] text-muted-foreground">
          把这一期内容介绍给观众
        </p>
      </div>
    </div>
    <label
      for="publish-writing-version"
      class="mb-1.5"
    >文案来源版本</label>
    <Select
      :model-value="draft.writingVersionId"
      :disabled="disabled"
      @update:model-value="emit('selectWriting', $event == null ? null : String($event))"
    >
      <SelectTrigger
        id="publish-writing-version"
        class="w-full min-w-0 text-info"
      >
        <SelectValue placeholder="请选择历史文案，或手动填写" />
      </SelectTrigger>
      <SelectContent class="w-(--reka-select-trigger-width)">
        <SelectItem :value="null">
          手动填写 / 旧任务未记录来源
        </SelectItem>
        <SelectItem
          v-for="version in writing"
          :key="version.id"
          :value="version.id"
        >
          v{{ version.versionNo }} · {{ version.content.title }} · {{ new Date(version.createdAt).toLocaleString() }}
        </SelectItem>
      </SelectContent>
    </Select>
    <p class="muted mt-2 mb-0 font-sans text-xs leading-[1.8]">
      选择后带入标题、内容和标签，仍可编辑；保存任务后固定文字快照与来源版本。
    </p>
    <div class="mt-4 mb-1.5 flex items-baseline justify-between gap-3">
      <label
        for="publish-title"
        class="m-0 font-bold text-foreground"
      >{{ isKuaishou ? '任务标题（选填，仅书引显示）' : '发布标题' }}</label>
      <span
        id="publish-title-count"
        class="font-mono text-xs leading-[18px] text-muted-foreground"
      >{{ titleCount }} / 30</span>
    </div>
    <Input
      id="publish-title"
      :model-value="draft.title"
      class="h-[42px] text-base font-semibold"
      :disabled="disabled"
      maxlength="30"
      aria-describedby="publish-title-count"
      @update:model-value="emit('patchDraft', { title: String($event), titleConfirmed: false })"
    />
    <div class="mt-4 mb-1.5 flex items-baseline justify-between gap-3">
      <label
        for="publish-description"
        class="m-0 font-bold text-foreground"
      >{{ isKuaishou ? '作品描述' : '发布内容' }}</label>
      <span
        id="publish-description-count"
        class="font-mono text-xs leading-[18px] text-muted-foreground"
      >{{ descriptionCount }} / 1000</span>
    </div>
    <Textarea
      id="publish-description"
      :model-value="draft.description"
      class="block min-h-[320px] px-3.5 py-3 text-sm leading-[1.8]"
      :disabled="disabled"
      rows="10"
      maxlength="1000"
      aria-describedby="publish-description-count"
      @update:model-value="emit('patchDraft', { description: String($event), titleConfirmed: false })"
    />
    <label
      for="publish-tags"
      class="mt-4 mb-1.5 font-bold text-foreground"
    >发布标签（可编辑）</label>
    <Input
      id="publish-tags"
      :model-value="draft.tags"
      class="text-sm font-normal text-primary"
      :disabled="disabled"
      maxlength="500"
      placeholder="#读书 #好书分享"
      :aria-invalid="!!tagsError"
      aria-describedby="publish-tags-help publish-tags-error"
      @update:model-value="emit('patchDraft', { tags: String($event), titleConfirmed: false })"
    />
    <p
      v-show="!!tagsError"
      id="publish-tags-error"
      class="error"
      role="status"
    >
      {{ tagsError }}
    </p>
    <p
      id="publish-tags-help"
      class="muted mt-2 mb-0 font-sans text-xs leading-[1.8]"
    >
      从所选文案版本带入，多个 #标签 用空格分隔。{{ isKuaishou ? '话题会追加到作品描述，建议选 1–3 个并在快手核对。' : '辅助发布时自动追加到抖音内容末尾。' }}也可留空。
    </p>
    <div
      class="mt-6 border-t border-border pt-2"
      aria-label="复制发布文字"
    >
      <div class="actions wrap mt-4 max-[560px]:[&>button]:flex-auto">
        <CopyButton
          label="复制标题"
          :copied="copiedField === 'title'"
          :disabled="!draft.title"
          @click="emit('copy', 'title')"
        />
        <CopyButton
          label="复制内容"
          :copied="copiedField === 'description'"
          :disabled="!draft.description"
          @click="emit('copy', 'description')"
        />
        <CopyButton
          label="复制标签"
          :copied="copiedField === 'tags'"
          :disabled="!draft.tags"
          @click="emit('copy', 'tags')"
        />
        <CopyButton
          label="一键复制全部"
          class="border-transparent bg-primary font-semibold text-primary-foreground hover:bg-primary/90 hover:text-primary-foreground"
          :copied="copiedField === 'all'"
          :disabled="(!isKuaishou && !draft.title) || !draft.description"
          @click="emit('copy', 'all')"
        />
      </div>
      <span
        class="sr-only"
        role="status"
        aria-live="polite"
      >{{ copiedField ? '已复制' : '' }}</span>
    </div>
  </Card>
</template>
