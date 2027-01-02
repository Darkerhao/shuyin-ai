<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { RouterLink, useRouter } from 'vue-router'
import type { DropdownMenuContentProps } from 'reka-ui'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import AppIcon from './AppIcon.vue'
import OperationFeedback from './OperationFeedback.vue'
import { projectStatuses, type Asset, type Project } from '../types/project'
import { resumeLabel, resumeRoute, type ResumeTask } from '../services/workflow'
import { deleteProject, exportVideoAsset, listAssets, openProjectDirectory } from '../services/projects'
import { confirmBookDeletion } from '../composables/useConfirmation'
import { useOperation } from '../composables/useOperation'
const props = defineProps<{ project: Project; resume?: ResumeTask }>()
const emit = defineEmits<{ deleted: [] }>()
const router = useRouter()
const menuOpen = ref(false)
const menuReference = shallowRef<DropdownMenuContentProps['reference']>()
const card = ref<globalThis.HTMLElement>()
const tilting = ref(false)
const videos = ref<Asset[]>([])
const loaded = ref(false)
let tiltBounds: globalThis.DOMRect | null = null
let tiltFrame = 0
let pendingTilt: { surface: globalThis.HTMLElement; x: number; y: number } | null = null
const canTilt = () => globalThis.matchMedia('(hover: hover) and (prefers-reduced-motion: no-preference)').matches
function enterBook(event: globalThis.PointerEvent) {
  if (event.pointerType !== 'mouse' || !canTilt()) return
  const surface = event.currentTarget as globalThis.HTMLElement
  tiltBounds = surface.getBoundingClientRect()
  tilting.value = true
}
function applyTilt() {
  tiltFrame = 0
  if (!pendingTilt) return
  const { surface, x, y } = pendingTilt
  pendingTilt = null
  const bounds = tiltBounds ?? surface.getBoundingClientRect()
  if (!bounds.width || !bounds.height) return
  const horizontal = Math.max(0, Math.min(1, (x - bounds.left) / bounds.width))
  const vertical = Math.max(0, Math.min(1, (y - bounds.top) / bounds.height))
  surface.style.setProperty('--book-rotate-x', `${(0.5 - vertical) * 6}deg`)
  surface.style.setProperty('--book-rotate-y', `${(horizontal - 0.5) * 10}deg`)
  surface.style.setProperty('--book-light-x', `${horizontal * 100}%`)
  surface.style.setProperty('--book-light-y', `${vertical * 100}%`)
}
function tiltBook(event: globalThis.PointerEvent) {
  if (event.pointerType !== 'mouse' || !canTilt()) return
  const surface = event.currentTarget as globalThis.HTMLElement
  if (!tilting.value) {
    tiltBounds = surface.getBoundingClientRect()
    tilting.value = true
  }
  pendingTilt = { surface, x: event.clientX, y: event.clientY }
  if (!tiltFrame) tiltFrame = globalThis.requestAnimationFrame(applyTilt)
}
function resetBook(event: globalThis.PointerEvent) {
  if (tiltFrame) { globalThis.cancelAnimationFrame(tiltFrame); tiltFrame = 0 }
  pendingTilt = null
  tiltBounds = null
  tilting.value = false
  const surface = event.currentTarget as globalThis.HTMLElement
  for (const property of ['--book-rotate-x', '--book-rotate-y', '--book-light-x', '--book-light-y']) surface.style.removeProperty(property)
}
onBeforeUnmount(() => { if (tiltFrame) globalThis.cancelAnimationFrame(tiltFrame) })
const { busy, error, message, run } = useOperation()
const to = computed(() => props.resume ? resumeRoute(props.resume) : `/projects/${props.project.id}/writing`)
const action = computed(() => props.resume ? resumeLabel(props.resume) : '继续创作')
const tone = computed(() => {
  if (props.project.status !== 'published') return 'neutral'
  const hash = [...props.project.id].reduce((value, char) => Math.imul(value ^ char.charCodeAt(0), 0x01000193) >>> 0, 0x811c9dc5)
  return hash % 3 === 0 ? 'warm' : 'cyan'
})
let returnFocus: globalThis.HTMLElement | null = null
function prepareMore(event: globalThis.Event) {
  returnFocus = event.currentTarget as globalThis.HTMLElement
  menuReference.value = undefined
}
function openContextMenu(event: globalThis.MouseEvent) {
  const { clientX, clientY } = event
  returnFocus = (event.target as globalThis.Element).closest<globalThis.HTMLElement>('a, button') ?? card.value?.querySelector<globalThis.HTMLElement>('a') ?? null
  menuReference.value = { getBoundingClientRect: () => new globalThis.DOMRect(clientX, clientY, 0, 0) }
  menuOpen.value = true
}
function menuShortcut(event: globalThis.KeyboardEvent) {
  if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
    event.preventDefault(); returnFocus = event.target as globalThis.HTMLElement; menuReference.value = undefined; menuOpen.value = true
  }
}
function restoreFocus(event: globalThis.Event) {
  event.preventDefault()
  const active = globalThis.document.activeElement as globalThis.HTMLElement | null
  if (active && active !== globalThis.document.body && !active.closest('[role="menu"]') && active !== returnFocus && !card.value?.contains(active)) { returnFocus = null; return }
  const target = returnFocus?.isConnected ? returnFocus : card.value?.querySelector<globalThis.HTMLElement>('a')
  target?.focus(); returnFocus = null
}
watch(menuOpen, async open => {
  if (!open) return
  error.value = ''
  loaded.value = false
  try {
    videos.value = (await listAssets(props.project.id)).filter(asset => asset.assetType === 'video' && asset.existsStatus === 'available' && /\.(mp4|mov|m4v)$/i.test(asset.filePath))
    loaded.value = true
  } catch { videos.value = []; error.value = '成片列表读取失败，请重新打开菜单重试。' }
})
const exportVideo = (asset: Asset) => run(async () => { if (await exportVideoAsset(asset)) message.value = '成片已另存，原文件保留。' })
const remove = async () => {
  if (!await confirmBookDeletion(props.project.title, `project-more-${props.project.id}`)) return
  await run(async () => { await deleteProject(props.project.id); emit('deleted') })
}
</script>

