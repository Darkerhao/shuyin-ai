// Shared by the desktop preview and the 1920 x 1080 Chromium renderer.
export const readingTrack = { x: 112, y: 986, width: 1696, height: 4, color: '#ffda82' };

export function drawReadingLayout(ctx, text, subtitle, track, layer = 'preview') {
  const centered = subtitle.position === 'center';
  const preview = layer === 'preview';
  const font = (size, weight = 400) => {
    ctx.font = weight + ' ' + size + 'px "Microsoft YaHei", "PingFang SC", "Noto Sans CJK SC", "LXGW WenKai", sans-serif';
  };
  const measure = value => ctx.measureText(value).width;
  const compact = (value, width) => {
    const chars = [...value.trim().replace(/\s+/gu, ' ')];
    if (measure(chars.join('')) <= width) return chars.join('');
    while (chars.length && measure(chars.join('') + '…') > width) chars.pop();
    return chars.join('') + '…';
  };
  ctx.save();
  ctx.textBaseline = 'middle';
  if (preview || layer === 'frame') {
    const shade = ctx.createLinearGradient(0, 0, 1700, 0);
    shade.addColorStop(0, '#0a1d32e6');
    shade.addColorStop(.46, '#10263ba3');
    shade.addColorStop(.9, '#10263b00');
    ctx.fillStyle = shade;
    ctx.fillRect(0, 0, 1920, 1080);
    const base = ctx.createLinearGradient(0, 0, 0, 1080);
    base.addColorStop(0, '#091b3080');
    base.addColorStop(.22, '#091b3000');
    base.addColorStop(.58, '#091b3000');
    base.addColorStop(1, '#091b30ed');
    ctx.fillStyle = base;
    ctx.fillRect(0, 0, 1920, 1080);
    ctx.textAlign = 'left';
    font(34, 700);
    ctx.fillStyle = '#e8bf72';
    ctx.fillText(compact(text.brand, 760), track.x, 81);
    font(28);
    ctx.fillText(compact(text.footer ?? '', 1200), track.x, 1027);
    const book = compact(text.bookLabel ?? '', 740);
    if (book) {
      const width = measure(book) + 56;
      const left = 1920 - track.x - width;
      ctx.fillStyle = '#243c51c9';
      ctx.beginPath();
      ctx.roundRect(left, 51, width, 60, 30);
      ctx.fill();
      ctx.fillStyle = '#faf3e5';
      ctx.fillText(book, left + 28, 81);
    }
    ctx.fillStyle = '#e8bf7266';
    ctx.fillRect(track.x, track.y, track.width, track.height);
    if (preview) {
      ctx.fillStyle = track.color;
      ctx.fillRect(track.x, track.y, track.width * .36, track.height);
    }
  }
  // Reserve space for two caption lines including the box and its padding.
  const centerX = centered ? 640 : 540;
  const bottom = centered ? Math.min(402, 496 - subtitle.fontSize * 1.35) : 592;
  const top = centered ? 130 : 174;
  const heading = text.title.trim();
  const chapter = text.subtitle.trim();
  const detailSize = centered ? 32 : 40;
  const gap = chapter ? detailSize * 1.75 : 0;
  const available = bottom - top - gap;
  const maxSize = centered ? 76 : 104;
  font(maxSize, 700);
  let lines = heading.split(/\r?\n/u).map(line => line.trim()).filter(Boolean);
  if (lines.length > 2) lines = [lines[0], lines.slice(1).join(' ')];
  if (lines.length === 1 && measure(heading) > 820) {
    const chars = [...heading];
    let split = Math.ceil(chars.length / 2);
    if (/^[，。！？、；：）》」』】,.!?]/u.test(chars[split])) split++;
    lines = [chars.slice(0, split).join(''), chars.slice(split).join('')];
  }
  const maxWidth = Math.max(1, ...lines.map(measure));
  const size = Math.floor(Math.min(maxSize, available / (1.18 * lines.length), Math.max(44, maxSize * 820 / maxWidth)));
  const lineHeight = size * 1.18;
  const start = top + (available - lineHeight * lines.length) / 2;
  ctx.textAlign = 'center';
  ctx.shadowColor = '#04111f99';
  ctx.shadowBlur = 14;
  if (preview || layer === 'title') {
    font(size, 700);
    ctx.fillStyle = '#ffda82';
    lines.forEach((line, i) => ctx.fillText(compact(line, 836), centerX, start + (i + .5) * lineHeight));
  }
  if (chapter && (preview || layer === 'chapter')) {
    font(detailSize);
    const label = compact(chapter, 710);
    const offset = measure(label) / 2 + 22;
    const y = start + lines.length * lineHeight + gap * .68;
    ctx.fillStyle = '#faf3e5';
    ctx.fillText(label, centerX, y);
    ctx.fillStyle = '#e8bf72b3';
    ctx.fillRect(centerX - offset - 54, y, 54, 2);
    ctx.fillRect(centerX + offset, y, 54, 2);
  }
  ctx.restore();
}

// Used with actual canvas measurements in Chromium; never reduce the chosen font size.
export function wrapStaticSubtitle(text, measure, maxWidth) {
  if (measure(text) <= maxWidth) return [text];
  const lines = [];
  let line = '';
  const closing = /^[，。！？、；：）》」』】,.!?;:%]/u;
  const opening = /[（《「『【(]$/u;
  const chars = [...text];
  let best;
  // Balance two lines and prefer an existing phrase boundary over an orphaned word.
  for (let split = 1; split < chars.length; split++) {
    const first = chars.slice(0, split).join(''), second = chars.slice(split).join('');
    const a = measure(first), b = measure(second);
    if (a > maxWidth || b > maxWidth || opening.test(first) || closing.test(second)) continue;
    const score = Math.abs(a - b) + (/[a-zA-Z0-9]$/.test(first) && /^[a-zA-Z0-9]/.test(second) ? maxWidth : 0)
      - (/[，。！？、；：,.!?;:\s]$/u.test(first) ? maxWidth * 0.3 : 0);
    if (!best || score < best.score) best = { score, lines: [first, second] };
  }
  if (best) return best.lines;
  for (const character of text) {
    if (line && measure(line + character) > maxWidth) {
      let carry = '';
      if (closing.test(character) || opening.test(line)) {
        const chars = [...line];
        carry = chars.pop() ?? '';
        line = chars.join('');
      }
      if (line) lines.push(line);
      line = carry + character;
    } else line += character;
  }
  if (line) lines.push(line);
  return lines;
}

export function layoutCaption(text, measure, subtitle, reading, wrap) {
  const padding = subtitle.style === 'box' ? 48 : 10;
  if (reading && subtitle.position === 'center') {
    const lines = wrap(text, measure, 1120 - padding);
    if (lines.length <= 2) return { lines, center: 640 };
  }
  return { lines: wrap(text, measure, 1920 * .84 - padding), center: 960 };
}
