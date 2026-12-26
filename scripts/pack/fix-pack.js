#!/usr/bin/env node
// 이미 만든 영상 펫 묶음(zip) 고치기·재기 — 공방 31-mf-frames.js 의 함수를 그대로 읽어 씀(공방이 새로 나누는 영상과 같은 규칙, 크레딧 없음).
//   node scripts/pack/fix-pack.js <입력.zip> <출력.zip>          고침
//   node scripts/pack/fix-pack.js --check <묶음.zip|폴더> [결과.json]  재기만(고치기 전·후 표)
//   DROP=work:0 — 그 동작의 그 칸을 손으로 뺌(쉼표로 여럿). LEGS=four — 몸 기준이 없는 묶음의 몸(바닥 맞추기는 두 발·네 발·발 없음만)
// 고치는 차례(동작마다, 쉬기 먼저):
//  ① 예전 되풀이 이음(loopBlend)이 끝 4칸에 첫 칸을 겹쳐 그린 잔상을 되돌림(unblendTail)
//  ② 튀는 칸(spikeFix): 잔상·모양·크기가 앞뒤와 다른 칸은 뺌(칸마다 키우거나 줄이지 않음), 색만 튀면 이웃 색에 맞춤
//  ③ 바닥 동작 칸마다 발줄(floorFit — 아래로만), 매달리기·벽 타기 손발을 벽에(wallPress)
//  ④ 되풀이 흐름 되돌림(loopJoin): 한 바퀴 동안 몸이 흘러 되풀이마다 툭 돌아가는 것
//  ⑤ 동작마다 색을 쉬기 흰점에(toneMatch)
// pet.json: 그 동작 frames·w·cols·foot(첫 칸 발줄, 공방 footOf 와 같은 셈)·맨 위 foot(쉬기). 다른 파일은 원래 차례대로 다시 담음. 화면 없는 크롬(playwright).
const fs = require('fs'), path = require('path'), os = require('os'), { execFileSync } = require('child_process');
const PW = process.env.PLAYWRIGHT || 'playwright';
const { chromium } = require(PW);
const args = process.argv.slice(2), CHECK = args[0] === '--check';
if (CHECK) args.shift();
const [inArg, outArg] = args;
if (!inArg || (!CHECK && !outArg)) { console.error('쓰는 법: node scripts/pack/fix-pack.js <입력.zip> <출력.zip> | --check <묶음.zip|폴더> [결과.json]'); process.exit(2); }
const JS = path.join(__dirname, '../../site/js');
const src = fs.readFileSync(path.join(JS, '31-mf-frames.js'), 'utf8'), src30 = fs.readFileSync(path.join(JS, '30-mf-prompt.js'), 'utf8');
const fn = name => { const m = new RegExp(`\\nfunction ${name}\\(.*?\\) \\{[\\s\\S]*?\\n\\}\\n`).exec(src); if (!m) throw new Error(`31-mf-frames.js 에 ${name} 없음`); return m[0]; };
const line = (text, name) => { const m = new RegExp(`\\nconst ${name} = [^\\n]*`).exec(text); if (!m) throw new Error(`${name} 없음`); return m[0].replace(/,\s*WALL_MARK[^;]*;/, ';'); };
const fnText = ['cellStat', 'cellSpikes', 'spikeFix', 'tintTo', 'toneOf', 'toneMatch', 'loopJoin', 'loopDrift', 'loopSeam', 'unblendTail', 'neutralPx', 'whitePt', 'floorFit', 'wallPress'].map(fn).join('')
  + line(src, 'sigDiff') + line(src, 'lumOf') + line(src, 'MF_FLOOR') + line(src30, 'MF_WALL')
  + '\nconst canvas = (w, h) => { const c = document.createElement("canvas"); c.width = Math.max(1, Math.round(w)); c.height = Math.max(1, Math.round(h)); return c; };';
const drop = {}; for (const t of (process.env.DROP || '').split(',').filter(Boolean)) { const [id, i] = t.split(':'); (drop[id] ||= new Set()).add(+i); }

