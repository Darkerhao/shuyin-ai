import type { CoverDesign } from './cover'
import type { ChapterSource } from './chapter'

export type ReasoningEffort = 'none' | 'minimal' | 'low' | 'medium' | 'high' | 'xhigh' | 'max'
export interface ProviderInput { modelKind: 'text' | 'image'; name: string; baseUrl: string; modelName: string; reasoningEffort: ReasoningEffort | null; retryCount: number; isDefault: boolean; isEnabled: boolean }
export interface ModelProvider extends ProviderInput { id: string; credentialStatus: 'available' | 'missing' | 'unavailable' }
export const emptyProvider = (): ProviderInput => ({ modelKind: 'text', name: '', baseUrl: 'https://api.openai.com/v1', modelName: '', reasoningEffort: null, retryCount: 3, isDefault: false, isEnabled: true })
export type WritingKind = 'publishing'
export interface PublishingContent {
  format: 'publishing'
  title: string
  description: string
  tags: string
  narrationScript?: string
  audioPrompt: string
  coverTitle: string
  coverSubtitle: string
  coverPromptLandscape: string
  coverPromptPortrait: string
  coverPromptWidescreen: string
  coverDesign?: CoverDesign | null
}
export const emptyPublishing = (): PublishingContent => ({ format: 'publishing', title: '', description: '', tags: '', narrationScript: '', audioPrompt: '', coverTitle: '', coverSubtitle: '', coverPromptLandscape: '', coverPromptPortrait: '', coverPromptWidescreen: '' })
export type WritingContent = PublishingContent
export interface WritingVersion { coverTemplateId?: 'blueGold'; id: string; projectId: string; chapterId?: string | null; sourceSnapshot?: ChapterSource | null; kind: WritingKind; versionNo: number; content: WritingContent; sourceType: 'ai' | 'manual' | 'mixed'; modelName: string; promptVersion: string; isConfirmed: boolean; createdAt: string }
export interface SaveWritingInput { projectId: string; chapterId?: string | null; kind: WritingKind; content: WritingContent; basedOn: string | null; isConfirmed: boolean }
export type PublishingTextField = keyof Omit<PublishingContent, 'format' | 'coverDesign'>
export type PublishingField = PublishingTextField | 'coverDesign'
export interface RevisionInput { basedOn: string; fields: PublishingField[]; instruction: string }
export interface GenerationInput { coverTemplateId?: 'blueGold'; projectId: string; chapterId?: string | null; providerId: string; revision?: RevisionInput }
export interface GenerationPreview { taskId: string; fields: PublishingField[]; before: PublishingContent; content: PublishingContent }
export type GenerationResult = WritingVersion | GenerationPreview

export type GenerationTextPreview = Partial<Record<PublishingTextField, string>>
