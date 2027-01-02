<script setup lang="ts">
import { displayPath } from '@/lib/displayPath'
import { Button } from '@/components/ui/button'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from '../../components/AppIcon.vue'
import CoverThumbnail from '../../components/CoverThumbnail.vue'
import type { CoverVersion } from '../../types/cover'

defineProps<{
  open: boolean
  versions: CoverVersion[]
  recentExports: CoverVersion[]
  selected: CoverVersion | null
  busy: boolean
  embeddedText: boolean
  actualTitleSize: number
  actualSubtitleSize: number
  workspace: string
}>()

const emit = defineEmits<{
  'update:open': [value: boolean]
  switchVersion: [id: string | null]
  openDirectory: []
}>()
</script>

<template>
  <Collapsible
    :open="open"
    class="history-panel mt-6 rounded-lg border border-border bg-card p-4"
    :unmount-on-hide="false"
    @update:open="emit('update:open', $event)"
  >
    <CollapsibleTrigger class="disclosure-trigger flex w-full items-center gap-2 font-sans text-xs font-medium leading-4 after:ml-0 after:text-muted-foreground [&_svg]:text-primary">
      <AppIcon name="clock" /><span>封面历史 · {{ versions.length }} 个版本</span><span class="ml-auto text-xs text-primary">展开历史</span>
    </CollapsibleTrigger>
    <div
      v-if="selected"
      class="mt-3 flex items-center justify-between gap-3 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_70%,transparent)] p-3 font-sans text-xs leading-4"
    >
      <div class="min-w-0">
        <strong class="leading-[17px] text-[var(--editor-foreground)]">v{{ selected.versionNo }} · {{ selected.config.width }} × {{ selected.config.height }} · {{ selected.exportedPath ? '已导出' : '编辑配置' }} · {{ new Date(selected.createdAt).toLocaleString() }}</strong><p
          v-if="selected.exportedPath"
          class="file-path m-0 mt-0.5 truncate rounded-none bg-transparent p-0 text-[11px] text-muted-foreground"
          :title="displayPath(selected.exportedPath)"
        >
          {{ displayPath(selected.exportedPath) }}
        </p>
      </div>
      <Button
        type="button"
        variant="outline"
        class="h-auto shrink-0 rounded-md px-3 py-1.5 font-inherit text-primary"
        :disabled="busy"
        @click="emit('switchVersion', selected.id)"
      >
        恢复此配置
      </Button>
    </div>
    <CollapsibleContent>
      <div
        v-if="open && recentExports.length"
        class="my-4"
        aria-label="最近导出的封面"
      >
        <p class="text-xs text-muted-foreground">
          最近导出 · 点击封面放大查看，恢复编辑请使用下方版本选择。
        </p>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(180px,1fr))] gap-3 [&_figure]:m-0 [&_figure]:min-w-0">
          <CoverThumbnail
            v-for="version in recentExports"
            :key="version.id"
            :cover="version"
            expandable
          />
        </div>
      </div>
      <label for="cover-history">恢复编辑配置</label><Select
        :model-value="selected?.id ?? null"
        :disabled="busy"
        @update:model-value="emit('switchVersion', $event == null ? null : String($event))"
      >
        <SelectTrigger
          id="cover-history"
          class="w-full min-w-0"
        >
          <SelectValue placeholder="尚未保存" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem
            :value="null"
            disabled
          >
            尚未保存
          </SelectItem><SelectItem
            v-for="version in versions"
            :key="version.id"
            :value="version.id"
          >
            v{{ version.versionNo }} · {{ version.config.width }} × {{ version.config.height }} · {{ version.exportedPath ? '已导出' : '编辑配置' }} · {{ new Date(version.createdAt).toLocaleString() }}
          </SelectItem>
        </SelectContent>
      </Select>
      <Collapsible
        class="mt-4 rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_60%,transparent)] p-3 text-xs text-muted-foreground"
        :unmount-on-hide="false"
      >
        <CollapsibleTrigger class="disclosure-trigger">
          排版与导出信息
        </CollapsibleTrigger>
        <CollapsibleContent>
          <p class="muted">
            <template v-if="embeddedText">
              整图按当前尺寸完整导出，文字和版式以图片为准。
            </template>
            <template v-else>
              文字自动换行，过长时缩小字号。当前标题 {{ actualTitleSize }} px，副标题 {{ actualSubtitleSize }} px。
            </template>
            每次保存或导出都会新建版本。
          </p><p class="file-path">
            导出目录：{{ displayPath(workspace) }} / covers
          </p><Button
            :disabled="busy"
            variant="outline"
            type="button"
            @click="emit('openDirectory')"
          >
            <AppIcon name="folder" />打开项目目录
          </Button>
        </CollapsibleContent>
      </Collapsible>
    </CollapsibleContent>
  </Collapsible>
</template>