<template>
  <OperationFeedback
    :error="error"
    :message="message"
  />
  <DropdownMenu
    v-model:open="menuOpen"
    :modal="false"
  >
    <article
      ref="card"
      class="project-card group relative overflow-hidden"
      :class="{ 'is-tilting': tilting }"
      :data-tone="tone"
      @contextmenu.prevent="openContextMenu"
      @keydown="menuShortcut"
      @pointerenter="enterBook"
      @pointermove="tiltBook"
      @pointerleave="resetBook"
      @pointercancel="resetBook"
    >
      <RouterLink
        :to="to"
        class="project-card-link min-w-0 text-card-foreground no-underline"
      >
        <div class="project-card-header">
          <Badge
            :variant="project.status === 'published' ? tone === 'warm' ? 'success' : 'info' : 'warning'"
            class="rounded-full text-[11px]"
          >
            {{ resume?.running ? action : projectStatuses[project.status] }}
          </Badge>
        </div>
        <div
          class="book-jacket"
        >
          <h2
            class="project-card-title"
            :title="project.title"
          >
            {{ project.title }}
          </h2>
          <p class="book-author">
            {{ project.author || '作者待补充' }}
          </p>
        </div>
        <div class="project-card-footer">
          <span>{{ new Date(project.updatedAt).toLocaleDateString('zh-CN', { month: 'long', day: 'numeric' }) }} 更新</span>
          <span class="project-continue">{{ action }}<AppIcon
            name="arrow"
            class="size-3.5"
          /></span>
        </div>
      </RouterLink>
      <DropdownMenuTrigger as-child>
        <Button
          :id="`project-more-${project.id}`"
          variant="ghost"
          size="icon-sm"
          class="book-more"
          :aria-label="`更多操作：${project.title}`"
          @click="prepareMore"
          @keydown="prepareMore"
        >
          <AppIcon name="more" />
        </Button>
      </DropdownMenuTrigger>
    </article>
    <DropdownMenuContent
      class="w-64"
      :aria-labelledby="`project-more-${project.id}`"
      :reference="menuReference"
      :side="menuReference ? 'right' : 'bottom'"
      :align="menuReference ? 'start' : 'end'"
      :side-offset="menuReference ? 2 : 6"
      :collision-padding="12"
      @close-auto-focus="restoreFocus"
    >
      <DropdownMenuLabel>
        {{ project.title }}
      </DropdownMenuLabel>
      <DropdownMenuItem
        :disabled="busy"
        @select="router.push({ path: `/projects/${project.id}`, query: { focus: 'title' } })"
      >
        <AppIcon name="pen" />重命名
      </DropdownMenuItem>
      <DropdownMenuItem
        :disabled="busy"
        @select="run(() => openProjectDirectory(project.id))"
      >
        <AppIcon name="folder" />在文件管理器中显示目录
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <DropdownMenuItem
        v-if="!videos.length"
        disabled
      >
        {{ loaded ? '暂无可导出的成片' : error ? '成片列表读取失败' : '正在读取成片…' }}
      </DropdownMenuItem>
      <DropdownMenuItem
        v-for="asset in videos"
        :key="asset.id"
        :disabled="busy"
        @select="exportVideo(asset)"
      >
        <AppIcon name="download" />{{ videos.length === 1 ? '导出成片' : `导出：${asset.originalName}` }}
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <DropdownMenuItem
        variant="destructive"
        :disabled="busy || resume?.running"
        @select="remove"
      >
        <AppIcon name="trash" />删除书籍{{ resume?.running ? '（请先停止任务）' : '' }}
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>

