<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { DialogRoot, DialogPortal, DialogOverlay, DialogContent, DialogTitle, DialogDescription, DialogClose } from 'reka-ui'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import ConfirmAction from './ConfirmAction.vue'
import { loadAutomationPresets, saveAutomationPresets, presetSignature, type AutomationPreset, type AutomationPresets, type AutomationPresetSettings } from '../services/automationPresets'

const props = defineProps<{ settings: AutomationPresetSettings; disabled: boolean }>()
const emit = defineEmits<{ apply: [settings: AutomationPresetSettings]; working: [value: boolean] }>()
const presets = ref<AutomationPresets>({ items: [], defaultId: null })
const selectedId = ref('')
const selected = computed(() => presets.value.items.find(item => item.id === selectedId.value))
const baseline = ref(presetSignature(props.settings))
const dirty = computed(() => presetSignature(props.settings) !== (selected.value ? presetSignature(selected.value.settings) : baseline.value))
const busy = ref(false)
const ready = ref(false)
const error = ref('')
const message = ref('')
const blocked = computed(() => props.disabled || busy.value || !ready.value)
const managing = ref(false)
const query = ref('')
const filtered = computed(() => presets.value.items.filter(item => item.name.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())))
const dialog = ref<'new' | 'rename' | 'delete' | 'switch' | null>(null)
const targetId = ref('')
const name = ref('')
const dialogTitle = computed(() => ({ new: '保存为新配置', rename: '重命名配置', delete: '删除这套常用配置？', switch: '当前配置有未保存的修改' })[dialog.value ?? 'new'])
const confirmLabel = computed(() => dialog.value === 'delete' ? '确认删除' : dialog.value === 'switch' ? '保存并切换' : '保存')
watch(busy, value => emit('working', value), { flush: 'sync' })
watch(() => props.disabled, value => { if (value) { dialog.value = null; managing.value = false } })
const copy = (settings: AutomationPresetSettings): AutomationPresetSettings => JSON.parse(JSON.stringify(settings))
let defaultPending = true
watch([ready, () => props.disabled], ([loaded, disabled]) => {
  if (!loaded || disabled || !defaultPending) return
  defaultPending = false
  const preferred = presets.value.items.find(item => item.id === presets.value.defaultId)
  if (preferred) apply(preferred)
}, { flush: 'post' })

