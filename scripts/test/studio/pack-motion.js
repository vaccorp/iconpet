'use strict';
// 앱에 넣은 펫 묶음의 움직임 재기·찍기(뚝뚝 끊기거나 덜덜거리나) —
// 데이터 폴더 characters/<번호>/move-<동작>.png(APNG, 앱이 그대로 재생)를 ffmpeg 로 풀어 칸마다 몸 상자를 잼:
//   칸 수 · 초당 장수(APNG 칸 시간) · 발끝(몸 아래) 흔들림 px · 몸 가운데 좌우 흔들림 px · 키 흔들림 px.
// 그리고 바탕화면 같은 회색 판 위에 앱 재생 속도 그대로 mp4·gif 로 찍음.
// 쓰는 법: node scripts/test/studio/pack-motion.js <펫 폴더> <내보낼 폴더> [동작,동작]
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
const FF = '/opt/homebrew/bin/ffmpeg', FP = '/opt/homebrew/bin/ffprobe';
const [dir, out, only] = process.argv.slice(2);
if (!dir || !out) { console.error('쓰는 법: pack-motion.js <펫 폴더> <내보낼 폴더> [동작,…]'); process.exit(2); }
fs.mkdirSync(out, { recursive: true });
const ids = only ? only.split(',') : fs.readdirSync(dir).filter(f => /^move-.+\.png$/.test(f)).map(f => f.slice(5, -4));
// APNG 칸 시간: acTL·fcTL 을 직접 읽음(ffprobe 의 r_frame_rate 는 APNG 에서 늘 맞지 않음)
function apngInfo(buf) {
  let p = 8, n = 0, delays = [], w = 0, h = 0;
  while (p < buf.length) {
    const len = buf.readUInt32BE(p), type = buf.toString('ascii', p + 4, p + 8), d = p + 8;
    if (type === 'IHDR') { w = buf.readUInt32BE(d); h = buf.readUInt32BE(d + 4); }
    if (type === 'acTL') n = buf.readUInt32BE(d);
    if (type === 'fcTL') { const num = buf.readUInt16BE(d + 20), den = buf.readUInt16BE(d + 22) || 100; delays.push(num / den); }
    p += 12 + len;
  }
  return { w, h, n, delays };
}
const rows = [];
for (const id of ids) {
  const file = path.join(dir, `move-${id}.png`);
  const buf = fs.readFileSync(file), info = apngInfo(buf);
  const raw = execFileSync(FF, ['-v', 'error', '-f', 'apng', '-i', file, '-f', 'rawvideo', '-pix_fmt', 'rgba', '-'], { maxBuffer: 1 << 30 });
  const fsz = info.w * info.h * 4, frames = Math.floor(raw.length / fsz);
  const boxes = [];
  for (let f = 0; f < frames; f++) {
    let x0 = info.w, x1 = -1, y0 = info.h, y1 = -1, sx = 0, cnt = 0;
    for (let y = 0; y < info.h; y++) for (let x = 0; x < info.w; x++) {
      if (raw[f * fsz + (y * info.w + x) * 4 + 3] > 40) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; sx += x; cnt++; }
    }
    if (cnt) boxes.push({ bottom: y1, top: y0, cx: sx / cnt, h: y1 - y0 + 1 });
  }
  const spread = k => { const v = boxes.map(b => b[k]); return Math.round((Math.max(...v) - Math.min(...v)) * 10) / 10; };
  // 이웃 칸 사이 가장 큰 튐(덜덜 떨림은 이웃 칸끼리 크게 왔다 갔다 함)
  const step = k => { let m = 0; for (let i = 1; i < boxes.length; i++) m = Math.max(m, Math.abs(boxes[i][k] - boxes[i - 1][k])); return Math.round(m * 10) / 10; };
  const avg = info.delays.length ? info.delays.reduce((a, b) => a + b, 0) / info.delays.length : 0;
  rows.push({ id, frames: info.n || frames, fps: avg ? Math.round(10 / avg) / 10 : null, secs: Math.round(info.delays.reduce((a, b) => a + b, 0) * 100) / 100, size: `${info.w}×${info.h}`,
    footSpread: spread('bottom'), footStep: step('bottom'), centerSpread: spread('cx'), centerStep: step('cx'), heightSpread: spread('h') });
  // 바탕화면처럼(회색 판 + 작업 표시줄 띠) 앱 재생 속도 그대로 6초
  const fps = avg ? Math.round(1 / avg) : 16, W = 720, H = 400;
  const filt = `color=c=0x2b3442:s=${W}x${H}:r=${fps}[bg];[bg]drawbox=y=${H - 40}:w=${W}:h=40:color=0x1b2230:t=fill[bg2];[0:v]fps=${fps}[pet];[bg2][pet]overlay=x=(W-w)/2:y=${H - 40}-h:shortest=0[v]`;
  execFileSync(FF, ['-v', 'error', '-y', '-stream_loop', '-1', '-f', 'apng', '-i', file, '-filter_complex', filt, '-map', '[v]', '-t', '6', '-pix_fmt', 'yuv420p', '-c:v', 'libx264', '-crf', '20', path.join(out, `${id}.mp4`)]);
  execFileSync(FF, ['-v', 'error', '-y', '-i', path.join(out, `${id}.mp4`), '-vf', `fps=${fps},scale=480:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse`, '-t', '3', path.join(out, `${id}.gif`)]);
  // 칸 띠 한 장(처음 12칸)
  execFileSync(FF, ['-v', 'error', '-y', '-f', 'apng', '-i', file, '-vf', `select='lt(n,12)',scale=-1:128,tile=12x1:color=0x2b3442`, '-frames:v', '1', path.join(out, `${id}-strip.png`)]);
}
console.table(rows);
fs.writeFileSync(path.join(out, 'motion.json'), JSON.stringify(rows, null, 2));
