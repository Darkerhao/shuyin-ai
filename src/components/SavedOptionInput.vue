<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover'
import { Input } from '@/components/ui/input'
import { Button } from '@/components/ui/button'
import AppIcon from '@/components/AppIcon.vue'

const props = defineProps<{
  id: string
  label: string
  modelValue: string
  options: string[]
  saveOptions: (values: string[]) => Promise<string[]>
  disabled: boolean
  placeholder: string
  footer: string
  type?: string
  maxlength?: number
  describedBy?: string
}>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const anchor = ref<globalThis.HTMLElement>()
const optionButtons = () => [...(globalThis.document.querySelector(`[data-saved-options="${props.id}"]`)?.querySelectorAll<globalThis.HTMLButtonElement>('[data-option-select]') ?? [])]
const open = ref(false)
const query = ref('')
const editing = ref<string | null>(null)
const editValue = ref('')
const saving = ref(false)
const error = ref('')
const message = ref('')
const blocked = computed(() => props.disabled || saving.value)
const filtered = computed(() => props.options.filter(value => value.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())))
const newValue = computed(() => props.modelValue.trim())
const canAdd = computed(() => !!newValue.value && !props.options.includes(newValue.value))
const focusInput = () => globalThis.document.getElementById(props.id)?.focus({ preventScroll: true })
watch(open, value => { if (!value) { editing.value = null; query.value = '' } })
watch(() => props.modelValue, () => { error.value = ''; message.value = '' })

function showOptions(resetQuery = true) {
  if (blocked.value) return
  if (resetQuery) query.value = ''
  open.value = true
}
function input(value: string | number) {
  emit('update:modelValue', String(value))
  query.value = String(value)
  open.value = true
  editing.value = null
}
function choose(value: string) {
  emit('update:modelValue', value)
  open.value = false
  focusInput()
}
async function persist(values: string[], onSuccess: (saved: string[]) => void) {
  if (blocked.value) return
  saving.value = true
  error.value = ''; message.value = ''
  try {
    const saved = await props.saveOptions(values)
    onSuccess(saved)
    await nextTick()
    message.value = '选项已保存'
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally { saving.value = false; await nextTick() }
}
async function add() {
  if (!newValue.value || blocked.value) return
  if (props.options.includes(newValue.value)) {
    choose(newValue.value)
    return
  }
  await persist([newValue.value, ...props.options], saved => {
    emit('update:modelValue', saved[0]!)
    query.value = ''; open.value = false
  })
  focusInput()
}
async function startEdit(value: string) {
  editing.value = value; editValue.value = value; error.value = ''; message.value = ''
  await nextTick()
  const element = globalThis.document.getElementById(`${props.id}-edit`) as globalThis.HTMLInputElement | null
  element?.focus(); element?.select()
}
async function saveEdit() {
  if (editing.value === null || !editValue.value.trim()) return
  const previous = editing.value
  await persist([editValue.value, ...props.options.filter(value => value !== previous)], saved => {
    if (props.modelValue === previous) emit('update:modelValue', saved[0]!)
    editing.value = null; query.value = ''
  })
  if (!error.value) focusInput()
}
async function remove(value: string) {
  await persist(props.options.filter(option => option !== value), () => {
    editing.value = null
  })
  focusInput()
}
async function onKeydown(event: globalThis.KeyboardEvent) {
  if (event.key === 'Enter') {
    event.preventDefault()
    if (!event.isComposing && event.keyCode !== 229) await add()
  } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    showOptions(false)
    await nextTick()
    const buttons = optionButtons()
    buttons[event.key === 'ArrowDown' ? 0 : buttons.length - 1]?.focus()
  } else if (event.key === 'Escape') { open.value = false }
}
function moveOption(event: globalThis.KeyboardEvent) {
  if (!['ArrowDown', 'ArrowUp'].includes(event.key) || !(event.target instanceof globalThis.HTMLElement) || !event.target.hasAttribute('data-option-select')) return
  event.preventDefault()
  const buttons = optionButtons()
  const index = buttons.indexOf(event.target as globalThis.HTMLButtonElement) + (event.key === 'ArrowDown' ? 1 : -1)
  if (buttons[index]) buttons[index].focus()
  else focusInput()
}
function cancelEdit() {
  editing.value = null; open.value = false; error.value = ''
  focusInput()
}
</script>