async function load() {
  busy.value = true; error.value = ''
  try {
    presets.value = await loadAutomationPresets()
    ready.value = true
    baseline.value = presetSignature(props.settings)
  } catch (cause) { error.value = `常用配置读取失败：${String(cause)}` }
  finally { busy.value = false }
}
onMounted(load)
function apply(item: AutomationPreset) {
  selectedId.value = item.id
  emit('apply', copy(item.settings))
  message.value = `已应用「${item.name}」，可继续调整下方参数。`
}
function choose(value: unknown) {
  if (blocked.value || String(value) === selectedId.value) return
  const item = presets.value.items.find(item => item.id === String(value))
  if (!item) return
  error.value = ''
  if (dirty.value) { targetId.value = item.id; name.value = ''; dialog.value = 'switch' }
  else apply(item)
}
async function persist(next: AutomationPresets): Promise<boolean> {
  if (blocked.value) return false
  busy.value = true; error.value = ''; message.value = ''
  try {
    presets.value = await saveAutomationPresets(next)
    message.value = '常用配置已保存'
    return true
  } catch (cause) { error.value = `保存失败：${String(cause)}`; return false }
  finally { busy.value = false }
}
function openNew() { name.value = ''; error.value = ''; dialog.value = 'new' }
async function saveCurrent(): Promise<boolean> {
  if (!selected.value) return false
  return persist({ ...presets.value, items: presets.value.items.map(item => item.id === selectedId.value ? { ...item, settings: copy(props.settings) } : item) })
}
async function create(): Promise<boolean> {
  const trimmed = name.value.trim()
  if (!trimmed || trimmed.length > 80) { error.value = '请输入1—80个字符的配置名称。'; return false }
  if (presets.value.items.some(item => item.name.toLocaleLowerCase() === trimmed.toLocaleLowerCase())) { error.value = '已有同名配置，请使用其他名称。'; return false }
  const item: AutomationPreset = { id: globalThis.crypto.randomUUID(), name: trimmed, settings: copy(props.settings) }
  if (!await persist({ items: [...presets.value.items, item], defaultId: presets.value.items.length ? presets.value.defaultId : item.id })) return false
  selectedId.value = item.id
  return true
}
function finishSwitch() {
  const item = presets.value.items.find(item => item.id === targetId.value)
  if (item) apply(item)
  dialog.value = null
}
function edit(item: AutomationPreset, action: 'rename' | 'delete') {
  managing.value = false; targetId.value = item.id; name.value = item.name; error.value = ''; dialog.value = action
}
async function confirm() {
  if (blocked.value) return
  if (dialog.value === 'switch') {
    if (await (selected.value ? saveCurrent() : create())) finishSwitch()
    return
  }
  if (dialog.value === 'new') { if (await create()) dialog.value = null; return }
  if (dialog.value === 'rename') {
    const trimmed = name.value.trim()
    if (!trimmed || trimmed.length > 80) { error.value = '请输入1—80个字符的配置名称。'; return }
    if (presets.value.items.some(item => item.id !== targetId.value && item.name.toLocaleLowerCase() === trimmed.toLocaleLowerCase())) { error.value = '已有同名配置，请使用其他名称。'; return }
    if (await persist({ ...presets.value, items: presets.value.items.map(item => item.id === targetId.value ? { ...item, name: trimmed } : item) })) dialog.value = null
    return
  }
  if (dialog.value === 'delete' && await persist({ items: presets.value.items.filter(item => item.id !== targetId.value), defaultId: presets.value.defaultId === targetId.value ? null : presets.value.defaultId })) {
    if (selectedId.value === targetId.value) { selectedId.value = ''; baseline.value = presetSignature(props.settings) }
    dialog.value = null
  }
}
</script>

