import { invoke } from '@tauri-apps/api/core'
import type { KuaishouPublishDefaults, KuaishouPublishPreset, PublishHistory, PublishInput, PublishQueueItem, PublishRecord, PublishTask } from '../types/publishing'

export interface KuaishouAccount { id: string; name: string }
export type KuaishouCover = 'frame' | 'landscape' | 'portrait'
export const openKuaishouWindow = () => invoke<KuaishouAccount | null>('open_kuaishou_window')
export const startKuaishouTask = (id: string, account: KuaishouAccount, cover: KuaishouCover) => invoke<string | null>('start_kuaishou_task', { id, account, cover })

export const douyinCollectionOptions = () => invoke<string[]>('douyin_collection_options')
export const saveDouyinCollectionOptions = (values: string[]) => invoke<string[]>('save_douyin_collection_options', { values })
export const kuaishouPublishDefaults = () => invoke<KuaishouPublishDefaults>('kuaishou_publish_defaults')
export const saveKuaishouPublishPreset = (preset: KuaishouPublishPreset | null) => invoke<KuaishouPublishPreset | null>('save_kuaishou_publish_preset', { preset })
export const listPublishTasks = (projectId: string, chapterId: string | null = null) => invoke<PublishTask[]>('list_publish_tasks', { projectId, ...(chapterId ? { chapterId } : {}) })
export const listPublishQueue = (taskIds?: string[]) => invoke<PublishQueueItem[]>('list_publish_queue', { taskIds })
export const listPublishHistory = (query: string, page: number) => invoke<PublishHistory>('list_publish_history', { query, page })
export const savePublishTask = (id: string | null, input: PublishInput) => invoke<PublishTask>('save_publish_task', { id, input })
export const preparePublishTask = (id: string) => invoke<PublishTask>('prepare_publish_task', { id })
export const recordPublishSuccess = (id: string, input: PublishRecord & { confirmed: boolean }) => invoke<PublishTask>('record_publish_success', { id, input })
export const openPublishItem = (id: string, item: 'directory' | 'video' | 'landscape' | 'portrait' | 'portal') => invoke<void>('open_publish_item', { id, item })
