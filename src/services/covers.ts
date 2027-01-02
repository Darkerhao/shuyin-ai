import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { bytesToBase64 } from '../lib/objectUrl'
import type { CoverConfig, CoverVersion, CoverPreset, CoverText, CoverLayout } from '../types/cover'
import type { Asset } from '../types/project'

export const previewCoverPrompt = (input: { projectId: string; providerId: string; chapterId: string | null; width: number; height: number; description: string; layout?: CoverLayout; coverText?: CoverText }) => invoke<string>('preview_cover_prompt', { input })
export const startCoverGeneration = (projectId: string, providerId: string, description: string, width: number, height: number, chapterId: string | null = null, coverText?: CoverText, layout?: CoverLayout) => invoke<string>('start_cover_generation', { input: { projectId, providerId, description, width, height, ...(chapterId ? { chapterId } : {}), ...(coverText ? { coverText } : {}), ...(layout ? { layout } : {}) } })
export const executeCoverGeneration = (id: string) => invoke<Asset>('execute_cover_generation', { id })

export const listCovers = (projectId: string, chapterId: string | null = null) => invoke<CoverVersion[]>('list_cover_versions', { projectId, ...(chapterId ? { chapterId } : {}) })
export const saveCover = (projectId: string, config: CoverConfig, png: Uint8Array | number[] | null = null, chapterId: string | null = null) => invoke<CoverVersion>('save_cover_version', { projectId, config, ...(png ? { pngBase64: bytesToBase64(png) } : {}), ...(chapterId ? { chapterId } : {}) })
export const readBackground = (projectId: string, assetId: string) => invoke<ArrayBuffer>('read_cover_background', { projectId, assetId })
export const readCoverExport = (projectId: string, id: string, verifyOnly = false) => invoke<ArrayBuffer>('read_cover_export', { projectId, id, ...(verifyOnly ? { verifyOnly: true } : {}) })
export const listPresets = () => invoke<CoverPreset[]>('list_cover_presets')
export const savePreset = (name: string, config: CoverConfig) => invoke<void>('save_cover_preset', { name, config })
export const deletePreset = (id: string) => invoke<void>('delete_cover_preset', { id })
export const chooseBackground = () => open({ title: '选择封面背景图', multiple: false, filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] })
