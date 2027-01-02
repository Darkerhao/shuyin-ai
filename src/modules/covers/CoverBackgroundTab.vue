<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { TabsContent } from '@/components/ui/tabs'
import { Textarea } from '@/components/ui/textarea'
import AppIcon from '../../components/AppIcon.vue'
import CoverTextFields from '../../components/CoverTextFields.vue'
import type { ModelProvider } from '../../types/ai'
import { chapterQuery } from '../../types/chapter'
import type { CoverConfig } from '../../types/cover'
import type { Asset } from '../../types/project'

const props = defineProps<{
  projectId: string
  chapterId: string | null
  draft: CoverConfig
  busy: boolean
  isBlueGold: boolean
  embeddedText: boolean
  layoutScene: string
  layoutLeft: number
  layoutTop: number
  layoutBottom: number
  currentSizeLabel: string
  images: Asset[]
  backgroundLoading: boolean
  useAi: boolean
  generationMode: 'background' | 'complete'
  imageModels: ModelProvider[]
  providerId: string
  promptPreview: string
  description: string
  suggestedPrompt: string
  taskId: string
  cancelling: boolean
  generatingComplete: boolean
}>()

const emit = defineEmits<{
  selectBackground: [id: string | null]
  chooseImage: []
  setEmbeddedText: [checked: boolean]
  patchDraft: [patch: Partial<CoverConfig>]
  reloadBackground: [id: string | null]
  toggleAi: []
  'update:useAi': [value: boolean]
  applyTemplate: [key: CoverConfig['templateId']]
  'update:generationMode': [mode: 'background' | 'complete']
  'update:providerId': [value: string]
  'update:description': [value: string]
  copyText: [text: string, label: string]
  showPrompt: []
  generateBackground: []
  loadImageModels: []
  cancelImage: []
  usePrompt: []
}>()

const selectedImageModel = computed(() => props.imageModels.find(model => model.id === props.providerId))
</script>

