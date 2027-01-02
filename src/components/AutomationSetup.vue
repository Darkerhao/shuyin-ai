<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { isDesktop, listMusicAssets } from '../services/projects'
import { listProviders } from '../services/ai'
import { douyinCollectionOptions, saveDouyinCollectionOptions } from '../services/publishing'
import { automationRuns, automationConsent, automationAccount, isActiveAutomationRun, isProductionQueueRun, startAutomation, refreshAutomation, prepareAccount, confirmAccount, type AutomationAccount, type AutomationPublishDelivery } from '../services/automation'
import type { ModelProvider } from '../types/ai'
import type { AudioSourceInput } from '../types/audio'
import BlueGoldPreview from './BlueGoldPreview.vue'
import { blueGold, coverTemplates, type CoverConfig } from '../types/cover'
import { emptyStaticConfig, videoThemes, videoThemeLabel, type BackgroundMusic, type VideoMode } from '../types/video'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import SavedOptionInput from '@/components/SavedOptionInput.vue'
import AutomationAccountPreference from './AutomationAccountPreference.vue'
import AutomationPresets from './AutomationPresets.vue'
import type { AutomationPresetSettings } from '../services/automationPresets'
import VideoThemePicker from './VideoThemePicker.vue'
import VideoSubtitleSettings from './VideoSubtitleSettings.vue'
import VideoMusicSettings from './VideoMusicSettings.vue'
import type { Asset } from '../types/project'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { DateTimePicker } from '@/components/ui/date-time-picker'
import { publishScheduleError } from '../types/publishing'

const props = defineProps<{ projectId?: string; chapterId?: string | null; saveSource: () => Promise<{ projectId: string; source: AudioSourceInput }>; disabled?: boolean }>()
const emit = defineEmits<{ busy: [value: boolean] }>()
function defaultSchedule() {
  const now = new Date(Date.now() + 8 * 60 * 60 * 1000)
  now.setUTCHours(1, 11, 0, 0)
  while (Date.parse(`${now.toISOString().slice(0, 16)}+08:00`) < Date.now() + 2 * 60 * 60 * 1000) now.setUTCDate(now.getUTCDate() + 1)
  return `${now.toISOString().slice(0, 16)}:00+08:00`
}
const providers = ref<ModelProvider[]>([])
const textProvider = ref('')
const imageProvider = ref('')
const theme = ref<keyof typeof videoThemes>('classic')
const videoMode = ref<VideoMode>('animation')
const backgroundMusic = ref<BackgroundMusic | null>(null)
const musicVolume = ref(0.12)
const presetBusy = ref(false)
const providersReady = ref(false)
const presetWarning = ref('')
const musicAssets = ref<Asset[]>([])
const musicBusy = ref(false)
async function refreshMusicAssets() {
  if (!props.projectId || !isDesktop()) return
  try { musicAssets.value = await listMusicAssets(props.projectId) }
  catch (cause) { error.value = `音乐素材读取失败：${String(cause)}` }
}
const videoSubtitle = ref(emptyStaticConfig().subtitle)
const coverTextMode = ref<CoverConfig['textMode']>('overlay')
const coverTemplateId = ref<CoverConfig['templateId'] | 'ai'>('ai')
const coverFooter = ref(blueGold.footer)
const coverFooterError = ref('')
const selectedFooter = computed(() => activeRun.value ? activeRun.value.input.selection.coverFooter ?? blueGold.footer : coverFooter.value)
const coverSettings = computed(() => ({
  coverTextMode: coverTextMode.value,
  coverTemplateId: coverTemplateId.value === 'ai' ? null : coverTemplateId.value,
  ...(coverTemplateId.value === 'blueGold' ? { coverFooter: coverFooter.value.trim() } : {}),
}))
watch(coverTextMode, mode => {
  if (mode === 'embedded' && coverTemplateId.value !== 'blueGold') coverTemplateId.value = 'ai'
}, { flush: 'sync' })
const selectedCoverTemplate = computed(() => activeRun.value ? activeRun.value.input.selection.coverTemplateId ?? 'ai' : coverTemplateId.value)
const account = ref<AutomationAccount | null>(automationAccount.value ? { ...automationAccount.value } : null)
const deliveryLabels = { pool: '放入待发布池（队列连续制作）', upload: '制作后自动上传抖音', submit: '全自动提交抖音' }
const publishDelivery = ref<AutomationPublishDelivery>('pool')
const accountConfirmed = computed(() => !!queueAccount.value || !!account.value && !!automationAccount.value
  && account.value.id === automationAccount.value.id && account.value.key === automationAccount.value.key
  && account.value.name === automationAccount.value.name)
