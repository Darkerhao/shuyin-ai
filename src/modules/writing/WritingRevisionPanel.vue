<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Textarea } from '@/components/ui/textarea'
import AppIcon from '../../components/AppIcon.vue'
import CoverDesignPreview from '../../components/CoverDesignPreview.vue'
import type { GenerationPreview, PublishingField } from '../../types/ai'
import { writingFields, writingRevisionOptions } from './writingFields'

defineProps<{
  busy: boolean
  dirty: boolean
  canSave: boolean
  providerId: string
  revisionFields: PublishingField[]
  revisionInstruction: string
  preview: GenerationPreview | null
}>()

const emit = defineEmits<{
  selectField: [field: PublishingField, checked: boolean | 'indeterminate']
  'update:revisionInstruction': [value: string]
  applyRevision: []
  generateRevision: []
  closeRevision: []
}>()
</script>

<template>
  <section
    class="panel revision-panel mb-6 space-y-5"
    aria-labelledby="revision-heading"
  >
    <div>
      <h2
        id="revision-heading"
        class="studio-section-title"
      >
        <AppIcon name="sliders" />按项调整
      </h2>
      <p class="muted">
        只重新生成选中的内容。生成前会保存当前修改，候选结果经你采用后才成为新版本。
      </p>
    </div>
    <fieldset :disabled="busy || !!preview">
      <legend class="mb-3 text-sm font-medium">
        选择要调整的内容
      </legend>
      <div class="revision-options">
        <label
          v-for="field in writingRevisionOptions"
          :key="field.key"
          :for="`revision-${field.key}`"
          class="revision-option"
          :class="{ 'is-selected': revisionFields.includes(field.key) }"
        >
          <Checkbox
            :id="`revision-${field.key}`"
            :model-value="revisionFields.includes(field.key)"
            :disabled="busy || !!preview"
            @update:model-value="emit('selectField', field.key, $event)"
          />{{ field.label }}
        </label>
      </div>
    </fieldset>
    <div>
      <label for="revision-instruction">修改要求 <span class="optional">· 选填</span></label>
      <Textarea
        id="revision-instruction"
        :model-value="revisionInstruction"
        class="min-h-28"
        :disabled="busy || !!preview"
        :maxlength="2000"
        :rows="4"
        placeholder="例如：标题更有悬念但不剧透；发布内容再简短一些。"
        @update:model-value="emit('update:revisionInstruction', String($event))"
      />
    </div>
    <template v-if="preview">
      <section
        v-if="preview.fields.includes('coverDesign')"
        class="comparison-section"
        aria-label="封面字号与配色调整对比"
      >
        <h3 class="text-sm font-semibold">
          封面字号与配色
        </h3>
        <div class="version-comparison">
          <div class="comparison-current space-y-3">
            <p>原推荐</p>
            <CoverDesignPreview
              v-if="preview.before.coverDesign"
              :design="preview.before.coverDesign"
            />
            <p v-else>
              此版本还没有排版推荐。
            </p>
          </div>
          <div class="comparison-candidate space-y-3">
            <p>候选推荐</p>
            <CoverDesignPreview
              v-if="preview.content.coverDesign"
              :design="preview.content.coverDesign"
            />
          </div>
        </div>
      </section>
      <section
        v-for="field in writingFields.filter(item => preview?.fields.includes(item.key))"
        :key="field.key"
        class="comparison-section"
        :aria-label="`${field.label}调整对比`"
      >
        <h3 class="text-sm font-semibold">
          {{ field.label }}
        </h3>
        <div class="version-comparison">
          <div class="comparison-current">
            <label :for="`revision-before-${field.key}`">原内容</label>
            <Textarea
              :id="`revision-before-${field.key}`"
              :model-value="preview.before[field.key]"
              :class="field.rows > 2 ? 'min-h-36' : ''"
              :rows="field.rows <= 2 ? 3 : Math.min(field.rows, 10)"
              readonly
            />
          </div>
          <div class="comparison-candidate">
            <label :for="`revision-after-${field.key}`">候选内容</label>
            <Textarea
              :id="`revision-after-${field.key}`"
              :model-value="preview.content[field.key]"
              :class="field.rows > 2 ? 'min-h-36' : ''"
              :rows="field.rows <= 2 ? 3 : Math.min(field.rows, 10)"
              readonly
            />
          </div>
        </div>
      </section>
    </template>
    <div class="actions wrap revision-actions">
      <Button
        v-if="preview"
        :disabled="busy"
        type="button"
        @click="emit('applyRevision')"
      >
        采用并保存新版本
      </Button>
      <Button
        v-else
        :disabled="busy || !revisionFields.length || !canSave || !providerId"
        type="button"
        @click="emit('generateRevision')"
      >
        {{ dirty ? '保存并生成预览' : '生成预览' }}
      </Button>
      <Button
        :disabled="busy"
        variant="outline"
        type="button"
        @click="emit('closeRevision')"
      >
        {{ preview ? '放弃候选结果' : '取消调整' }}
      </Button>
    </div>
  </section>
</template>