<template>
  <div class="min-w-0">
    <Popover v-model:open="open">
      <PopoverAnchor as-child>
        <div
          ref="anchor"
          class="relative"
        >
          <Input
            :id="id"
            :model-value="modelValue"
            :type="type ?? 'text'"
            :maxlength="maxlength"
            :placeholder="placeholder"
            :disabled="blocked"
            :aria-describedby="[describedBy, `${id}-option-help`, `${id}-option-feedback`].filter(Boolean).join(' ')"
            :aria-invalid="!!error"
            :aria-expanded="open"
            :aria-controls="open ? `${id}-options` : undefined"
            role="combobox"
            aria-haspopup="dialog"
            aria-autocomplete="list"
            autocomplete="off"
            spellcheck="false"
            required
            class="pr-10"
            @update:model-value="input"
            @click="showOptions"
            @keydown="onKeydown"
          />
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            class="absolute top-0.5 right-0.5 text-muted-foreground"
            :disabled="blocked"
            :aria-label="`展开${label}选项`"
            :aria-expanded="open"
            @click="open ? open = false : showOptions()"
          >
            <AppIcon
              name="chevron"
              class="rotate-90"
            />
          </Button>
        </div>
      </PopoverAnchor>
      <PopoverContent
        :data-saved-options="id"
        :aria-label="`${label}选项`"
        :aria-busy="saving"
        class="w-[var(--reka-popover-trigger-width)] p-2"
        align="start"
        :side-offset="6"
        :collision-padding="12"
        @open-auto-focus.prevent
        @close-auto-focus.prevent
        @interact-outside="anchor?.contains($event.target as Node) && $event.preventDefault()"
        @escape-key-down="cancelEdit"
        @keydown="moveOption"
      >
        <div :id="`${id}-options`">
          <p class="m-0 flex justify-between px-2 py-1.5 text-xs leading-[18px] text-muted-foreground">
            已保存的{{ label }} <span>{{ options.length }}</span>
          </p>
          <div class="max-h-[240px] overflow-y-auto">
            <div
              v-for="value in filtered"
              :key="value"
              class="flex items-center gap-1 py-0.5"
            >
              <template v-if="editing === value">
                <Input
                  :id="`${id}-edit`"
                  v-model="editValue"
                  :aria-label="`编辑${label}选项`"
                  :disabled="blocked"
                  :maxlength="maxlength"
                  :aria-describedby="`${id}-option-feedback`"
                  class="h-8 px-2"
                  @keydown.enter.prevent="!$event.isComposing && $event.keyCode !== 229 && saveEdit()"
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  :disabled="blocked || !editValue.trim()"
                  aria-label="保存选项修改"
                  title="保存修改"
                  @click="saveEdit"
                >
                  <AppIcon name="check" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  :disabled="blocked"
                  aria-label="取消选项修改"
                  title="取消修改"
                  @click="cancelEdit"
                >
                  <AppIcon name="close" />
                </Button>
              </template>
              <template v-else>
                <Button
                  type="button"
                  variant="ghost"
                  class="h-[34px] min-w-0 flex-1 justify-between px-2 font-sans text-[13px]"
                  data-option-select
                  :disabled="blocked"
                  :title="value"
                  :aria-label="`选择 ${value}`"
                  @click="choose(value)"
                >
                  <span class="truncate">{{ value }}</span><AppIcon
                    v-if="value === modelValue"
                    name="check"
                  />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  :disabled="blocked"
                  :aria-label="`编辑选项 ${value}`"
                  title="编辑选项"
                  @click="startEdit(value)"
                >
                  <AppIcon name="pen" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  :disabled="blocked"
                  :aria-label="`删除选项 ${value}`"
                  title="删除选项"
                  @click="remove(value)"
                >
                  <AppIcon name="trash" />
                </Button>
              </template>
            </div>
            <p
              v-if="!filtered.length"
              class="m-0 px-2 py-1.5 text-xs leading-[18px] text-muted-foreground"
            >
              {{ options.length ? '没有匹配的选项，输入后按回车保存。' : '暂无选项，输入后按回车保存。' }}
            </p>
          </div>
          <Button
            v-if="canAdd"
            type="button"
            variant="ghost"
            class="mt-1 w-full justify-start px-2 py-2.5 text-primary"
            :disabled="blocked"
            @click="add"
          >
            <AppIcon name="plus" /><span class="truncate">保存“{{ newValue }}”</span><kbd class="ml-auto text-[11px] text-muted-foreground">Enter</kbd>
          </Button>
          <p class="m-0 mt-1 border-t border-border px-2 py-1.5 text-xs leading-[18px] text-muted-foreground">
            {{ footer }}
          </p>
          <p
            v-if="error"
            class="m-0 break-words text-xs text-destructive"
          >
            {{ error }}
          </p>
        </div>
      </PopoverContent>
    </Popover>
    <div class="mt-1.5 flex flex-wrap gap-x-2 gap-y-0.5 text-xs leading-[18px] text-muted-foreground">
      <span :id="`${id}-option-help`">输入后回车保存选项，下拉可选择、编辑或删除。</span>
      <span
        :id="`${id}-option-feedback`"
        :role="error ? 'alert' : 'status'"
        :class="error ? 'break-words text-xs text-destructive' : 'text-primary'"
      >{{ error || (saving ? '正在保存…' : message) }}</span>
    </div>
  </div>
</template>