<template>
  <TabsContent
    tabindex="-1"
    value="background"
    class="space-y-4 data-[state=active]:block"
  >
    <div>
      <label for="cover-background">背景来源</label>
      <Select
        :model-value="draft.backgroundAssetId"
        :disabled="busy"
        @update:model-value="emit('selectBackground', $event == null ? null : String($event))"
      >
        <SelectTrigger
          id="cover-background"
          class="w-full"
          :title="images.find(image => image.id === draft.backgroundAssetId)?.originalName"
        >
          <SelectValue placeholder="纯色背景" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem :value="null">
            纯色背景
          </SelectItem>
          <SelectItem
            v-if="draft.backgroundAssetId && !images.some(image => image.id === draft.backgroundAssetId)"
            :value="draft.backgroundAssetId"
          >
            背景关联已失效，请重新选择
          </SelectItem>
          <SelectItem
            v-for="asset in images"
            :key="asset.id"
            :value="asset.id"
          >
            {{ asset.originalName }}{{ asset.existsStatus !== 'available' ? '（文件不可用）' : '' }}
          </SelectItem>
        </SelectContent>
      </Select>
    </div>
    <Button
      type="button"
      variant="outline"
      class="flex w-full py-2.5 text-[var(--text-secondary)] [&_svg]:text-[var(--cover-accent)]"
      :disabled="busy"
      title="支持 PNG、JPEG、WebP"
      @click="emit('chooseImage')"
    >
      <AppIcon name="download" />选择本地图片替换
    </Button>
    <label
      v-if="draft.backgroundAssetId"
      class="flex items-center gap-2 text-sm"
    >
      <Checkbox
        aria-label="图片已包含文字，直接作为完整封面"
        :model-value="embeddedText"
        :disabled="busy"
        @update:model-value="emit('setEmbeddedText', $event === true)"
      />
      图片已包含文字，直接作为完整封面
    </label>
    <div
      v-if="draft.backgroundAssetId && !embeddedText"
      class="cover-mask rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_70%,transparent)] p-3.5"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
        <label
          for="cover-overlay"
          class="m-0 font-inherit"
        >底色蒙层遮罩</label><strong class="font-bold text-primary">{{ Math.round(draft.overlayOpacity * 100) }}%</strong>
      </div>
      <Slider
        id="cover-overlay"
        aria-label="底色蒙层"
        :model-value="[draft.overlayOpacity]"
        :min="0"
        :max="0.85"
        :step="0.05"
        :disabled="busy"
        @update:model-value="emit('patchDraft', { overlayOpacity: $event![0]! })"
      />
    </div>
    <div class="flex gap-2">
      <Button
        type="button"
        variant="outline"
        class="min-w-0 flex-1 py-2 text-[var(--text-secondary)]"
        :disabled="busy || backgroundLoading || !draft.backgroundAssetId"
        @click="emit('reloadBackground', draft.backgroundAssetId)"
      >
        重新读取背景
      </Button>
      <Button
        type="button"
        variant="outline"
        class="min-w-0 flex-1 gap-1.5 border-[var(--active-border)] bg-[var(--input-surface)] py-2 font-semibold text-primary aria-[expanded=false]:bg-primary aria-[expanded=false]:text-primary-foreground"
        :disabled="busy"
        :aria-expanded="useAi"
        @click="emit('toggleAi')"
      >
        <AppIcon name="sparkle" />{{ useAi ? '收起 AI 生图' : '使用 AI 生成封面' }}
      </Button>
    </div>
    <section
      v-if="useAi"
      class="relative rounded-lg border border-border bg-[color-mix(in_srgb,var(--terminal)_80%,transparent)] p-4 [&_label]:m-0 [&_label]:mb-1.5 [&_label]:font-sans [&_label]:text-xs [&_label]:font-medium [&_label]:leading-[18px]"
      aria-label="可选 AI 背景"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="m-0 flex items-center gap-2 font-sans text-xs font-semibold leading-4 text-primary">
          <i
            class="status-dot size-1.5 bg-primary"
            aria-hidden="true"
          />AI 封面生成
        </h3>
        <Button
          type="button"
          variant="outline"
          class="h-auto gap-1.5 rounded-md border-border bg-card px-2.5 py-1 font-medium text-[var(--text-secondary)] [&_svg]:size-3 [&_svg]:text-primary"
          aria-label="收起 AI 生图面板"
          :disabled="busy"
          @click="emit('update:useAi', false)"
        >
          <AppIcon name="sparkle" />收起 AI 生图
        </Button>
      </div>
      <p
        v-if="!imageModels.length"
        class="notice"
      >
        尚无已启用的图片模型。可继续使用本地模板，或前往 <RouterLink to="/settings/models">
          模型设置
        </RouterLink> 添加。
      </p>
      <form
        class="mt-3.5"
        @submit.prevent="emit('generateBackground')"
      >
        <fieldset
          class="space-y-3.5"
          :disabled="busy || !imageModels.length"
        >
          <div class="mb-4 space-y-2">
            <label class="flex items-center gap-2">
              <Checkbox
                :model-value="isBlueGold"
                aria-label="典藏蓝金构图"
                @update:model-value="emit('applyTemplate', $event === true ? 'blueGold' : 'spotlight')"
              />
              典藏蓝金构图
            </label>
            <p
              v-if="isBlueGold"
              class="muted"
            >
              {{ layoutScene }}横向 {{ layoutLeft }}%–{{ 100 - layoutLeft }}%、纵向 {{ layoutTop }}%–{{ layoutBottom }}% 为文字区，顶底各留 18%。
              {{ generationMode === 'complete' ? '仅绘制下方非空文字，位置以版式为准。' : '仅生成无字背景，留白和配色优先于旧描述。' }}
            </p>
            <p
              v-if="isBlueGold && /主体居中|人物居中|正中央|亮黄底/.test(description)"
              class="notice"
            >
              画面描述与蓝金留白或配色有冲突，请核对实际提示词。
            </p>
            <span class="text-sm font-medium">生成方式</span>
            <div
              class="grid grid-cols-2 gap-2"
              role="group"
              aria-label="AI 封面生成方式"
            >
              <Button
                type="button"
                class="aria-pressed:border-[var(--cover-accent)] aria-pressed:bg-[var(--cover-accent)]/12 aria-pressed:text-[var(--cover-accent)]"
                :variant="generationMode === 'background' ? 'secondary' : 'outline'"
                :aria-pressed="generationMode === 'background'"
                @click="emit('update:generationMode', 'background')"
              >
                仅生成背景
              </Button>
              <Button
                type="button"
                class="aria-pressed:border-[var(--cover-accent)] aria-pressed:bg-[var(--cover-accent)]/12 aria-pressed:text-[var(--cover-accent)]"
                :variant="generationMode === 'complete' ? 'secondary' : 'outline'"
                :aria-pressed="generationMode === 'complete'"
                @click="emit('update:generationMode', 'complete')"
              >
                AI 整图封面
              </Button>
            </div>
            <p class="muted text-sm">
              {{ generationMode === 'complete' ? '背景、标题、副标题和品牌文字一起设计，无需再设置字体和排版。' : '生成无文字背景，标题和品牌文字由本地叠加，可随时调整。' }}
            </p>
          </div>
          <div
            v-if="generationMode === 'complete'"
            class="mb-4 rounded-lg border p-3"
          >
            <p class="muted text-sm">
              已带入当前封面文案，可直接生成；副标题和品牌可留空。
            </p>
            <CoverTextFields
              :title="draft.title"
              :subtitle="draft.subtitle"
              :brand="draft.brand"
              :book-label="draft.bookLabel"
              :footer="draft.footer"
              :blue-gold="isBlueGold"
              id-prefix="cover-ai"
              @update:title="emit('patchDraft', { title: $event })"
              @update:subtitle="emit('patchDraft', { subtitle: $event })"
              @update:brand="emit('patchDraft', { brand: $event })"
              @update:book-label="emit('patchDraft', { bookLabel: $event })"
              @update:footer="emit('patchDraft', { footer: $event })"
            />
            <p
              v-if="embeddedText"
              class="muted text-sm"
            >
              修改文字后需要重新生成，当前图片保持原样。
            </p>
          </div>
          <div class="[&_[data-slot=select-value]]:font-medium">
            <label for="cover-model">图片模型</label>
            <Select
              :model-value="providerId"
              required
              :disabled="busy || !imageModels.length"
              @update:model-value="emit('update:providerId', String($event ?? ''))"
            >
              <SelectTrigger
                id="cover-model"
                class="w-full"
              >
                <SelectValue placeholder="请选择图片模型">
                  <i
                    v-if="selectedImageModel"
                    class="status-dot size-1.5 bg-primary"
                  /><span>{{ selectedImageModel ? `${selectedImageModel.name} (${selectedImageModel.modelName})` : '请选择图片模型' }}</span>
                </SelectValue>
              </SelectTrigger>
              <SelectContent>
                <SelectItem
                  v-for="model in imageModels"
                  :key="model.id"
                  :value="model.id"
                >
                  {{ model.name }} ({{ model.modelName }})
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="pb-1.5 [&_textarea]:block [&_textarea]:border-[var(--input-border)]/80 [&_textarea]:p-3 [&_textarea]:font-sans [&_textarea]:text-[13px] [&_textarea]:leading-[1.7]">
            <div class="mb-1.5 flex h-[16.5px] items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
              <label
                for="cover-description"
                class="m-0 text-[var(--text-secondary)]"
              >画面描述</label><Button
                type="button"
                variant="ghost"
                class="h-auto border-0 bg-transparent p-0 font-mono text-xs leading-[15px] text-inherit"
                :disabled="!description.trim()"
                @click="emit('copyText', description, '画面描述')"
              >
                复制描述
              </Button>
            </div>
            <Textarea
              id="cover-description"
              :model-value="description"
              class="min-h-44"
              rows="7"
              maxlength="2000"
              required
              :placeholder="suggestedPrompt || (generationMode === 'complete' ? '描述画面主题、风格与希望的文字视觉效果' : '描述画面主体、场景、氛围和文字留白区域')"
              @update:model-value="emit('update:description', String($event))"
            />
          </div>
          <div
            v-if="isBlueGold"
            class="my-3"
          >
            <Button
              type="button"
              variant="outline"
              @click="emit('showPrompt')"
            >
              查看实际生图提示词
            </Button>
            <Button
              v-if="promptPreview"
              type="button"
              variant="ghost"
              @click="emit('copyText', promptPreview, '实际生图提示词')"
            >
              复制提示词
            </Button>
            <pre
              v-if="promptPreview"
              class="mt-2 max-h-64 overflow-y-auto whitespace-pre-wrap break-all text-xs"
            >{{ promptPreview }}</pre>
          </div>
          <p class="m-0 font-sans text-xs leading-[1.7] text-muted-foreground [&_strong]:text-[var(--cover-accent)]">
            按 <strong>{{ currentSizeLabel }}</strong> {{ generationMode === 'complete' ? '生成完整封面，文字直接融入图片。采用前请核对中文是否准确；修改图片内的文字需要重新生成。' : '请求无文字背景，中文由本地排版。' }}
            服务返回尺寸不符时保留原封面并提示错误。书名、作者、画面描述{{ generationMode === 'complete' ? '及上方封面文字' : '' }}会发送至所选服务，可能产生模型费用。
          </p>
          <div class="pt-1">
            <Button
              type="submit"
              class="flex w-full gap-2 bg-[var(--action-gradient)] py-2.5 font-bold text-primary-foreground shadow-[var(--primary-glow)]"
              :disabled="!description.trim() || !providerId || (generationMode === 'complete' && !draft.title.trim())"
            >
              <AppIcon name="bolt" />{{ generationMode === 'complete' ? '生成当前尺寸整图封面' : '生成当前尺寸背景' }}
            </Button>
          </div>
        </fieldset>
      </form>
      <Button
        type="button"
        variant="outline"
        class="mt-2 flex w-full gap-1.5 py-2 text-[var(--text-secondary)] [&_svg]:size-3.5 [&_svg]:text-[var(--cover-accent)]"
        :disabled="busy"
        @click="emit('loadImageModels')"
      >
        <AppIcon name="refresh" />刷新图片模型
      </Button>
      <div
        v-if="taskId"
        class="notice"
        role="status"
      >
        正在生成{{ generatingComplete ? '整图封面' : '背景' }}，最多等待 180 秒…<Button
          type="button"
          :disabled="cancelling"
          variant="outline"
          @click="emit('cancelImage')"
        >
          {{ cancelling ? '正在取消…' : '取消生成' }}
        </Button>
      </div>
    </section>
    <section
      class="rounded-lg border border-border bg-[var(--terminal)] p-3.5 font-sans text-xs leading-4"
      aria-label="本书的画面提示词"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 font-sans text-xs font-medium leading-4 text-muted-foreground">
        <strong class="font-bold text-heading">{{ currentSizeLabel.split(' · ')[0] }} · 专属画面提示词</strong><Button
          type="button"
          variant="ghost"
          class="h-auto border-0 bg-transparent p-0 font-inherit text-muted-foreground"
          aria-label="复制封面提示词"
          :disabled="!suggestedPrompt.trim()"
          @click="emit('copyText', suggestedPrompt, '封面提示词')"
        >
          复制
        </Button>
      </div>
      <p
        v-if="!suggestedPrompt"
        class="muted"
      >
        该尺寸暂无提示词，可在 <RouterLink :to="{ path: `/projects/${projectId}/writing`, query: { ...chapterQuery(chapterId), tab: 'cover', ...(isBlueGold ? { coverLayout: 'blueGold' } : {}) } }">
          内容创作的按项调整
        </RouterLink> 中单独生成，或自行填写画面描述。
      </p>
      <Textarea
        id="cover-suggested-prompt"
        aria-label="书籍专属画面提示词"
        class="mt-2 block min-h-36 rounded-md border-border p-2.5 font-sans text-xs leading-[1.6] text-[var(--text-secondary)]"
        :model-value="suggestedPrompt"
        rows="6"
        readonly
      />
      <Button
        type="button"
        variant="secondary"
        class="mt-3 rounded-md px-3 py-1.5 font-sans text-xs font-medium leading-4 text-primary"
        :disabled="busy || !suggestedPrompt.trim()"
        @click="emit('usePrompt')"
      >
        用于 AI 生图
      </Button>
    </section>
  </TabsContent>
</template>
