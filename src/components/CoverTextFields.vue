<script setup lang="ts">
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'

defineProps<{ idPrefix: string; blueGold?: boolean; hideFooter?: boolean }>()
const bookLabel = defineModel<string>('bookLabel')
const footer = defineModel<string>('footer')
const title = defineModel<string>('title', { required: true })
const subtitle = defineModel<string>('subtitle', { required: true })
const brand = defineModel<string>('brand', { required: true })
</script>

<template>
  <label :for="`${idPrefix}-title`">主标题 *</label>
  <Textarea
    :id="`${idPrefix}-title`"
    v-model="title"
    rows="2"
    maxlength="200"
    required
    placeholder="一句话，让人想了解这本书"
  />
  <label
    :for="`${idPrefix}-subtitle`"
    class="mt-4"
  >副标题</label>
  <Textarea
    :id="`${idPrefix}-subtitle`"
    v-model="subtitle"
    rows="2"
    maxlength="300"
    :placeholder="blueGold ? '原编号 · 短主题，无编号只写主题' : '补充书名或这一期的看点，可留空'"
  />
  <label
    :for="`${idPrefix}-brand`"
    class="mt-4"
  >品牌标识</label>
  <Input
    :id="`${idPrefix}-brand`"
    v-model="brand"
    maxlength="60"
    placeholder="你的名字或栏目名称，可留空"
  />
  <template v-if="blueGold">
    <label
      :for="`${idPrefix}-book-label`"
      class="mt-4"
    >右上书名</label>
    <Input
      :id="`${idPrefix}-book-label`"
      v-model="bookLabel"
      maxlength="200"
      placeholder="留空隐藏书名"
    />
    <template v-if="!hideFooter">
      <label
        :for="`${idPrefix}-footer`"
        class="mt-4"
      >栏目文案</label>
      <Input
        :id="`${idPrefix}-footer`"
        v-model="footer"
        maxlength="60"
        placeholder="留空隐藏栏目文案"
      />
    </template>
    <div
      v-if="bookLabel && [bookLabel, '《' + bookLabel + '》'].includes(subtitle.trim())"
      class="mt-2 text-sm text-muted-foreground"
    >
      右上角已显示书名。<button
        type="button"
        class="underline"
        @click="subtitle = ''"
      >
        清空重复副标题
      </button>
    </div>
  </template>
</template>
