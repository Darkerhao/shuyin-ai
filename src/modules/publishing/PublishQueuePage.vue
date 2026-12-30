<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { RouterLink } from 'vue-router'
import { chapterQuery } from '../../types/chapter'
import { Alert } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button, buttonVariants } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import AppIcon from '../../components/AppIcon.vue'
import PageLoading from '../../components/PageLoading.vue'
import OperationFeedback from '../../components/OperationFeedback.vue'
import { useOperation } from '../../composables/useOperation'
import { useQueryState } from '../../composables/useQueryState'
import { isDesktop } from '../../services/projects'
import { listPublishQueue } from '../../services/publishing'
import { publishDisplayStatus, publishStatuses, publishPlatforms, type PublishQueueItem } from '../../types/publishing'

const desktop = isDesktop()
const tasks = ref<PublishQueueItem[]>([])
const filters = ['ready', 'draft', 'submitted', 'unknown', 'published'] as const
const status = useQueryState('status', 'ready', filters)
const search = useQueryState('q', '')
const loaded = ref(false)
const { busy, error, message, run } = useOperation()
const visible = computed(() => {
  const query = search.value.trim().toLocaleLowerCase()
  return tasks.value.filter(task => publishDisplayStatus(task) === status.value && [task.projectTitle, task.chapterTitle ?? '', task.title].some(text => text.toLocaleLowerCase().includes(query)))
})
function taskScheduleLabel(task: PublishQueueItem) {
  return task.scheduledAt ? `定时 ${task.scheduledAt.slice(0, 16).replace('T', ' ')}（北京时间）` : '立即发布'
}
function taskCollectionName(task: PublishQueueItem) {
  if ((task.platform ?? 'douyin') === 'kuaishou') return task.kuaishouCollection || ''
  if (!task.douyinCollection) return ''
  return task.douyinCollection.name ?? '不加入合集'
}
const load = () => run(async () => { tasks.value = await listPublishQueue(); loaded.value = true })
async function copyLink(link: string) {
  error.value = ''; message.value = ''
  try { await globalThis.navigator.clipboard.writeText(link); error.value = ''; message.value = '作品链接已复制。' }
  catch { error.value = '复制失败，请选中作品链接后手动复制。' }
}
onMounted(() => { if (desktop) void load() })
</script>

