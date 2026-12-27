<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { Alert } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Progress } from '@/components/ui/progress'
import { Switch } from '@/components/ui/switch'
import appLogo from '../../../assets/app-icon.svg'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import ConfirmAction from '../../components/ConfirmAction.vue'
import { useAppUpdates } from '../../composables/useAppUpdates'
import { currentReleaseNotes, isDesktop } from '../../services/updates'

const desktop = isDesktop()
const { version, automatic, initialized, saving, status, update, error, settingsError, checkedAt, downloaded, progress, busy,
  initialize, checkForUpdates, downloadUpdate, installUpdate, setAutomatic } = useAppUpdates()
const confirmInstall = ref(false)
const statusText = computed(() => !desktop ? '请在桌面应用中检查更新' : error.value ? '更新未完成，请重试' : ({
  idle: '检查是否有可用的新版本', checking: '正在检查更新…', current: '当前已是最新版本',
  available: '发现新版本', downloading: '正在下载并校验更新…', ready: '更新已下载，等待安装',
  installing: '正在安装更新…', restart: '更新已安装，请重启应用',
})[status.value])
const publishedDate = computed(() => {
  const date = update.value?.date && new Date(update.value.date)
  return date && !Number.isNaN(date.getTime()) ? date.toLocaleDateString('zh-CN') : ''
})
const releaseVersion = computed(() => update.value?.version || version.value)
const releaseLines = computed(() => {
  const notes = update.value ? update.value.body?.trim() : currentReleaseNotes?.trim()
  if (!notes) return undefined
  return notes.split(/\r?\n/).map(line => ({
    bullet: /^\s*[-*]\s+/.test(line),
    parts: line.replace(/^\s*[-*]\s+/, '').split(/((?:feat|fix|perf|style|refactor|docs|test|build|ci|chore|revert|sec)(?:\([\w./-]+\))?!?)(?=:)/g),
  }))
})
onMounted(() => { void initialize() })
onBeforeRouteLeave(() => status.value !== 'installing')
async function confirmAndInstall() { confirmInstall.value = false; await installUpdate() }
</script>

