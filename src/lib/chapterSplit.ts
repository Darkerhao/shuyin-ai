import { countChars } from './text'

export const MAX_CHAPTER_TITLE = 200
export const MAX_CHAPTER_CONTENT = 100_000

export interface SplitChapter {
  title: string
  content: string
  chars: number
  tooLong: boolean
}

const markdownHeading = /^#{1,2}\s+(.+?)\s*#*$/
const chineseChapterHeading = /^[ \t\u3000]*(第[一二三四五六七八九十百千万零〇两兩0-9]{1,8}[章节回篇卷部](?:[\s：:·—\-、.].*)?)$/
const standaloneSectionHeading = /^[ \t\u3000]*((?:楔子|序章|序言|引言|前言|导言|尾声|后记|番外)(?:[\s：:·—\-、.].*)?)$/
const englishChapterHeading = /^[ \t\u3000]*(chapter\s+[0-9ivxlcdm]+(?:[\s:.\-—].*)?)$/i
const sentenceEnd = /[。！？!?；;，,]$/

function matchHeading(line: string): string | null {
  const md = markdownHeading.exec(line)
  if (md) {
    const title = md[1]!.trim()
    return title ? title : null
  }
  const trimmed = line.trim()
  if (!trimmed || countChars(trimmed) > 80 || sentenceEnd.test(trimmed)) return null
  for (const pattern of [chineseChapterHeading, standaloneSectionHeading, englishChapterHeading]) {
    const matched = pattern.exec(line)
    if (matched) return matched[1]!.trim()
  }
  return null
}

function clampTitle(title: string): string {
  const clean = title.trim()
  if (countChars(clean) <= MAX_CHAPTER_TITLE) return clean
  return Array.from(clean).slice(0, MAX_CHAPTER_TITLE).join('')
}

/**
 * Splits a full book text or Markdown file into chapters using common Chinese, English,
 * and Markdown (`#` / `##`) chapter headings. Returns an empty array if no headings match.
 */
export function splitChaptersFromText(raw: string): SplitChapter[] {
  const normalized = raw.replace(/^\uFEFF/, '').replace(/\r\n/g, '\n').replace(/\r/g, '\n')
  const lines = normalized.split('\n')
  const sections: { title: string; lines: string[] }[] = []
  const preface: string[] = []
  let current: { title: string; lines: string[] } | null = null

  for (const line of lines) {
    const heading = matchHeading(line)
    if (heading) {
      current = { title: clampTitle(heading), lines: [] }
      sections.push(current)
    } else if (current) {
      current.lines.push(line)
    } else {
      preface.push(line)
    }
  }

  if (sections.length === 0) return []

  const results: SplitChapter[] = []
  const prefaceContent = preface.join('\n').trim()
  if (prefaceContent) {
    const chars = countChars(prefaceContent)
    results.push({ title: '开篇', content: prefaceContent, chars, tooLong: chars > MAX_CHAPTER_CONTENT })
  }

  for (const section of sections) {
    const content = section.lines.join('\n').trim()
    if (!content) continue
    const chars = countChars(content)
    results.push({ title: section.title, content, chars, tooLong: chars > MAX_CHAPTER_CONTENT })
  }

  return results
}
