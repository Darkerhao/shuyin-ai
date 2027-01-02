<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import type { VideoCue } from '../../types/video'
import { cueKey, replaceAllSubtitleMatches, replaceSubtitleText, SUBTITLE_MAX_CHARS, subtitleCharCount, subtitleClock, subtitleOriginalDiff, subtitleRows, type VideoEditorPosition } from './subtitles'
import { revealInScroller } from '../../lib/scroll'
import AudioPlayer from '../../components/AudioPlayer.vue'
import AppIcon from '../../components/AppIcon.vue'

const props = defineProps<{ originals: VideoCue[]; originalError: string; projectId: string; audioAssetId: string | null; disabled: boolean }>()
const emit = defineEmits<{ playback: [index: number, follow: boolean] }>()
const text = defineModel<string>({ required: true })
const position = defineModel<VideoEditorPosition>('position', { required: true })
const editorRoot = ref<globalThis.HTMLElement>()
const player = ref<InstanceType<typeof AudioPlayer>>()
const audio = computed(() => player.value?.media)
const playing = ref<number | null>(null)
const isPlaying = ref(false)
const playbackCue = ref(-1)
const playbackTime = ref(0)
const followPlayback = ref(false)
let stopTimer: ReturnType<typeof globalThis.setTimeout> | undefined
let playRevision = 0
const rows = computed(() => subtitleRows(text.value))
const originalsByTime = computed(() => new Map(props.originals.map(cue => [cueKey(cue), cue])))
const compared = computed(() => rows.value.map(row => {
  const original = originalsByTime.value.get(cueKey(row))
  return {
    ...row,
    original,
    charCount: subtitleCharCount(row.text),
    diff: original && original.text !== row.text ? subtitleOriginalDiff(original.text, row.text) : null,
  }
}))
const changed = computed(() => compared.value.filter(row => row.original && row.original.text !== row.text))
const overLimit = computed(() => compared.value.filter(row => row.charCount > SUBTITLE_MAX_CHARS))
const searchQuery = ref('')
const onlyOverLimit = ref(false)
const replaceOpen = ref(false)
const findText = ref('')
const replaceText = ref('')
const replaceNotice = ref('')
const replaceMatches = computed(() => {
  const needle = findText.value
  if (!needle) return { cues: 0, count: 0 }
  let cues = 0
  let count = 0
  for (const row of rows.value) {
    if (!row.text.includes(needle)) continue
    cues++
    count += row.text.split(needle).length - 1
  }
  return { cues, count }
})
function toggleReplace() {
  replaceOpen.value = !replaceOpen.value
  replaceNotice.value = ''
  if (replaceOpen.value && !findText.value && searchQuery.value.trim()) findText.value = searchQuery.value.trim()
}
function applyReplaceAll() {
  if (props.disabled || !findText.value || !replaceMatches.value.count) return
  const result = replaceAllSubtitleMatches(text.value, rows.value, findText.value, replaceText.value)
  if (!result.replacedCount) return
  text.value = result.srt
  replaceNotice.value = `已替换 ${result.replacedCues} 句共 ${result.replacedCount} 处，保存校对后生效。`
}
async function handleRowKeydown(row: (typeof compared.value)[number], event: globalThis.KeyboardEvent) {
  if (props.disabled || !event.altKey || event.ctrlKey || event.metaKey || event.isComposing || event.keyCode === 229) return
  if (event.code === 'Space' || event.key === ' ') {
    if (!audio.value) return
    event.preventDefault()
    if (playing.value === row.index) stop()
    else void play(row.index)
    return
  }
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    const pos = filtered.value.findIndex(item => item.index === row.index)
    const next = filtered.value[pos + (event.key === 'ArrowDown' ? 1 : -1)]
    if (!next) return
    event.preventDefault()
    select(next.index)
    await nextTick()
    const target = editorRoot.value?.querySelector<globalThis.HTMLTextAreaElement>(`#subtitle-text-${next.index}`)
    target?.focus()
    revealInScroller(editorRoot.value?.querySelector<globalThis.HTMLElement>(`#subtitle-row-${next.index}`))
    return
  }
  if (event.key.toLowerCase() === 'r' && row.original && row.text !== row.original.text) {
    event.preventDefault()
    edit(row.index, row.original.text)
  }
}
const filtered = computed(() => {
  let list = position.value.onlyChanges ? changed.value : compared.value
  if (onlyOverLimit.value) list = list.filter(row => row.charCount > SUBTITLE_MAX_CHARS)
  const query = searchQuery.value.trim().toLowerCase()
  if (query) list = list.filter(row => row.text.toLowerCase().includes(query) || (row.original?.text.toLowerCase().includes(query) ?? false))
  return list
})
function isEditingText() {
  const active = globalThis.document.activeElement as globalThis.HTMLElement | null
  return active?.tagName === 'INPUT' || active?.tagName === 'TEXTAREA' || active?.isContentEditable
}
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / 20)))
const page = computed(() => Math.max(0, Math.floor(filtered.value.findIndex(row => row.index === (followPlayback.value && isPlaying.value && playbackCue.value >= 0 && !isEditingText() ? playbackCue.value : position.value.index)) / 20)))
const visible = computed(() => filtered.value.slice(page.value * 20, (page.value + 1) * 20))
const rawOpen = ref(false)
watch(() => position.value.section, section => { if (section === 'srt') rawOpen.value = true }, { immediate: true })
watch(overLimit, list => { if (!list.length && onlyOverLimit.value) onlyOverLimit.value = false })