// 브라우저 안: 동작 하나 → 재기(check) 또는 고치기
async function inPage([data, m, H, how, ref]) {
  const img = new Image(); img.src = 'data:image/png;base64,' + data; await img.decode();
  let cells = [];
  for (let i = 0; i < m.frames; i++) {
    const c = canvas(m.w, H); c.getContext('2d', { willReadFrequently: true }).drawImage(img, (i % m.cols) * m.w, Math.floor(i / m.cols) * H, m.w, H, 0, 0, m.w, H);
    cells.push(c);
  }
  const measure = cs => {
    const S = cs.map(cellStat), sp = cellSpikes(S), n = cs.length, ok = S.filter(v => v.n);
    // 되풀이 이음 툭(점): 공방 loopDrift — 바닥 동작은 가로, 매달리기·벽 타기는 세로
    const dr = how.loop ? loopDrift(cs, how.id, S) : { axis: '', s: 0 }, seam = dr.s, ax = dr.axis;
    // 벽 쪽(오른쪽) 틈: 몸 위 절반·아래 절반의 가장 오른쪽 점과 칸 오른쪽 끝 사이 — 칸마다 가장 큰 값
    let wall = null;
    if (how.wallId) {
      wall = [0, 0];
      for (const c of cs) {
        const W = c.width, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, W, H).data, rr = [];
        let top = H, bot = -1;
        for (let y = 0; y < H; y++) { let r = -1; for (let x = W - 1; x >= 0; x--) if (d[(y * W + x) * 4 + 3] > 40) { r = x; break; } rr.push(r); if (r >= 0) { if (y < top) top = y; bot = y; } }
        const mid = (top + bot) / 2, rx = [-1, -1]; rr.forEach((r, y) => { if (r >= 0) { const k = y < mid ? 0 : 1; rx[k] = Math.max(rx[k], r); } });
        rx.forEach((r, k) => { wall[k] = how.id === 'wallplay' ? (wall.seen ? Math.min(wall[k], W - 1 - r) : W - 1 - r) : Math.max(wall[k], W - 1 - r); });
        wall.seen = true;
      }
    }
    const tone = toneOf(cs);
    return { n, ghost: sp.ghost, shape: sp.shape, size: sp.size, tint: sp.tint, seam, seamAxis: ax, wall, tone: tone && tone.map(v => +v.toFixed(1)),
      toneOff: tone && ref ? Math.max(...tone.map((v, k) => Math.abs(ref[k] / v - 1) * 100)) : 0, ghostMax: +Math.max(...ok.map(v => v.ghost)).toFixed(3) };
  };
  if (how.check) return { before: measure(cells) };
  const notes = [];
  if (how.loop) { const k = unblendTail(cells); if (k) notes.push(`잔상 ${k}칸 되돌림`); }
  if (how.drop.length) { cells = cells.filter((_, i) => !how.drop.includes(i)); notes.push(`칸 ${how.drop.join('·')}번 뺌`); }
  let r = spikeFix(cells); cells = r.cells; if (r.note) notes.push(`${r.note}(${[...r.sp.ghost, ...r.sp.shape, ...r.sp.size].join('·') || r.sp.tint.join('·')}번)`);
  if (how.floor) {
    const boxes = cells.map(c => { const v = cellStat(c); return v.n ? { x: v.x0, y: v.y0, w: v.w, h: v.h } : null; });
    const dy = floorFit(boxes) || []; let k = 0, mx = 0;
    cells = cells.map((c, i) => { if (!dy[i]) return c; const o = canvas(c.width, H); o.getContext('2d').drawImage(c, 0, dy[i]); k++; mx = Math.max(mx, dy[i]); return o; });
    if (k) notes.push(`바닥 ${k}칸 옮김(최대 ${mx}점)`);
  }
  if (how.wall) { cells = wallPress(cells, cells[0].width - 1); if (cells.pressed) notes.push(`벽 붙임 ${cells.pressed}칸`); }
  if (how.loop) { r = loopJoin(cells, how.id); cells = r.cells; if (r.note) notes.push(r.note); }
  if (ref && how.id !== 'idle') { r = toneMatch(cells, ref); cells = r.cells; if (r.note) notes.push(r.note); }
  const after = measure(cells);
  const W = cells[0].width, d0 = cells[0].getContext('2d', { willReadFrequently: true }).getImageData(0, 0, W, H).data; let low = H - 1;
  find: for (; low >= 0; low--) for (let x = 0; x < W; x++) if (d0[(low * W + x) * 4 + 3] > 40) break find;
  const foot = low < 0 ? 0 : Math.round(((H - 1 - low) / H) * 1000) / 1000;
  const tone = toneOf(cells);
  if (!notes.length) return { notes, foot, frames: cells.length, w: W, cols: m.cols, after, tone };
  const n = cells.length, cols = Math.max(1, Math.min(n, m.cols, Math.floor(8192 / W))), sh = canvas(cols * W, Math.ceil(n / cols) * H), g = sh.getContext('2d');
  cells.forEach((c, i) => g.drawImage(c, (i % cols) * W, Math.floor(i / cols) * H));
  const blob = await new Promise(ok => sh.toBlob(ok, 'image/png'));
  const buf = new Uint8Array(await blob.arrayBuffer()); let s = '';
  for (let i = 0; i < buf.length; i += 0x8000) s += String.fromCharCode.apply(null, buf.subarray(i, i + 0x8000));
  return { notes, foot, frames: n, w: W, cols, after, tone, png: btoa(s) };
}

