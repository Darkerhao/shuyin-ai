<script setup lang="ts">
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { DateTimePicker } from '@/components/ui/date-time-picker'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import AppIcon from '../../components/AppIcon.vue'
import type { KuaishouPublishPreset, PublishInput } from '../../types/publishing'

defineProps<{
  draft: PublishInput
  platformLabel: string
  isKuaishou: boolean
  taskLocked: boolean
  disabled: boolean
  busy: boolean
  recordOpen: boolean
  kuaishouPreset: KuaishouPublishPreset | null
  publishMode: string
  scheduledTime: string
  scheduleDateRange: { minDate?: string; maxDate?: string }
  scheduleError: string
  kuaishouCollection: string
  collectionOptions: string[]
  kuaishouAllowDuet: boolean
  kuaishouShowNearby: boolean
}>()

const emit = defineEmits<{
  patchDraft: [patch: Partial<PublishInput>]
  saveKuaishouPreset: []
  clearKuaishouPreset: []
  'update:publishMode': [mode: string]
  'update:scheduledTime': [value: string | number]
  'update:kuaishouCollection': [value: string]
  normalizeKuaishouCollection: []
  'update:kuaishouAllowDuet': [value: boolean]
  'update:kuaishouShowNearby': [value: boolean]
}>()
</script>

