<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { DateTimePicker } from '@/components/ui/date-time-picker'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import AppIcon from '../../components/AppIcon.vue'
import ConfirmAction from '../../components/ConfirmAction.vue'
import type { PublishQueueItem } from '../../types/publishing'

export interface PublishRecordForm {
  publishedAt: string
  postUrl: string
  notes: string
}

defineProps<{
  platformLabel: string
  isKuaishou: boolean
  busy: boolean
  assistedSupported: boolean
  recordTimeZone: string
  record: PublishRecordForm
  nextTasks: PublishQueueItem[]
  nextTaskId: string | null
}>()

const emit = defineEmits<{
  cancel: []
  submit: [startNext: boolean]
  patchRecord: [patch: Partial<PublishRecordForm>]
  'update:nextTaskId': [value: string | null]
}>()
</script>

<template>
  <ConfirmAction
    class="publish-record-dialog"
    title="记录发布成功"
    confirm-label="确认已发布并保存"
    form="publish-record-form"
    :destructive="false"
    :disabled="!record.publishedAt || (isKuaishou && !record.postUrl.trim())"
    :busy="busy"
    @cancel="emit('cancel')"
  >
    <p class="publish-record-description">
      请在{{ platformLabel }}看到作品发布成功后再保存。审核中或定时等待中，请等待实际发布；<template v-if="isKuaishou">
        快手任务需要填写作品链接。
      </template>
    </p>
    <form
      id="publish-record-form"
      @submit.prevent="emit('submit', false)"
    >
      <fieldset
        class="publish-record-fields"
        :disabled="busy"
      >
        <div class="publish-record-field">
          <label for="published-at">实际发布时间</label>
          <DateTimePicker
            id="published-at"
            :model-value="record.publishedAt"
            :time-zone="recordTimeZone"
            :disabled="busy"
            @update:model-value="emit('patchRecord', { publishedAt: String($event) })"
          />
        </div>
        <div class="publish-record-field">
          <label for="post-url">作品链接 <span
            v-if="!isKuaishou"
            class="optional"
          >选填</span><span v-else>（必填）</span></label>
          <Input
            id="post-url"
            :model-value="record.postUrl"
            type="url"
            maxlength="2048"
            placeholder="粘贴已发布作品的链接，如 https://…"
            @update:model-value="emit('patchRecord', { postUrl: String($event) })"
          />
        </div>
        <div class="publish-record-field">
          <label for="publish-notes">备注 <span class="optional">选填</span></label>
          <Textarea
            id="publish-notes"
            :model-value="record.notes"
            class="min-h-28"
            rows="4"
            maxlength="2000"
            placeholder="补充本次发布的说明，方便以后回顾"
            @update:model-value="emit('patchRecord', { notes: String($event) })"
          />
        </div>
        <div
          v-if="nextTasks.length"
          class="publish-record-next publish-record-field"
        >
          <label for="publish-next-task">接下来处理的作品 <span class="optional">选填</span></label>
          <Select
            :model-value="nextTaskId"
            :disabled="busy"
            @update:model-value="emit('update:nextTaskId', $event == null ? null : String($event))"
          >
            <SelectTrigger
              id="publish-next-task"
              class="w-full min-w-0"
              aria-describedby="publish-next-help"
            >
              <SelectValue placeholder="选择下一篇待发布作品" />
            </SelectTrigger>
            <SelectContent class="w-(--reka-select-trigger-width)">
              <SelectItem
                v-for="task in nextTasks"
                :key="task.id"
                :value="task.id"
              >
                {{ task.projectTitle }} · {{ task.title || task.description.slice(0, 30) }}{{ task.platform === 'kuaishou' ? ' · 快手' : '' }}
              </SelectItem>
            </SelectContent>
          </Select>
          <p
            id="publish-next-help"
            class="publish-record-help"
          >
            {{ assistedSupported ? '先保存本次记录，再开始所选作品的辅助发布。' : '先保存本次记录，再打开所选作品的发布准备页导出任务包并手动发布。' }}
          </p>
        </div>
      </fieldset>
    </form>
    <template #actions>
      <Button
        v-if="nextTasks.length"
        id="publish-record-next"
        type="button"
        form="publish-record-form"
        variant="outline"
        :disabled="busy || !nextTaskId || !record.publishedAt || (isKuaishou && !record.postUrl.trim())"
        @click="($event.currentTarget as globalThis.HTMLButtonElement).form?.reportValidity() && emit('submit', true)"
      >
        确认记录并准备下一篇
        <AppIcon name="arrow" />
      </Button>
    </template>
  </ConfirmAction>
</template>

<style scoped>
:global(.publish-record-dialog) { max-width: 600px; gap: 0; border-radius: 8px; background: var(--card); }
:global(.publish-record-dialog > h2) { margin: 0; font-size: 20px; line-height: 1.5; }
:global(.publish-record-dialog > .actions) { justify-content: flex-end; gap: 10px; margin-top: 24px; padding-top: 20px; border-top: 1px solid var(--border); }
.publish-record-description { margin: 8px 0 24px; color: var(--muted-foreground); font-size: 13px; line-height: 1.7; }
.publish-record-fields { display: grid; gap: 20px; }
.publish-record-field { display: grid; min-width: 0; gap: 8px; }
.publish-record-field label { display: flex; align-items: baseline; gap: 8px; margin: 0; color: var(--foreground); }
.publish-record-field .optional { margin-left: auto; }
.publish-record-next { padding: 16px; border: 1px solid var(--border); border-radius: 8px; background: var(--accent); }
.publish-record-help { margin: 0; color: var(--muted-foreground); font-size: 12px; line-height: 1.6; }
@media (max-width: 560px) {
  :global(.publish-record-dialog) { padding: 20px; }
  :global(.publish-record-dialog > .actions) { flex-direction: column; align-items: stretch; }
}
</style>