<style scoped>
.project-card-link { padding: 20px; display: var(--book-link-display, block); }
.project-card-header { display: flex; align-items: center; justify-content: space-between; min-height: 22px; padding-right: 28px; margin-bottom: 16px; }
.book-jacket { position: relative; isolation: isolate; display: flex; flex-direction: column; align-items: center; justify-content: center; height: var(--book-preview-height, 192px); padding: 16px 22px; border: 1px solid #33415599; border-left: 5px solid #334155; border-radius: 5px 12px 12px 5px; background: linear-gradient(to bottom, #1e293b, #020617); box-shadow: 4px 4px 0 -1px #cbd5e133, 8px 8px 0 -3px #64748b33, 0 12px 22px -12px #00000080; text-align: center; transform: perspective(700px) rotateY(-6deg) rotateX(2deg); transition: transform 280ms cubic-bezier(.22, 1, .36, 1), box-shadow 240ms; }
.project-card.is-tilting .book-jacket { will-change: transform; transition: transform 55ms linear, box-shadow 240ms; }
.book-jacket::after { content: ''; position: absolute; inset: 0; z-index: -1; border-radius: inherit; pointer-events: none; background: radial-gradient(ellipse at var(--book-light-x, 20%) var(--book-light-y, 0%), #ffffff1f, transparent 65%); opacity: .35; transition: opacity 240ms; }
.book-jacket::before { content: ''; position: absolute; inset: 0 0 auto; height: 4px; background: linear-gradient(to right, transparent, var(--info), transparent); }
.project-card[data-tone='neutral'] .book-jacket { background: linear-gradient(to bottom, #0f172a, #020617); }
.project-card[data-tone='warm'] .book-jacket { background: linear-gradient(to bottom, #451a0366, #0f172a, #020617); border-color: #78350f66; }
.project-card[data-tone='neutral'] .book-jacket::before, .project-card[data-tone='warm'] .book-jacket::before { display: none; }
.project-card[data-tone='neutral'] .book-author { color: #fcd34d; }
.project-card[data-tone='warm'] .project-card-title { color: #fde68a; }
.project-card[data-tone='warm'] .book-author { color: #fbbf24cc; }
.project-card-title { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; margin: 0; color: #fff; font-size: 20px; font-weight: 900; line-height: 28px; letter-spacing: .5px; }
.book-author { margin: 8px 0 0; font: 400 12px/16px var(--font-mono); color: #00e5ff; }
.project-card-footer { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 20px; padding-top: 12px; border-top: 1px solid var(--border); color: var(--muted-foreground); font: 400 12px/16px var(--font-sans); font-variant-numeric: tabular-nums; }
.book-more { position: absolute; top: 18px; right: 14px; width: 28px; height: 28px; padding: 4px; border-radius: 6px; color: var(--muted-foreground); background: transparent; }
.book-more[data-state="open"] { background: var(--accent); color: var(--primary); }
.project-card:focus-within .book-jacket { box-shadow: 4px 4px 0 -1px #cbd5e14d, 0 16px 28px -12px color-mix(in srgb, var(--info) 35%, transparent); }
@media (hover: hover) and (pointer: fine) { .project-card:hover .book-jacket { transform: perspective(700px) rotateY(var(--book-rotate-y, -2deg)) rotateX(var(--book-rotate-x, 0deg)) translateY(-4px); box-shadow: 4px 4px 0 -1px #cbd5e14d, 0 18px 28px -12px color-mix(in srgb, var(--info) 35%, transparent); } .project-card:hover .book-jacket::after { opacity: 1; } }
@media (prefers-reduced-motion: reduce) { .book-jacket, .project-card:hover .book-jacket { transform: none; } .book-jacket::after { background: linear-gradient(135deg, #ffffff12, transparent); } }
</style>