<template>
  <section
    class="grid gap-3 rounded-lg border border-border bg-background/40 p-4"
    aria-label="常用配置"
  >
    <label
      for="automation-preset"
      class="m-0 text-sm font-medium"
    >常用配置</label>
    <div class="flex flex-wrap items-center gap-2">
      <Select
        :model-value="selectedId"
        :disabled="blocked || !presets.items.length"
        @update:model-value="choose"
      >
        <SelectTrigger
          id="automation-preset"
          class="min-w-48 flex-1"
        >
          <SelectValue :placeholder="presets.items.length ? '选择常用配置' : '还没有配置，调好参数后保存'" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem
            v-for="item in presets.items"
            :key="item.id"
            :value="item.id"
          >
            {{ item.name }}{{ item.id === presets.defaultId ? ' · 默认' : '' }}
          </SelectItem>
        </SelectContent>
      </Select>
      <Button
        type="button"
        variant="outline"
        :disabled="blocked"
        @click="openNew"
      >
        保存为新配置
      </Button>
      <Button
        v-if="selected"
        type="button"
        variant="outline"
        :disabled="blocked || !dirty"
        @click="saveCurrent"
      >
        更新当前配置
      </Button>
      <Button
        type="button"
        variant="ghost"
        :disabled="blocked || !presets.items.length"
        @click="managing = true; query = ''; error = ''"
      >
        管理配置
      </Button>
    </div>
    <p
      v-if="disabled"
      class="text-xs text-muted-foreground"
    >
      当前任务使用启动时的参数，暂不能切换常用配置。
    </p>
    <p
      v-else
      class="text-xs text-muted-foreground"
      role="status"
    >
      {{ dirty ? '已修改，尚未保存到常用配置。' : message || '保存多套制作参数，跨书籍复用；第一套自动设为默认。' }}
    </p>
    <p
      v-if="error"
      class="text-sm text-destructive"
      role="alert"
    >
      {{ error }}
    </p>
    <Button
      v-if="!ready && !busy"
      type="button"
      variant="outline"
      @click="load"
    >
      重新读取配置
    </Button>
  </section>

  <DialogRoot v-model:open="managing">
    <DialogPortal>
      <DialogOverlay class="fixed inset-0 z-50 bg-black/70" />
      <DialogContent
        class="fixed left-1/2 top-1/2 z-50 grid max-h-[85dvh] w-[calc(100%_-_2rem)] max-w-xl -translate-x-1/2 -translate-y-1/2 gap-4 overflow-y-auto rounded-xl border border-input bg-card p-6 shadow-[var(--overlay-shadow)]"
        @escape-key-down="busy && $event.preventDefault()"
        @pointer-down-outside="busy && $event.preventDefault()"
      >
        <DialogTitle class="text-lg font-semibold">
          管理常用配置
        </DialogTitle>
        <DialogDescription class="text-sm text-muted-foreground">
          默认配置在打开新的制作表单时自动带入。删除配置不会改变当前参数或历史任务。
        </DialogDescription>
        <Input
          v-model="query"
          type="search"
          aria-label="搜索配置名称"
          placeholder="搜索配置名称"
        />
        <div
          v-for="item in filtered"
          :key="item.id"
          class="flex flex-wrap items-center gap-2 rounded-lg border border-border p-3"
        >
          <span class="min-w-0 flex-1 break-words">{{ item.name }}{{ item.id === presets.defaultId ? ' · 默认' : '' }}</span>
          <Button
            type="button"
            size="sm"
            variant="outline"
            :disabled="blocked"
            @click="choose(item.id); managing = false"
          >
            使用
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            :disabled="blocked"
            @click="persist({ ...presets, defaultId: item.id === presets.defaultId ? null : item.id })"
          >
            {{ item.id === presets.defaultId ? '取消默认' : '设为默认' }}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            :disabled="blocked"
            @click="edit(item, 'rename')"
          >
            重命名
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            :disabled="blocked"
            @click="edit(item, 'delete')"
          >
            删除
          </Button>
        </div>
        <p
          v-if="!filtered.length"
          class="text-sm text-muted-foreground"
        >
          没有匹配的配置。
        </p>
        <p
          v-if="error"
          class="text-sm text-destructive"
          role="alert"
        >
          {{ error }}
        </p>
        <DialogClose as-child>
          <Button
            type="button"
            variant="outline"
            :disabled="busy"
          >
            关闭
          </Button>
        </DialogClose>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>

  <ConfirmAction
    v-if="dialog"
    :key="dialog"
    :title="dialogTitle"
    :confirm-label="confirmLabel"
    :destructive="dialog === 'delete'"
    :busy="busy"
    :disabled="blocked"
    @confirm="confirm"
    @cancel="dialog = null; error = ''"
  >
    <template v-if="dialog === 'new' || dialog === 'rename' || (dialog === 'switch' && !selected)">
      <label for="automation-preset-name">配置名称</label>
      <Input
        id="automation-preset-name"
        v-model="name"
        :disabled="busy"
        :maxlength="80"
        placeholder="例如：黑金图文 · 日常读书"
      />
    </template>
    <p
      v-if="dialog === 'delete'"
      class="text-sm text-muted-foreground"
    >
      将删除「{{ name }}」。当前表单参数和已启动任务会保留。
    </p>
    <p
      v-if="dialog === 'switch'"
      class="text-sm text-muted-foreground"
    >
      保存当前调整后切换，或放弃本次调整直接使用所选配置。
    </p>
    <p
      v-if="dialog === 'new'"
      class="text-sm text-muted-foreground"
    >
      保存模型选择、视频与封面样式、字幕、配乐音量和合集名称。具体曲目与账号授权按本次任务选择。
    </p>
    <p
      v-if="error"
      class="text-sm text-destructive"
      role="alert"
    >
      {{ error }}
    </p>
    <template #actions>
      <Button
        v-if="dialog === 'switch'"
        type="button"
        variant="outline"
        :disabled="blocked"
        @click="finishSwitch"
      >
        放弃修改并切换
      </Button>
    </template>
  </ConfirmAction>
</template>
