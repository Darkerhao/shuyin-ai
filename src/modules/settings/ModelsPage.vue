<script setup lang="ts">
import { Alert } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { computed, nextTick, onMounted, onBeforeUnmount, ref } from 'vue'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'
import ConfirmAction from '../../components/ConfirmAction.vue'
import { requestConfirmation } from '../../composables/useConfirmation'
import * as api from '../../services/ai'
import { isDesktop } from '../../services/projects'
import { emptyProvider, type ModelProvider, type ProviderInput, type ReasoningEffort } from '../../types/ai'
import { useOperation } from '../../composables/useOperation'
import { useSaveShortcut } from '../../composables/useSaveShortcut'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import OperationFeedback from '../../components/OperationFeedback.vue'
import SavedOptionInput from '@/components/SavedOptionInput.vue'
const reasoningEffortOptions: { value: ReasoningEffort; label: string }[] = [
  { value: 'none', label: '关闭 · none' },
  { value: 'minimal', label: '极低 · minimal' },
  { value: 'low', label: '低 · low' },
  { value: 'medium', label: '中 · medium' },
  { value: 'high', label: '高 · high' },
  { value: 'xhigh', label: '极高 · xhigh' },
  { value: 'max', label: '最高 · max' },
]
const desktop = isDesktop()
const route = useRoute()
const router = useRouter()
const providers = ref<ModelProvider[]>([])
const fieldOptions = ref<Record<api.ModelOptionField, string[]>>({ baseUrl: [], modelName: [] })
const optionsBusy = ref(false)
const id = ref<string | null>(null)
const form = ref(emptyProvider())
const apiKey = ref('')
const showApiKey = ref(false)
const search = ref('')
const modelKinds = [
  { kind: 'text', label: '文本模型', icon: 'pen', usage: '内容创作' },
  { kind: 'image', label: '图片模型', icon: 'image', usage: '封面背景' },
] as const
const selectedProvider = computed(() => providers.value.find(provider => provider.id === id.value))
const providerGroups = computed(() => {
  const query = search.value.trim().toLocaleLowerCase()
  return modelKinds.map(group => ({
    ...group,
    providers: providers.value.filter(provider => provider.modelKind === group.kind &&
      (!query || `${provider.name} ${provider.modelName}`.toLocaleLowerCase().includes(query))),
  })).filter(group => group.providers.length)
})
const defaultModels = computed(() => modelKinds.map(group => ({
  ...group,
  provider: providers.value.find(provider => provider.modelKind === group.kind && provider.isDefault && provider.isEnabled),
})))
const original = ref(JSON.stringify(form.value))
const dirty = computed(() => JSON.stringify(form.value) !== original.value || !!apiKey.value)
const deleting = ref(false)
const loaded = ref(false)
let initialized = false
const { busy, error, message, operation, run } = useOperation()
const controlsDisabled = computed(() => !desktop || busy.value || optionsBusy.value || !loaded.value)
const canLeave = () => !busy.value && !optionsBusy.value && (!dirty.value || requestConfirmation('模型配置尚未保存，确定放弃修改？'))
onBeforeRouteLeave(canLeave)
function beforeUnload(event: globalThis.BeforeUnloadEvent) { if (dirty.value || busy.value || optionsBusy.value) event.preventDefault() }
globalThis.addEventListener('beforeunload', beforeUnload)
onBeforeUnmount(() => { apiKey.value = ''; globalThis.removeEventListener('beforeunload', beforeUnload) })
async function edit(provider?: ModelProvider) {
  if (!await canLeave()) return
  selectProvider(provider)
  await router.replace({ query: { ...route.query, model: provider?.id ?? 'new' } })
  if (!provider) {
    await nextTick()
    globalThis.document.getElementById('provider-name')?.focus()
  }
}
function selectProvider(provider?: ModelProvider) {
  id.value = provider?.id ?? null
  form.value = provider ? { modelKind: provider.modelKind, name: provider.name, baseUrl: provider.baseUrl, modelName: provider.modelName, reasoningEffort: provider.reasoningEffort, retryCount: provider.retryCount, isEnabled: provider.isEnabled, isDefault: provider.isDefault } : emptyProvider()
  apiKey.value = ''; showApiKey.value = false; original.value = JSON.stringify(form.value); deleting.value = false
  error.value = ''; message.value = ''
}
const load = () => run(async () => {
  const [models, baseUrl, modelName] = await Promise.all([api.listProviders(), api.modelFieldOptions('baseUrl'), api.modelFieldOptions('modelName')])
  providers.value = models
  fieldOptions.value = { baseUrl, modelName }
  if (!initialized && !dirty.value) selectProvider(route.query.model === 'new' ? undefined : providers.value.find(p => p.id === route.query.model) ?? providers.value.find(p => p.modelKind === 'text' && p.isDefault) ?? providers.value[0])
  initialized = true
  loaded.value = true
}, '正在读取模型列表…')
async function saveOptions(field: api.ModelOptionField, values: string[]) {
  optionsBusy.value = true
  try {
    const saved = await api.saveModelFieldOptions(field, values)
    fieldOptions.value[field] = saved
    return saved
  } finally { optionsBusy.value = false }
}
const save = () => run(async () => {
  const input: ProviderInput = { ...form.value, reasoningEffort: form.value.modelKind === 'text' ? form.value.reasoningEffort : null }
  const result = await api.saveProvider(id.value, input, apiKey.value || null)
  selectProvider(result.provider)
  message.value = result.warning ?? '模型配置已保存。密钥仅保存在系统凭据库中。'
  providers.value = await api.listProviders()
  await router.replace({ query: { ...route.query, model: id.value } })
}, '正在保存模型配置…')
const test = () => run(async () => { if (id.value) message.value = await api.testConnection(id.value) }, '正在测试连接，每次最多等待 5 分钟，失败按当前模型设置重试…')
const remove = () => run(async () => {
  if (!id.value) return
  await api.deleteProvider(id.value)
  selectProvider()
  message.value = '模型配置与对应系统凭据已删除。'; providers.value = await api.listProviders()
  await router.replace({ query: { ...route.query, model: 'new' } })
}, '正在删除模型及密钥…')
async function discard() {
  if (await canLeave()) selectProvider(selectedProvider.value)
}
onMounted(() => { if (desktop) void load() })
useSaveShortcut(() => {
  if (!controlsDisabled.value && dirty.value && form.value.name.trim() && form.value.baseUrl.trim() && form.value.modelName.trim()) void save()
})
</script>
<template>
  <div class="text-foreground">
    <header class="mb-6 flex flex-wrap items-center justify-between gap-6 max-[600px]:gap-4">
      <div>
        <div class="flex flex-wrap items-center gap-3">
          <h1>
            模型设置
          </h1><Badge
            v-if="loaded"
            variant="success"
            class="rounded-full text-xs"
          >
            {{ providers.filter(provider => provider.isEnabled).length }} 个已启用
          </Badge>
        </div>
        <p class="mt-1 mb-0 text-sm text-muted-foreground">
          为内容创作与封面制作，连接合适的 AI 模型。
        </p>
      </div>
      <Button
        :disabled="controlsDisabled"
        type="button"
        @click="edit()"
      >
        <AppIcon name="plus" />新增模型
      </Button>
    </header>
    <Alert
      v-if="!desktop"
      variant="warning"
      role=""
      class="mb-5 block"
    >
      请在桌面应用中配置模型与系统凭据。
    </Alert>
    <OperationFeedback
      :error="error"
      :message="message"
      @dismiss="message = ''"
    />
    <Alert
      v-if="!loaded && desktop && !busy"
      class="mb-5 flex flex-wrap items-center justify-between gap-4"
    >
      <div>
        <strong class="text-[13px]">暂时无法读取模型列表</strong>
        <p class="mt-1 mb-0 text-xs text-muted-foreground">
          请重试，读取成功后即可编辑配置。
        </p>
      </div>
      <Button
        type="button"
        variant="outline"
        @click="load"
      >
        <AppIcon name="refresh" />重新读取
      </Button>
    </Alert>

    <PageLoading
      :open="busy && !loaded"
      label="正在读取模型设置…"
    />
    <div
      v-if="loaded || !busy"
      class="grid grid-cols-1 items-start gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]"
      :aria-busy="busy"
    >
      <Card
        as="aside"
        class="min-w-0 gap-0 p-4 lg:sticky lg:top-[var(--workspace-sticky-top)]"
        aria-label="已配置服务"
      >
        <div class="mb-4 flex items-center justify-between">
          <h2 class="m-0 flex items-center gap-2 text-xs leading-4 font-semibold">
            模型库 <Badge
              variant="secondary"
              class="rounded-full px-2 py-0 text-xs font-normal tabular-nums"
            >
              {{ providers.length }}
            </Badge>
          </h2>
          <Button
            :disabled="!desktop || busy || optionsBusy"
            aria-label="刷新列表"
            title="刷新列表"
            variant="ghost"
            size="icon-sm"
            type="button"
            @click="load"
          >
            <AppIcon
              name="refresh"
              :class="{ spin: busy && !loaded }"
            />
          </Button>
        </div>
        <div class="relative">
          <AppIcon
            name="search"
            class="pointer-events-none absolute top-[11px] left-[11px] z-1 size-3.5 text-muted-foreground"
          />
          <Input
            id="model-search"
            v-model="search"
            aria-label="搜索模型"
            placeholder="搜索名称或模型 ID"
            autocomplete="off"
            class="px-8"
            :disabled="!desktop || !loaded"
            @keydown.esc="search = ''"
          />
          <Button
            v-if="search"
            type="button"
            variant="ghost"
            size="icon-sm"
            class="absolute top-0.5 right-0.5"
            aria-label="清空搜索"
            @click="search = ''"
          >
            <AppIcon name="close" />
          </Button>
        </div>
        <div class="mt-4 max-h-[min(540px,54vh)] overflow-y-auto p-0.5 [scrollbar-gutter:stable] max-[1023px]:max-h-[280px]">
          <section
            v-for="group in providerGroups"
            :key="group.kind"
            class="not-first:mt-4"
            :aria-label="group.label"
          >
            <h3
              class="m-0 mb-2 flex justify-between font-sans text-xs font-medium"
              :class="group.kind === 'image' ? 'text-[var(--cover-accent)]' : 'text-muted-foreground'"
            >
              {{ group.label }} <span>{{ group.providers.length }}</span>
            </h3>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-1">
              <Button
                v-for="provider in group.providers"
                :key="provider.id"
                :disabled="busy"
                :aria-pressed="id === provider.id"
                :aria-label="`编辑模型 ${provider.name}`"
                variant="ghost"
                class="flex h-auto min-h-[88px] w-full items-start justify-start gap-3 whitespace-normal rounded-lg border border-border bg-input-surface/40 p-3 text-left shadow-none hover:border-[var(--active-border)] hover:bg-input-surface aria-pressed:border-[var(--active-border)] aria-pressed:bg-primary/10"
                type="button"
                @click="edit(provider)"
              >
                <span
                  class="grid size-8 shrink-0 place-items-center rounded-lg border"
                  :class="provider.modelKind === 'image'
                    ? 'border-[var(--cover-border)] bg-[var(--cover-surface)] text-[var(--cover-accent)]'
                    : id === provider.id
                      ? 'border-[var(--active-border)] bg-accent text-primary'
                      : 'border-border bg-secondary text-muted-foreground'"
                ><AppIcon :name="group.icon" /></span>
                <span class="grid min-w-0 flex-1 gap-1">
                  <span class="flex flex-wrap items-baseline gap-x-1.5 gap-y-1 leading-[18px]">
                    <strong
                      class="min-w-0 break-words text-xs font-bold"
                      :class="id === provider.id ? 'text-heading' : undefined"
                    >{{ provider.name }}</strong>
                    <Badge
                      v-if="provider.isDefault"
                      variant="info"
                      class="shrink-0 px-1 py-0 text-xs"
                    >默认</Badge>
                  </span>
                  <span class="break-all font-mono text-xs leading-4 text-muted-foreground">{{ provider.modelName }}</span>
                  <span
                    class="flex items-center gap-1.5 font-mono text-xs leading-4"
                    :class="provider.credentialStatus === 'unavailable' || !provider.isEnabled ? 'text-warning' : 'text-primary'"
                  >
                    <span
                      class="status-dot size-[5px]"
                      :class="{ 'bg-muted-foreground': !provider.isEnabled || provider.credentialStatus === 'missing' }"
                    />
                    {{ !provider.isEnabled ? '已停用' : { available: '密钥已保存', missing: '未设置密钥', unavailable: '凭据库不可用' }[provider.credentialStatus] }}
                  </span>
                </span>
                <AppIcon
                  v-if="id === provider.id"
                  name="chevron"
                  class="mt-1 size-3 text-info"
                />
              </Button>
            </div>
          </section>
          <div
            v-if="loaded && !providerGroups.length"
            class="grid justify-items-center gap-2 px-3 py-9 text-center"
          >
            <AppIcon
              :name="search.trim() ? 'search' : 'sparkle'"
              class="size-6 text-muted-foreground"
            />
            <strong class="text-[13px]">{{ search.trim() ? '没有找到匹配的模型' : '添加你的第一个模型' }}</strong>
            <p class="m-0 text-xs leading-5 text-muted-foreground">
              {{ search.trim() ? '试试其他名称或模型 ID。' : '在右侧填写服务信息，即可开始使用。' }}
            </p>
            <Button
              v-if="search.trim()"
              type="button"
              variant="link"
              @click="search = ''"
            >
              清空搜索
            </Button>
          </div>
          <p
            v-else-if="!loaded"
            class="m-0 px-2.5 py-7 text-center text-xs leading-5 text-muted-foreground"
          >
            {{ busy ? '正在读取模型…' : '尚未读取模型' }}
          </p>
        </div>
        <div
          v-if="providers.length"
          class="mt-4 border-t border-border pt-4"
        >
          <h3 class="m-0 mb-3 text-xs font-semibold text-[var(--text-secondary)]">
            创作时默认使用
          </h3>
          <div
            v-for="item in defaultModels"
            :key="item.kind"
            class="mt-2 flex items-baseline justify-between gap-3 font-mono text-xs leading-4"
          >
            <span class="inline-flex shrink-0 items-center gap-1.5 text-muted-foreground"><AppIcon
              :name="item.icon"
              class="size-3"
            />{{ item.usage }}</span>
            <strong class="min-w-0 break-words text-right font-medium text-info">{{ item.provider?.name ?? '未设置' }}</strong>
          </div>
          <p class="mt-3 mb-0 font-mono text-xs leading-4 text-muted-foreground">
            每种用途可设置一个默认模型。
          </p>
        </div>
        <div class="mt-4 flex items-start gap-2 border-t border-border pt-4">
          <AppIcon
            name="shield"
            class="mt-0.5 text-primary"
          />
          <div>
            <strong class="text-xs font-medium">密钥由本机安全保管</strong>
            <p class="mt-0.5 mb-0 font-mono text-xs leading-[18px] text-muted-foreground">
              存入系统凭据库，不随数据库备份。
            </p>
          </div>
        </div>
      </Card>

      <div class="min-w-0">
        <Card
          as="form"
          class="gap-0 overflow-hidden py-0"
          @submit.prevent="save"
        >
          <div class="flex flex-wrap items-center gap-3 border-b border-border p-6 max-[600px]:p-4">
            <span
              class="grid size-10 shrink-0 place-items-center rounded-lg border"
              :class="form.modelKind === 'image'
                ? 'border-[var(--cover-border)] bg-[var(--cover-surface)] text-[var(--cover-accent)]'
                : 'border-[var(--active-border)] bg-accent text-primary'"
            ><AppIcon
              :name="form.modelKind === 'image' ? 'image' : 'pen'"
              class="size-5"
            /></span>
            <div class="min-w-0">
              <h2 class="m-0 break-words text-lg leading-7 font-bold">
                {{ id ? selectedProvider?.name ?? form.name : '添加模型' }}
              </h2>
              <p class="mt-0.5 mb-0 font-sans text-xs text-muted-foreground">
                {{ id ? '管理连接信息与使用偏好' : '接入兼容 OpenAI 协议的服务' }}
              </p>
            </div>
            <Badge
              variant="info"
              class="ml-auto shrink-0 text-xs max-[600px]:ml-0"
            >
              {{ form.modelKind === 'image' ? '图片模型' : '文本模型' }}
            </Badge>
          </div>

          <div>
            <fieldset :disabled="controlsDisabled">
              <section
                class="p-6 max-[600px]:p-4"
                aria-labelledby="connection-title"
              >
                <div class="mb-4 flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                  <h3
                    id="connection-title"
                    class="m-0 text-xs font-semibold"
                  >
                    连接配置
                  </h3><span class="text-xs text-muted-foreground max-[600px]:hidden">填写服务提供的接口信息</span>
                </div>
                <div class="grid grid-cols-1 gap-x-4 gap-y-5 sm:grid-cols-2">
                  <div class="min-w-0">
                    <label
                      for="provider-name"
                      class="mb-1.5 font-sans text-xs font-medium"
                    >服务名称 <span
                      class="text-info"
                      aria-hidden="true"
                    >*</span></label>
                    <Input
                      id="provider-name"
                      v-model="form.name"
                      required
                      maxlength="100"
                      placeholder="例如：我的创作模型"
                    />
                  </div>
                  <div class="min-w-0">
                    <label
                      for="model-kind"
                      class="mb-1.5 font-sans text-xs font-medium"
                    >模型用途</label>
                    <Select
                      v-model="form.modelKind"
                      :disabled="controlsDisabled"
                    >
                      <SelectTrigger
                        id="model-kind"
                        class="w-full min-w-0"
                      >
                        <SelectValue placeholder="请选择" />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="text">
                          文本 · 发布文案
                        </SelectItem>
                        <SelectItem value="image">
                          图片 · AI 封面背景
                        </SelectItem>
                      </SelectContent>
                    </Select>
                  </div>
                  <div class="min-w-0 sm:col-span-2">
                    <label
                      for="base-url"
                      class="mb-1.5 font-sans text-xs font-medium"
                    >服务地址 <span class="ml-1.5 font-mono text-xs text-muted-foreground">Base URL</span><span
                      class="text-info"
                      aria-hidden="true"
                    >*</span></label>
                    <SavedOptionInput
                      id="base-url"
                      v-model="form.baseUrl"
                      label="服务地址"
                      footer="编辑或删除选项不改变已保存的模型配置。"
                      :options="fieldOptions.baseUrl"
                      :save-options="(values: string[]) => saveOptions('baseUrl', values)"
                      :disabled="controlsDisabled"
                      type="url"
                      placeholder="https://api.example.com/v1"
                      described-by="base-url-help"
                    />
                    <p
                      id="base-url-help"
                      class="mt-1.5 mb-0 font-sans text-xs leading-[18px] text-muted-foreground"
                    >
                      密钥和书籍资料会发送到此地址，请仅连接可信服务。
                    </p>
                  </div>
                  <div class="min-w-0 sm:col-span-2">
                    <label
                      for="model-name"
                      class="mb-1.5 font-sans text-xs font-medium"
                    >模型名称 <span class="ml-1.5 font-mono text-xs text-muted-foreground">Model ID</span><span
                      class="text-info"
                      aria-hidden="true"
                    >*</span></label>
                    <SavedOptionInput
                      id="model-name"
                      v-model="form.modelName"
                      label="模型名称"
                      footer="编辑或删除选项不改变已保存的模型配置。"
                      :options="fieldOptions.modelName"
                      :save-options="(values: string[]) => saveOptions('modelName', values)"
                      :disabled="controlsDisabled"
                      :maxlength="200"
                      placeholder="填写服务实际支持的模型 ID"
                    />
                  </div>
                  <div class="min-w-0 sm:col-span-2">
                    <div class="flex flex-wrap items-baseline justify-between gap-2">
                      <label
                        for="api-key"
                        class="mb-1.5 font-sans text-xs font-medium"
                      >API Key</label>
                      <span
                        v-if="selectedProvider?.credentialStatus === 'available'"
                        class="inline-flex items-center gap-1 text-xs text-primary"
                      ><AppIcon
                        name="shield"
                        class="size-3"
                      />已有密钥</span>
                    </div>
                    <div class="relative">
                      <Input
                        id="api-key"
                        v-model="apiKey"
                        :type="showApiKey ? 'text' : 'password'"
                        autocomplete="new-password"
                        spellcheck="false"
                        maxlength="4096"
                        class="pr-10"
                        :placeholder="id ? '留空保留已保存的密钥' : '输入服务提供的 API Key'"
                        aria-describedby="api-key-help"
                      />
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon-sm"
                        class="absolute top-0.5 right-0.5 text-muted-foreground"
                        :disabled="controlsDisabled"
                        :aria-label="showApiKey ? '隐藏输入的密钥' : '显示输入的密钥'"
                        :aria-pressed="showApiKey"
                        aria-controls="api-key"
                        @click="showApiKey = !showApiKey"
                      >
                        <AppIcon :name="showApiKey ? 'eyeOff' : 'eye'" />
                      </Button>
                    </div>
                    <p
                      id="api-key-help"
                      class="mt-1.5 mb-0 font-sans text-xs leading-[18px] text-muted-foreground"
                    >
                      {{ id ? '已保存的密钥不会回显。更换服务地址时，请重新输入密钥。' : '本机免密服务可留空；密钥仅保存在本机系统凭据库。' }}
                    </p>
                  </div>
                </div>
                <Collapsible
                  class="mt-4"
                  :unmount-on-hide="false"
                >
                  <CollapsibleTrigger class="disclosure-trigger min-h-6 text-xs">
                    接口与密钥说明
                  </CollapsibleTrigger>
                  <CollapsibleContent class="space-y-3 pt-3 text-xs leading-[1.8] text-muted-foreground">
                    <p class="m-0">
                      填写 API 根地址，系统会追加 <code class="break-words text-foreground">{{ form.modelKind === 'image' ? '/images/generations' : '/chat/completions' }}</code>；本机服务支持 HTTP。
                    </p>
                    <p class="m-0">
                      密钥存入 Windows 凭据管理器 / macOS 钥匙串 / Linux Secret Service，不随数据库备份。
                    </p>
                    <p
                      v-if="form.modelKind === 'text'"
                      class="m-0"
                    >
                      推理档位以服务说明为准；强度越高通常耗时、用量越多。不支持时请选择「服务默认」。
                    </p>
                    <p
                      v-else
                      class="m-0"
                    >
                      支持兼容 GPT Image、返回 base64 PNG、JPEG 或 WebP 的服务。生成图片可能产生服务费用；不配置图片模型也可使用本地模板。
                    </p>
                  </CollapsibleContent>
                </Collapsible>
              </section>

              <section
                class="border-t border-border bg-terminal/30 p-6 max-[600px]:p-4"
                aria-labelledby="preferences-title"
              >
                <div class="mb-4 flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                  <h3
                    id="preferences-title"
                    class="m-0 text-xs font-semibold"
                  >
                    使用偏好
                  </h3>
                </div>
                <div
                  v-if="form.modelKind === 'text'"
                  class="grid grid-cols-1 gap-2 py-4"
                >
                  <div>
                    <label
                      for="reasoning-effort"
                      class="m-0 cursor-pointer font-sans text-xs font-medium"
                    >推理强度</label><p
                      id="reasoning-effort-help"
                      class="mt-1.5 mb-0 font-sans text-xs leading-[18px] text-muted-foreground"
                    >
                      默认由服务决定，请按模型支持的档位选择。
                    </p>
                  </div>
                  <Select
                    :model-value="form.reasoningEffort ?? 'default'"
                    :disabled="controlsDisabled"
                    @update:model-value="form.reasoningEffort = $event === 'default' ? null : $event as ReasoningEffort"
                  >
                    <SelectTrigger
                      id="reasoning-effort"
                      class="w-full min-w-0"
                      aria-describedby="reasoning-effort-help"
                    >
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="default">
                        服务默认（推荐）
                      </SelectItem>
                      <SelectItem
                        v-for="option in reasoningEffortOptions"
                        :key="option.value"
                        :value="option.value"
                      >
                        {{ option.label }}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div class="grid grid-cols-1 gap-2 py-4">
                  <div>
                    <label
                      for="retry-count"
                      class="m-0 cursor-pointer font-sans text-xs font-medium"
                    >失败自动重试</label>
                    <p
                      id="retry-count-help"
                      class="mt-1.5 mb-0 font-sans text-xs leading-[18px] text-muted-foreground"
                    >
                      每次请求失败后额外尝试的次数，0 次为关闭。仅重试网络异常、超时、限流及服务端临时错误，间隔逐步增加，可能产生额外费用。
                    </p>
                  </div>
                  <Select
                    :model-value="String(form.retryCount)"
                    :disabled="controlsDisabled"
                    @update:model-value="form.retryCount = Number($event)"
                  >
                    <SelectTrigger
                      id="retry-count"
                      class="w-full min-w-0"
                      aria-describedby="retry-count-help"
                    >
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem
                        v-for="count in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]"
                        :key="count"
                        :value="String(count)"
                      >
                        {{ count === 0 ? '关闭（0 次）' : `${count} 次${count === 3 ? '（推荐）' : ''}` }}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div class="mt-3 flex items-center justify-between gap-5 rounded-lg border border-border bg-input-surface/60 p-3">
                  <div>
                    <label
                      for="model-enabled"
                      class="m-0 cursor-pointer font-sans text-xs font-medium"
                    >启用模型</label><p class="mt-1 mb-0 font-sans text-xs leading-[18px] text-muted-foreground">
                      {{ form.modelKind === 'image' ? '在封面工坊中可选择此模型' : '在内容创作中可选择此模型' }}
                    </p>
                  </div>
                  <Checkbox
                    id="model-enabled"
                    aria-label="启用模型"
                    :model-value="form.isEnabled"
                    :disabled="controlsDisabled"
                    @update:model-value="form.isEnabled = $event === true; if (!form.isEnabled) form.isDefault = false"
                  />
                </div>
                <div class="mt-3 flex items-center justify-between gap-5 rounded-lg border border-border bg-input-surface/60 p-3">
                  <div>
                    <label
                      for="model-default"
                      class="m-0 cursor-pointer font-sans text-xs font-medium"
                    >设为默认{{ form.modelKind === 'image' ? '图片' : '文本' }}模型</label><p class="mt-1 mb-0 font-sans text-xs leading-[18px] text-muted-foreground">
                      {{ form.isEnabled ? '开始创作时优先选择此模型' : '启用模型后可设置为默认' }}
                    </p>
                  </div>
                  <Checkbox
                    id="model-default"
                    :aria-label="`设为默认${form.modelKind === 'image' ? '图片' : '文本'}模型`"
                    :model-value="form.isDefault"
                    :disabled="controlsDisabled || !form.isEnabled"
                    @update:model-value="form.isDefault = $event === true"
                  />
                </div>
                <p
                  v-if="form.modelKind === 'image'"
                  class="mt-3 mb-0 flex items-start gap-2 rounded-lg bg-input-surface p-3 text-xs text-muted-foreground"
                >
                  <AppIcon name="info" />保存后，前往封面工坊生成背景验证效果。
                </p>
              </section>
            </fieldset>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-4 border-t border-border bg-input-surface/60 px-6 py-4 max-[600px]:p-4">
            <div class="min-w-0 flex-1 basis-[120px] max-[600px]:basis-full">
              <p
                v-if="busy"
                class="loading-state m-0 p-0 text-xs"
                role="status"
              >
                <AppIcon
                  name="refresh"
                  class="spin size-3.5"
                />{{ operation }}
              </p>
              <p
                v-else
                class="m-0 flex items-center gap-1.5 font-sans text-xs leading-[18px]"
                :class="dirty ? 'text-warning' : 'text-muted-foreground'"
              >
                <AppIcon
                  :name="dirty ? 'pen' : id ? 'check' : 'info'"
                  class="size-3.5"
                />{{ dirty ? '有修改尚未保存' : id ? '配置已保存' : '填写完成后保存配置' }}
              </p>
              <span
                v-if="!busy && form.modelKind === 'text' && (!id || dirty)"
                class="mt-1 ml-5 block text-xs text-muted-foreground"
              >保存后即可测试连接</span>
            </div>
            <div class="flex flex-wrap items-center gap-2 max-[600px]:w-full max-[600px]:[&>button]:flex-1">
              <Button
                v-if="dirty"
                type="button"
                variant="ghost"
                :disabled="controlsDisabled"
                @click="discard"
              >
                撤销修改
              </Button>
              <Button
                v-if="form.modelKind === 'text'"
                type="button"
                variant="outline"
                :disabled="controlsDisabled || !id || dirty"
                :title="!id || dirty ? '先保存配置，再测试连接' : '测试当前服务'"
                @click="test"
              >
                <AppIcon name="refresh" />测试连接
              </Button>
              <Button
                type="submit"
                :disabled="controlsDisabled"
              >
                <AppIcon name="save" />保存模型
              </Button>
            </div>
          </div>
        </Card>

        <Alert
          v-if="id"
          variant="destructive"
          role=""
          class="mt-4 flex flex-wrap items-center justify-between gap-4 border-destructive/25"
        >
          <div>
            <strong class="text-xs text-destructive">删除此模型</strong>
            <p class="mt-0.5 mb-0 text-xs text-muted-foreground">
              同时移除本机密钥，保留历史创作。
            </p>
          </div>
          <Button
            type="button"
            variant="ghost"
            class="text-xs text-destructive hover:bg-destructive/10 hover:text-destructive"
            :disabled="controlsDisabled"
            @click="deleting = true"
          >
            删除模型
          </Button>
        </Alert>
        <ConfirmAction
          v-if="deleting"
          :title="`删除模型「${form.name}」及密钥？`"
          :busy="busy"
          @confirm="remove"
          @cancel="deleting = false"
        >
          <p>历史创作版本保留。使用此模型的运行任务需要先结束。</p>
        </ConfirmAction>
        <p class="mt-4 mb-0 flex items-center justify-end gap-1.5 text-xs text-muted-foreground max-[600px]:justify-start">
          <AppIcon name="folder" /><a
            href="#/settings"
            class="text-inherit no-underline hover:text-info"
          >数据备份与应用目录</a>
        </p>
      </div>
    </div>
  </div>
</template>
