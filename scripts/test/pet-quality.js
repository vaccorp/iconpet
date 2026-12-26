'use strict';
// 펫 동작 그림 품질 점검 — 움직이는 PNG(move-*.png)를 칸마다 풀어 동작별로 잼. 화면 없이 ffmpeg 만 씀.
// 쓰는 법: node scripts/test/pet-quality.js <캐릭터 폴더> [--md]   예) assets/characters/nyangky · ~/Library/Application Support/mypet/characters/<id>
//   쉬기 대비 보이는 몸 크기(fit 넷째 값 반영)·발 높이 편차·칸 사이 튐·되풀이 이음새·방향·가장자리 얼룩·흐림을 줄마다 찍고 판정함.
const { execFileSync } = require('child_process'), fs = require('fs'), path = require('path');
const dir = process.argv[2];
const info = fs.existsSync(dir + '/char.json') ? JSON.parse(fs.readFileSync(dir + '/char.json')) : {};
const FIT = info.fit || {}, ONCE = new Set(info.once || ['turn', 'turnin', 'turnout']);
const OWN = { // 기본 펫(char.json 없음)은 앱 ui/pet.html ART_K 배율(쉬기 = 1) — 그림 높이 = 1/배율
  nyangky: { walk: 0.95, think: 0.91, work: 0.88, hello: 0.9, climb: 0.88, cling: 0.87 },
  rooki: { walk: 1.04, work: 0.9, climb: 0.9, cling: 0.9 },
  mungky: { turn: 0.91, think: 0.92, work: 0.87, hello: 0.95, climb: 0.85, cling: 0.85 },
}[path.basename(dir)] || {};
const relOf = m => (FIT[m] && FIT[m][3]) || (OWN[m] ? 1 / OWN[m] : 1);
const dimsOf = p => execFileSync('ffprobe', ['-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', p]).toString().trim().split(',').map(Number);
const med = a => { const s = [...a].sort((x, y) => x - y); return s.length ? s[s.length >> 1] : 0; };
function load(p) { const [W, H] = dimsOf(p); const buf = execFileSync('ffmpeg', ['-v', 'error', '-i', p, '-f', 'rawvideo', '-pix_fmt', 'rgba', '-'], { maxBuffer: 1 << 30 }); return { W, H, n: buf.length / (W * H * 4), buf }; }
function analyze(m) {
  const L = load(`${dir}/move-${m}.png`), { W, H, n, buf } = L, stride = W * H * 4;
  const frames = [];
  for (let i = 0; i < n; i++) {
    const o = i * stride; let y0 = -1, y1 = -1, x0 = W, x1 = -1, area = 0, sx = 0, sy = 0; const span = new Int32Array(H);
    for (let y = 0; y < H; y++) { let a = W, b = -1; for (let x = 0; x < W; x++) { const al = buf[o + (y * W + x) * 4 + 3]; if (al > 128) { area++; sx += x; sy += y; } if (al > 40) { if (x < a) a = x; b = x; } } if (b >= 0) { span[y] = b - a + 1; if (y0 < 0) y0 = y; y1 = y; if (a < x0) x0 = a; if (b > x1) x1 = b; } }
    if (y0 < 0) { frames.push(null); continue; }
    const bh = y1 - y0 + 1; let head = 0; for (let y = y0; y < y0 + bh / 2; y++) head = Math.max(head, span[y]);
    // 방향: 위 40% 와 아래 40% 질량 중심의 가로 차이(머리가 간 쪽 +). 몸 너비로 나눔
    let tx = 0, tn = 0, bx = 0, bn = 0;
    for (let y = y0; y <= y1; y++) for (let x = 0; x < W; x++) if (buf[o + (y * W + x) * 4 + 3] > 128) { if (y < y0 + bh * 0.4) { tx += x; tn++; } else if (y > y0 + bh * 0.6) { bx += x; bn++; } }
    frames.push({ h: bh / H, head: head / H, area: area / (H * H), foot: y1 / H, cx: (x0 + x1) / 2 / W, w: (x1 - x0 + 1) / W, x0, x1, dir: tn && bn ? (tx / tn - bx / bn) / (x1 - x0 + 1) : 0, mx: area ? sx / area / W : 0, my: area ? sy / area / H : 0 });
  }
  const ok = frames.filter(Boolean);
  // 칸 사이 차이: 두 칸의 알파·색 평균 차이(투명한 곳은 건너뜀) — 칸마다 계속 비슷하면 중간값 근처, 튀는 칸은 몇 배
  const sub = 2, diff = (i, j) => { let s = 0, c = 0; const a = i * stride, b = j * stride; for (let y = 0; y < H; y += sub) for (let x = 0; x < W; x += sub) { const p = (y * W + x) * 4; const A = buf[a + p + 3], B = buf[b + p + 3]; if (A < 8 && B < 8) continue; s += Math.abs(A - B) + (Math.abs(buf[a + p] - buf[b + p]) + Math.abs(buf[a + p + 1] - buf[b + p + 1]) + Math.abs(buf[a + p + 2] - buf[b + p + 2])) / 3; c++; } return c ? s / c : 0; };
  const d = []; for (let i = 0; i + 1 < n; i++) d.push(diff(i, i + 1));
  // 튀는 칸 = 앞뒤 칸 사이 변화보다 한 칸만 4배 넘게 크고 절대 크기도 큰 것(부드럽게 느려졌다 빨라지는 동작은 안 걸림). 이음새도 같은 눈금: 끝→처음 변화가 이웃 변화의 4배 넘으면
  const dMax = Math.max(...d, 1), spike = (v, a, b) => v > 20 && v > 0.35 * dMax && v > 4 * Math.max((a + b) / 2, 1);
  let jumps = 0; for (let i = 1; i + 1 < d.length; i++) if (spike(d[i], d[i - 1], d[i + 1])) jumps++;
  const seamV = n > 2 ? diff(n - 1, 0) : 0, seam = n > 3 ? (spike(seamV, d[d.length - 1], d[0]) ? seamV / Math.max((d[d.length - 1] + d[0]) / 2, 1) : 1) : 0;
  // 가장자리: 반투명 점(40~215) 중 초록 기운이 강한 것 / 떨어진 작은 점(얼룩)
  let green = 0, fringe = 0, specks = 0; const samp = Math.max(1, Math.floor(n / 6));
  for (let i = 0; i < n; i += samp) {
    const o = i * stride;
    for (let k = 0; k < W * H; k++) { const al = buf[o + k * 4 + 3]; if (al > 40 && al < 215) { fringe++; const r = buf[o + k * 4], g = buf[o + k * 4 + 1], b = buf[o + k * 4 + 2]; if (g > r + 25 && g > b + 25) green++; } }
    // 떨어진 점: 불투명(>128) 영역을 4방향으로 이어 붙여 가장 큰 덩어리 밖의 아주 작은(40점 미만) 조각 수
    const seen = new Uint8Array(W * H), comps = [];
    for (let k = 0; k < W * H; k++) { if (seen[k] || buf[o + k * 4 + 3] <= 128) continue; let c = 0; const st = [k]; seen[k] = 1; while (st.length) { const q = st.pop(); c++; const x = q % W, y = (q - x) / W; for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { const nx = x + dx, ny = y + dy; if (nx < 0 || ny < 0 || nx >= W || ny >= H) continue; const nk = ny * W + nx; if (!seen[nk] && buf[o + nk * 4 + 3] > 128) { seen[nk] = 1; st.push(nk); } } } comps.push(c); }
    specks += comps.filter(c => c < 40).length;
  }
  // 번짐: 그림 테두리의 반투명 띠 폭(점) = 반투명 점 수 ÷ 테두리 길이(불투명 점 중 이웃에 투명이 있는 것). 흐리게 늘린 그림은 폭이 넓음
  let fr = 0, bd = 0; { const o = Math.floor(n / 2) * stride; for (let y = 1; y < H - 1; y++) for (let x = 1; x < W - 1; x++) { const k = y * W + x, al = buf[o + k * 4 + 3]; if (al > 40 && al < 215) fr++; if (al >= 128 && (buf[o + (k - 1) * 4 + 3] < 128 || buf[o + (k + 1) * 4 + 3] < 128 || buf[o + (k - W) * 4 + 3] < 128 || buf[o + (k + W) * 4 + 3] < 128)) bd++; } }
  const lap = fr, lc = Math.max(bd, 1);
  const f = key => med(ok.map(x => x[key]));
  return { n, W, H, h: f('h'), head: f('head'), area: f('area'), foot: f('foot'), footSpread: Math.max(...ok.map(x => x.foot)) - Math.min(...ok.map(x => x.foot)), hSpread: (Math.max(...ok.map(x => x.h)) - Math.min(...ok.map(x => x.h))) / (f('h') || 1), dir: f('dir'), x1: f('x1') / W, x0: f('x0') / W, jumps, seam, greenPct: fringe ? green / fringe * 100 : 0, specks, soft: lap / lc, blank: ok.length < n };
}
const files = fs.readdirSync(dir).filter(f => /^move-.*\.png$/.test(f)).sort(), R = {};
for (const f of files) R[f.slice(5, -4)] = analyze(f.slice(5, -4));
const idle = R.idle; if (!idle) { console.log('쉬기 없음'); process.exit(1); }
const NAME = { idle: '쉬기', walk: '걷기', turn: '돌기', turnin: '돌기(들어)', turnout: '돌기(나)', think: '생각', work: '일하기', hello: '반가움', cheer: '기쁨', sleep: '자기', sad: '시무룩', look: '살펴보기', climb: '벽 타기', cling: '매달리기', fly: '날기' };
const SKIP_SIZE = new Set(['sleep', 'climb', 'cling', 'fly', 'fall', 'jump', 'land', 'wallplay']); // 자세 때문에 몸 높이가 달라지는 동작
const rows = [];
for (const [m, s] of Object.entries(R)) {
  const rel = relOf(m), vis = s.h * rel / idle.h * 100, visHead = s.head * rel / idle.head * 100, visArea = Math.sqrt(s.area / idle.area) * rel * 100;
  const issues = [];
  if (!SKIP_SIZE.has(m) && m !== 'idle') { const med3 = [vis, visHead, visArea].sort((a, b) => a - b)[1]; if (med3 < 90) issues.push(`작게 보임 ${med3.toFixed(0)}%`); else if (med3 > 112) issues.push(`크게 보임 ${med3.toFixed(0)}%`); }
  if (s.footSpread > 0.03 && !/^(fly|jump|fall|climb|cling|cheer|dance)$/.test(m)) issues.push(`발 높이 흔들림 ${(s.footSpread * 100).toFixed(1)}%`);
  if (s.hSpread > 0.18 && !/^(cheer|fly|jump|fall|land|sad|bored|dance|surprised)$/.test(m)) issues.push(`몸 높이 칸마다 ${(s.hSpread * 100).toFixed(0)}% 흔들`);
  if (s.jumps > 0) issues.push(`튀는 칸 ${s.jumps}`);
  const loops = !ONCE.has(m);
  if (loops && s.seam > 4 && s.n > 4) issues.push(`이음새 ${s.seam.toFixed(1)}배`);
  if (m === 'walk' && s.dir < -0.02) issues.push('왼쪽을 봄(오른쪽이 기준)');
  if (m === 'cling' || m === 'climb') { if (s.x1 < 0.93) issues.push('벽(오른쪽 끝)에서 떨어짐'); }
  if (s.greenPct > 5) issues.push(`초록 가장자리 ${s.greenPct.toFixed(0)}%`);
  if (s.specks > 3 * Math.ceil(s.n / Math.max(1, Math.floor(s.n / 6)))) issues.push(`떨어진 점 ${s.specks}`);
  const sh = s.soft / (idle.soft || 1); if (sh > 1.6 && s.soft > 1) issues.push(`테두리 번짐 ${s.soft.toFixed(1)}점(쉬기 ${idle.soft.toFixed(1)}점)`);
  if (s.blank) issues.push('빈 칸 있음');
  rows.push({ m, s, rel, vis, visHead, visArea, sh, issues });
}
console.log(`| 동작 | 칸 | 몸 높이(쉬기=100) | 머리(쉬기=100) | 면적(쉬기=100) | 발 높이 편차 | 튀는 칸 | 이음새 | 테두리 띠(점) | 점검 |`);
console.log('|---|---|---|---|---|---|---|---|---|---|');
for (const r of rows) console.log(`| ${NAME[r.m] || r.m} | ${r.s.n} | ${r.vis.toFixed(0)} | ${r.visHead.toFixed(0)} | ${r.visArea.toFixed(0)} | ${(r.s.footSpread * 100).toFixed(1)}% | ${r.s.jumps} | ${r.s.n > 4 && !ONCE.has(r.m) ? r.s.seam.toFixed(1) + '배' : '-'} | ${r.s.soft.toFixed(1)} | ${r.issues.length ? r.issues.join(' · ') : '이상 없음'} |`);
if (process.argv.includes('--json')) fs.writeFileSync('/tmp/ak/quality-' + path.basename(dir) + '.json', JSON.stringify(rows));
