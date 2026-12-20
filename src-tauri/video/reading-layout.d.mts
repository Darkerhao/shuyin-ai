import type { CoverText } from '../../src/types/cover'
import type { StaticVideoConfig } from '../../src/types/video'

type Subtitle = StaticVideoConfig['subtitle']
type Measure = (text: string) => number
export const readingTrack: { x: number; y: number; width: number; height: number; color: string; captionBottom: number }
export function drawReadingLayout(ctx: CanvasRenderingContext2D, text: CoverText, subtitle: Subtitle, track: typeof readingTrack): void
export function wrapStaticSubtitle(text: string, measure: Measure, width: number): string[]
export function layoutCaption(text: string, measure: Measure, subtitle: Subtitle, reading: boolean, wrap: typeof wrapStaticSubtitle): { lines: string[]; center: number }
