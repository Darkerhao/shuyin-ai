import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { Buffer } from 'node:buffer';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { URL, fileURLToPath } from 'node:url';
import { staticTimeline, wrapStaticSubtitle } from '../src-tauri/video/static-video.mjs';
import { layoutCaption, readingTrack } from '../src-tauri/video/reading-layout.mjs';
import { inspectRuntime } from '../src-tauri/video/runtime.mjs';

const plan = {
  mode: 'static', title: '静态字幕', duration: 6, scenes: [],
  staticConfig: { background: { assetId: 'image', sha256: 'a'.repeat(64), fit: 'cover' }, subtitle: { fontSize: 72, position: 'bottom' } },
  cues: [{ start: 0.5, end: 2, text: '第一句静态字幕' }, { start: 3, end: 4.5, text: '第二句字幕' }],
};

test('static timeline preserves opening, inter-cue and trailing blank intervals without scenes', () => {
  assert.deepEqual(staticTimeline(plan), { frames: 144, segments: [
    { file: 'blank.png', frames: 12 }, { file: 'cue-0.png', frames: 36 },
    { file: 'blank.png', frames: 24 }, { file: 'cue-1.png', frames: 36 }, { file: 'blank.png', frames: 36 },
  ] });
  assert.deepEqual(staticTimeline(plan, { start: 1, end: 3.5 }), { frames: 60, segments: [
    { file: 'cue-0.png', frames: 24 }, { file: 'blank.png', frames: 24 }, { file: 'cue-1.png', frames: 12 },
  ] });
});

test('static timeline quantizes absolute cue boundaries so millisecond durations do not accumulate drift', () => {
  const cues = Array.from({ length: 1000 }, (_, i) => ({ start: i * 0.073, end: (i + 1) * 0.073, text: '字幕' }));
  const result = staticTimeline({ ...plan, duration: 73, cues });
  assert.equal(result.segments.reduce((total, segment) => total + segment.frames, 0), 73 * 24);
  assert(result.segments.every(segment => segment.frames > 0));
  assert.equal(result.frames, 73 * 24);
});

test('static validation rejects missing images, animated scenes, overlapping cues and invalid styles', () => {
  for (const change of [
    { staticConfig: undefined }, { scenes: [{}] }, { imageProviderId: 'image-provider' },
    { staticConfig: { ...plan.staticConfig, subtitle: { fontSize: 121, position: 'bottom' } } },
    { cues: [{ start: 0, end: 3, text: '一' }, { start: 2, end: 4, text: '二' }] },
    { cues: [{ start: 0, end: 3, text: '长'.repeat(33) }] },
  ]) assert.throws(() => staticTimeline({ ...plan, ...change }));
  assert.throws(() => staticTimeline(plan, { start: 5, end: 7 }), /区间/);
});

test('subtitle wrapping keeps all characters and punctuation without shrinking the requested size', () => {
  const measure = value => [...value].length * 72;
  assert.deepEqual(wrapStaticSubtitle('一二三四，五六', measure, 4 * 72), ['一二三', '四，五六']);
  assert.deepEqual(wrapStaticSubtitle('一二三（四五六', measure, 4 * 72), ['一二三', '（四五六']);
  assert.deepEqual(wrapStaticSubtitle('这一期，我们一起读《士兵突击》中的第二章。', measure, 19 * 72), ['这一期，我们一起读', '《士兵突击》中的第二章。']);
  for (const text of ['中文 English 混排', '很长的字幕应该换行而不是删除原始文字或者缩小字号']) {
    const lines = wrapStaticSubtitle(text, measure, 8 * 72);
    assert.equal(lines.join(''), text);
    assert(lines.every(line => measure(line) <= 8 * 72));
  }
});

test('reading layout reserves the right side for the subject when two full-size lines fit', () => {
  const measure = value => [...value].length * 90;
  const center = { position: 'center', style: 'outline' };
  const short = '许三多说，去当兵就能躲开父亲的打骂。';
  const compact = layoutCaption(short, measure, center, true, wrapStaticSubtitle);
  assert.equal(compact.lines.join(''), short);
  assert.equal(compact.center, 640);
  assert.equal(compact.lines.length, 2);
  const long = '读'.repeat(30);
  const full = layoutCaption(long, measure, center, true, wrapStaticSubtitle);
  assert.equal(full.center, 960);
  assert.equal(full.lines.join(''), long);
  assert.equal(full.lines.length, 2);
  assert.equal(layoutCaption(short, measure, center, false, wrapStaticSubtitle).center, 960);
});

