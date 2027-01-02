<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { RouterLink, RouterView, START_LOCATION, useRoute, useRouter } from 'vue-router'
import appLogo from '../assets/app-icon.svg'
import AppIcon from './components/AppIcon.vue'
import AppNotifications from './components/AppNotifications.vue'
import AppConfirmation from './components/AppConfirmation.vue'
import VoiceReminderToggle from './components/VoiceReminderToggle.vue'
import OperationFeedback from './components/OperationFeedback.vue'
import { useAppUpdates } from './composables/useAppUpdates'
import RunningTasks from './components/RunningTasks.vue'
import AutomationTasks from './components/AutomationTasks.vue'
import { useInterfacePreferences } from './composables/useInterfacePreferences'
import { useTheme } from './composables/useTheme'
import { workspaceSettings, openProjectDirectory } from './services/projects'
import { displayPath } from './lib/displayPath'
import { chapterQuery } from './types/chapter'
import { Button } from '@/components/ui/button'

const { initialize, version: appVersion, status: updateStatus, update, toastError: updateToastError, settingsError } = useAppUpdates()
const updateMessage = computed(() => updateStatus.value === 'current' ? '当前已是最新版本。' : update.value
  ? `书引 AI v${update.value.version} ${updateStatus.value === 'ready' ? '已下载，请在关于与更新中确认安装。' : updateStatus.value === 'restart' ? '已安装，请重启应用。' : updateStatus.value === 'available' ? '可用，可在关于与更新中查看。' : ''}` : '')
onMounted(() => { void initialize() })

const route = useRoute()
const router = useRouter()
const chapterParams = computed(() => chapterQuery(typeof route.query.chapter === 'string' ? route.query.chapter : null))
const preferences = useInterfacePreferences()
const { theme, toggleTheme, error: themeError } = useTheme()
const workspaceRoot = ref('')
const directoryError = ref('')
const dropHover = ref(false)
let unlistenDrop: (() => void) | undefined
let disposed = false
onMounted(async () => {
  if (!isTauri()) return
  try {
    const unlisten = await getCurrentWindow().onDragDropEvent(event => {
      if (route.path !== '/projects') { dropHover.value = false; return }
      const data = event.payload
      dropHover.value = data.type === 'enter' || data.type === 'over'
      if (data.type !== 'drop') return
      if (data.paths.length !== 1) { directoryError.value = '请每次拖入一个文件，逐本添加书籍。'; return }
      const path = data.paths[0]!
      if (!/\.(txt|md|epub|pdf|docx)$/i.test(path)) { directoryError.value = '支持 TXT、Markdown、EPUB、PDF 或 DOCX 书籍文件。'; return }
      directoryError.value = ''
      void router.push({ path: '/projects/new', query: { source: path } })
    })
    if (disposed) unlisten()
    else unlistenDrop = unlisten
  } catch { directoryError.value = '文件拖入暂不可用，仍可通过添加书籍选择本地文件。' }
})
onBeforeUnmount(() => { disposed = true; unlistenDrop?.() })
watch(() => route.path, () => { dropHover.value = false })
onMounted(async () => {
  await preferences.initialize()
  if (isTauri()) {
    try { workspaceRoot.value = (await workspaceSettings()).root } catch { workspaceRoot.value = '' }
  }
})
async function openDirectory() {
  if (typeof route.params.id !== 'string') return
  try { await openProjectDirectory(route.params.id); directoryError.value = '' }
  catch { directoryError.value = '工作目录暂不可用，请在书籍资料中检查路径。' }
}
function switchStep(event: globalThis.KeyboardEvent) {
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.repeat || event.isComposing || event.keyCode === 229 || !/^[1-5]$/.test(event.key) || typeof route.params.id !== 'string') return
  if (globalThis.document.querySelector('[role="alertdialog"], [role="dialog"], [role="menu"]')) return
  if (route.query.chapter === 'new') return
  event.preventDefault()
  const suffix = ['', '/writing', '/covers', '/video', '/publishing'][Number(event.key) - 1]
  void router.push({ path: `/projects/${route.params.id}${suffix}`, query: chapterParams.value })
}
function closeMobileTools(event: globalThis.MouseEvent) {
  (event.currentTarget as globalThis.HTMLAnchorElement).closest('details')?.removeAttribute('open')
}
onMounted(() => globalThis.addEventListener('keydown', switchStep))
onBeforeUnmount(() => globalThis.removeEventListener('keydown', switchStep))
const mainContent = ref<globalThis.HTMLElement | null>(null)
const inProjects = computed(() => route.path.startsWith('/projects'))
const primaryNavigation = computed(() => [
  { to: '/projects', label: '我的书籍', icon: 'shelf', active: inProjects.value },
  { to: '/publishing', label: '发布任务', icon: 'upload', active: route.path === '/publishing' },
] as const)
const toolNavigation = computed(() => [
  { to: '/settings/models', label: '模型设置', icon: 'settings', active: route.path === '/settings/models' },
  { to: '/settings', label: '数据与备份', icon: 'folder', active: route.path === '/settings' },
  { to: '/verification', label: '技术验证', icon: 'shield', active: route.path === '/verification' },
  { to: '/about', label: '关于与更新', icon: 'info', active: route.path === '/about' },
] as const)
const workspaceTitle = computed(() => {
  if (route.path === '/projects/new') return '添加一本书'
  if (route.params.id) return route.path.endsWith('/writing') ? '内容创作' : route.path.endsWith('/covers') ? '封面工坊' : route.path.endsWith('/video') ? '视频制作' : route.path.endsWith('/publishing') ? '发布准备' : '书籍资料'
  return route.path === '/publishing' ? '发布任务' : inProjects.value ? '我的书籍' : route.path === '/settings/models' ? '模型设置' : route.path === '/about' ? '关于书引 AI' : route.path === '/verification' ? '技术验证' : '数据与备份'
})
watch(router.currentRoute, async (to, from) => {
  await nextTick()
  globalThis.document.title = `${workspaceTitle.value} · 书引 AI`
  if (from && from !== START_LOCATION && to.path !== from.path) {
    mainContent.value?.focus({ preventScroll: true })
  }
}, { immediate: true })
</script>