const accountReady = computed(() => selectedPublishDelivery.value === 'pool' ? (!account.value || accountConfirmed.value) : accountConfirmed.value)
const collectionName = ref<string | null>(null)
const collectionOptions = ref<string[]>([])
const collectionOptionsReady = ref(false)
const collectionLoading = ref(false)
const collectionOptionsError = ref('')
const allowDownload = ref(false)
const publishMode = ref<'immediate' | 'scheduled'>('scheduled')
const scheduledAt = ref(defaultSchedule())
const scheduledTime = computed({
  get: () => scheduledAt.value?.slice(0, 16) ?? '',
  set: (value: string | number) => { scheduledAt.value = value ? `${value}:00+08:00` : '' },
})
const scheduleError = computed(() => publishMode.value === 'scheduled' ? publishScheduleError(scheduledAt.value) : '')
const effectiveScheduleError = computed(() => willQueue.value || activeRun.value?.status === 'queued' ? '' : scheduleError.value)
const collectionMode = computed({
  get: () => collectionName.value === null ? 'none' : 'named',
  set: (value: string) => { collectionName.value = value === 'none' ? null : collectionName.value ?? '' },
})
const collectionValid = computed(() => collectionName.value === null || !!collectionName.value.trim())
const submitConsent = ref(false)
const busy = ref(false)
const preferenceBusy = ref(false)
watch([busy, preferenceBusy, musicBusy, presetBusy], values => emit('busy', values.some(Boolean)), { flush: 'sync' })
const error = ref('')
const requestKey = ref(globalThis.crypto.randomUUID())
const textModels = computed(() => providers.value.filter(provider => provider.modelKind === 'text' && provider.isEnabled))
const imageModels = computed(() => providers.value.filter(provider => provider.modelKind === 'image' && provider.isEnabled))
const presetSettings = computed<AutomationPresetSettings>(() => ({
  textProviderId: textProvider.value, imageProviderId: imageProvider.value,
  videoMode: videoMode.value, theme: theme.value, ...coverSettings.value,
  videoSubtitle: { ...videoSubtitle.value }, musicVolume: backgroundMusic.value?.volume ?? musicVolume.value,
  collectionName: collectionName.value?.trim() ?? null,
  allowDownload: allowDownload.value,
  publishDelivery: publishDelivery.value,
}))
function applyPreset(settings: AutomationPresetSettings) {
  if (active.value) return
  textProvider.value = textModels.value.some(model => model.id === settings.textProviderId) ? settings.textProviderId : ''
  imageProvider.value = imageModels.value.some(model => model.id === settings.imageProviderId) ? settings.imageProviderId : ''
  presetWarning.value = !textProvider.value || !imageProvider.value ? '此配置中的模型已删除或停用，请重新选择模型。' : ''
  videoMode.value = settings.videoMode; theme.value = settings.theme
  coverTextMode.value = settings.coverTextMode
  coverTemplateId.value = settings.coverTemplateId ?? 'ai'
  coverFooter.value = settings.coverFooter ?? blueGold.footer
  videoSubtitle.value = { ...settings.videoSubtitle }; collectionName.value = settings.collectionName
  musicVolume.value = settings.musicVolume
  allowDownload.value = settings.allowDownload ?? false
  publishDelivery.value = settings.publishDelivery ?? 'pool'
  if (backgroundMusic.value) backgroundMusic.value = { ...backgroundMusic.value, volume: settings.musicVolume }
}
function updateMusic(value: BackgroundMusic | null) {
  if (value) musicVolume.value = value.volume
  backgroundMusic.value = value
}
const unfinishedRuns = computed(() => automationRuns.value.filter(isActiveAutomationRun))
const productionRuns = computed(() => unfinishedRuns.value.filter(isProductionQueueRun))
const queueAccount = computed(() => unfinishedRuns.value.find(run => run.input.account)?.input.account ?? null)
const activeRun = computed(() => unfinishedRuns.value.find(run => run.projectId === props.projectId && (run.chapterId ?? null) === (props.chapterId ?? null)))
const willQueue = computed(() => productionRuns.value.length > 0 && !activeRun.value)
const active = computed(() => !!activeRun.value)
const selectedPublishDelivery = computed(() => activeRun.value ? activeRun.value.input.selection.publishDelivery ?? 'upload' : publishDelivery.value)
const consent = computed({
  get: () => selectedPublishDelivery.value === 'submit' ? active.value || submitConsent.value : automationConsent.value,
  set: value => {
    if (selectedPublishDelivery.value === 'submit') submitConsent.value = value
    else automationConsent.value = value
  },
})
watch([publishDelivery, () => props.projectId, () => props.chapterId, () => account.value?.key,
  () => productionRuns.value.at(-1)?.id, collectionName, allowDownload, publishMode, scheduledAt], () => {
  submitConsent.value = false
}, { flush: 'sync' })
const selectedMusic = computed(() => activeRun.value ? activeRun.value.input.selection.backgroundMusic ?? null : backgroundMusic.value)
watch(() => [props.projectId, props.chapterId], () => { backgroundMusic.value = null; musicAssets.value = []; void refreshMusicAssets() }, { immediate: true })
const selectedVideoMode = computed(() => activeRun.value?.input.selection.videoMode ?? (active.value ? 'animation' : videoMode.value))
const selectedVideoSubtitle = computed(() => activeRun.value
  ? activeRun.value.input.selection.videoSubtitle ?? { fontSize: 72, position: 'bottom' as const }
  : videoSubtitle.value)