<template>
  <Card
    as="section"
    class="gap-0 p-6 shadow-none min-[1101px]:col-span-2 max-[560px]:p-5"
    aria-labelledby="publish-settings-heading"
  >
    <div class="mb-[18px] flex flex-wrap items-center justify-between gap-3">
      <h2
        id="publish-settings-heading"
        class="m-0 font-sans text-base font-semibold text-heading"
      >
        {{ platformLabel }}发布设置
      </h2>
      <div
        v-if="isKuaishou && !taskLocked"
        class="flex flex-wrap items-center gap-2"
      >
        <Button
          id="publish-kuaishou-save-preset"
          type="button"
          variant="outline"
          size="sm"
          :disabled="busy || recordOpen"
          @click="emit('saveKuaishouPreset')"
        >
          <AppIcon name="save" />{{ kuaishouPreset ? '更新默认设置' : '保存为默认设置' }}
        </Button>
        <Button
          v-if="kuaishouPreset"
          id="publish-kuaishou-clear-preset"
          type="button"
          variant="ghost"
          size="sm"
          :disabled="busy || recordOpen"
          @click="emit('clearKuaishouPreset')"
        >
          清除默认
        </Button>
      </div>
    </div>
    <p
      v-if="isKuaishou && kuaishouPreset && !taskLocked"
      class="muted -mt-2 mb-4"
    >
      已保存快手默认设置：新建快手任务自动套用当前配置{{ kuaishouPreset.publishMode === 'scheduled' ? `，定时时间自动顺延至上一篇的下一天${kuaishouPreset.scheduledTime ? ` ${kuaishouPreset.scheduledTime}` : ''}` : '' }}。
    </p>
    <div class="form-grid">
      <div v-if="isKuaishou">
        <label for="publish-visibility">可见范围</label>
        <Select
          :model-value="draft.visibility"
          :disabled="disabled"
          @update:model-value="emit('patchDraft', { visibility: $event as PublishInput['visibility'] })"
        >
          <SelectTrigger id="publish-visibility">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="public">
              公开
            </SelectItem>
            <SelectItem value="friends">
              好友可见
            </SelectItem>
            <SelectItem value="private">
              私密
            </SelectItem>
          </SelectContent>
        </Select>
        <p class="muted">
          私密对应快手的「仅自己可见」。正式发布前请核对查看权限。
        </p>
      </div>
      <div v-else>
        <label
          class="check-label"
          for="publish-allow-download"
        >
          <Checkbox
            id="publish-allow-download"
            :model-value="draft.allowDownload"
            :disabled="disabled"
            aria-describedby="publish-download-help"
            @update:model-value="emit('patchDraft', { allowDownload: $event === true })"
          />允许保存视频
        </label>
        <p
          id="publish-download-help"
          class="muted"
        >
          允许其他用户将本条作品保存到本地；取消后会在抖音设置为「不允许」。
        </p>
      </div>
      <div>
        <label for="publish-mode">发布时间</label>
        <Select
          :model-value="publishMode"
          :disabled="disabled"
          @update:model-value="emit('update:publishMode', String($event ?? 'immediate'))"
        >
          <SelectTrigger id="publish-mode">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="immediate">
              立即发布
            </SelectItem>
            <SelectItem value="scheduled">
              定时发布
            </SelectItem>
          </SelectContent>
        </Select>
        <template v-if="publishMode === 'scheduled'">
          <label for="publish-scheduled-at">定时发布时间（北京时间）</label>
          <DateTimePicker
            id="publish-scheduled-at"
            :model-value="scheduledTime"
            :min-date="scheduleDateRange.minDate"
            :max-date="scheduleDateRange.maxDate"
            :disabled="disabled"
            :aria-invalid="!!scheduleError"
            aria-describedby="publish-schedule-help publish-schedule-error"
            @update:model-value="emit('update:scheduledTime', $event)"
          />
          <p
            v-show="!!scheduleError"
            id="publish-schedule-error"
            class="error"
            role="status"
          >
            {{ scheduleError }}
          </p>
        </template>
        <p
          id="publish-schedule-help"
          class="muted"
        >
          {{ isKuaishou ? '快手定时发布支持北京时间 1 小时后至 12 天内；辅助上传后请在快手核对设置，定时作品实际发布后再记录成功。' : '设置随本次任务保存并填入官方页。定时范围以当前抖音账号为准；定时作品实际发布后再记录成功。' }}
        </p>
      </div>
      <div v-if="isKuaishou">
        <label for="publish-collection">加入合集 <span class="optional">选填</span></label>
        <Input
          id="publish-collection"
          :model-value="kuaishouCollection"
          list="publish-collection-options"
          maxlength="200"
          placeholder="填写快手账号已有合集完整名称，留空则不加入合集"
          :disabled="disabled"
          aria-describedby="publish-collection-hint"
          @update:model-value="emit('update:kuaishouCollection', String($event))"
          @blur="emit('normalizeKuaishouCollection')"
        />
        <datalist id="publish-collection-options">
          <option
            v-for="name in collectionOptions"
            :key="name"
            :value="name"
          />
        </datalist>
        <p
          id="publish-collection-hint"
          class="muted"
        >
          留空表示不加入合集；请填写当前快手账号已有的合集完整名称，辅助上传时按名选中，无法唯一匹配会提示人工核对。
        </p>
      </div>
      <div v-if="isKuaishou">
        <label class="mb-2">互动设置</label>
        <div class="flex flex-wrap items-center gap-x-5 gap-y-2.5">
          <label
            class="check-label m-0"
            for="publish-kuaishou-duet"
          >
            <Checkbox
              id="publish-kuaishou-duet"
              :model-value="kuaishouAllowDuet"
              :disabled="disabled"
              aria-describedby="publish-kuaishou-interaction-help"
              @update:model-value="emit('update:kuaishouAllowDuet', $event === true)"
            />允许别人跟我拍同框
          </label>
          <label
            class="check-label m-0"
            for="publish-kuaishou-download"
          >
            <Checkbox
              id="publish-kuaishou-download"
              :model-value="draft.allowDownload"
              :disabled="disabled"
              aria-describedby="publish-kuaishou-interaction-help"
              @update:model-value="emit('patchDraft', { allowDownload: $event === true })"
            />允许下载此作品
          </label>
          <label
            class="check-label m-0"
            for="publish-kuaishou-nearby"
          >
            <Checkbox
              id="publish-kuaishou-nearby"
              :model-value="kuaishouShowNearby"
              :disabled="disabled"
              aria-describedby="publish-kuaishou-interaction-help"
              @update:model-value="emit('update:kuaishouShowNearby', $event === true)"
            />作品展示在同城页
          </label>
        </div>
        <p
          id="publish-kuaishou-interaction-help"
          class="muted"
        >
          对应快手「互动设置」；若快手对超长视频禁用某项（如拍同框），辅助上传会自动跳过该项并提示核对。
        </p>
      </div>
    </div>
  </Card>
</template>
