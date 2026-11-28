import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

export interface NarrationJob {
  id: string; projectId: string; chapterId: string | null; title: string; text: string
  status: 'running' | 'pending' | 'succeeded' | 'failed' | 'cancelled'
  error: string | null; result: { assetId: string; durationSeconds: number } | null; createdAt: string
}
export interface NarrationView {
  configured: boolean; settingsError: string | null; jobs: NarrationJob[]
  activeId: string | null; activeProjectId: string | null
  progress: { stage: string; completed: number; total: number } | null
}
export const snapshot = (projectId: string, chapterId: string | null) => invoke<NarrationView>('narration_snapshot', { projectId, chapterId })
export const start = (input: { projectId: string; chapterId: string | null; title: string; text: string }) => invoke<string>('start_narration', { input })
export const cancel = (projectId: string, id: string) => invoke<void>('cancel_narration', { projectId, id })
export async function importSettings() {
  const path = await open({ title: '导入本机配音配置', multiple: false, filters: [{ name: '配音配置', extensions: ['json'] }] })
  if (!path) return false
  await invoke<void>('import_narration_settings', { path }); return true
}
export async function importText() {
  const path = await open({ title: '导入正式讲稿', multiple: false, filters: [{ name: 'UTF-8 讲稿', extensions: ['txt', 'md'] }] })
  return path ? invoke<string>('import_narration_text', { path }) : null
}