const subtitleValid = computed(() => selectedVideoMode.value !== 'static' || (
  Number.isInteger(selectedVideoSubtitle.value.fontSize)
  && selectedVideoSubtitle.value.fontSize >= 48 && selectedVideoSubtitle.value.fontSize <= 120
))
const selectedCoverTextMode = computed(() => activeRun.value?.input.selection.coverTextMode ?? (active.value ? 'overlay' : coverTextMode.value))
const readingExample = computed(() => selectedCoverTextMode.value === 'overlay' ? {
  title: '真正的强者\n从不急于证明自己', subtitle: '第三十八回 · 隆中对', brand: '甲子 · 读书', bookLabel: '三国演义',
} : undefined)
const coverImageLabel = computed(() => selectedCoverTextMode.value === 'embedded' ? 'AI 整图封面' : 'AI 背景')
watch([activeRun, providers], ([current]) => {
  textProvider.value = current?.input.selection.textProviderId ?? (textProvider.value || textModels.value.find(provider => provider.isDefault)?.id || textModels.value[0]?.id || '')
  imageProvider.value = current?.input.selection.imageProviderId ?? (imageProvider.value || imageModels.value.find(provider => provider.isDefault)?.id || imageModels.value[0]?.id || '')
}, { immediate: true })
watch([activeRun, queueAccount], ([current, queuedAccount]) => {
  if (!current && queuedAccount) { account.value = { ...queuedAccount }; return }
  if (!current) return
  account.value = current.input.account ? { ...current.input.account } : null
  collectionName.value = current.input.selection.collectionName ?? null
  allowDownload.value = current.input.selection.allowDownload ?? false
  publishDelivery.value = current.input.selection.publishDelivery ?? 'upload'
  publishMode.value = current.input.selection.publishMode ?? 'scheduled'
  scheduledAt.value = current.input.selection.scheduledAt ?? ''
}, { immediate: true })
onMounted(async () => {
  if (!isDesktop()) return
  await Promise.all([
    loadCollectionOptions(),
    listProviders().then(list => {
      providers.value = list
      providersReady.value = true
    }, () => {
      error.value = '模型配置读取失败，请在模型设置中检查。'
    }),
  ])
})
async function loadCollectionOptions() {
  collectionLoading.value = true; collectionOptionsError.value = ''
  try {
    collectionOptions.value = await douyinCollectionOptions()
    collectionOptionsReady.value = true
  } catch (cause) { collectionOptionsError.value = `合集选项读取失败：${String(cause)}` }
  finally { collectionLoading.value = false }
}
async function saveCollections(values: string[]) {
  busy.value = true
  try {
    const saved = await saveDouyinCollectionOptions(values)
    collectionOptions.value = saved
    return saved
  } finally { busy.value = false }
}
async function readAccount() {
  busy.value = true; error.value = ''; account.value = null
  try { account.value = await prepareAccount() }
  catch (cause) { error.value = String(cause) }
  finally { busy.value = false }
}
function clearAccount() {
  account.value = null
  automationAccount.value = null
}
async function acceptAccount() {
  if (!account.value?.name.trim() || busy.value || active.value) return
  busy.value = true; error.value = ''
  try { account.value = { ...await confirmAccount({ ...account.value, name: account.value.name.trim() }) } }
  catch (cause) { error.value = String(cause) }
  finally { busy.value = false }
}
const startBlockReason = computed(() => {
  if (!isDesktop() || active.value || busy.value || presetBusy.value || preferenceBusy.value || musicBusy.value || props.disabled) return ''
  if (!textProvider.value) return '请先选择已启用的文本模型。'
  if (!imageProvider.value) return '请先选择已启用的图片模型。'
  if (selectedCoverTemplate.value === 'blueGold' && coverFooterError.value) return coverFooterError.value
  if (!subtitleValid.value) return '请填写 48—120 之间的整数字幕字号。'
  if (!accountReady.value) return selectedPublishDelivery.value === 'pool' ? '已读取抖音账号，请先点击「确认使用此账号」或选择「暂不绑定账号」。' : '请先打开抖音并确认本次发布账号。'
  if (!collectionValid.value) return '已选择加入指定合集，请填写或选择合集完整名称。'
  if (effectiveScheduleError.value) return effectiveScheduleError.value
  if (!consent.value) return selectedPublishDelivery.value === 'submit' ? '请先勾选上方的全自动投稿授权。' : '请先勾选上方的自动制作授权。'
  return ''
})
const startDisabled = computed(() => !!startBlockReason.value || busy.value || presetBusy.value || preferenceBusy.value || musicBusy.value || !!props.disabled || active.value || !isDesktop())
async function start() {
  if (startDisabled.value) return
  busy.value = true; error.value = ''
  try {
    const source = await props.saveSource()
    if (!consent.value || !accountReady.value) throw new Error('发布设置或队列已变化，请重新核对后启动。')
    await startAutomation({ ...source, ...(backgroundMusic.value ? { backgroundMusic: { ...backgroundMusic.value } } : {}), textProviderId: textProvider.value, imageProviderId: imageProvider.value, format: 'deep_dive', requestKey: requestKey.value, theme: theme.value, videoMode: videoMode.value, ...(videoMode.value === 'static' ? { videoSubtitle: { ...videoSubtitle.value } } : {}), ...coverSettings.value, collectionName: collectionName.value?.trim() ?? null, allowDownload: allowDownload.value, publishMode: publishMode.value, scheduledAt: publishMode.value === 'scheduled' ? scheduledAt.value : null, scheduleFromRunId: willQueue.value ? productionRuns.value.at(-1)?.id ?? null : null, publishDelivery: publishDelivery.value, bindAccount: accountConfirmed.value })
    submitConsent.value = false
    requestKey.value = globalThis.crypto.randomUUID()
    await refreshAutomation()
  } catch (cause) { error.value = String(cause) }
  finally { busy.value = false }
}
</script>

