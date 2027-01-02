<script setup lang="ts">
import { Button } from '@/components/ui/button'
import AppIcon from '../../components/AppIcon.vue'
import type { PublishingContent, PublishingField, WritingVersion } from '../../types/ai'
import { writingFields } from './writingFields'

defineProps<{
  visible: boolean
  generating: boolean
  revising: boolean
  revisionFields: PublishingField[]
  candidateStatus: string
  candidateVersion: WritingVersion | null
  candidateContent: Partial<PublishingContent>
  waitingSeconds: number
}>()

const emit = defineEmits<{
  viewCandidate: []
}>()
</script>

<template>
  <Transition name="candidate-panel">
    <aside
      v-if="visible"
      class="writing-candidate panel"
      :aria-label="generating ? '生成中的候选预览' : '已完成的生成候选'"
      :data-state="generating ? 'receiving' : 'complete'"
    >
      <div class="candidate-heading">
        <h2 class="studio-section-title">
          <AppIcon name="sparkle" />生成候选
        </h2>
        <span
          class="candidate-status"
          role="status"
        ><AppIcon :name="generating ? 'clock' : 'check'" />{{ candidateStatus }}</span>
      </div>
      <p class="candidate-help">
        {{ generating ? '以下内容尚未校验或保存，停止或失败后会清除。当前稿和历史版本保留。' : `已保存为 v${candidateVersion?.versionNo}，当前稿保留。对照后选择需要的内容。` }}
      </p>
      <div
        v-if="!Object.keys(candidateContent).length"
        class="candidate-waiting"
      >
        <AppIcon name="pen" />
        <p>{{ revising && revisionFields.every(field => field === 'coverDesign') ? '正在调整封面字号与配色…' : '等待正文返回…' }}</p>
        <span>返回的内容将在这里显示</span>
      </div>
      <div
        v-else
        class="candidate-content"
        tabindex="0"
        aria-label="候选内容，可滚动阅读"
      >
        <section
          v-for="field in writingFields.filter(item => candidateContent[item.key])"
          :key="field.key"
          :aria-label="`候选${field.label}`"
        >
          <h3>{{ field.label }}</h3>
          <p>{{ candidateContent[field.key] }}</p>
        </section>
      </div>
      <div class="candidate-footer">
        <span v-if="generating">已等待 {{ waitingSeconds }} 秒 · 最长 5 分钟</span>
        <Button
          v-else
          type="button"
          variant="outline"
          @click="emit('viewCandidate')"
        >
          <AppIcon name="eye" />查看对照并取用
        </Button>
      </div>
    </aside>
  </Transition>
</template>