<template>
  <AppNotifications />
  <AppConfirmation />
  <div
    v-if="dropHover"
    class="book-drop-overlay"
    role="status"
  >
    <div><AppIcon name="book" /><strong>释放文件，快速添加书籍</strong><p>TXT · Markdown · EPUB · PDF · DOCX</p><span>保存前可以核对书名与来源文件。</span></div>
  </div>
  <OperationFeedback :error="preferences.error.value || directoryError" />
  <OperationFeedback :error="themeError" />
  <OperationFeedback
    :error="(updateToastError ?? '') || settingsError"
    :message="['current', 'available', 'ready', 'restart'].includes(updateStatus) ? updateMessage : ''"
    variant="info"
    :announce="false"
  />
  <div class="app-shell">
    <a
      class="skip-link"
      href="#main-content"
      @click.prevent="mainContent?.focus()"
    >跳到主要内容</a>
    <aside class="app-sidebar">
      <div class="sidebar-main">
        <RouterLink
          to="/projects"
          aria-label="书引 AI 首页"
          class="brand-link"
        >
          <img
            :src="appLogo"
            class="brand-symbol"
            width="40"
            height="40"
            alt=""
          >
          <span class="brand-copy hidden min-w-0 md:block">
            <span class="brand-name">书引 <span>AI</span></span>
            <span class="block whitespace-nowrap text-[11px]">让阅读，成为创作。</span>
          </span>
        </RouterLink>
        <nav
          class="sidebar-navigation"
          aria-label="主导航"
        >
          <div class="sidebar-nav-group">
            <p class="sidebar-group-label">
              创作空间
            </p>
            <RouterLink
              v-for="item in primaryNavigation"
              :key="item.label"
              :to="item.to"
              :title="item.label"
              :aria-label="item.label"
              :aria-current="item.active ? 'page' : undefined"
              class="sidebar-nav-row"
            >
              <AppIcon :name="item.icon" />
              <span>{{ item.label }}</span>
              <span
                v-if="item.active"
                class="sidebar-current-dot"
                aria-hidden="true"
              />
            </RouterLink>
          </div>
          <div class="sidebar-nav-group sidebar-tools-group">
            <p class="sidebar-group-label">
              工具
            </p>
            <RouterLink
              v-for="item in toolNavigation"
              :key="item.label"
              :to="item.to"
              :title="item.label"
              :aria-label="item.label"
              :aria-current="item.active ? 'page' : undefined"
              class="sidebar-nav-row"
            >
              <AppIcon :name="item.icon" />
              <span>{{ item.label }}</span>
              <span
                v-if="item.active"
                class="sidebar-current-dot"
                aria-hidden="true"
              />
            </RouterLink>
          </div>
          <details class="mobile-tools-menu">
            <summary class="mobile-tools-trigger">
              <AppIcon name="more" />
              <span>工具</span>
              <AppIcon name="chevron" />
            </summary>
            <div class="mobile-tools-panel">
              <RouterLink
                v-for="item in toolNavigation"
                :key="item.label"
                :to="item.to"
                :aria-label="item.label"
                :aria-current="item.active ? 'page' : undefined"
                class="sidebar-nav-row"
                @click="closeMobileTools"
              >
                <AppIcon :name="item.icon" />
                <span>{{ item.label }}</span>
                <span
                  v-if="item.active"
                  class="sidebar-current-dot"
                  aria-hidden="true"
                />
              </RouterLink>
            </div>
          </details>
        </nav>
      </div>
      <div class="sidebar-footer">
        <details
          v-if="preferences.sidebarPrompt.value"
          class="sidebar-guidance hidden md:block"
        >
          <summary>创作提示</summary>
          <div class="sidebar-prompt relative">
            <Button
              variant="ghost"
              size="icon-sm"
              class="absolute right-1 top-1"
              aria-label="收起创作提示"
              :disabled="!isTauri() || preferences.busy.value"
              @click="preferences.setPrompt(false)"
            >
              <AppIcon name="close" />
            </Button>
            <p class="m-0 text-sm font-medium leading-6">
              让阅读，成为创作。
            </p>
            <p class="mb-0 mt-1 text-xs leading-5 sidebar-caption">
              从一个好故事开始，分享你的独特视角。
            </p>
          </div>
        </details>
        <div
          v-if="workspaceRoot"
          class="sidebar-location hidden min-w-0 md:block"
        >
          <p class="m-0 text-xs text-muted-foreground">
            本地存储目录
          </p>
          <div class="sidebar-directory-row">
            <p
              class="sidebar-directory"
              :title="displayPath(workspaceRoot)"
            >
              {{ displayPath(workspaceRoot) }}
            </p>
            <Button
              v-if="route.params.id"
              variant="ghost"
              size="icon-sm"
              class="size-5 p-0 text-info"
              aria-label="打开本书目录"
              title="打开本书目录"
              @click="openDirectory"
            >
              <AppIcon name="folder" />
            </Button>
          </div>
        </div>
        <div class="sidebar-system-row">
          <div class="sidebar-system">
            <span><i class="status-dot" />本地保存</span><span
              v-if="appVersion"
              class="sidebar-version"
            >v{{ appVersion }}<i
              v-if="update"
              class="status-dot"
            /></span>
          </div>
        </div>
      </div>
    </aside>
    <div class="app-workspace min-w-0">
      <div class="app-topbar">
        <div class="flex min-w-0 items-center gap-3 text-sm">
          <RouterLink
            to="/projects"
            class="workspace-home"
          >
            工作台
          </RouterLink><span
            class="text-border"
            aria-hidden="true"
          >/</span><span
            class="min-w-0 truncate font-medium"
            aria-current="page"
          >{{ workspaceTitle }}</span>
        </div>
        <div class="topbar-actions">
          <VoiceReminderToggle />
          <Button
            variant="outline"
            class="theme-toggle"
            :aria-label="theme === 'dark' ? '切换为浅色风格' : '切换为深色风格'"
            :title="theme === 'dark' ? '切换为浅色风格' : '切换为深色风格'"
            @click="toggleTheme"
          >
            <AppIcon :name="theme === 'dark' ? 'sun' : 'moon'" />
            <span>{{ theme === 'dark' ? '浅色风格' : '深色风格' }}</span>
          </Button>
          <span class="local-storage-badge"><AppIcon name="shield" />资料保存在本地</span>
        </div>
      </div>
      <main
        id="main-content"
        ref="mainContent"
        tabindex="-1"
        class="app-main"
      >
        <RouterLink
          v-if="update && route.path !== '/about'"
          to="/about"
          class="mb-6 flex flex-wrap items-center justify-between gap-2 rounded-lg border bg-accent px-4 py-3 text-sm text-primary"
          aria-live="polite"
        >
          <span>书引 AI v{{ update.version }} {{ updateStatus === 'ready' ? '已下载，可以安装' : updateStatus === 'downloading' ? '正在后台下载' : updateStatus === 'restart' ? '已安装，请重启' : '可用' }}</span>
          <span>查看更新内容 →</span>
        </RouterLink>
        <AutomationTasks />
        <RunningTasks />
        <RouterView v-slot="{ Component, route: currentRoute }">
          <div
            :key="`${currentRoute.path}:${currentRoute.query.chapter ?? 'book'}`"
            class="route-stage min-w-0"
          >
            <component :is="Component" />
          </div>
        </RouterView>
      </main>
    </div>
  </div>
</template>