<template>
  <section
    class="panel my-6 grid gap-4 border-primary/30 p-6"
    aria-labelledby="automation-title"
  >
    <div>
      <h2
        id="automation-title"
        class="text-lg font-semibold"
      >
        自动制作并准备发布
      </h2>
      <p class="mt-1 text-sm text-muted-foreground">
        按当前选择的整本书或章节内容，生成创作方案、音频、三尺寸封面和视频，再准备抖音网页，最后由你检查并发布。
      </p>
    </div>
    <AutomationPresets
      v-if="providersReady"
      :settings="presetSettings"
      :disabled="busy || active || !!disabled || musicBusy || preferenceBusy"
      @apply="applyPreset"
      @working="presetBusy = $event"
    />
    <p
      v-if="presetWarning && (!textProvider || !imageProvider)"
      class="text-sm text-destructive"
      role="alert"
    >
      {{ presetWarning }}
    </p>
    <div class="grid gap-4 sm:grid-cols-2">
      <div class="grid gap-2 sm:col-span-2">
        <label
          for="automation-video-mode"
          class="m-0"
        >视频制作方式</label>
        <Select
          v-model="videoMode"
          :disabled="busy || presetBusy || active"
        >
          <SelectTrigger
            id="automation-video-mode"
            aria-describedby="automation-video-mode-hint"
          >
            <SelectValue>{{ selectedVideoMode === 'static' ? '背景图文视频' : '动画视频' }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="animation">
              动画视频
            </SelectItem>
            <SelectItem value="static">
              背景图文视频
            </SelectItem>
          </SelectContent>
        </Select>
        <p
          id="automation-video-mode-hint"
          class="text-xs text-muted-foreground"
        >
          {{ selectedVideoMode === 'static' ? '复用本次 16:9 封面图片与原声。无字背景自动套用典藏蓝金版式，AI 整图封面保留图片内的文字。' : '根据实际音频字幕生成分镜，按所选主题制作动画视频。' }}
        </p>
      </div>
      <div class="grid gap-2">
        <label
          for="automation-text"
          class="m-0"
        >文本模型</label>
        <Select
          v-model="textProvider"
          :disabled="busy || presetBusy || active"
        >
          <SelectTrigger id="automation-text">
            <SelectValue placeholder="选择文本模型" />
          </SelectTrigger><SelectContent>
            <SelectItem
              v-for="provider in textModels"
              :key="provider.id"
              :value="provider.id"
            >
              {{ provider.name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="grid gap-2">
        <label
          for="automation-image"
          class="m-0"
        >图片模型</label>
        <Select
          v-model="imageProvider"
          :disabled="busy || presetBusy || active"
        >
          <SelectTrigger id="automation-image">
            <SelectValue placeholder="选择图片模型" />
          </SelectTrigger><SelectContent>
            <SelectItem
              v-for="provider in imageModels"
              :key="provider.id"
              :value="provider.id"
            >
              {{ provider.name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div
        v-if="selectedVideoMode === 'animation'"
        class="grid gap-2"
      >
        <label
          for="automation-theme"
          class="m-0"
        >视频主题</label>
        <VideoThemePicker
          id="automation-theme"
          v-model="theme"
          :display-label="videoThemeLabel(activeRun?.input.selection.theme ?? theme)"
          :disabled="busy || presetBusy || active"
        />
      </div>
      <div class="grid gap-2">
        <label
          for="automation-cover-mode"
          class="m-0"
        >封面生成方式</label>
        <Select
          v-model="coverTextMode"
          :disabled="busy || presetBusy || active"
        >
          <SelectTrigger
            id="automation-cover-mode"
            aria-describedby="automation-cover-mode-hint"
          >
            <SelectValue>{{ selectedCoverTextMode === 'embedded' ? 'AI 整图封面' : 'AI 背景 + 本地排字' }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="overlay">
              AI 背景 + 本地排字
            </SelectItem>
            <SelectItem value="embedded">
              AI 整图封面
            </SelectItem>
          </SelectContent>
        </Select>
        <p
          id="automation-cover-mode-hint"
          class="text-xs text-muted-foreground"
        >
          {{ selectedCoverTextMode === 'embedded' ? '音频生成期间提前生成完整封面，校核文字与画面后自动采用并导出，不再叠字。AI 中文可能有误，发布前请检查三张封面。' : '音频生成期间提前生成无字背景，校核后由本地排版叠加最终标题、副标题和品牌文字。' }}
        </p>
      </div>
      <div class="grid gap-2 sm:col-span-2">
        <label
          v-if="selectedCoverTextMode === 'embedded'"
          class="flex items-center gap-2"
        >
          <Checkbox
            :model-value="selectedCoverTemplate === 'blueGold'"
            :disabled="busy || presetBusy || active"
            aria-label="整图使用典藏蓝金"
            @update:model-value="coverTemplateId = $event === true ? 'blueGold' : 'ai'"
          />
          典藏蓝金 · {{ selectedCoverTemplate === 'blueGold' ? '书名独立，按版式绘制整图' : '当前为自由设计' }}
        </label>
        <template v-else>
          <label
            for="automation-cover-template"
            class="m-0"
          >封面排版样式</label>
          <Select
            v-model="coverTemplateId"
            :disabled="busy || presetBusy || active"
          >
            <SelectTrigger
              id="automation-cover-template"
              aria-describedby="automation-cover-template-hint"
            >
              <SelectValue>{{ selectedCoverTemplate === 'ai' ? 'AI 推荐排版' : coverTemplates[selectedCoverTemplate].label }}</SelectValue>
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="ai">
                AI 推荐排版
              </SelectItem>
              <SelectItem
                v-for="(item, id) in coverTemplates"
                :key="id"
                :value="id"
              >
                {{ item.label }} · {{ item.description }}
              </SelectItem>
            </SelectContent>
          </Select>
          <p
            id="automation-cover-template-hint"
            class="text-xs text-muted-foreground"
          >
            {{ selectedCoverTemplate === 'ai' ? '根据本次内容采用 AI 推荐的字号与配色。' : '三张封面使用所选版式，按比例适配字号和构图。' }}
          </p>
        </template>
        <div
          v-if="selectedCoverTemplate === 'blueGold'"
          class="grid gap-3 sm:grid-cols-2"
          aria-label="封面排版样式示意"
        >
          <div>
            <label for="automation-cover-footer">典藏蓝金 · 栏目文案</label>
            <Input
              id="automation-cover-footer"
              :model-value="selectedFooter"
              :disabled="busy || presetBusy || active"
              maxlength="60"
              placeholder="留空隐藏页脚和横线"
              @update:model-value="coverFooter = String($event)"
            />
            <p
              v-if="coverFooterError"
              role="alert"
              class="mt-2 text-sm text-destructive"
            >
              {{ coverFooterError }}
            </p>
            <p class="mt-2 text-xs text-muted-foreground">
              右上显示书名，副标题显示本期主题和已有章节编号。三张图按各自比例留白。
            </p>
          </div>
          <BlueGoldPreview
            :width="1080"
            :footer="selectedFooter"
            @layout-error="coverFooterError = $event"
          />
        </div>
        <div
          v-else-if="selectedCoverTemplate !== 'ai'"
          class="rounded-lg border p-4"
          :style="{ backgroundColor: coverTemplates[selectedCoverTemplate].style.backgroundColor, color: coverTemplates[selectedCoverTemplate].style.textColor, textAlign: coverTemplates[selectedCoverTemplate].style.align, fontFamily: coverTemplates[selectedCoverTemplate].style.fontFamily === 'serif' ? 'serif' : 'sans-serif' }"
          aria-label="封面排版样式示意"
        >
          <p class="text-lg font-bold">
            故事有引力
          </p>
          <p
            class="text-sm"
            :style="{ color: coverTemplates[selectedCoverTemplate].style.subtitleColor }"
          >
            一本书，一种新视角
          </p>
          <p class="mt-2 text-xs">
            {{ coverTemplates[selectedCoverTemplate].label }} · 样式示意，实际背景由 AI 生成
          </p>
        </div>
      </div>
    </div>
    <div
      v-if="selectedVideoMode === 'static'"
      class="grid gap-3"
    >
      <h3 class="text-sm font-semibold">
        画面与字幕设置
      </h3>
      <p
        v-if="readingExample"
        class="text-sm text-muted-foreground"
      >
        成片使用本次封面标题与背景，背景缓慢推拉，金线显示播放进度。
      </p>
      <div
        v-if="selectedCoverTextMode === 'embedded'"
        class="flex flex-wrap items-center gap-2 text-sm"
      >
        <span>封面文字将贯穿视频，{{ selectedVideoSubtitle.position === 'center' ? '居中字幕容易遮住主标题' : '靠下字幕可能压住页脚' }}。</span>
        <Button
          v-if="!active"
          type="button"
          variant="outline"
          :disabled="busy || presetBusy"
          @click="coverTextMode = 'overlay'"
        >
          切换为背景 + 本地排字
        </Button>
      </div>
      <VideoSubtitleSettings
        :model-value="selectedVideoSubtitle"
        :cover-text="readingExample"
        :disabled="busy || presetBusy || active"
        prefix="automation-subtitle"
        placeholder="背景将在自动制作中生成，此处预览字幕样式"
        @update:model-value="videoSubtitle = $event"
      >
        <BlueGoldPreview
          v-if="selectedCoverTemplate === 'blueGold' && selectedCoverTextMode === 'embedded'"
          :width="1920"
          :footer="selectedFooter"
        />
      </VideoSubtitleSettings>
    </div>
    <VideoMusicSettings
      v-if="projectId"
      :model-value="selectedMusic"
      :project-id="projectId"
      :chapter-id="chapterId"
      :assets="musicAssets"
      :default-volume="musicVolume"
      :disabled="busy || presetBusy || active || !!disabled"
      prefix="automation"
      @update:model-value="updateMusic"
      @refresh-assets="refreshMusicAssets"
      @working="musicBusy = $event"
    />
    <p
      v-else
      class="muted"
    >
      保存书籍后可选择背景音乐。
    </p>
    <div class="flex flex-wrap gap-2 text-xs text-muted-foreground">
      <span class="rounded-full border border-border bg-input-surface px-2.5 py-1">按实际音频完整时长制作</span>
      <span class="rounded-full border border-border bg-input-surface px-2.5 py-1">4:3、3:4与16:9各一张{{ coverImageLabel }}</span>
      <span class="rounded-full border border-border bg-input-surface px-2.5 py-1">默认北京时间 01:11 定时 · 不允许保存视频</span>
    </div>
    <div class="grid min-w-0 gap-4 rounded-lg border border-border bg-background/40 p-4">
      <div class="grid gap-2">
        <label
          for="automation-publish-delivery"
          class="m-0"
        >完成后交付方式</label>
        <Select
          :model-value="selectedPublishDelivery"
          :disabled="busy || presetBusy || active"
          @update:model-value="publishDelivery = $event as AutomationPublishDelivery"
        >
          <SelectTrigger
            id="automation-publish-delivery"
            aria-describedby="automation-publish-delivery-hint"
          >
            <SelectValue>{{ deliveryLabels[selectedPublishDelivery] }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem
              v-for="(label, key) in deliveryLabels"
              :key="key"
              :value="key"
            >
              {{ label }}
            </SelectItem>
          </SelectContent>
        </Select>
        <p
          id="automation-publish-delivery-hint"
          class="text-xs text-muted-foreground"
        >
          {{ selectedPublishDelivery === 'submit' ? '自动上传、填写并点击「发布」，按所选时间公开投稿。遇到验证码、声明或页面异常时需接管，提交结果不明时不会重试。' : selectedPublishDelivery === 'pool' ? '渲染完成后自动导出完整发布任务包放入「发布任务 · 待发布」，并立即开始队列下一项；无需提前打开抖音窗口，也支持提前确认账号以自动沿用。' : '渲染完成后自动打开抖音窗口上传并填写，等待你检查并发布；停在等待发布时仍不阻塞后续制作队列。' }}
        </p>
      </div>
      <div>
        <h3 class="text-sm font-semibold">
          {{ selectedPublishDelivery === 'pool' ? '本次发布账号（选填）与合集' : '本次发布账号与合集' }}
        </h3>
        <p class="mt-1 text-sm text-muted-foreground">
          {{ selectedPublishDelivery === 'pool' ? '可不打开抖音窗口直接开始连续制作；如提前确认账号，后续进入发布详情辅助上传时会自动沿用。' : '在这里确认一次；开启下方自动沿用后，重开窗口或重新登录仍会核对账号并自动继续。账号变化或合集无法匹配时会暂停。' }}
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-3">
        <Button
          variant="outline"
          :disabled="busy || presetBusy || active || !!queueAccount || !isDesktop()"
          @click="readAccount"
        >
          打开抖音并读取账号
        </Button>
        <span
          v-if="accountConfirmed || active"
          role="status"
          class="text-sm text-primary"
        >{{ active ? '已保存本次任务的账号与合集' : '账号已确认，后续步骤自动沿用' }}</span>
        <span
          v-else-if="selectedPublishDelivery === 'pool' && !account"
          role="status"
          class="text-sm text-muted-foreground"
        >未绑定账号 · 制作完成后放入待发布池</span>
      </div>
      <div
        v-if="account"
        class="grid min-w-0 gap-2"
      >
        <label
          for="automation-account-name"
          class="m-0"
        >官方窗口显示的账号昵称</label>
        <div class="flex flex-wrap items-center gap-3">
          <Input
            id="automation-account-name"
            v-model="account.name"
            class="min-w-0 flex-1 basis-48"
            placeholder="核对官方窗口后填写昵称"
            maxlength="200"
            :disabled="busy || presetBusy || active || accountConfirmed"
          />
          <Button
            v-if="!accountConfirmed && !active"
            variant="outline"
            :disabled="busy || !account.name.trim()"
            @click="acceptAccount"
          >
            确认使用此账号
          </Button>
          <Button
            v-if="selectedPublishDelivery === 'pool' && !accountConfirmed && !active"
            variant="ghost"
            :disabled="busy"
            @click="clearAccount"
          >
            暂不绑定账号
          </Button>
        </div>
      </div>
      <div class="grid min-w-0 gap-2">
        <label
          for="automation-collection"
          class="m-0"
        >加入合集</label>
        <Select
          v-model="collectionMode"
          :disabled="busy || presetBusy || active"
        >
          <SelectTrigger id="automation-collection">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="none">
              不加入合集
            </SelectItem>
            <SelectItem value="named">
              加入指定合集
            </SelectItem>
          </SelectContent>
        </Select>
        <template v-if="collectionName !== null">
          <label
            for="automation-collection-name"
            class="mt-2 mb-0"
          >合集完整名称</label>
          <SavedOptionInput
            id="automation-collection-name"
            v-model="collectionName"
            label="合集"
            :options="collectionOptions"
            :save-options="saveCollections"
            placeholder="选择或输入已有合集名称，回车保存"
            :maxlength="200"
            :disabled="busy || presetBusy || active || collectionLoading || !collectionOptionsReady"
            described-by="automation-collection-hint"
            footer="仅管理本地候选，不会创建、重命名或删除抖音上的合集，也不改变已启动任务。"
          />
          <div
            v-if="collectionOptionsError"
            class="flex flex-wrap items-center gap-2"
          >
            <p
              role="alert"
              class="text-sm text-destructive"
            >
              {{ collectionOptionsError }}
            </p>
            <Button
              variant="outline"
              size="sm"
              :disabled="busy || presetBusy || active || collectionLoading"
              @click="loadCollectionOptions"
            >
              重新读取合集选项
            </Button>
          </div>
          <p
            id="automation-collection-hint"
            class="text-sm text-muted-foreground"
          >
            候选保存在本地，可跨书籍复用。请选择当前账号已有的完整合集名称；上传后自动匹配官方唯一同名合集，无法匹配时会暂停提示。
          </p>
        </template>
      </div>
      <div class="grid min-w-0 gap-3 border-t border-border pt-4 sm:col-span-2 sm:grid-cols-2">
        <div class="grid content-start gap-2">
          <label class="flex items-center gap-3 text-sm">
            <Checkbox
              v-model="allowDownload"
              :disabled="busy || presetBusy || active"
            />
            <span>允许保存视频</span>
          </label>
          <p class="text-xs text-muted-foreground">
            控制抖音是否允许其他用户保存本条作品。
          </p>
        </div>
        <div
          v-if="!willQueue && activeRun?.status !== 'queued'"
          class="grid gap-2"
        >
          <label
            for="automation-publish-mode"
            class="m-0"
          >发布时间</label>
          <Select
            :model-value="publishMode"
            :disabled="busy || presetBusy || active"
            @update:model-value="publishMode = $event as 'immediate' | 'scheduled'"
          >
            <SelectTrigger id="automation-publish-mode">
              <SelectValue>{{ publishMode === 'scheduled' ? '定时发布' : '立即发布' }}</SelectValue>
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
            <DateTimePicker
              id="automation-scheduled-at"
              v-model="scheduledTime"
              :disabled="busy || presetBusy || active"
              aria-describedby="automation-schedule-help automation-schedule-error"
            />
            <p
              id="automation-schedule-help"
              class="text-xs text-muted-foreground"
            >
              按北京时间设置，至少提前两小时。后续排队作品自动按上一条定时发布时间顺延一天；制作耗时过长时会顺延到满足间隔的日期。
            </p>
            <p
              v-if="scheduleError"
              id="automation-schedule-error"
              role="alert"
              class="text-xs text-destructive"
            >
              {{ scheduleError }}
            </p>
          </template>
        </div>
        <p
          v-else
          class="m-0 self-center text-xs text-muted-foreground"
        >
          发布时间会沿用队列前一条作品；定时发布自动顺延一天，立即发布继续立即发布。
        </p>
      </div>
    </div>
    <AutomationAccountPreference
      v-if="isDesktop()"
      :disabled="busy"
      @busy="preferenceBusy = $event"
    />
    <div class="grid gap-2">
      <label class="flex items-start gap-3 text-sm">
        <Checkbox
          v-model="consent"
          :disabled="busy || presetBusy || active"
          :aria-label="selectedPublishDelivery === 'submit' ? '授权本次自动制作并提交抖音' : '允许自动制作和上传'"
        />
        <span v-if="selectedPublishDelivery === 'submit'">我授权本次自动制作并用「{{ account?.name || '待确认账号' }}」公开投稿，按{{ willQueue ? '队列时间' : publishMode === 'scheduled' ? '定时设置' : '立即发布设置' }}自动点击「发布」，提交前无需我再次确认。</span>
        <span v-else>{{ selectedPublishDelivery === 'pool' ? `允许自动生成创作方案、音频、三尺寸${coverImageLabel}、视频及待发布任务包，并放入「发布任务 · 待发布」后继续队列，最终发布由我完成。` : `我已确认账号与合集，允许自动生成创作方案、音频、三尺寸${coverImageLabel}和视频并准备抖音上传，最终发布由我完成。` }}</span>
      </label>
      <p
        v-if="activeRun?.input.selection.detailedInk"
        class="notice m-0"
      >
        本历史任务仍按原授权逐镜生成水墨画作，费用与镜头张数有关；继续时只处理未完成画面。
      </p>
      <details class="pl-7 text-xs text-muted-foreground">
        <summary class="cursor-pointer font-medium text-foreground/80">
          查看数据发送、重试切换与费用说明
        </summary>
        <p class="mt-2 leading-6">
          将发送本次书名、作者及整书资料或章节正文至文本模型，原书文件或章节文字及完整音频指导发送至 Notebook，再按实际字幕校核并渲染视频。音频生成期间会提前生成封面图片；校核若修改生图内容，仅重做受影响尺寸，可能产生额外费用。模型临时请求失败后按各模型设置自动重试，仍失败则切换其他已启用的同类模型，可能产生额外费用；已完成成果均保留。
        </p>
      </details>
    </div>
    <p
      v-if="error"
      role="alert"
      class="text-sm text-destructive"
    >
      {{ error }}
    </p>
    <p
      v-if="willQueue"
      role="status"
      class="text-sm text-muted-foreground"
    >
      {{ selectedPublishDelivery === 'pool' ? '加入后按顺序连续制作；当前制作任务完成并放入待发布池后立即开始下一项，无需等待手动点击发布。' : '加入后按顺序制作；前面的流程暂停或需要处理时继续等待，等待最终发布不会阻塞本任务。' }}
    </p>
    <p
      v-else-if="activeRun?.status === 'queued'"
      role="status"
      class="text-sm text-muted-foreground"
    >
      当前内容已加入队列，设置已保存；可在任务列表取消排队。
    </p>
    <div class="flex flex-wrap items-center gap-3">
      <Button
        class="justify-self-start"
        :disabled="startDisabled"
        :aria-describedby="startBlockReason ? 'automation-start-reason' : undefined"
        @click="start"
      >
        {{ busy ? '正在准备…' : selectedPublishDelivery === 'submit' ? (willQueue ? '加入队列并自动提交' : '自动制作并提交抖音') : willQueue ? '加入自动制作队列' : '自动制作并准备发布' }}
      </Button>
      <p
        v-if="startBlockReason"
        id="automation-start-reason"
        class="m-0 text-xs text-muted-foreground"
      >
        {{ startBlockReason }}
      </p>
    </div>
  </section>
</template>