function select(index: number) { position.value = { ...position.value, section: 'subtitles', index } }
function stop() {
  playRevision++
  globalThis.clearTimeout(stopTimer)
  if (playing.value !== null || isPlaying.value) player.value?.pause()
  isPlaying.value = false
  playbackCue.value = -1
  emit('playback', -1, false)
  playing.value = null
}
function stopAtEnd() {
  const row = rows.value.find(row => row.index === playing.value)
  if (row && audio.value && audio.value.currentTime >= row.end) stop()
}
function updatePlayback() {
  playbackTime.value = audio.value?.currentTime ?? 0
  const index = rows.value.find(row => playbackTime.value >= row.start && playbackTime.value < row.end)?.index ?? -1
  const following = followPlayback.value && !isEditingText()
  if (index !== playbackCue.value) { playbackCue.value = index; emit('playback', index, !!following) }
  if (following && index >= 0) {
    const row = editorRoot.value?.querySelector<globalThis.HTMLElement>(`#subtitle-row-${index}`)
    revealInScroller(row)
  }
  stopAtEnd()
}
function pausePlayback() {
  // A queued pause event can arrive after the next play() has resumed this element.
  if (!audio.value?.paused) return
  isPlaying.value = false; playing.value = null; globalThis.clearTimeout(stopTimer)
  playbackCue.value = -1
  emit('playback', -1, false)
}
function toggleFollow() {
  followPlayback.value = !followPlayback.value
  emit('playback', playbackCue.value, followPlayback.value)
}
function checkPlayback() {
  stopAtEnd()
  if (playing.value !== null) stopTimer = globalThis.setTimeout(checkPlayback, 50)
}
async function play(index: number) {
  const row = rows.value[index]
  stop(); select(index)
  if (!audio.value || !row) return
  const revision = playRevision
  playing.value = index
  isPlaying.value = true
  const started = await player.value!.play(row.start)
  if (revision !== playRevision) return
  if (started) checkPlayback()
  else stop()
}
async function togglePlay() {
  if (playing.value !== null || isPlaying.value) { stop(); return }
  if (!audio.value) return
  await player.value?.play()
}
function filterOverLimit() {
  onlyOverLimit.value = !onlyOverLimit.value
  if (onlyOverLimit.value && overLimit.value[0]) select(overLimit.value[0].index)
}
function jumpToPage(nextPage: unknown) {
  const index = Number(nextPage)
  const target = filtered.value[index * 20]
  if (target) select(target.index)
}
function clearBoundary() { playing.value = null; globalThis.clearTimeout(stopTimer) }
function edit(index: number, value: string) {
  const row = rows.value[index]
  if (row) { select(index); text.value = replaceSubtitleText(text.value, row, value) }
}
function filterChanges() {
  const onlyChanges = !position.value.onlyChanges
  position.value = { ...position.value, onlyChanges, section: 'subtitles', index: (onlyChanges ? changed.value[0]?.index : position.value.index) ?? 0 }
}
function rawPosition(event: globalThis.Event) {
  const target = event.target as globalThis.HTMLTextAreaElement
  position.value = { ...position.value, section: 'srt', cursor: target.selectionStart }
}
function restorePosition() {
  if (position.value.section === 'srt') {
    const target = editorRoot.value?.querySelector<globalThis.HTMLTextAreaElement>('#video-subtitles')
    target?.focus({ preventScroll: true }); target?.setSelectionRange(position.value.cursor, position.value.cursor)
    target?.scrollIntoView?.({ block: 'center' })
  } else {
    editorRoot.value?.querySelector(`#subtitle-row-${position.value.index}`)?.scrollIntoView?.({ block: 'center' })
  }
}
defineExpose({ restorePosition, play, stop, togglePlay, toggleFollow, audio, isPlaying, playbackCue, playbackTime, followPlayback })
watch(() => props.audioAssetId, stop)
watch(() => props.disabled, disabled => { if (disabled) stop() })
onBeforeUnmount(stop)
</script>

