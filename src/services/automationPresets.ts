import { invoke } from '@tauri-apps/api/core'
import type { AutomationPublishDelivery } from './automation'
import type { CoverConfig } from '../types/cover'
import type { StaticVideoConfig, VideoMode, videoThemes } from '../types/video'

export interface AutomationPresetSettings {
  textProviderId: string
  imageProviderId: string
  videoMode: VideoMode
  theme: keyof typeof videoThemes
  coverTextMode: CoverConfig['textMode']
  coverTemplateId: CoverConfig['templateId'] | null
  coverFooter?: string
  videoSubtitle: StaticVideoConfig['subtitle']
  musicVolume: number
  collectionName: string | null
  allowDownload: boolean
  publishDelivery?: AutomationPublishDelivery
}
export interface AutomationPreset { id: string; name: string; settings: AutomationPresetSettings }
export interface AutomationPresets { items: AutomationPreset[]; defaultId: string | null }
export const loadAutomationPresets = () => invoke<AutomationPresets>('automation_presets')
export const saveAutomationPresets = (presets: AutomationPresets) => invoke<AutomationPresets>('save_automation_presets', { presets })

// Compare fields rather than JSON object insertion order after a SQLite round trip.
export function presetSignature(settings: AutomationPresetSettings): string {
  const subtitle = settings.videoSubtitle
  return JSON.stringify([
    settings.textProviderId, settings.imageProviderId, settings.videoMode, settings.theme,
    settings.coverTextMode, settings.coverTemplateId, settings.coverFooter, settings.musicVolume, settings.collectionName, settings.allowDownload, settings.publishDelivery ?? 'pool',
    subtitle.fontSize, subtitle.position, subtitle.textColor, subtitle.effectColor, subtitle.style, subtitle.bold,
  ])
}