<template>
  <div class="mx-auto max-w-[960px] pb-12">
    <header class="mb-6">
      <p class="m-0 mb-1 flex items-center gap-2 font-sans text-xs font-medium tracking-[.04em] text-info">
        <span
          class="size-1.5 rounded-full bg-current"
          aria-hidden="true"
        />应用与版本
      </p>
      <h1>关于书引 AI</h1>
      <p class="mt-1 mb-0 text-sm leading-5 text-muted-foreground">
        让阅读，成为创作。为每一本书准备值得分享的深度多模态内容。
      </p>
    </header>
    <Alert
      v-if="!desktop"
      variant="warning"
      role=""
      class="mb-5 block"
    >
      请在桌面应用中查看版本并更新。
    </Alert>
    <PageLoading
      :open="desktop && !initialized && !settingsError"
      label="正在读取应用与更新状态…"
    />
    <template v-if="!(desktop && !initialized && !settingsError)">
      <Card
        as="section"
        class="mb-5 gap-0 p-6 max-[639px]:p-5"
        aria-labelledby="about-app-title"
      >
        <div class="flex flex-wrap items-center justify-between gap-6 pt-2 max-[639px]:flex-col max-[639px]:items-stretch">
          <div class="flex min-w-0 items-center gap-4">
            <img
              :src="appLogo"
              class="block size-14 shrink-0"
              width="64"
              height="64"
              alt=""
            >
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2.5">
                <h2
                  id="about-app-title"
                  class="m-0 text-[22px] leading-[30px] font-extrabold text-heading"
                >
                  书引 AI
                </h2>
                <Badge
                  variant="success"
                  class="rounded-full text-[11px] font-semibold"
                >
                  DESKTOP
                </Badge>
              </div>
              <p class="mt-1 mb-0 flex flex-wrap items-center gap-2 font-sans text-xs text-muted-foreground">
                <span>当前版本:</span>
                <span class="break-words rounded border border-input bg-input-surface px-2 py-0.5 font-mono font-semibold text-info">{{ version ? `v${version}` : '—' }}</span>
                <span
                  class="text-muted-foreground max-[639px]:hidden"
                  aria-hidden="true"
                >·</span>
                <span class="text-[11px] max-[639px]:basis-full">桌面创作工作台</span>
              </p>
            </div>
          </div>
          <Button
            type="button"
            variant="outline"
            class="hover:border-info/50 max-[639px]:w-full"
            :disabled="!desktop || busy || status === 'ready' || status === 'restart'"
            :aria-busy="status === 'checking'"
            @click="checkForUpdates(false)"
          >
            <AppIcon
              name="refresh"
              class="text-info"
              :class="{ 'motion-safe:animate-spin': status === 'checking' }"
            />{{ status === 'checking' ? '检查中…' : '检查更新' }}
          </Button>
        </div>
        <div class="mt-5 flex items-start gap-3 border-t border-border pt-4">
          <Switch
            id="automatic-updates"
            :model-value="automatic"
            class="mt-0.5"
            aria-labelledby="automatic-updates-label"
            aria-describedby="automatic-updates-description"
            :disabled="!desktop || !initialized || saving || status === 'installing'"
            @update:model-value="setAutomatic(Boolean($event))"
          />
          <div>
            <label
              id="automatic-updates-label"
              for="automatic-updates"
              class="m-0 cursor-pointer font-sans text-[13px] leading-5 font-semibold text-heading hover:text-primary"
            >自动检查并下载更新</label>
            <p
              id="automatic-updates-description"
              class="mt-1 mb-0 text-xs leading-[18px] text-muted-foreground"
            >
              启动时检查新版本并在后台下载，安装前由你确认。关闭后仍可手动检查和更新。
            </p>
            <Button
              v-if="!initialized && settingsError"
              type="button"
              variant="outline"
              class="mt-3"
              @click="initialize"
            >
              重新读取设置
            </Button>
          </div>
        </div>
      </Card>
      <Card
        as="section"
        class="mb-5 gap-4 p-6 max-[639px]:p-5"
        aria-labelledby="update-status-title"
      >
        <div class="flex flex-wrap items-center justify-between gap-x-5 gap-y-3 border-b border-border pb-3">
          <h2
            id="update-status-title"
            class="m-0 flex items-center gap-2 font-sans text-base font-semibold text-heading"
          >
            <AppIcon
              name="shield"
              class="text-info"
            />应用更新通道
          </h2>
          <p
            class="m-0 flex items-center gap-1.5 text-xs font-medium"
            :class="error ? 'text-destructive' : ['current', 'ready'].includes(status) ? 'text-primary' : ['available', 'checking', 'downloading'].includes(status) ? 'text-info' : ['installing', 'restart'].includes(status) ? 'text-warning' : 'text-muted-foreground'"
            role="status"
            aria-live="polite"
            aria-atomic="true"
          >
            <span
              class="size-2 shrink-0 rounded-full bg-current"
              aria-hidden="true"
            />
            <span>{{ statusText }}<template v-if="update"> · v{{ update.version }}</template></span>
          </p>
        </div>
        <p class="m-0 text-xs leading-5 text-muted-foreground">
          应用内安装适用于 Windows 安装版、macOS 应用和 Linux AppImage。ZIP、DEB、RPM 请使用对应安装包更新。
        </p>
        <div class="flex flex-wrap items-center justify-between gap-4 rounded-lg border border-border bg-terminal/80 p-3.5">
          <p class="m-0 flex flex-wrap gap-x-3 gap-y-1.5 text-xs tabular-nums text-editor-foreground">
            <span class="text-muted-foreground">上次检查：</span><span>{{ checkedAt || '尚未检查' }}</span>
          </p>
          <ul
            class="m-0 flex list-none flex-wrap gap-2 p-0"
            aria-label="支持应用内更新的平台"
          >
            <li
              v-for="platform in ['Windows x64', 'macOS Intel / Apple Silicon', 'Linux AppImage']"
              :key="platform"
            >
              <Badge
                variant="outline"
                class="bg-input-surface text-[11px] font-normal text-muted-foreground"
              >
                {{ platform }}
              </Badge>
            </li>
          </ul>
        </div>
        <Alert
          v-if="error"
          variant="destructive"
          class="block break-words text-xs leading-5"
        >
          {{ error }}
        </Alert>
        <div
          v-if="status === 'downloading'"
          class="about-download"
        >
          <Progress
            :model-value="progress"
            aria-label="更新下载进度"
          />
          <p class="mt-2 mb-0 text-xs tabular-nums text-muted-foreground">
            {{ progress === undefined ? '已下载' : `${progress}% · 已下载` }} {{ (downloaded / 1024 / 1024).toFixed(1) }} MB
          </p>
        </div>
        <div
          v-if="update && ['available', 'ready', 'restart'].includes(status)"
          class="flex flex-wrap gap-3"
        >
          <Button
            v-if="status === 'available'"
            type="button"
            @click="downloadUpdate(false)"
          >
            <AppIcon name="download" />{{ error ? '重试下载' : '下载更新' }}
          </Button>
          <Button
            v-else
            type="button"
            @click="confirmInstall = true"
          >
            <AppIcon name="refresh" />{{ status === 'restart' ? '重启应用' : '安装并重启' }}
          </Button>
        </div>
      </Card>
      <ConfirmAction
        v-if="confirmInstall"
        title="确认安装并重启？"
        confirm-label="确认并重启"
        cancel-label="稍后再说"
        :destructive="false"
        @confirm="confirmAndInstall"
        @cancel="confirmInstall = false"
      >
        <p>应用将关闭并更新到 v{{ update?.version }}。请确认当前工作已保存。</p>
      </ConfirmAction>
      <Card
        as="section"
        class="mb-5 gap-4 p-6 max-[639px]:p-5"
        aria-labelledby="release-notes-title"
      >
        <div class="flex flex-wrap items-center justify-between gap-x-5 gap-y-3 border-b border-border pb-3">
          <h2
            id="release-notes-title"
            class="m-0 flex items-center gap-2 font-sans text-base font-semibold text-heading"
          >
            <AppIcon
              name="list"
              class="text-primary"
            />更新内容
          </h2>
          <span class="about-release-version break-words text-xs tabular-nums text-muted-foreground">{{ releaseVersion ? `v${releaseVersion} ` : '' }}Release Notes</span>
        </div>
        <p
          v-if="publishedDate"
          class="m-0 break-words text-xs tabular-nums text-muted-foreground"
        >
          发布时间：{{ publishedDate }}
        </p>
        <div class="about-release-log rounded-lg border border-border bg-terminal p-4 text-xs leading-5 text-[var(--text-secondary)] max-[639px]:p-3">
          <template v-if="releaseLines">
            <div
              v-for="(line, index) in releaseLines"
              :key="index"
              class="flex min-h-5 items-start gap-2.5 not-first:mt-2.5 not-first:border-t not-first:border-input-surface not-first:pt-1"
            >
              <span
                v-if="line.bullet"
                class="shrink-0 font-bold"
                :class="index % 3 === 1 ? 'text-primary' : index % 3 === 2 ? 'text-warning' : 'text-info'"
                aria-hidden="true"
              >-</span>
              <div class="min-w-0 whitespace-pre-wrap break-words">
                <span
                  v-for="(part, partIndex) in line.parts"
                  :key="partIndex"
                  :class="partIndex % 2 === 1 ? [
                    'about-commit rounded border border-current/30 bg-current/8 px-1.5 py-0.5 text-[11px] box-decoration-clone',
                    /^(?:test|fix\(test)/.test(part) ? 'text-video-accent' : /^(?:perf|feat)/.test(part) ? 'text-primary' : part.startsWith('sec') ? 'text-warning' : 'text-info',
                  ] : undefined"
                  :data-kind="partIndex % 2 === 1 ? part : undefined"
                >{{ part }}</span>
              </div>
            </div>
          </template>
          <p
            v-else
            class="m-0 text-muted-foreground"
          >
            {{ update ? '此版本暂未提供更新说明。' : '此构建暂未附带更新说明。检查更新后，这里会显示新版本的更新内容。' }}
          </p>
        </div>
      </Card>
    </template>
  </div>
</template>