<template>
  <div class="publish-queue-page">
    <div class="page-return-row">
      <RouterLink
        to="/projects"
        class="back-link"
      >
        <AppIcon name="back" />返回我的书籍
      </RouterLink>
    </div>
    <header class="page-heading">
      <div>
        <h1>发布任务</h1>
        <p class="muted">
          查看待发布作品和自动提交结果，作品公开后可记录实际时间与链接。
        </p>
      </div>
      <Button
        :disabled="!desktop || busy"
        variant="outline"
        type="button"
        @click="load"
      >
        <AppIcon
          name="refresh"
          :class="{ spin: busy }"
        />{{ busy ? '读取中…' : '刷新任务' }}
      </Button>
    </header>
    <Alert
      v-if="!desktop"
      variant="warning"
      role="status"
      class="mb-5 block"
    >
      请在桌面应用中查看发布任务。
    </Alert>
    <OperationFeedback
      :error="error"
      :message="message"
      @dismiss="message = ''"
    />
    <div class="mb-6 flex flex-wrap items-center justify-between gap-4 rounded-lg border border-border bg-card p-3">
      <div
        class="flex flex-wrap gap-1"
        aria-label="发布任务筛选"
      >
        <Button
          v-for="filter in filters"
          :key="filter"
          variant="ghost"
          size="sm"
          type="button"
          :aria-pressed="status === filter"
          :data-status="filter"
          :disabled="!desktop"
          class="rounded-md border border-transparent text-[13px] text-muted-foreground"
          :class="status === filter
            ? filter === 'draft'
              ? 'border-[var(--cover-border)] bg-[var(--warning-surface)] text-warning hover:bg-[var(--warning-surface)] hover:text-warning'
              : filter === 'published'
                ? 'border-[var(--active-border)] bg-accent text-primary hover:bg-accent hover:text-primary'
                : 'border-info/30 bg-info/10 text-info hover:bg-info/10 hover:text-info'
            : undefined"
          @click="status = filter"
        >
          {{ publishStatuses[filter] }} <span class="text-xs tabular-nums">{{ tasks.filter(task => publishDisplayStatus(task) === filter).length }}</span>
        </Button>
      </div>
      <div class="relative w-64 max-w-full max-[600px]:w-full">
        <label
          for="publish-search"
          class="sr-only"
        >搜索书名或发布标题</label>
        <Input
          id="publish-search"
          v-model="search"
          name="search"
          type="search"
          autocomplete="off"
          class="pl-9 pr-9"
          placeholder="搜索书名或发布标题"
          :disabled="!desktop"
          @keydown.esc="search = ''"
        />
        <AppIcon
          name="search"
          class="pointer-events-none absolute left-3 top-2.5 size-4 text-muted-foreground"
        />
        <Button
          v-if="search"
          type="button"
          variant="ghost"
          size="icon-sm"
          class="absolute right-0.5 top-0.5"
          aria-label="清空任务搜索"
          @click="search = ''"
        >
          <AppIcon name="close" />
        </Button>
      </div>
    </div>
    <PageLoading
      :open="busy && !loaded"
      label="正在读取发布任务…"
    />
    <template v-if="loaded">
      <p
        class="mb-4 text-xs text-muted-foreground"
        role="status"
      >
        共 {{ visible.length }} 项{{ publishStatuses[status] }}任务 · 按创建时间先后排列
      </p>
      <Card
        v-if="!visible.length"
        as="section"
        class="empty-state block"
      >
        <AppIcon :name="search ? 'search' : 'upload'" />
        <h2>{{ search ? '没有匹配的任务' : status === 'ready' ? '作品就绪后，在这里开始发布' : status === 'draft' ? '还没有发布草稿' : '还没有发布记录' }}</h2>
        <p class="muted">
          {{ search ? '试试其他书名或发布标题。' : status === 'ready' ? '在草稿中补齐对应平台的素材，生成任务包后继续。' : status === 'draft' ? '打开一本书，进入发布准备，选择文案与素材即可新建任务。' : '在官方页面完成发布后，回到发布准备页确认并记录结果。' }}
        </p>
        <div class="actions justify-center">
          <Button
            v-if="search"
            variant="outline"
            @click="search = ''"
          >
            清空搜索
          </Button>
          <Button
            v-else-if="status === 'ready'"
            variant="outline"
            @click="status = 'draft'"
          >
            查看发布草稿
          </Button>
          <RouterLink
            v-else
            to="/projects"
            :class="buttonVariants({ variant: 'outline' })"
          >
            前往我的书籍
          </RouterLink>
        </div>
      </Card>
      <Card
        v-for="task in visible"
        :key="task.id"
        as="article"
        class="mb-4 gap-3 p-6 transition-colors max-[600px]:p-4"
        :class="task.status === 'draft' ? 'hover:border-[var(--cover-border)]' : task.status === 'published' ? 'hover:border-[var(--active-border)]' : 'hover:border-info/40'"
        :data-status="publishDisplayStatus(task)"
      >
        <div class="flex flex-wrap items-start justify-between gap-4">
          <div class="min-w-0 flex-1">
            <p class="m-0 mb-2 font-sans text-xs tabular-nums text-muted-foreground">
              {{ publishPlatforms[task.platform ?? 'douyin'] }} · {{ task.projectTitle }}{{ task.chapterTitle ? ` · ${task.chapterTitle}` : '' }}
            </p>
            <h2 class="m-0 break-words text-lg leading-[26px] font-bold text-heading">
              {{ task.title || (task.platform === 'kuaishou' && task.description.slice(0, 30)) || '未填写发布标题' }}
            </h2>
            <p class="muted mt-2 mb-0 font-sans text-xs tabular-nums">
              {{ task.record ? '发布于 ' + new Date(task.record.publishedAt).toLocaleString() : '创建于 ' + new Date(task.createdAt).toLocaleString() }}
            </p>
            <p
              v-if="task.status !== 'published'"
              class="muted mt-1.5 mb-0 font-sans text-xs tabular-nums"
            >
              {{ taskScheduleLabel(task) }}<template v-if="(task.platform ?? 'douyin') === 'douyin'">
                · {{ task.allowDownload ? '允许保存' : '不允许保存' }}
              </template><template v-if="taskCollectionName(task)">
                · 合集：{{ taskCollectionName(task) }}
              </template>
            </p>
          </div>
          <Badge
            :variant="task.status === 'published' ? 'success' : task.status === 'draft' ? 'warning' : 'info'"
            class="shrink-0 rounded-full px-2.5"
          >
            {{ publishStatuses[publishDisplayStatus(task)] }}
          </Badge>
        </div>
        <Alert
          v-if="task.douyinSubmission && !task.record"
          :variant="task.douyinSubmission === 'unknown' ? 'warning' : 'default'"
          class="block text-xs"
        >
          {{ task.douyinSubmission === 'unknown' ? '未能确认提交结果，请先核对抖音作品管理，避免重复投稿。' : '抖音已受理，审核和实际公开时间以作品管理为准。' }}
        </Alert>
        <Alert
          v-if="task.status === 'draft'"
          variant="warning"
          role=""
          class="block border-[var(--cover-border)] px-3 py-2.5 text-xs"
        >
          待完成：{{ task.checklist.filter(item => !item.passed).map(item => item.label).join('；') || '重新生成有效任务包' }}
        </Alert>
        <Alert
          v-if="task.contentCheckWarnings?.length"
          variant="warning"
          role="status"
          aria-label="音频内容提醒"
          class="block px-3 py-2.5 text-xs"
        >
          <p class="m-0 font-medium">
            音频内容提醒（发布前请试听确认）：
          </p>
          <ul class="m-0 mt-1 pl-[18px]">
            <li
              v-for="(warning, index) in task.contentCheckWarnings"
              :key="index"
            >
              {{ warning }}
            </li>
          </ul>
        </Alert>
        <template v-if="task.record">
          <p
            v-if="task.record.postUrl"
            class="file-path m-0 select-text"
          >
            {{ task.record.postUrl }}
          </p>
          <p
            v-else
            class="muted m-0 font-sans text-xs"
          >
            未填写作品链接。
          </p>
          <p
            v-if="task.record.notes"
            class="m-0 whitespace-pre-wrap font-sans text-sm"
          >
            {{ task.record.notes }}
          </p>
        </template>
        <div class="actions mt-1 justify-end border-t border-border pt-4 max-[600px]:justify-start">
          <RouterLink
            :to="{ path: '/projects/' + task.projectId + '/publishing', query: { ...chapterQuery(task.chapterId ?? null), task: task.id } }"
            :class="[buttonVariants({ variant: 'outline' }), task.status === 'draft' ? 'border-[var(--cover-border)] text-warning' : 'border-info/40 text-info']"
          >
            {{ task.status === 'published' ? '查看发布记录' : task.douyinSubmission ? '查看提交详情' : task.status === 'ready' ? '处理这篇' : '完善发布准备' }}
          </RouterLink>
          <Button
            v-if="task.record?.postUrl"
            type="button"
            variant="outline"
            @click="copyLink(task.record.postUrl)"
          >
            复制作品链接
          </Button>
        </div>
      </Card>
    </template>
  </div>
</template>
