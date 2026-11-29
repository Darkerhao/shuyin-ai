import { createRequire } from 'node:module'
import { readFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { pathToFileURL } from 'node:url'
import process from 'node:process'
import { log } from 'node:console'

const root = process.argv[2]
const require = createRequire(join(root, 'engine/package.json'))
const { chromium } = require('playwright-core')
const engine = JSON.parse(readFileSync(join(root, 'engine/package.json'), 'utf8'))
if (engine.version !== '0.7.3') throw new Error('Frametell version mismatch')
const ffmpeg = spawnSync(join(root, 'ffmpeg/ffmpeg.exe'), ['-version'], { windowsHide: true })
if (ffmpeg.error || ffmpeg.status !== 0) throw new Error('FFmpeg failed to start')
const browser = await chromium.launch({ executablePath: join(root, 'browser/chrome-win64/chrome.exe'), headless: true })
try {
  const page = await browser.newPage()
  if (!await page.evaluate(() => !!globalThis.document.createElement('canvas').getContext('webgl2'))) throw new Error('WebGL2 unavailable')
  const themes = JSON.parse(readFileSync(join(root, 'themes.json'), 'utf8'))
  for (const theme of Object.keys(themes)) {
    for (const file of ['style.js', 'style.css']) if (!existsSync(join(root, 'engine/styles', theme === 'classic' ? 'study' : theme, file))) throw new Error(`Missing theme: ${theme}`)
  }
  const fonts = [['lxgw-wenkai-webfont/lxgwwenkai-regular.css', '400 20px "LXGW WenKai"', '中文'], ['@fontsource/caveat/500.css', '500 20px "Caveat"', 'Book'], ['@fontsource/fredoka/500.css', '500 20px "Fredoka"', 'Book'], ['@fontsource/jetbrains-mono/400.css', '400 20px "JetBrains Mono"', '123']]
  // A local document can load file:// font styles without network access.
  await page.goto(pathToFileURL(join(root, 'engine/template/index.html')).href)
  for (const [file, font, sample] of fonts) {
    await page.addStyleTag({ url: pathToFileURL(join(root, 'engine/node_modules', file)).href })
    if (!await page.evaluate(async ([face, text]) => (await globalThis.document.fonts.load(face, text)).length > 0, [font, sample])) throw new Error(`Font unavailable: ${font}`)
  }
  log(JSON.stringify({ node: process.versions.node, browser: browser.version(), engine: engine.version, themes: Object.keys(themes).length, fonts: 'ok', webgl: 'ok' }))
} finally { await browser.close() }
