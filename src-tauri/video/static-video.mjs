import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { drawReadingLayout, readingTrack, layoutCaption, wrapStaticSubtitle } from './reading-layout.mjs';
export { wrapStaticSubtitle };

const width = 1920, height = 1080, fps = 24;

export function staticTimeline(plan, range) {
  const config = plan.staticConfig;
  const subtitle = { textColor: '#ffffff', effectColor: '#000000', style: 'outline', bold: false, ...config?.subtitle };
  if (plan.mode !== 'static' || plan.scenes?.length || plan.imageProviderId || !config
    || !['cover', 'contain'].includes(config.background?.fit)
    || !config.background.assetId || !/^[a-f0-9]{64}$/.test(config.background.sha256)
    || !Number.isInteger(config.subtitle?.fontSize) || config.subtitle.fontSize < 48 || config.subtitle.fontSize > 120
    || !['bottom', 'center'].includes(config.subtitle.position)
    || !['outline', 'shadow', 'box', 'plain'].includes(subtitle.style) || typeof subtitle.bold !== 'boolean'
    || ![subtitle.textColor, subtitle.effectColor].every(color => typeof color === 'string' && /^#[a-f0-9]{6}$/i.test(color))) throw new Error('静态图文配置无效，请重新保存背景与字幕设置。');
  if (!Number.isFinite(plan.duration) || plan.duration <= 0 || !Array.isArray(plan.cues) || !plan.cues.length || plan.cues.length > 10000) throw new Error('静态视频缺少有效的音频时长或字幕。');
  let end = 0;
  for (const [index, cue] of plan.cues.entries()) {
    if (!Number.isFinite(cue.start) || !Number.isFinite(cue.end) || cue.start < end || cue.end <= cue.start
      || cue.end > plan.duration + 0.05 || typeof cue.text !== 'string' || !cue.text.trim()
      || [...cue.text].length > 32 || /\p{Cc}/u.test(cue.text)) throw new Error(`第 ${index + 1} 条字幕的文字或时间码无效。`);
    end = cue.end;
  }
  const from = range?.start ?? 0, to = range?.end ?? plan.duration;
  if (![from, to].every(Number.isFinite) || from < 0 || to > plan.duration || to <= from || (range && to - from > 60)) throw new Error('静态试片时间区间无效。');
  const frames = Math.ceil((to - from) * fps), segments = [];
  let cursor = 0;
  const append = (file, stop) => {
    if (stop > cursor) segments.push({ file, frames: stop - cursor });
    cursor = stop;
  };
  for (const [index, cue] of plan.cues.entries()) {
    if (cue.end <= from || cue.start >= to) continue;
    const start = Math.max(0, Math.min(frames, Math.round((cue.start - from) * fps)));
    const stop = Math.max(start, Math.min(frames, Math.round((cue.end - from) * fps)));
    append('blank.png', start);
    append(`cue-${index}.png`, stop);
  }
  append('blank.png', frames);
  return { frames, segments };
}

// Only the opening and the transition need changing overlays. FFmpeg holds
// the last drawing for the rest of the chapter, including mid-book previews.
function readingTimeline(start, frames, hasChapter) {
  const segments = [];
  const fade = time => Math.max(0, Math.min(1, time / .8));
  for (let frame = 0; frame < frames;) {
    const time = start + frame / fps;
    const progress = Math.max(0, Math.min(1, (time - 5) / 1.5));
    const motion = {
      titleOpacity: fade(time),
      chapterOpacity: fade(time - .38),
      settled: (1 - Math.cos(Math.PI * progress)) / 2,
    };
    let next = frame + 1;
    if (progress === 1) next = frames;
    else if (time < 5 && (hasChapter ? motion.chapterOpacity : motion.titleOpacity) === 1) {
      next = Math.min(frames, Math.ceil((5 - start) * fps));
    }
    segments.push({ file: 'reading-' + frame + '.png', frames: next - frame, motion });
    frame = next;
  }
  return segments;
}

function readingFilters(plan, start) {
  const filters = [];
  let source = '0:v';
  if (plan.staticConfig.background.fit === 'cover') {
    // Subpixel movement toward the right-hand focal point. 'on' starts at 1.
    const move = '(1-cos(PI*(' + start + '+(on-1)/24)/30))/2';
    const left = 'W*0.0225*' + move, right = 'W-W*0.0075*' + move;
    const top = 'H*0.015*' + move, bottom = 'H-H*0.015*' + move;
    filters.push('[0:v]format=yuv420p,perspective=' + [left, top, right, top, left, bottom, right, bottom].join(':') + ':eval=frame[motion]');
    source = 'motion';
  }
  filters.push('[' + source + '][2:v]overlay=0:0[frame]', '[frame][3:v]overlay=0:0[layout]');
  const { x, y, color, width, height } = readingTrack;
  const size = ':s=' + width + 'x' + height + ':r=24';
  filters.push('color=black@0' + size + ',format=rgba[track]', 'color=' + color + size + '[gold]',
    '[track][gold]overlay=x=W*((' + start + '+t+1/24)/' + plan.duration + '-1):format=auto[bar]',
    '[layout][bar]overlay=' + x + ':' + y + '[reading]');
  return filters.join(';') + ';';
}

export async function renderStaticVideo({ plan, range, background, engine, directory, findChrome, encode, report }) {
  const timeline = staticTimeline(plan, range);
  const { coverText } = plan.staticConfig;
  const start = range?.start ?? 0;
  const headings = coverText ? readingTimeline(start, timeline.frames, !!coverText.subtitle.trim()) : [];
  if (!background || !path.isAbsolute(background.path ?? '')) throw new Error('静态背景图尚未冻结。');
  const descriptor = fs.openSync(background.path, 'r');
  let bytes;
  try {
    if (fs.fstatSync(descriptor).size > 15 * 1024 * 1024) throw new Error('背景图超过 15 MB。');
    bytes = fs.readFileSync(descriptor);
  } finally { fs.closeSync(descriptor); }
  const hash = createHash('sha256').update(bytes).digest('hex');
  if (hash !== plan.staticConfig.background.sha256 || hash !== background.sha256) throw new Error('背景图已变化，请重新选择并保存。');
  const mime = bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])) ? 'image/png'
    : bytes[0] === 255 && bytes[1] === 216 ? 'image/jpeg'
      : bytes.toString('ascii', 0, 4) === 'RIFF' && bytes.toString('ascii', 8, 12) === 'WEBP' ? 'image/webp' : null;
  if (!mime) throw new Error('背景图必须是 PNG、JPEG 或 WebP 静态图片。');
  const work = path.join(directory, 'static');
  fs.mkdirSync(work, { recursive: true });
  const { engineModulesDir } = await import(pathToFileURL(path.join(engine, 'tools/project.mjs')));
  const font = path.join(fs.realpathSync(engineModulesDir()), 'lxgw-wenkai-webfont/lxgwwenkai-regular.css');
  if (!fs.existsSync(font)) throw new Error('静态视频缺少霞鹜文楷字体，请修复视频运行环境。');
  fs.writeFileSync(path.join(work, 'index.html'), `<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="${pathToFileURL(font).href.replaceAll('&', '&amp;')}"><canvas width="${width}" height="${height}"></canvas>`);
  const { chromium } = createRequire(path.join(engine, 'package.json'))('playwright-core');
  const browser = await chromium.launch({ executablePath: findChrome(), headless: true, timeout: 30000 });
  const writePng = (file, data) => fs.writeFileSync(path.join(work, file), Buffer.from(data.slice(data.indexOf(',') + 1), 'base64'));
  try {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    await page.goto(pathToFileURL(path.join(work, 'index.html')).href);
    const subtitle = { textColor: '#ffffff', effectColor: '#000000', style: 'outline', bold: false, ...plan.staticConfig.subtitle };
    const fontSpec = `${subtitle.bold ? '700' : '400'} ${subtitle.fontSize}px "LXGW WenKai"`;
    const loaded = await page.evaluate(async ({ fontSpec, sample }) => (await document.fonts.load(fontSpec, sample)).length > 0,
      { fontSpec, sample: [...new Set(plan.cues.flatMap(cue => [...cue.text]))].join('') });
    if (!loaded) throw new Error('静态视频中文字体未加载，未使用系统替代字体导出。');
    writePng('background.png', await page.evaluate(async ({ source, fit }) => {
      const canvas = document.querySelector('canvas'), ctx = canvas.getContext('2d');
      const image = new Image(); image.src = source;
      await image.decode();
      if (!image.naturalWidth || !image.naturalHeight) throw new Error('背景图无法解码。');
      const scale = Math[fit === 'cover' ? 'max' : 'min'](canvas.width / image.naturalWidth, canvas.height / image.naturalHeight);
      const w = image.naturalWidth * scale, h = image.naturalHeight * scale;
      ctx.fillStyle = '#000'; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(image, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
      return canvas.toDataURL('image/png');
    }, { source: `data:${mime};base64,${bytes.toString('base64')}`, fit: plan.staticConfig.background.fit }));
    if (coverText) {
      const drawLayer = async (file, layer, motion) => writePng(file, await page.evaluate(({ draw, coverText, subtitle, track, layer, motion }) => {
        const canvas = document.querySelector('canvas'), ctx = canvas.getContext('2d');
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        const drawLayout = (0, eval)('(' + draw + ')');
        drawLayout(ctx, coverText, subtitle, track, layer, motion);
        return canvas.toDataURL('image/png');
      }, { draw: drawReadingLayout.toString(), coverText, subtitle, track: readingTrack, layer, motion }));
      await drawLayer('frame.png', 'frame');
      for (const { file, motion } of headings) await drawLayer(file, 'heading', motion);
    }
    writePng('blank.png', await page.evaluate(() => {
      const canvas = document.querySelector('canvas'); canvas.getContext('2d').clearRect(0, 0, canvas.width, canvas.height);
      return canvas.toDataURL('image/png');
    }));
    // Measure every cue, even for previews, so a later overflow cannot hide behind a short trial.
    const layouts = await page.evaluate(({ cues, fontSpec, wrap, layout, reading, subtitle }) => {
      const ctx = document.querySelector('canvas').getContext('2d');
      ctx.font = fontSpec;
      const wrapText = (0, eval)('(' + wrap + ')');
      const layoutText = (0, eval)('(' + layout + ')');
      return cues.map(cue => layoutText(cue.text, text => ctx.measureText(text).width, subtitle, reading, wrapText));
    }, { cues: plan.cues, fontSpec, wrap: wrapStaticSubtitle.toString(), layout: layoutCaption.toString(), reading: !!coverText, subtitle });
    const overflow = layouts.findIndex(layout => layout.lines.length > 2);
    if (overflow !== -1) throw new Error(`第 ${overflow + 1} 条字幕超出两行，请减小字号或人工校对字幕。`);
    const files = [...new Set(timeline.segments.map(segment => segment.file).filter(file => file !== 'blank.png'))];
    report('preparing_subtitles', { completed: 0, total: files.length, unit: 'cues' });
    for (const [index, file] of files.entries()) {
      const cue = Number(/^cue-(\d+)\.png$/.exec(file)[1]);
      writePng(file, await page.evaluate(({ lines, center, fontSpec, subtitle, bottom }) => {
        const { fontSize: size, position, style, textColor, effectColor } = subtitle;
        const canvas = document.querySelector('canvas'), ctx = canvas.getContext('2d');
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.font = fontSpec; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
        ctx.shadowColor = 'transparent'; ctx.shadowBlur = 0; ctx.shadowOffsetX = 0; ctx.shadowOffsetY = 0;
        const padding = style === 'box' ? 12 : 0;
        const lineHeight = size * 1.35, blockHeight = lineHeight * lines.length + padding * 2;
        const top = position === 'center' ? (1080 - blockHeight) / 2 : bottom - blockHeight;
        if (style === 'box') {
          const boxWidth = Math.max(...lines.map(text => ctx.measureText(text).width)) + 48;
          ctx.fillStyle = `${effectColor}b8`; ctx.beginPath();
          ctx.roundRect(center - boxWidth / 2, top, boxWidth, blockHeight, 12); ctx.fill();
        }
        ctx.fillStyle = textColor; ctx.strokeStyle = effectColor; ctx.lineWidth = 5; ctx.lineJoin = 'round';
        if (style === 'shadow') { ctx.shadowColor = effectColor; ctx.shadowBlur = 8; ctx.shadowOffsetX = 3; ctx.shadowOffsetY = 3; }
        lines.forEach((text, line) => {
          const y = top + padding + (line + 0.5) * lineHeight;
          if (style === 'outline') ctx.strokeText(text, center, y);
          ctx.fillText(text, center, y);
        });
        return canvas.toDataURL('image/png');
      }, { ...layouts[cue], fontSpec, subtitle, bottom: coverText ? readingTrack.captionBottom : height * .9 }));
      report('preparing_subtitles', { completed: index + 1, total: files.length, unit: 'cues' });
    }
  } finally { await browser.close(); }
  // Relative names keep user paths (including apostrophes) out of ffconcat syntax.
  const sequence = (name, segments) => {
    const list = segments.flatMap(segment => [`file '${segment.file}'`, 'option framerate 24', `duration ${(segment.frames / fps).toFixed(9)}`]);
    list.push("file 'blank.png'", 'option framerate 24');
    const file = path.join(work, name + '.txt');
    fs.writeFileSync(file, list.join('\n') + '\n');
    return ['-f', 'concat', '-safe', '0', '-i', file];
  };
  const video = path.join(work, 'picture.mp4');
  const layout = coverText ? readingFilters(plan, start) : '';
  const source = coverText ? '[reading]' : '[0:v]';
  await encode('rendering_subtitles', ['-nostdin', '-y', '-loglevel', 'error',
    '-loop', '1', '-framerate', '24', '-i', path.join(work, 'background.png'),
    ...sequence('subtitles', timeline.segments),
    ...(coverText ? ['-i', path.join(work, 'frame.png'), ...sequence('reading', headings)] : []),
    '-filter_complex', layout + '[1:v]format=rgba[s];' + source + '[s]overlay=0:0:format=auto,format=yuv420p[v]',
    '-map', '[v]', '-an', '-frames:v', String(timeline.frames), '-r', '24', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '16', '-movflags', '+faststart', video], work);
  return video;
}
