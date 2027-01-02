import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import type { Asset, Project, ProjectInput, WorkspaceSettings } from '../types/project'
import type { Chapter, ChapterInput, ChapterSummary } from '../types/chapter'
export { isDesktop, errorMessage } from './verification'
export const listProjects = (search = '', status = '') => invoke<Project[]>('list_projects', { search, status })
export const getProject = (id: string) => invoke<Project>('get_project', { id })
export const listChapters = (projectId: string) => invoke<ChapterSummary[]>('list_chapters', { projectId })
export const getChapter = (projectId: string, id: string) => invoke<Chapter>('get_chapter', { projectId, id })
export const saveChapter = (projectId: string, id: string | null, input: ChapterInput) => invoke<Chapter>('save_chapter', { projectId, id, input })
export const deleteChapter = (projectId: string, id: string) => invoke<void>('delete_chapter', { projectId, id })
export const saveProject = (id: string | null, input: ProjectInput, sourcePaths: string[] = []) => invoke<Project>('save_project', { id, input, sourcePaths })
export const deleteProject = (id: string) => invoke<void>('delete_project', { id })
export const listAssets = (projectId: string, chapterId: string | null = null) => invoke<Asset[]>('list_assets', { projectId, ...(chapterId ? { chapterId } : {}) })
export const listMusicAssets = (projectId: string) => invoke<Asset[]>('list_music_assets', { projectId })
export const linkAsset = (projectId: string, path: string, assetId: string | null = null, chapterId: string | null = null) => invoke<string>('link_asset', { projectId, path, assetId, ...(chapterId ? { chapterId } : {}) })
export const linkMusicAsset = (projectId: string, path: string, chapterId: string | null = null) => invoke<string>('link_music_asset', { projectId, path, ...(chapterId ? { chapterId } : {}) })
export const unlinkAsset = (id: string) => invoke<void>('unlink_asset', { id })
export const openAsset = (id: string, directory = false) => invoke<void>('open_asset', { id, directory })
export const mediaSource = async (projectId: string, assetId: string) => convertFileSrc(await invoke<string>('media_asset_path', { projectId, assetId }))
export const workspaceSettings = () => invoke<WorkspaceSettings>('workspace_settings')
export const setWorkspaceRoot = (path: string) => invoke<WorkspaceSettings>('set_workspace_root', { path })
export const openProjectDirectory = (id: string) => invoke<void>('open_project_directory', { id })
export interface VideoMetadata { durationSeconds: number; width: number; height: number; hasAudio: boolean }
export const videoAssetMetadata = (projectId: string, id: string) => invoke<VideoMetadata>('video_asset_metadata', { projectId, id })
export async function exportVideoAsset(asset: Asset) {
  const extension = asset.filePath.split('.').pop()!.toLowerCase()
  const destination = await save({ title: '另存成片', defaultPath: asset.originalName, filters: [{ name: '原格式成片', extensions: [extension] }] })
  if (!destination) return false
  await invoke<void>('export_video_asset', { projectId: asset.projectId, id: asset.id, destination })
  return true
}
export const relocateWorkspace = (id: string, path: string) => invoke<Project>('relocate_workspace', { id, path })
export const createBackup = (directory: string) => invoke<string>('create_backup', { directory })
export const restoreBackup = (path: string) => invoke<string>('restore_backup', { path })
export const chooseDirectory = () => open({ title: '选择目录', directory: true, multiple: false })
export const chooseBackup = () => open({ title: '选择书引 AI 数据库备份', multiple: false, filters: [{ name: 'SQLite 备份', extensions: ['sqlite3'] }] })
export const chooseAsset = () => open({ title: '关联本地素材', multiple: false, filters: [{ name: '视频、音频、图片、字幕和文档', extensions: ['mp4', 'mov', 'mkv', 'avi', 'webm', 'm4v', 'mp3', 'm4a', 'wav', 'aac', 'flac', 'ogg', 'png', 'jpg', 'jpeg', 'webp', 'srt', 'ass', 'vtt', 'txt', 'md', 'pdf', 'docx', 'epub'] }] })
export const chooseAudio = () => open({ title: '导入音频成品', multiple: false, filters: [{ name: '音频', extensions: ['mp3', 'm4a', 'wav', 'aac', 'flac', 'ogg'] }] })
export const chooseSourceDocument = () => open({ title: '选择原书来源文件', multiple: false, filters: [{ name: '书籍资料', extensions: ['pdf', 'epub', 'txt', 'md', 'docx'] }] })