test('subtitle appearance rejects malformed colors, unsupported styles and non-boolean weight', () => {
  for (const change of [{ textColor: '#fff' }, { effectColor: 'red' }, { textColor: null }, { style: 'glow' }, { bold: 'true' }]) {
    assert.throws(() => staticTimeline({ ...plan, staticConfig: { ...plan.staticConfig, subtitle: { ...plan.staticConfig.subtitle, ...change } } }), /配置无效/);
  }
  for (const style of ['outline', 'shadow', 'box', 'plain']) {
    assert.equal(staticTimeline({ ...plan, staticConfig: { ...plan.staticConfig, subtitle: { ...plan.staticConfig.subtitle, style, textColor: '#FFD166', effectColor: '#123456', bold: true } } }).frames, 144);
  }
});

const engine = process.env.SHUYIN_TEST_FRAMETELL;
const ffmpeg = process.env.SHUYIN_TEST_FFMPEG;
test('real static render preserves fixed background, cue gaps, preview timing and original audio', { skip: !engine || !ffmpeg, timeout: 180000 }, async t => {
  const directory = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "shuyin-静态-'字幕-")));
  t.after(() => fs.rmSync(directory, { recursive: true }));
  const command = (args, binary = ffmpeg, encoding = 'utf8') => {
    const result = spawnSync(binary, args, { encoding, windowsHide: true, timeout: 90000, maxBuffer: 8 * 1024 * 1024 });
    assert.equal(result.status, 0, result.error?.message || result.stderr?.toString());
    return result;
  };
  const image = path.join(directory, '背景.png'), audio = path.join(directory, '旁白.wav');
  command(['-v', 'error', '-f', 'lavfi', '-i', 'color=c=0x203050:s=1920x1080', '-frames:v', '1', image]);
  command(['-v', 'error', '-f', 'lavfi', '-i', 'sine=frequency=330:sample_rate=48000:duration=8', audio]);
  const sha256 = createHash('sha256').update(fs.readFileSync(image)).digest('hex');
  const sourceHash = createHash('sha256').update(fs.readFileSync(audio)).digest('hex');
  const inputPlan = { ...plan, duration: 8, staticConfig: { ...plan.staticConfig, background: { ...plan.staticConfig.background, sha256 } } };
  const script = fileURLToPath(new URL('../src-tauri/video/render.mjs', import.meta.url));
  const render = (name, range, configuredPlan = inputPlan) => {
    const output = path.join(directory, name); fs.mkdirSync(output);
    const input = { action: range ? 'preview' : 'render', engineRoot: engine, audioPath: audio, plan: configuredPlan, background: { path: image, sha256 }, ...(range ? { window: range, signature: 'static-fixture' } : {}) };
    fs.writeFileSync(path.join(output, 'input.json'), JSON.stringify(input));
    command([script, path.join(output, 'input.json'), path.join(output, 'output.json')], process.execPath);
    const metadata = JSON.parse(fs.readFileSync(path.join(output, 'output.json'), 'utf8'));
    assert.equal(metadata.width, 1920); assert.equal(metadata.height, 1080);
    assert(Math.abs(metadata.duration - (range ? range.end - range.start : configuredPlan.duration)) < 0.2);
    return { output, metadata };
  };
  const full = render('完整片');
  const preview = render('试片', { start: 1, end: 3.5 });
  assert.deepEqual(preview.metadata.preview, { start: 1, end: 3.5, signature: 'static-fixture', scenes: [] });
  const frames = output => command(['-v', 'error', '-i', path.join(output, 'video.mp4'), '-vf', 'crop=1920:400:0:680,scale=384:80', '-pix_fmt', 'gray', '-f', 'rawvideo', '-'], ffmpeg, null).stdout;
  const present = (data, time) => {
    const size = 384 * 80, frame = data.subarray(Math.round(time * 24) * size, (Math.round(time * 24) + 1) * size);
    return [...frame].filter(value => value > 210).length > 20;
  };
  const fullFrames = frames(full.output), previewFrames = frames(preview.output);
  for (const [time, expected] of [[0, false], [0.5, true], [1.5, true], [2, false], [2.5, false], [3, true], [4.5, false], [5.8, false]]) assert.equal(present(fullFrames, time), expected, `caption at ${time}s`);
  for (const [time, expected] of [[0, true], [1, false], [2, true]]) assert.equal(present(previewFrames, time), expected, `preview caption at ${time}s`);
  const top = command(['-v', 'error', '-i', path.join(full.output, 'video.mp4'), '-vf', 'crop=1920:400:0:0,scale=24:5', '-pix_fmt', 'gray', '-f', 'rawvideo', '-'], ffmpeg, null).stdout;
  const first = top.subarray(0, 120);
  for (let offset = 120; offset < top.length; offset += 120) assert.deepEqual(top.subarray(offset, offset + 120), first, 'Background does not move between frames.');
  assert.equal(createHash('sha256').update(fs.readFileSync(audio)).digest('hex'), sourceHash);
  const coverText = { title: '许三多离家\n却想回家', subtitle: '第二章', brand: '甲子 · 读书', bookLabel: '士兵突击', footer: '深度解读' };
  const reading = { ...inputPlan, staticConfig: { ...inputPlan.staticConfig, coverText } };
  const book = render('蓝金成片', null, reading);
  const clip = render('蓝金试片', { start: 5.75, end: 7.5 }, reading);
  const brightPixels = (result, at, crop, threshold = 175) => {
    const pixels = command(['-v', 'error', '-ss', String(at), '-i', path.join(result.output, 'video.mp4'), '-frames:v', '1',
      '-vf', 'crop=' + crop, '-pix_fmt', 'gray', '-f', 'rawvideo', '-'], ffmpeg, null).stdout;
    return pixels.filter(value => value > threshold).length;
  };
  const titleArea = '880:430:100:170';
  assert.equal(brightPixels(book, 0, titleArea), 0);
  const opening = brightPixels(book, 4, titleArea);
  const transition = brightPixels(book, 5.75, titleArea);
  const body = brightPixels(book, 7, titleArea);
  assert(opening > 10000 && opening > transition && transition > body && body > opening * .35);
  assert(Math.abs(brightPixels(clip, 0, titleArea) / transition - 1) < .05);
  assert(Math.abs(brightPixels(clip, 1.25, titleArea) / body - 1) < .05);
  for (const time of [0, 5.75, 7]) {
    assert(brightPixels(book, time, '240:80:1580:40') > 100, 'Book label stays visible');
    assert.equal(brightPixels(book, time, '160:56:110:1000'), 0, 'Legacy footer is omitted');
  }
  const { width, height, x, y } = readingTrack;
  const progress = (result, at) => brightPixels(result, at, [width, height, x, y].join(':'), 145) / (width * height);
  assert(progress(book, 0) < .02);
  assert(Math.abs(progress(book, 4) - .5) < .02);
  assert(Math.abs(progress(clip, 0) - 5.75 / reading.duration) < .02);
  assert(progress(book, 7.95) > .97);
  const styleHashes = new Set();
  for (const style of ['outline', 'shadow', 'box', 'plain']) {
    const styled = render(`样式-${style}`, { start: 0.5, end: 1.5 }, { ...inputPlan, staticConfig: { ...inputPlan.staticConfig,
      subtitle: { fontSize: 96, position: 'center', textColor: '#ffd166', effectColor: '#123456', style, bold: true },
    } });
    const pixels = command(['-v', 'error', '-i', path.join(styled.output, 'video.mp4'), '-frames:v', '1', '-pix_fmt', 'rgb24', '-f', 'rawvideo', '-'], ffmpeg, null).stdout;
    let yellow = 0;
    for (let i = 0; i < pixels.length; i += 3) if (pixels[i] > 230 && pixels[i + 1] > 175 && pixels[i + 1] < 235 && pixels[i + 2] < 140) yellow++;
    assert(yellow > 500, `${style} must encode the selected yellow text`);
    styleHashes.add(createHash('sha256').update(pixels).digest('hex'));
  }
  assert.equal(styleHashes.size, 4, 'All four subtitle effects produce different encoded frames.');
  const overflow = path.join(directory, '超出两行'); fs.mkdirSync(overflow);
  const overflowPlan = { ...inputPlan, staticConfig: { ...inputPlan.staticConfig, subtitle: { fontSize: 120, position: 'center' } }, cues: [inputPlan.cues[0], { ...inputPlan.cues[1], text: '大'.repeat(32) }] };
  fs.writeFileSync(path.join(overflow, 'input.json'), JSON.stringify({ action: 'preview', window: { start: 0, end: 1 }, signature: 'overflow', engineRoot: engine, audioPath: audio, plan: overflowPlan, background: { path: image, sha256 } }));
  const rejected = spawnSync(process.execPath, [script, path.join(overflow, 'input.json'), path.join(overflow, 'output.json')], { encoding: 'utf8', windowsHide: true, timeout: 30000 });
  assert.equal(rejected.status, 1);
  assert.match(rejected.stderr, /第 2 条字幕超出两行/);
  assert.equal(fs.existsSync(path.join(overflow, 'video.mp4')), false, 'A short preview must also reject overflow outside its time window.');
  const report = await inspectRuntime(engine, directory, 'static');
  assert(report.every(item => item.status === 'ok'), JSON.stringify(report));
  assert.match(report.find(item => item.id === 'browser').detail, /无需 WebGL2/);
  assert.equal(fs.existsSync(path.join(full.output, 'episode')), false, 'Static video never creates a Frametell animation project.');
  assert(Buffer.isBuffer(fullFrames));
});