<template>
  <section
    ref="editorRoot"
    class="subtitle-review grid min-w-0 gap-5 font-sans text-sm leading-[1.75]"
    aria-label="字幕逐句对照"
  >
    <div class="actions m-0 gap-3">
      <Button
        variant="ghost"
        class="py-1.5"
        :aria-pressed="followPlayback"
        :disabled="disabled || !audio"
        @click="toggleFollow"
      >
        <span
          class="grid size-3.5 place-items-center rounded-[3px] border"
          :class="followPlayback ? 'border-primary bg-primary text-primary-foreground' : 'border-input'"
          aria-hidden="true"
        ><AppIcon
          v-if="followPlayback"
          name="check"
          class="size-3"
        /></span>跟随播放
      </Button>
      <Button
        variant="outline"
        class="border-info/40 px-3 py-1.5 text-info aria-pressed:bg-info/15"
        :aria-pressed="position.onlyChanges"
        :disabled="disabled || !originals.length"
        @click="filterChanges"
      >
        只看修改项（{{ changed.length }}）
      </Button>
      <Button
        v-if="overLimit.length"
        variant="outline"
        class="border-destructive/40 px-3 py-1.5 text-destructive aria-pressed:bg-destructive/15"
        :aria-pressed="onlyOverLimit"
        :disabled="disabled"
        @click="filterOverLimit"
      >
        超 {{ SUBTITLE_MAX_CHARS }} 字（{{ overLimit.length }}）
      </Button>
      <div class="relative flex min-w-[180px] max-w-[280px] flex-[1_1_200px] items-center">
        <AppIcon
          name="search"
          class="pointer-events-none absolute left-2.5 size-3.5 text-muted-foreground"
        />
        <Input
          v-model="searchQuery"
          type="search"
          class="h-8 pl-[30px] text-xs"
          :disabled="disabled || !rows.length"
          placeholder="搜索字幕原文或校对文"
          aria-label="搜索字幕"
          @keydown.esc="searchQuery = ''"
        />
      </div>
      <Button
        type="button"
        variant="outline"
        size="sm"
        class="px-3 py-1.5"
        :aria-expanded="replaceOpen"
        :disabled="disabled || !rows.length"
        @click="toggleReplace"
      >
        批量替换
      </Button>
      <span class="muted ml-auto max-[980px]:ml-0 max-[980px]:basis-full">共 {{ rows.length }} 句 · <strong class="font-bold text-info">{{ changed.length }} 句与原文不同</strong><template v-if="overLimit.length"> · <b class="font-bold text-destructive">{{ overLimit.length }} 句超 {{ SUBTITLE_MAX_CHARS }} 字</b></template></span>
      <Button
        v-if="playing !== null || isPlaying"
        variant="outline"
        @click="stop"
      >
        停止试听
      </Button>
    </div>
    <div
      v-if="replaceOpen"
      class="grid gap-3 rounded-lg border border-border bg-input-surface/60 p-3.5"
      role="region"
      aria-label="字幕批量查找替换"
    >
      <div class="flex flex-wrap items-center gap-2.5">
        <Input
          v-model="findText"
          class="h-8 min-w-[160px] flex-1 text-xs"
          :disabled="disabled"
          placeholder="查找字幕中的错字或人名"
          aria-label="查找字幕文本"
          @input="replaceNotice = ''"
        />
        <Input
          v-model="replaceText"
          class="h-8 min-w-[160px] flex-1 text-xs"
          :disabled="disabled"
          placeholder="替换为（留空表示删除）"
          aria-label="替换为文本"
          @input="replaceNotice = ''"
        />
        <Button
          type="button"
          size="sm"
          :disabled="disabled || !findText || !replaceMatches.count"
          @click="applyReplaceAll"
        >
          全部替换{{ replaceMatches.count ? `（${replaceMatches.count} 处）` : '' }}
        </Button>
      </div>
      <p
        class="muted m-0 text-xs"
        role="status"
      >
        {{ replaceNotice || (findText ? (replaceMatches.count ? `匹配 ${replaceMatches.cues} 句共 ${replaceMatches.count} 处，仅替换字幕正文并保留全部时间码。` : '当前字幕中没有匹配文本。') : '输入要统一修正的书名、人名或术语，一键替换全部匹配字幕。') }}
      </p>
    </div>
    <p
      v-if="originalError"
      class="notice"
      role="status"
    >
      {{ originalError }}
    </p>
    <AudioPlayer
      v-if="audioAssetId"
      ref="player"
      :project-id="projectId"
      :asset-id="audioAssetId"
      title="字幕与分镜试听"
      subtitle="当前任务原声 · 按原时间码核对"
      :disabled="disabled"
      aria-label="当前视频任务原声"
      @timeupdate="updatePlayback"
      @play="isPlaying = true"
      @pause="pausePlayback"
      @ended="stop"
      @seek="clearBoundary"
      @error="stop"
    />
    <p
      v-if="audioAssetId"
      class="muted m-0 flex flex-wrap items-center justify-between gap-2 text-xs tabular-nums"
      role="status"
    >
      <span>原声 {{ subtitleClock(playbackTime) }}{{ isPlaying && playbackCue >= 0 ? ` · 第 ${playbackCue + 1} 句` : '' }}</span>
      <span class="shortcut-hint text-muted-foreground/85">校对快捷键：Alt+空格 试听当前句 · Alt+↑/↓ 切换上下句 · Alt+R 恢复原文</span>
    </p>
    <p
      v-if="!audioAssetId"
      class="muted"
    >
      此任务的原声暂不可试听，请核对音频素材。
    </p>
    <p
      v-if="!rows.length"
      class="notice"
    >
      SRT 格式尚未完整，请在下方完整文本中继续编辑；未完成内容也会暂存。
    </p>
    <p
      v-else-if="!filtered.length"
      class="muted"
    >
      {{ searchQuery.trim() ? '没有匹配该关键词的字幕。' : onlyOverLimit ? `没有超过 ${SUBTITLE_MAX_CHARS} 字的字幕。` : '没有与原文不同的字幕。' }}
    </p>
    <div class="grid max-h-[680px] gap-4 overflow-auto p-[3px]">
      <article
        v-for="row in visible"
        :id="`subtitle-row-${row.index}`"
        :key="row.index"
        class="subtitle-row grid min-w-0 gap-3 rounded-lg border p-4 max-[520px]:p-3"
        :class="[
          position.section === 'subtitles' && position.index === row.index ? 'border-info/50' : 'border-border',
          isPlaying && playbackCue === row.index ? 'subtitle-row-playing bg-info/5 shadow-[inset_3px_0_var(--info)]' : 'bg-card',
        ]"
      >
        <div class="actions m-0 gap-3 max-[520px]:gap-2">
          <Button
            variant="ghost"
            class="h-auto min-h-7 px-0 py-0.5 text-xs font-bold text-info"
            :disabled="disabled || !audio"
            :aria-label="playing === row.index ? `停止试听第${row.index + 1}句` : `试听第${row.index + 1}句`"
            @click="playing === row.index ? stop() : play(row.index)"
          >
            <AppIcon :name="playing === row.index ? 'stop' : 'play'" />{{ playing === row.index ? '停止试听' : '试听' }} · 第 {{ row.index + 1 }} 句
          </Button>
          <span class="muted max-w-full rounded-md bg-input-surface px-2 py-0.5 font-mono text-xs leading-[1.65] tabular-nums break-words">{{ subtitleClock(row.start) }}—<wbr>{{ subtitleClock(row.end) }}</span>
          <span
            v-if="row.original && row.text !== row.original.text"
            class="rounded-md border border-info/30 bg-info/10 px-2 py-0.5 text-xs text-info"
          >已修改</span>
          <Button
            variant="ghost"
            class="ml-auto h-auto min-h-7 px-0 py-0.5 text-xs text-muted-foreground"
            :disabled="disabled || !row.original || row.text === row.original.text"
            :aria-label="`恢复第${row.index + 1}句原文`"
            @click="edit(row.index, row.original!.text)"
          >
            恢复原文
          </Button>
        </div>
        <div class="grid grid-cols-1 gap-4 min-[981px]:grid-cols-2">
          <div class="flex min-w-0 flex-col gap-1.5">
            <span class="muted text-xs">原文</span><p class="m-0 min-h-[68px] flex-1 whitespace-pre-wrap break-words rounded-md border border-border bg-input-surface/50 p-2.5 text-muted-foreground">
              <template v-if="row.diff">
                <template
                  v-for="(seg, segIndex) in row.diff"
                  :key="segIndex"
                >
                  <mark
                    v-if="seg.changed"
                    class="subtitle-diff-mark rounded-[3px] bg-warning/25 px-0.5 text-foreground line-through decoration-warning/75"
                  >{{ seg.text }}</mark><span v-else>{{ seg.text }}</span>
                </template>
              </template>
              <template v-else>
                {{ row.original?.text ?? '时间码已变化，无法对应原文' }}
              </template>
            </p>
          </div>
          <div class="flex min-w-0 flex-col gap-1.5">
            <div class="flex items-baseline justify-between gap-2">
              <label
                :for="`subtitle-text-${row.index}`"
                class="m-0 text-xs font-semibold text-info"
              >校对文</label>
              <span
                class="subtitle-char-count font-mono text-[11px] leading-4 tabular-nums"
                :class="row.charCount > SUBTITLE_MAX_CHARS || row.charCount === 0 ? 'font-bold text-destructive' : 'text-muted-foreground'"
                :data-over-limit="row.charCount > SUBTITLE_MAX_CHARS || row.charCount === 0"
              >{{ row.charCount }} / {{ SUBTITLE_MAX_CHARS }} 字</span>
            </div>
            <Textarea
              :id="`subtitle-text-${row.index}`"
              :model-value="row.text"
              :disabled="disabled"
              class="min-h-[68px] flex-1 rounded-md p-2.5 text-sm leading-[1.75]"
              :class="{ 'border-destructive': row.charCount > SUBTITLE_MAX_CHARS }"
              :aria-invalid="row.charCount > SUBTITLE_MAX_CHARS || row.charCount === 0"
              rows="2"
              spellcheck="false"
              @focus="select(row.index)"
              @keydown="handleRowKeydown(row, $event)"
              @update:model-value="edit(row.index, String($event))"
            />
            <p
              v-if="row.charCount > SUBTITLE_MAX_CHARS"
              class="subtitle-limit-warning m-0 text-xs text-destructive"
              role="status"
            >
              超出 {{ row.charCount - SUBTITLE_MAX_CHARS }} 字，保存前请精简至 {{ SUBTITLE_MAX_CHARS }} 字以内。
            </p>
          </div>
        </div>
      </article>
    </div>
    <div
      v-if="filtered.length > 20"
      class="actions m-0 gap-3"
      aria-label="字幕分页"
    >
      <Button
        variant="outline"
        class="px-3 py-1.5"
        :disabled="disabled || page === 0"
        @click="select(filtered[(page - 1) * 20]!.index)"
      >
        上一页
      </Button>
      <span>{{ page + 1 }} / {{ pageCount }}</span>
      <Select
        :model-value="String(page)"
        :disabled="disabled"
        @update:model-value="jumpToPage"
      >
        <SelectTrigger
          class="h-8 min-h-8 w-[104px]"
          aria-label="跳转到字幕页码"
        >
          <SelectValue>第 {{ page + 1 }} 页</SelectValue>
        </SelectTrigger>
        <SelectContent>
          <SelectItem
            v-for="index in pageCount"
            :key="index"
            :value="String(index - 1)"
          >
            第 {{ index }} 页
          </SelectItem>
        </SelectContent>
      </Select>
      <Button
        variant="outline"
        class="px-3 py-1.5"
        :disabled="disabled || (page + 1) * 20 >= filtered.length"
        @click="select(filtered[(page + 1) * 20]!.index)"
      >
        下一页
      </Button>
    </div>
    <Collapsible
      v-model:open="rawOpen"
      class="border-t border-border pt-3"
      :unmount-on-hide="false"
    >
      <CollapsibleTrigger class="disclosure-trigger py-1 text-xs text-muted-foreground">
        编辑完整 SRT 文本
      </CollapsibleTrigger>
      <CollapsibleContent>
        <label for="video-subtitles">SRT 字幕</label><Textarea
          id="video-subtitles"
          v-model="text"
          class="min-h-72"
          :disabled="disabled"
          rows="14"
          spellcheck="false"
          @click="rawPosition"
          @keyup="rawPosition"
          @input="rawPosition"
        />
      </CollapsibleContent>
    </Collapsible>
  </section>
</template>

<style scoped>
.subtitle-review :deep(.audio-player:not([data-theme='oled'])) { --player-accent: var(--info); --player-accent-light: var(--info); --player-glow: color-mix(in srgb, var(--info) 35%, transparent); background: var(--player-surface); border-color: var(--border); }
</style>