(async () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'fixpack-'));
  try {
    let root = path.resolve(inArg);
    if (!fs.statSync(root).isDirectory()) { execFileSync('unzip', ['-q', root, '-d', work]); root = work; }
    const pj = path.join(root, 'pet.json'), p = JSON.parse(fs.readFileSync(pj, 'utf8')), H = p.h;
    const legs = process.env.LEGS || (p.character && p.character.base && p.character.base.legs) || '';
    const floorOk = ['two', 'four', 'none'].includes(legs); // 바퀴·날개 몸은 떠 있는 게 그 표현일 수 있어(붕붕이 쉬기 불꽃) 바닥은 안 맞춤
    const floorIds = [...JSON.parse(/const MF_FLOOR = new Set\((\[[^\]]*\])\)/.exec(src)[1].replace(/'/g, '"'))];
    const wallIds = [...JSON.parse(/const MF_WALL = new Set\((\[[^\]]*\])\)/.exec(src30)[1].replace(/'/g, '"'))];
    const b = await chromium.launch({ channel: process.env.PW_CHANNEL || 'chrome', headless: true });
    const report = { name: p.name, legs, motions: {} };
    try {
      const pg = await b.newPage();
      await pg.setContent('<html><body></body></html>');
      await pg.addScriptTag({ content: fnText });
      const ids = Object.keys(p.motions).sort((a, c) => (a === 'idle' ? -1 : c === 'idle' ? 1 : 0));
      let ref = null;
      for (const id of ids) {
        const m = p.motions[id], file = path.join(root, m.file), data = fs.readFileSync(file).toString('base64');
        const how = { id, check: CHECK, loop: !!m.loop, floor: floorOk && floorIds.includes(id), wall: id === 'cling' || id === 'climb', wallId: wallIds.includes(id), drop: [...(drop[id] || [])] };
        const r = await pg.evaluate(inPage, [data, m, H, how, ref]);
        if (CHECK) {
          if (id === 'idle') ref = r.before.tone;
          report.motions[id] = r.before;
          const v = r.before, bad = [v.ghost.length && `잔상 ${v.ghost.length}칸(${v.ghost.join('·')})`, v.shape.length + v.size.length && `튀는 칸 ${v.shape.length + v.size.length}(${[...v.shape, ...v.size].join('·')})`, v.tint.length && `색 튀는 칸 ${v.tint.length}`,
            Math.abs(v.seam) >= 2 && `되풀이 이음 툭 ${v.seamAxis === 'x' ? '가로' : '세로'} ${v.seam}점`, v.wall && (id === 'wallplay' ? v.wall[0] > 3 && `손이 벽에 한 번도 안 닿음(가장 가까이 ${v.wall[0]}점)` : v.wall.some(x => x > 3) && `벽 틈 손 ${v.wall[0]}·발 ${v.wall[1]}점`), v.toneOff >= 2 && `색 쉬기와 ${v.toneOff.toFixed(1)}% 다름`].filter(Boolean);
          console.log(`${id.padEnd(14)} ${v.n}칸${bad.length ? ' — ' + bad.join(' · ') : ''}`);
          continue;
        }
        if (id === 'idle') ref = r.tone;
        report.motions[id] = { notes: r.notes, after: r.after };
        console.log(`${id.padEnd(14)} ${r.notes.length ? r.notes.join(' · ') : '그대로'}${r.frames !== m.frames ? ` (칸 ${m.frames} → ${r.frames})` : ''}`);
        if (r.png) fs.writeFileSync(file, Buffer.from(r.png, 'base64'));
        Object.assign(m, { foot: r.foot, frames: r.frames, w: r.w, cols: r.cols });
      }
    } finally { await b.close(); }
    if (CHECK) { if (outArg) fs.writeFileSync(outArg, JSON.stringify(report, null, 1)); return; }
    if (p.motions.idle) p.foot = p.motions.idle.foot;
    fs.writeFileSync(pj, JSON.stringify(p, null, 2));
    const names = execFileSync('unzip', ['-Z1', path.resolve(inArg)]).toString().trim().split('\n').filter(n => !n.endsWith('/'));
    const out = path.resolve(outArg); if (fs.existsSync(out)) fs.unlinkSync(out);
    execFileSync('zip', ['-q', '-X', out, ...names], { cwd: work });
    fs.writeFileSync(out.replace(/\.zip$/, '') + '-고침.json', JSON.stringify(report, null, 1));
    console.log('→', out);
  } finally { fs.rmSync(work, { recursive: true, force: true }); }
})().catch(e => { console.error(e); process.exit(1); });
