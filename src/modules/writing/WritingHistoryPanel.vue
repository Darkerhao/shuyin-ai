<script setup lang="ts">
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import AppIcon from '../../components/AppIcon.vue'
import type { PublishingContent, PublishingTextField, WritingVersion } from '../../types/ai'
import type { WritingFieldMeta } from './writingFields'

defineProps<{
  open: boolean
  versions: WritingVersion[]
  selected: WritingVersion | null
  historyVersionId: string | null
  historyVersion?: WritingVersion
  historyFields: WritingFieldMeta[]
  historyAudioCompatible: boolean
  activeTab: string
  draft: PublishingContent
  busy: boolean
  hasPreview: boolean
  revisionLocked: boolean
}>()

const emit = defineEmits<{
  'update:historyVersionId': [value: string | null]
  switchVersion: [id: string | null]
  takeField: [field: PublishingTextField]
}>()

const versionSource = (version: WritingVersion) => version.sourceType === 'ai' ? 'AI 生成' : version.sourceType === 'mixed' ? 'AI 生成后修改' : '手动修改'
</script>

<template>
  <section
    v-if="versions.length"
    v-show="open"
    class="history-panel"
    aria-label="历史版本对照"
  >
    <CollapsibleContent>
      <div class="history-heading">
        <div>
          <h2 class="studio-section-title">
            <AppIcon name="clock" />历史版本对照
          </h2><p>查看只做对照，取用后才会改变当前稿。</p>
        </div>
        <CollapsibleTrigger as-child>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            aria-label="收起历史版本"
          >
            <AppIcon name="close" />
          </Button>
        </CollapsibleTrigger>
      </div>
      <label for="writing-version">预览历史版本</label>
      <Select
        :model-value="historyVersionId"
        :disabled="busy || hasPreview"
        @update:model-value="emit('update:historyVersionId', $event == null ? null : String($event))"
      >
        <SelectTrigger
          id="writing-version"
          class="w-full min-w-0"
        >
          <SelectValue placeholder="请选择" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem
            v-for="version in versions"
            :key="version.id"
            :value="version.id"
          >
            v{{ version.versionNo }} · {{ versionSource(version) }} · {{ version.modelName || '手动保存' }} · {{ new Date(version.createdAt).toLocaleString() }}{{ selected?.id === version.id ? ' · 当前编辑来源' : '' }}
          </SelectItem>
        </SelectContent>
      </Select>
      <template v-if="historyVersion">
        <div class="history-version-meta">
          <span><Badge variant="secondary">{{ versionSource(historyVersion) }}</Badge> v{{ historyVersion.versionNo }} <span v-if="historyVersion.id === selected?.id">· 当前编辑来源</span></span>
          <time :datetime="historyVersion.createdAt">{{ new Date(historyVersion.createdAt).toLocaleString() }}</time>
        </div>
        <div class="actions history-actions">
          <Button
            variant="outline"
            :disabled="busy || revisionLocked"
            @click="emit('switchVersion', historyVersion.id)"
          >
            用于当前编辑
          </Button>
          <span class="muted text-sm">预览不会改变当前稿；取用单项后保存为新版本。</span>
        </div>
        <p
          v-if="activeTab === 'audio' && !historyAudioCompatible"
          class="text-sm text-muted-foreground"
        >
          此版本的章节来源与当前稿不同，请使用“用于当前编辑”切换完整版本，保留对应正文和音频指导。
        </p>
        <div
          v-for="field in historyFields"
          :key="field.key"
          class="version-comparison"
        >
          <div class="comparison-current">
            <label :for="`history-current-${field.key}`">当前稿 · {{ field.label }}</label><Textarea
              :id="`history-current-${field.key}`"
              :model-value="draft[field.key]"
              :class="field.rows > 2 ? 'min-h-36' : ''"
              readonly
              :rows="field.rows <= 2 ? 3 : Math.min(field.rows, 8)"
            />
          </div>
          <div class="comparison-candidate">
            <label :for="`history-candidate-${field.key}`">v{{ historyVersion.versionNo }} · {{ field.label }}</label><Textarea
              :id="`history-candidate-${field.key}`"
              :model-value="historyVersion.content[field.key]"
              :class="field.rows > 2 ? 'min-h-36' : ''"
              readonly
              :rows="field.rows <= 2 ? 3 : Math.min(field.rows, 8)"
            /><Button
              variant="ghost"
              size="sm"
              :disabled="busy || revisionLocked || draft[field.key] === historyVersion.content[field.key] || (['audioPrompt', 'narrationScript'].includes(field.key) && !historyAudioCompatible)"
              @click="emit('takeField', field.key)"
            >
              取用{{ field.label }}
            </Button>
          </div>
        </div>
      </template>
    </CollapsibleContent>
  </section>
</template>
