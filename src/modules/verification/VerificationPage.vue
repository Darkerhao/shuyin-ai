<script setup lang="ts">
import { displayPath } from '@/lib/displayPath'
import OperationFeedback from '../../components/OperationFeedback.vue'
import PageLoading from '../../components/PageLoading.vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Textarea } from '@/components/ui/textarea'
import { onMounted, ref } from 'vue'
import { errorMessage, isDesktop, readProbe, saveProbe, selectVideo } from '../../services/verification'
import type { ProbeSnapshot } from '../../services/verification'

const desktop = isDesktop()
const note = ref('')
const snapshot = ref<ProbeSnapshot | null>(null)
const databaseBusy = ref(false)
const databaseError = ref('')
const databaseStatus = ref('')
const selectedVideo = ref('')
const selecting = ref(false)
const fileError = ref('')
const fileStatus = ref('')

async function load() {
  databaseBusy.value = true
  databaseError.value = ''
  databaseStatus.value = ''
  try {
    snapshot.value = await readProbe()
    note.value = snapshot.value.record?.note ?? ''
    databaseStatus.value = snapshot.value.record ? '已读取上次保存的内容。' : '数据库已就绪，尚无验证记录。'
  } catch (error) {
    databaseError.value = errorMessage(error)
  } finally {
    databaseBusy.value = false
  }
}

async function save() {
  databaseBusy.value = true
  databaseError.value = ''
  databaseStatus.value = ''
  try {
    snapshot.value = await saveProbe(note.value)
    databaseStatus.value = '写入并回读成功。请关闭应用后重新打开，核对内容。'
  } catch (error) {
    databaseError.value = errorMessage(error)
  } finally {
    databaseBusy.value = false
  }
}

async function chooseVideo() {
  selecting.value = true
  fileError.value = ''
  fileStatus.value = ''
  try {
    const path = await selectVideo()
    if (path !== null) {
      selectedVideo.value = path
      fileStatus.value = '已取得本地视频路径。'
    } else {
      fileStatus.value = '已取消选择，保留原路径。'
    }
  } catch (error) {
    fileError.value = errorMessage(error)
  } finally {
    selecting.value = false
  }
}

onMounted(() => { if (desktop) void load() })
</script>

<template>
  <header class="page-heading">
    <div>
      <p class="eyebrow">
        M0 / 工程初始化与技术验证
      </p>
      <h1>先让基础能力可靠运行</h1>
      <p class="muted">
        验证桌面容器、本地数据库和文件选择。此页面不包含创作业务。
      </p>
    </div>
    <Badge variant="secondary">
      {{ desktop ? 'Tauri 桌面环境' : '浏览器预览' }}
    </Badge>
  </header>

  <p
    v-if="!desktop"
    class="notice"
    role="status"
  >
    当前为浏览器预览。请使用桌面应用验证 SQLite 和原生文件选择。
  </p>

  <PageLoading
    :open="databaseBusy && !snapshot"
    label="正在读取验证状态…"
  />
  <template v-if="!(databaseBusy && !snapshot)">
    <section
      class="panel"
      aria-labelledby="database-heading"
      :aria-busy="databaseBusy"
    >
      <h2 id="database-heading">
        01 · SQLite 持久化
      </h2>
      <p class="muted">
        保存一段文字，关闭并重新打开应用后检查是否仍然存在。
      </p>
      <form @submit.prevent="save">
        <label for="probe-note">验证文字</label>
        <Textarea
          id="probe-note"
          v-model="note"
          rows="3"
          maxlength="2000"
          :disabled="!desktop || databaseBusy"
          placeholder="例如：书引 AI，重启后见。"
        />
        <div class="actions">
          <Button
            type="submit"
            :disabled="!desktop || databaseBusy"
          >
            {{ databaseBusy ? '处理中…' : '写入并回读' }}
          </Button>
          <Button
            type="button"
            :disabled="!desktop || databaseBusy"
            variant="outline"
            @click="load"
          >
            重新读取
          </Button>
        </div>
      </form>
      <OperationFeedback :error="databaseError" />
      <OperationFeedback :message="databaseStatus" />
      <dl v-if="snapshot">
        <dt>数据库文件</dt><dd>{{ displayPath(snapshot.databasePath) }}</dd>
        <dt>已保存内容</dt><dd>{{ snapshot.record?.note ?? '尚未保存' }}</dd>
        <dt>写入时间（UTC）</dt><dd>{{ snapshot.record?.updatedAt ?? '—' }}</dd>
      </dl>
    </section>

    <section
      class="panel"
      aria-labelledby="file-heading"
      :aria-busy="selecting"
    >
      <h2 id="file-heading">
        02 · 本地视频选择
      </h2>
      <p class="muted">
        通过 Windows 原生对话框选择视频，仅显示路径，不复制、修改或删除文件。
      </p>
      <Button
        type="button"
        :disabled="!desktop || selecting"
        @click="chooseVideo"
      >
        {{ selecting ? '选择中…' : '选择本地视频' }}
      </Button>
      <p
        v-if="selectedVideo"
        class="file-path"
      >
        {{ displayPath(selectedVideo) }}
      </p>
      <p
        v-else
        class="muted"
      >
        尚未选择视频
      </p>
      <OperationFeedback :error="fileError" />
      <OperationFeedback :message="fileStatus" />
    </section>
  </template>
</template>
