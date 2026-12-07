import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { assertNodeRuntime, enginePackage, videoStyle, readVideoStyle, sceneKits, videoBrowserArgs } from './runtime.mjs';
import { renderStaticVideo } from './static-video.mjs';
export { assertNodeRuntime } from './runtime.mjs';

const catalog = JSON.parse(fs.readFileSync(new URL('./visual-catalog.json', import.meta.url), 'utf8'));
const visuals = ['ink-painting.js', 'scene-kits.js', 'illustrations.js'].map(file => fs.readFileSync(new URL('./' + file, import.meta.url), 'utf8')).join('\n');

// The model selects trusted drawings and subtitle anchors; it never supplies code.
export function buildEpisode(plan, range, images = {}) {
  const shortText = (value, limit) => typeof value === 'string' && value.trim() && [...value].length <= limit && !/[\p{Cc}{}*`]/u.test(value);
  const theme = plan.theme ?? 'classic';
  const style = videoStyle(theme);
  let next = 0;
  for (const scene of plan.scenes) {
    const { environment = 'plain', framing = 'reference' } = scene;
    if (Object.keys(scene).some(key => !['first', 'last', 'title', 'kind', 'labels', 'beats', 'environment', 'framing', 'image', 'painting'].includes(key))) throw new Error('Unknown scene field.');
    if (scene.painting) {
      const painting = scene.painting;
      if (theme !== 'ink' || !scene.image || scene.beats?.length
        || typeof painting.description !== 'string' || [...painting.description.trim()].length < 80 || [...painting.description].length > 1200
        || !['static', 'push_in', 'pull_out', 'pan_left', 'pan_right'].includes(painting.motion)
        || Object.keys(painting).some(key => !['description', 'motion', 'taskId'].includes(key))) throw new Error('Invalid or unfinished ink painting.');
      if (!images[scene.image.assetId]?.dataUri) throw new Error('A detailed ink painting must be embedded from the host-verified local image.');
    }
    if (plan.imageProviderId && !scene.painting) throw new Error('Detailed ink video requires a painting for every scene.');
    if (!Object.hasOwn(catalog.environments, environment)) throw new Error('Unknown scene environment.');
    if (!Object.hasOwn(catalog.framings, framing)) throw new Error('Unknown scene framing.');
    if (!scene.beats?.length && !scene.image) throw new Error('旧版文字图解分镜：请保留字幕并重新生成分镜，升级为同款手绘动画。');
    if (!Object.hasOwn(catalog.kinds, scene.kind)) throw new Error('Unknown scene kind.');
    if (!shortText(scene.title, catalog.limits.titleChars) || scene.labels?.length) throw new Error('Invalid scene title or legacy labels.');
    if (!Number.isInteger(scene.first) || scene.first !== next || !Number.isInteger(scene.last) || scene.last < scene.first || scene.last >= plan.cues.length || scene.last - scene.first >= catalog.limits.maxSceneCues) throw new Error('Invalid scene cue coverage.');
    if ((scene.beats?.length ?? 0) > catalog.limits.maxBeats) throw new Error('A scene supports at most three objects.');
    if (scene.image) {
      const im = scene.image, frozen = images[im.assetId];
      const text = (v, n) => typeof v === 'string' && v.trim() && [...v].length <= n && !/[\p{Cc}]/u.test(v.replaceAll('\n', ''));
      if (Object.keys(im).some(k => !['assetId', 'source', 'rights', 'creator', 'fit', 'x', 'y', 'sha256'].includes(k))
        || !text(im.assetId, 128) || !text(im.source, 1000) || !text(im.rights, 1000) || (im.creator && !text(im.creator, 200))
        || !['contain', 'cover'].includes(im.fit) || !Number.isFinite(im.x) || !Number.isFinite(im.y) || im.x < 0 || im.x > 1 || im.y < 0 || im.y > 1
        || scene.beats?.length || !frozen || !/^[a-f0-9]{64}$/.test(im.sha256) || im.sha256 !== frozen.sha256
        || !new RegExp('^assets/' + im.sha256 + '\\.(png|jpg|webp)$').test(frozen.src)) throw new Error('Invalid or missing frozen scene image.');
    }
    let previous = scene.first;
    for (const beat of scene.beats ?? []) {
      if (!Object.hasOwn(catalog.objects, beat.object) && !Object.hasOwn(sceneKits[theme]?.objects ?? {}, beat.object)) throw new Error('Unknown drawing object for this video theme.');
      if (sceneKits[theme]?.webgl && !Object.hasOwn(catalog.objects, beat.object) && !['draw', 'check', 'cross'].includes(beat.action ?? 'draw')) throw new Error('Unknown action for a native 3D subject.');
      if (!Object.hasOwn(catalog.actions, beat.action ?? 'draw')) throw new Error('Unknown drawing action.');
      if (!shortText(beat.label, catalog.limits.labelChars)) throw new Error('Invalid object label.');
      if (!Number.isInteger(beat.cue) || beat.cue < previous || beat.cue > scene.last) throw new Error('Invalid object cue anchor.');
      previous = beat.cue;
    }
    if (theme === 'globe' && (scene.beats ?? []).filter(beat => beat.object === 'world_globe').length > 1) throw new Error('A scene supports only one native globe.');
    if (theme === 'exploded') {
      const products = (scene.beats ?? []).filter(beat => Object.hasOwn(sceneKits.exploded.objects, beat.object));
      if (products.some((beat, i) => i > 0 && beat.cue === products[i - 1].cue)) throw new Error('Native products must have separate cue anchors.');
    }
    next = scene.last + 1;
  }
  if (!plan.scenes.length || next !== plan.cues.length) throw new Error('Incomplete scene cue coverage.');
  if (range && (!Number.isFinite(range.start) || !Number.isFinite(range.end) || range.start < 0 || range.end <= range.start || range.end > plan.duration || range.end - range.start > 60 || !plan.scenes.some((s, i) => (i === 0 ? 0 : plan.cues[s.first].start) === range.start))) throw new Error('Invalid preview window: choose a scene boundary and at most 60 seconds.');
  const from = range?.start ?? 0, to = range?.end ?? plan.duration;
  const pages = plan.scenes.map((scene, index) => {
    const start = index === 0 ? 0 : plan.cues[scene.first].start;
    const end = index + 1 === plan.scenes.length ? plan.duration : plan.cues[plan.scenes[index + 1].first].start;
    return {
      id: `p${String(index + 1).padStart(4, '0')}`, index, title: scene.title, kind: scene.kind, theme,
      environment: scene.environment ?? 'plain', framing: scene.framing ?? 'reference', ...(scene.painting ? { painting: scene.painting } : {}),
      // Keep the full drawing clock even when the preview ends before this scene does.
      drawDuration: end - start, ...(scene.image ? { image: { ...scene.image, src: scene.painting ? `ink-image:${scene.image.assetId}` : images[scene.image.assetId].src, at: plan.cues[scene.first].start - start } } : {}), beats: (scene.beats ?? []).map(b => ({ ...b, at: plan.cues[b.cue].start - start })),
      start: start - from, end: Math.min(end, to) - from,
      cues: plan.cues.slice(scene.first, scene.last + 1).map((c, offset) => ({ id: scene.first + offset, t: c.text, start: c.start - from, end: (range ? Math.min(c.end, to) : c.end) - from })).filter(c => c.start < to - from && c.end > 0),
    };
  }).filter(p => p.start >= 0 && p.start < to - from).map((p, index) => ({ ...p, sourceIndex: p.index, index }));
  const inkImages = Object.fromEntries(plan.scenes.filter(scene => scene.painting).map(scene => [scene.image.assetId, images[scene.image.assetId].dataUri]).filter(([,uri]) => !!uri));
  const kit = sceneKits[theme];
  const data = { META: { title: plan.title, name: 'film', lang: 'zh', style, theme, ...(kit?.webgl ? { vendor: ['three'], webgl: true } : {}), extras: ['timeline.js', ...(kit ? [`engine/styles/${style}/kit.js`] : []), 'illustrations.js'], fadeDelay: 0, fadeOut: 0, pageMotion: false }, PAGES: pages, INK_IMAGES: inkImages, duration: to - from };
  const script = `(function(root) {
root.SCRIPT = ${JSON.stringify(data)};
root.applyVideoTimeline = function() {
  root.TIMING.layout = function() {
    return { duration: root.SCRIPT.duration, gap: 0,
      pages: root.SCRIPT.PAGES.map(p => ({ ...p, speechEnd: p.cues.at(-1)?.end ?? p.end,
        cues: p.cues.map(c => ({ id: c.id, text: c.t, sub: c.t, start: c.start, end: c.end, dur: c.end-c.start, hold: 0 })) })) };
  };
};
if (root.TIMING) root.applyVideoTimeline();
})(typeof window === 'undefined' ? globalThis : window);`;
  return { script, pages, visuals };
}

// Only the host resolves asset IDs to bounded, frozen local files. No path comes from the plan.
export function freezeImages(plan, files, episode) {
  const images = {}, inkAssets = new Set(plan.scenes.filter(scene => scene.painting && scene.image).map(scene => scene.image.assetId));
  for (const scene of plan.scenes) {
    if (!scene.image || Object.hasOwn(images, scene.image.assetId)) continue;
    const image = scene.image, file = files?.[image.assetId];
    if (!file || !path.isAbsolute(file.path ?? '') || !['png', 'jpg', 'webp'].includes(file.extension)) throw new Error('Missing frozen scene image.');
    const input = fs.openSync(file.path, 'r');
    let bytes;
    try {
      if (fs.fstatSync(input).size > 15 * 1024 * 1024) throw new Error('Scene image exceeds 15 MB.');
      bytes = fs.readFileSync(input);
    } finally { fs.closeSync(input); }
    const hash = createHash('sha256').update(bytes).digest('hex');
    if (hash !== image.sha256 || hash !== file.sha256) throw new Error('Scene image changed after confirmation.');
    const src = `assets/${hash}.${file.extension}`;
    fs.mkdirSync(path.join(episode, 'assets'), { recursive: true });
    fs.writeFileSync(path.join(episode, src), bytes);
    const mime = file.extension === 'jpg' ? 'image/jpeg' : `image/${file.extension}`;
    images[image.assetId] = { src, sha256: hash, ...(inkAssets.has(image.assetId) ? { dataUri: `data:${mime};base64,${bytes.toString('base64')}` } : {}) };
  }
  return images;
}

// FFmpeg seals mdat and appends moov when a fragment finishes. The engine only
// renames fragments after a whole worker group finishes, so size alone is not progress.
function finalizedFragment(file, startedAt) {
  let descriptor;
  try {
    descriptor = fs.openSync(file, 'r');
    const metadata = fs.fstatSync(descriptor);
    if (metadata.mtimeMs < startedAt) return false;
    const length = metadata.size;
    const header = Buffer.alloc(16);
    for (let offset = 0; offset + 8 <= length;) {
      if (fs.readSync(descriptor, header, 0, 8, offset) !== 8) return false;
      let size = header.readUInt32BE(0);
      if (size === 1) {
        if (fs.readSync(descriptor, header, 8, 8, offset + 8) !== 8) return false;
        size = Number(header.readBigUInt64BE(8));
        if (size < 16) return false;
      }
      if (size < 8 || offset + size > length) return false;
      if (header.toString('ascii', 4, 8) === 'moov') return true;
      offset += size;
    }
    return false;
  } catch { return false; }
  finally { if (descriptor !== undefined) fs.closeSync(descriptor); }
}

export function measureRenderProgress(segments, directory, startedAt) {
  let completed = 0, total = 0;
  for (const segment of segments) {
    const frames = segment.b - segment.a;
    total += frames;
    const file = path.join(directory, segment.file);
    if (fs.existsSync(file) || finalizedFragment(file + '.part.mp4', startedAt)) completed += frames;
  }
  return { completed, total };
}

export function measureSubtitleProgress(directory, total, startedAt) {
  try {
    const completed = fs.readdirSync(directory).filter(file => /^cue-\d+\.png$/.test(file) && fs.statSync(path.join(directory, file)).mtimeMs >= startedAt).length;
    return { completed: Math.min(completed, total), total };
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
    return { completed: 0, total };
  }
}

export function encodingProgress(total, report) {
  let completed = 0, speed;
  return line => {
    const [key, raw] = line.split('=');
    const value = raw?.trim();
    if (key === 'out_time_us' && Number.isFinite(Number(value))) completed = Math.min(total, Math.max(completed, Number(value) / 1e6));
    if (key === 'speed') {
      const measured = /^(\d+(?:\.\d+)?)x$/.exec(value ?? '');
      speed = measured && Number(measured[1]) > 0 ? Number(measured[1]) : undefined;
    }
    if (key === 'progress') report({ completed, total, unit: 'seconds', speed });
  };
}

export function writeProgress(file, progress) {
  const temporary = file + '.tmp';
  fs.writeFileSync(temporary, JSON.stringify(progress));
  try { fs.renameSync(temporary, file); }
  catch (error) {
    // A Windows sharing conflict may hold the previous snapshot; let the next report replace it.
    if (process.platform !== 'win32' || !['EPERM', 'EBUSY'].includes(error.code)) throw error;
  }
}

function run(executable, args, cwd, onLine, onErrorLine) {
  return new Promise((resolve, reject) => {
    const child = spawn(executable, args, { cwd, stdio: ['ignore', onLine ? 'pipe' : 'inherit', onErrorLine ? 'pipe' : 'inherit'], windowsHide: true });
    if (onLine) {
      createInterface({ input: child.stdout }).on('line', onLine);
    }
    if (onErrorLine) createInterface({ input: child.stderr }).on('line', onErrorLine);
    child.on('error', reject);
    child.on('close', code => code === 0 ? resolve() : reject(new Error(`Render process exited ${code}`)));
  });
}

const audioFormat = 'aformat=sample_rates=48000:channel_layouts=stereo,asetpts=PTS-STARTPTS';
// The extra 0.5 dB leaves room for AAC; the encoded track is also measured below.
const audioTarget = 'loudnorm=I=-16:TP=-2:LRA=11';

async function measureAudio(ffmpeg, audio, duration, phase, report) {
  let analysis = '';
  report(phase, { completed: 0, total: duration, unit: 'seconds' });
  try {
    await run(ffmpeg, ['-hide_banner', '-progress', 'pipe:1', '-stats_period', '1', '-nostats', '-nostdin',
      '-protocol_whitelist', 'file,pipe', '-i', audio, '-map', '0:a:0', '-af', `${audioFormat},${audioTarget}:print_format=json`, '-f', 'null', '-'],
    path.dirname(audio), encodingProgress(duration, counts => report(phase, counts)), line => { analysis = (analysis + line + '\n').slice(-8192); });
  } catch (error) { throw new Error(`无法测量原音频响度：${error.message}\n${analysis.slice(-1500)}`); }
  const json = /\{[^{}]*"input_i"[^{}]*\}/s.exec(analysis)?.[0];
  if (!json) throw new Error('无法读取音频响度测量结果。');
  const stats = JSON.parse(json);
  if (!(stats.input_i === '-inf' && stats.input_tp === '-inf')) {
    const keys = ['input_i', 'input_tp', 'input_lra', 'input_thresh', 'target_offset'];
    if (!keys.every(key => typeof stats[key] === 'string' && stats[key].trim() && Number.isFinite(Number(stats[key])))) {
      throw new Error('音频没有有效的响度测量结果，请检查音频文件。');
    }
  }
  return stats;
}

function audioNormalization(stats) {
  return stats.input_i === '-inf' ? 'anull'
    : `${audioTarget}:measured_I=${Number(stats.input_i)}:measured_TP=${Number(stats.input_tp)}:measured_LRA=${Number(stats.input_lra)}:measured_thresh=${Number(stats.input_thresh)}:offset=${Number(stats.target_offset)}:linear=true`;
}

// Prepare the complete mix before cutting a preview, so music timing and fades
// are identical in a trial clip and the corresponding part of the final video.
export async function muxVideoAudio(ffmpeg, input, report) {
  const music = input.backgroundMusic;
  if (!music) return muxNormalizedVideoAudio(ffmpeg, input, report);
  if (fs.existsSync(input.output)) throw new Error('输出视频已存在，请使用新的任务目录；已有成片未修改。');
  if (!path.isAbsolute(music.path ?? '') || !Number.isFinite(music.duration) || music.duration <= 0
    || !Number.isFinite(music.volume) || music.volume < 0 || music.volume > 0.5) throw new Error('背景音乐文件、时长或音量无效。');
  const directory = fs.mkdtempSync(path.join(path.dirname(input.output), 'music-mix-'));
  const loop = path.join(directory, 'music.wav'), mixed = path.join(directory, 'mixed.wav');
  try {
    const voiceStats = await measureAudio(ffmpeg, input.audio, input.duration, 'measuring_audio', report);
    const musicStats = await measureAudio(ffmpeg, music.path, music.duration, 'measuring_music', report);
    let loopDuration = 0;
    await run(ffmpeg, ['-nostdin', '-n', '-v', 'error', '-progress', 'pipe:1', '-protocol_whitelist', 'file,pipe', '-i', music.path,
      '-map', '0:a:0', '-af', `${audioFormat},${audioNormalization(musicStats)},aresample=48000`, '-ar', '48000', '-c:a', 'pcm_f32le', '-rf64', 'auto', loop], directory,
    line => { if (line.startsWith('out_time_us=')) loopDuration = Number(line.slice(12)) / 1e6; });
    if (!Number.isFinite(loopDuration) || loopDuration <= 0) throw new Error('背景音乐没有可解码的音频。');
    const fade = Math.min(2, input.duration / 2), join = Math.min(0.3, loopDuration / 4);
    // A short fade on each loop boundary softens tracks that do not loop naturally.
    const envelope = `volume='${music.volume}*min(1,min(mod(t,${loopDuration})/${join},(${loopDuration}-mod(t,${loopDuration}))/${join}))':eval=frame`;
    const filter = `[0:a:0]${audioFormat},${audioNormalization(voiceStats)},aresample=48000[voice];`
      + `[1:a:0]${audioFormat},${envelope},afade=t=in:d=${fade},afade=t=out:st=${input.duration - fade}:d=${fade}[music];`
      + '[voice][music]amix=inputs=2:duration=first:dropout_transition=0:normalize=0[mix]';
    report('mixing_music', { completed: 0, total: input.duration, unit: 'seconds' });
    await run(ffmpeg, ['-nostdin', '-n', '-v', 'error', '-progress', 'pipe:1',
      '-protocol_whitelist', 'file,pipe', '-i', input.audio, '-stream_loop', '-1', '-protocol_whitelist', 'file,pipe', '-i', loop,
      '-filter_complex', filter, '-map', '[mix]', '-t', String(input.duration), '-ar', '48000', '-c:a', 'pcm_f32le', '-rf64', 'auto', mixed], directory,
    encodingProgress(input.duration, counts => report('mixing_music', counts)));
    await muxNormalizedVideoAudio(ffmpeg, { ...input, audio: mixed }, report);
  } finally {
    for (const file of [loop, mixed]) if (fs.existsSync(file)) fs.unlinkSync(file);
    fs.rmdirSync(directory);
  }
}

async function muxNormalizedVideoAudio(ffmpeg, { video, audio, output, duration, range }, report) {
  if (fs.existsSync(output)) throw new Error('输出视频已存在，请使用新的任务目录；已有成片未修改。');
  // Always normalize and check the full source before cutting a preview. Both
  // paths then copy the same AAC packets, including any peak correction.
  const stats = await measureAudio(ffmpeg, audio, duration, 'measuring_audio', report);
  const normalization = audioNormalization(stats);
  const directory = fs.mkdtempSync(path.join(path.dirname(output), 'normalized-audio-'));
  const tracks = [path.join(directory, 'audio.m4a'), path.join(directory, 'corrected.m4a')];
  try {
    let track, gain = 0;
    for (let attempt = 0; attempt < tracks.length; attempt++) {
      track = tracks[attempt];
      report('normalizing_audio', { completed: 0, total: duration, unit: 'seconds' });
      await run(ffmpeg, ['-progress', 'pipe:1', '-stats_period', '1', '-nostats', '-nostdin', '-n', '-loglevel', 'error',
        '-protocol_whitelist', 'file,pipe', '-i', audio, '-map', '0:a:0', '-af', `${audioFormat},${normalization},aresample=48000,volume=${gain}dB`,
        '-ar', '48000', '-c:a', 'aac', '-b:a', '192k', track], directory,
      encodingProgress(duration, counts => report('normalizing_audio', counts)));
      const checked = await measureAudio(ffmpeg, track, duration, 'checking_audio', report);
      if (checked.input_tp === '-inf' || Number(checked.input_tp) <= -1.5) break;
      if (attempt === tracks.length - 1) throw new Error('音轨编码后的峰值仍过高，请检查原音频；已保存的字幕与分镜保留。');
      // Re-encode from the source once, never repeatedly encode the lossy track.
      gain = -1.5 - Number(checked.input_tp) - 0.2;
    }
    const clipDuration = range ? range.end - range.start : duration;
    report('muxing_audio', { completed: 0, total: clipDuration, unit: 'seconds' });
    await run(ffmpeg, ['-progress', 'pipe:1', '-stats_period', '1', '-nostats', '-nostdin', '-n', '-loglevel', 'error',
      '-protocol_whitelist', 'file,pipe', '-i', video,
      ...(range ? ['-ss', String(range.start), '-t', String(clipDuration)] : []),
      '-protocol_whitelist', 'file,pipe', '-i', track, '-map', '0:v:0', '-map', '1:a:0',
      '-c:v', 'copy', '-c:a', 'copy', '-movflags', '+faststart', output],
    directory, encodingProgress(clipDuration, counts => report('muxing_audio', counts)));
    report('muxing_audio', { completed: clipDuration, total: clipDuration, unit: 'seconds' });
  } finally {
    for (const track of tracks) if (fs.existsSync(track)) fs.unlinkSync(track);
    fs.rmdirSync(directory);
  }
}

async function main(inputFile, outputFile) {
  inputFile = path.resolve(inputFile);
  outputFile = path.resolve(outputFile);
  if (process.argv[4]) {
    const deadline = Date.now() + 10000;
    while (!fs.existsSync(process.argv[4])) {
      if (Date.now() > deadline) throw new Error('Host process gate timed out.');
      await new Promise(resolve => setTimeout(resolve, 50));
    }
  }
  assertNodeRuntime();
  const input = JSON.parse(fs.readFileSync(inputFile, 'utf8'));
  const engine = path.resolve(input.engineRoot);
  const pkg = enginePackage(engine);
  const { FFMPEG, probe, findChrome } = await import(pathToFileURL(path.join(engine, 'tools/bins.mjs')));
  if (!fs.existsSync(FFMPEG) || !findChrome()) throw new Error('FFmpeg or Chrome/Edge is missing from the independent engine installation.');
  const metadata = probe(input.audioPath);
  if (!Number.isFinite(metadata.duration) || metadata.duration <= 0) throw new Error('Audio must have a valid positive duration.');
  if (input.action === 'probe') {
    fs.writeFileSync(outputFile, JSON.stringify({ duration: metadata.duration, engineVersion: pkg.version }), { flag: 'wx' });
    return;
  }
  const plan = input.plan;
  const backgroundMusic = input.backgroundMusic ? { ...input.backgroundMusic, duration: probe(input.backgroundMusic.path).duration } : undefined;
  process.env.FRAMETELL_CHROME_ARGS = videoBrowserArgs(plan.theme, process.platform, process.env.FRAMETELL_CHROME_ARGS);
  const range = input.action === 'preview' ? input.window : undefined;
  if (input.action === 'preview' && (!range || typeof input.signature !== 'string')) throw new Error('A preview requires its source window and snapshot signature.');
  const duration = range ? range.end - range.start : plan.duration;
  const progressFile = path.join(path.dirname(inputFile), 'progress.json');
  const report = (phase, counts = {}) => {
    writeProgress(progressFile, { stage: range ? 'previewing' : 'rendering', phase, updatedAt: Date.now(), ...counts });
  };
  const encode = async (phase, args, cwd = episode) => {
    report(phase, { completed: 0, total: duration, unit: 'seconds' });
    await run(FFMPEG, ['-progress', 'pipe:1', '-stats_period', '1', '-nostats', ...args], cwd, encodingProgress(duration, counts => report(phase, counts)));
    report(phase, { completed: duration, total: duration, unit: 'seconds' });
  };
  report('checking_layout');
  if (Math.abs(metadata.duration - plan.duration) > 0.15) throw new Error('The audio duration changed. Create a new video task.');
  if (plan.mode === 'static') {
    const picture = await renderStaticVideo({ plan, range, background: input.background, engine, directory: path.dirname(inputFile), findChrome, encode, report });
    const video = path.join(path.dirname(inputFile), 'video.mp4');
    await muxVideoAudio(FFMPEG, { video: picture, audio: input.audioPath, output: video, duration: plan.duration, range, backgroundMusic }, report);
    report('checking_video');
    const output = probe(video);
    if (output.width !== 1920 || output.height !== 1080 || Math.abs(output.duration - duration) > 0.2) throw new Error('Rendered video metadata does not match the audio.');
    if (range) output.preview = { ...range, signature: input.signature, scenes: [] };
    fs.writeFileSync(outputFile, JSON.stringify(output), { flag: 'wx' });
    return;
  }
  const styleSource = readVideoStyle(engine, plan.theme);
  const key = createHash('sha256').update(JSON.stringify({ plan, range })).update(engine).update(styleSource).update(fs.readFileSync(fileURLToPath(import.meta.url))).update(visuals).update(JSON.stringify(catalog)).digest('hex').slice(0, 24);
  const episode = input.cacheRoot ? path.join(path.resolve(input.cacheRoot), key) : path.join(path.dirname(inputFile), 'episode');
  const fresh = !fs.existsSync(episode);
  if (fresh) fs.mkdirSync(path.join(episode, 'pages'), { recursive: true });
  const { linkProject } = await import(pathToFileURL(path.join(engine, 'tools/project.mjs')));
  if (fresh) linkProject(episode);
  else if (fs.realpathSync(path.join(episode, 'engine')) !== fs.realpathSync(engine)) throw new Error('The render cache belongs to a different engine.');
  const images = freezeImages(plan, input.images, episode);
  const result = buildEpisode(plan, range, images);
  fs.writeFileSync(path.join(episode, 'script.js'), result.script);
  fs.writeFileSync(path.join(episode, 'timeline.js'), 'window.applyVideoTimeline();');
  fs.writeFileSync(path.join(episode, 'illustrations.js'), result.visuals);
  // Chromium cannot read some Windows file URLs through deeply nested junctions.
  const modulesUrl = pathToFileURL(fs.realpathSync(path.join(episode, 'engine_modules')) + path.sep).href.replaceAll('&', '&amp;');
  const bootUrl = pathToFileURL(path.join(engine, 'boot.js')).href.replaceAll('&', '&amp;');
  // Engine readiness covers DOM/fonts, not paint. All capture workers must await the initial paint too.
  fs.writeFileSync(path.join(episode, 'index.html'), `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><meta name="engine-modules" content="${modulesUrl}"><script src="script.js"></script><script src="${bootUrl}"></script>
<script>window.__ready = window.__ready.then(async duration => {
  await Promise.all([...new Set(SCRIPT.PAGES.filter(p => p.image).map(p => p.image.src.startsWith('ink-image:') ? SCRIPT.INK_IMAGES[p.image.src.slice(10)] : p.image.src))].map(async src => {
    const image = new Image(); image.src = src;
    try { await image.decode(); } catch { throw new Error('Scene image failed to decode: ' + src); }
    if (!image.naturalWidth || !image.naturalHeight) throw new Error('Scene image is empty: ' + src);
  }));
  if (window.INK_PAINTING?.ready.length) {
    await Promise.all(window.INK_PAINTING.ready);
    window.ENGINE.renderAt(0);
  }
  if (window.SCENE_KITS?.ready.length) {
    await Promise.all(window.SCENE_KITS.ready);
    window.ENGINE.renderAt(0);
  }
  return new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(duration))));
});</script>
</head><body></body></html>`);
  for (const page of result.pages) fs.writeFileSync(path.join(episode, 'pages', `${page.id}.js`), `ENGINE.visual(${JSON.stringify(page.id)}, P => EPISODE.draw(P));`);
  process.chdir(episode);
  const { openStage, loadEpisode, closeStage } = await import(pathToFileURL(path.join(engine, 'tools/lib.mjs')));
  const { lintPages } = await import(pathToFileURL(path.join(engine, 'tools/checks.mjs')));
  const stage = await openStage('render');
  const thumbnailScenes = [];
  try {
    const { L, META } = loadEpisode();
    L.meta = META;
    const issues = await lintPages(stage.page, { L, pages: L.pages, determinism: true });
    fs.writeFileSync(path.join(path.dirname(inputFile), 'layout-check.json'), JSON.stringify(issues));
    const errors = issues.filter(issue => issue.level === 'error');
    if (errors.length) throw new Error(`Layout check failed: ${errors.slice(0, 3).map(issue => issue.msg).join('; ')}`);
    // The engine otherwise inserts a future "cover" frame at t=0. Use the actual first frame.
    await stage.page.evaluate(() => globalThis.ENGINE.renderAt(0));
    const cover = `cover-${key.slice(0, 12)}.png`;
    await stage.page.screenshot({ path: path.join(episode, cover) });
    fs.writeFileSync(path.join(episode, 'cover.json'), JSON.stringify({ image: cover }));
    if (range) {
      report('rendering_thumbnails');
      for (const page of result.pages.slice(0, 12)) {
        await stage.page.evaluate(time => globalThis.ENGINE.renderAt(time), Math.max(page.start, page.end - 1 / 24));
        await stage.page.screenshot({ path: path.join(path.dirname(inputFile), `scene-${page.sourceIndex}.png`) });
        thumbnailScenes.push(page.sourceIndex);
      }
    }
  } finally { await closeStage(stage.browser); }
  const renderArgs = [path.join(engine, 'tools/render.mjs'), '--fps', '24', '--workers', '2', '--name', 'film'];
  let planJson = '';
  await run(process.execPath, [...renderArgs, '--plan'], episode, line => {
    if (line.startsWith('PLAN ')) planJson = line.slice(5);
    else console.log(line);
  });
  const { segments } = JSON.parse(planJson);
  const startedAt = Date.now();
  const updateFrames = () => report('rendering_frames', { ...measureRenderProgress(segments, path.join(episode, 'out/chunks'), startedAt), unit: 'frames' });
  updateFrames();
  const clock = setInterval(updateFrames, 1000);
  try { await run(process.execPath, [...renderArgs, '--skip-subs'], episode); }
  finally { clearInterval(clock); }
  const subtitleDirectory = path.join(episode, 'out/subs');
  const cueCount = result.pages.reduce((total, page) => total + page.cues.length, 0);
  const subtitleStartedAt = Date.now();
  report('preparing_subtitles', { completed: 0, total: cueCount, unit: 'cues' });
  const subtitleClock = setInterval(() => report('preparing_subtitles', { ...measureSubtitleProgress(subtitleDirectory, cueCount, subtitleStartedAt), unit: 'cues' }), 1000);
  // Reuse the engine's exact subtitle images; own the encode invocation to read FFmpeg's progress stream.
  try { await run(process.execPath, [path.join(engine, 'tools/subs.mjs'), '0', String(duration)], episode); }
  finally { clearInterval(subtitleClock); }
  const subtitled = path.join(episode, 'out/film-有字幕.mp4');
  await encode('rendering_subtitles', ['-nostdin', '-y', '-loglevel', 'error', '-i', path.join(episode, 'out/film-无字幕.mp4'), '-f', 'concat', '-safe', '0', '-i', path.join(subtitleDirectory, 'list.txt'),
    '-filter_complex', '[1:v]fps=24,format=rgba[s];[0:v][s]overlay=0:0:format=auto:shortest=1,format=yuv420p[v]',
    '-map', '[v]', '-map', '0:a?', '-c:a', 'copy', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '16', '-r', '24', '-movflags', '+faststart', subtitled]);
  const video = path.join(path.dirname(inputFile), 'video.mp4');
  await muxVideoAudio(FFMPEG, { video: subtitled, audio: input.audioPath, output: video, duration: plan.duration, range, backgroundMusic }, report);
  report('checking_video');
  const output = probe(video);
  if (output.width !== 1920 || output.height !== 1080 || Math.abs(output.duration - duration) > 0.2) throw new Error('Rendered video metadata does not match the audio.');
  if (range) output.preview = { ...range, signature: input.signature, scenes: thumbnailScenes };
  fs.writeFileSync(outputFile, JSON.stringify(output), { flag: 'wx' });
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main(process.argv[2], process.argv[3]).catch(error => {
    console.error(error.message);
    // A failed openStage can leave browser handles alive. Exit so the host closes the process job.
    process.exit(1);
  });
}
