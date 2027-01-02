import type { BackgroundMusic, StaticVideoConfig, VideoCue } from '../../types/video'
import { countChars } from '../../lib/text'

export interface SubtitleRow extends VideoCue { index: number; textStart: number; textEnd: number }
export interface VideoEditorPosition { section: 'subtitles' | 'scene' | 'srt'; index: number; onlyChanges: boolean; cursor: number }
export interface VideoEditorDraft { backgroundMusic?: BackgroundMusic | null; staticConfig?: StaticVideoConfig; subtitles: string; scenes: string; position: VideoEditorPosition }
export const initialPosition = (): VideoEditorPosition => ({ section: 'subtitles', index: 0, onlyChanges: false, cursor: 0 })

// Offsets let sentence edits replace only the text, preserving the user's SRT formatting/timecodes.
export function subtitleRows(srt: string): SubtitleRow[] {
  const rows: SubtitleRow[] = []
  const blocks = /(?:^\uFEFF?|\r?\n[\t ]*\r?\n)(\d+)\r?\n(\d{2}:\d{2}:\d{2},\d{3}) --> (\d{2}:\d{2}:\d{2},\d{3})\r?\n([\s\S]*?)(?=\r?\n[\t ]*\r?\n|$)/g
  for (const match of srt.matchAll(blocks)) {
    const text = match[4]!.replace(/\r?\n$/, '')
    const textStart = match.index + match[0].length - match[4]!.length
    const time = (value: string) => {
      const [h, m, s, ms] = value.split(/[:,]/).map(Number)
      return m! < 60 && s! < 60 ? h! * 3600 + m! * 60 + s! + ms! / 1000 : NaN
    }
    const start = time(match[2]!); const end = time(match[3]!)
    if (!Number.isFinite(start) || !Number.isFinite(end) || end <= start || Number(match[1]) !== rows.length + 1) return []
    rows.push({ index: rows.length, start, end, text, textStart, textEnd: textStart + text.length })
  }
  // Do not offer row operations on a partially parsed file.
  const stripped = srt.replace(/^\uFEFF/, '').replace(blocks, '').trim()
  return stripped ? [] : rows
}

export function replaceSubtitleText(srt: string, row: SubtitleRow, text: string) {
  return srt.slice(0, row.textStart) + text + srt.slice(row.textEnd)
}

export function replaceAllSubtitleMatches(srt: string, rows: SubtitleRow[], find: string, replacement: string) {
  if (!find || !rows.length) return { srt, replacedCues: 0, replacedCount: 0 }
  let result = ''
  let cursor = 0
  let replacedCues = 0
  let replacedCount = 0
  for (const row of rows) {
    if (!row.text.includes(find)) continue
    const parts = row.text.split(find)
    const count = parts.length - 1
    if (!count) continue
    result += srt.slice(cursor, row.textStart) + parts.join(replacement)
    cursor = row.textEnd
    replacedCues++
    replacedCount += count
  }
  if (!replacedCount) return { srt, replacedCues: 0, replacedCount: 0 }
  result += srt.slice(cursor)
  return { srt: result, replacedCues, replacedCount }
}

export const SUBTITLE_MAX_CHARS = 32

export const subtitleCharCount = (text: string) => countChars(text.trim())

export interface SubtitleDiffSegment { text: string; changed: boolean }

const diffCache = new Map<string, SubtitleDiffSegment[]>()

// Highlight characters in the original subtitle that were modified or removed in the proofread text.
export function subtitleOriginalDiff(original: string, current: string): SubtitleDiffSegment[] {
  if (!original) return []
  if (original === current) return [{ text: original, changed: false }]
  const cacheKey = `${original}\0${current}`
  const cached = diffCache.get(cacheKey)
  if (cached) return cached
  const a = [...original]
  const b = [...current]
  const rows = a.length
  const cols = b.length
  const dp: number[][] = Array.from({ length: rows + 1 }, () => new Array<number>(cols + 1).fill(0))
  for (let i = rows - 1; i >= 0; i--) {
    for (let j = cols - 1; j >= 0; j--) {
      dp[i]![j] = a[i] === b[j] ? dp[i + 1]![j + 1]! + 1 : Math.max(dp[i + 1]![j]!, dp[i]![j + 1]!)
    }
  }
  const segments: SubtitleDiffSegment[] = []
  let i = 0
  let j = 0
  while (i < rows) {
    if (j < cols && a[i] === b[j]) {
      const last = segments.at(-1)
      if (last && !last.changed) last.text += a[i]!
      else segments.push({ text: a[i]!, changed: false })
      i++; j++
    } else if (j < cols && dp[i]![j + 1]! >= dp[i + 1]![j]!) {
      j++
    } else {
      const last = segments.at(-1)
      if (last && last.changed) last.text += a[i]!
      else segments.push({ text: a[i]!, changed: true })
      i++
    }
  }
  if (diffCache.size >= 512) diffCache.delete(diffCache.keys().next().value!)
  diffCache.set(cacheKey, segments)
  return segments
}

export const cueKey = (row: VideoCue) => `${Math.round(row.start * 1000)}:${Math.round(row.end * 1000)}`

export const subtitleClock = (seconds: number) => new Date(seconds * 1000).toISOString().slice(11, 23)
