import { ref, shallowRef } from 'vue'
import { workflowSnapshot, type ResumeTask, type WorkflowSnapshot } from '../services/workflow'
const snapshot = shallowRef<WorkflowSnapshot>({ resume: [], running: [] })
const error = ref('')
let pending: Promise<void> | undefined
const key = (task: ResumeTask) => JSON.stringify([task.projectId, task.chapterId, task.kind, task.taskId])
function reconcile(previous: ResumeTask[], next: ResumeTask[]) {
  const byScope = new Map(previous.map(task => [key(task), task]))
  const rows = next.map(task => {
    const old = byScope.get(key(task))
    return old && old.updatedAt === task.updatedAt && old.status === task.status && old.stage === task.stage && old.running === task.running && old.title === task.title ? old : task
  })
  return rows.length === previous.length && rows.every((task, i) => task === previous[i]) ? previous : rows
}
async function refresh() {
  if (pending) return pending
  pending = workflowSnapshot().then(value => {
    const current = snapshot.value
    const resume = reconcile(current.resume, value.resume)
    const running = reconcile(current.running, value.running)
    if (resume !== current.resume || running !== current.running) snapshot.value = { resume, running }
    error.value = ''
  }, () => { error.value = '任务状态暂时无法同步，当前显示上次状态。' }).finally(() => { pending = undefined })
  return pending
}
export const useWorkflow = () => ({ snapshot, error, refresh })
