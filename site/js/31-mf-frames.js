'use strict';
// ---- 빠른 길: 영상 칸을 하나씩 찾아가면(seek) 영상에 기준 장면이 맨 앞 하나뿐이라 칸마다 처음부터 다시 풀어 느림(Kling 5초 한 개 4.4초).
// 영상을 한 번에 차례로 풀고(WebCodecs), 초록 빼기는 일꾼 여럿(Worker)이 나눠 함. 못 쓰는 브라우저·영상이면 예전 길로.
function mp4Track(buf) {
  const dv = new DataView(buf), u8 = new Uint8Array(buf);
  const kids = (a, b) => { const out = []; for (let o = a; o + 8 <= b;) { let n = dv.getUint32(o), h = 8; const t = String.fromCharCode(u8[o + 4], u8[o + 5], u8[o + 6], u8[o + 7]); if (n === 1) { n = Number(dv.getBigUint64(o + 8)); h = 16; } else if (n === 0) n = b - o; if (n < h) break; out.push({ t, a: o + h, b: o + n }); o += n; } return out; };
  const find = (box, t) => kids(box.a, box.b).find(k => k.t === t);
  const moov = kids(0, buf.byteLength).find(k => k.t === 'moov'); if (!moov) return null;
  for (const trak of kids(moov.a, moov.b).filter(k => k.t === 'trak')) {
    const mdia = find(trak, 'mdia'), hdlr = mdia && find(mdia, 'hdlr');
    if (!hdlr || String.fromCharCode(...u8.subarray(hdlr.a + 8, hdlr.a + 12)) !== 'vide') continue;
    const mdhd = find(mdia, 'mdhd'), scale = dv.getUint8(mdhd.a) === 1 ? dv.getUint32(mdhd.a + 20) : dv.getUint32(mdhd.a + 12);
    const stbl = find(find(mdia, 'minf'), 'stbl'), stsd = find(stbl, 'stsd');
    const ent = kids(stsd.a + 8, stsd.b)[0]; if (!ent || (ent.t !== 'avc1' && ent.t !== 'avc3')) return null;
    const w = dv.getUint16(ent.a + 24), h = dv.getUint16(ent.a + 26), avcC = kids(ent.a + 78, ent.b).find(k => k.t === 'avcC'); if (!avcC) return null;
    const hex = n => u8[avcC.a + n].toString(16).padStart(2, '0');
    const tab = t => { const x = find(stbl, t); return x ? { o: x.a, v: dv.getUint8(x.a), n: dv.getUint32(x.a + 4) } : null; };
    const stsz = find(stbl, 'stsz'), size0 = dv.getUint32(stsz.a + 4), count = dv.getUint32(stsz.a + 8);
    if (!count) return null;
    const sizes = i => (size0 || dv.getUint32(stsz.a + 12 + i * 4));
    const stco = tab('stco'), co64 = tab('co64'), chunkOff = i => (stco ? dv.getUint32(stco.o + 8 + i * 4) : Number(dv.getBigUint64(co64.o + 8 + i * 8))), chunks = (stco || co64).n;
    const stsc = tab('stsc'), stts = tab('stts'), ctts = tab('ctts'), stss = tab('stss');
    const keys = stss ? new Set(Array.from({ length: stss.n }, (_, i) => dv.getUint32(stss.o + 8 + i * 4) - 1)) : null;
    const samples = [];
    let si = 0;
    for (let c = 0, e = 0; c < chunks && si < count; c++) {
      while (e + 1 < stsc.n && dv.getUint32(stsc.o + 8 + (e + 1) * 12) - 1 <= c) e++;
      let off = chunkOff(c);
      for (let k = dv.getUint32(stsc.o + 8 + e * 12 + 4); k > 0 && si < count; k--, si++) { samples.push({ off, size: sizes(si), key: keys ? keys.has(si) : true }); off += sizes(si); }
    }
    let t = 0, i = 0;
    for (let e = 0; e < stts.n; e++) for (let k = dv.getUint32(stts.o + 8 + e * 8), d = dv.getUint32(stts.o + 12 + e * 8); k > 0 && i < samples.length; k--, i++) { samples[i].dts = t; samples[i].dur = d; t += d; }
    if (i < samples.length) return null;
    i = 0;
    if (ctts) for (let e = 0; e < ctts.n; e++) for (let k = dv.getUint32(ctts.o + 8 + e * 8), d = ctts.v ? dv.getInt32(ctts.o + 12 + e * 8) : dv.getUint32(ctts.o + 12 + e * 8); k > 0 && i < samples.length; k--, i++) samples[i].cto = d;
    const first = Math.min(...samples.map(x => x.dts + (x.cto || 0)));
    for (const x of samples) { x.ts = Math.round((x.dts + (x.cto || 0) - first) / scale * 1e6); x.us = Math.round(x.dur / scale * 1e6); }
    return { codec: `avc1.${hex(1)}${hex(2)}${hex(3)}`, description: u8.slice(avcC.a, avcC.b), w, h, samples, secs: t / scale };
  }
  return null;
}
let keyPool = null;
function keyWorkers() {
  if (keyPool !== null) return keyPool;
  try {
    if (typeof OffscreenCanvas === 'undefined' || typeof Worker === 'undefined') throw new Error('없음');
    const src = `${cutBg.toString()}\n${keyBg.toString()}\n${bgPure.toString()}\n${bboxOf.toString()}\nonmessage = e => { const { id, pic, w, h, clean } = e.data; try { const c = new OffscreenCanvas(w, h), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(pic, 0, 0, w, h); pic.close(); const bg = bgPure(c); keyBg(c, false, clean); const box = bboxOf(c); const out = c.transferToImageBitmap(); postMessage({ id, out, bg, box }, [out]); } catch (err) { postMessage({ id, err: String(err) }); } };`;
    const url = URL.createObjectURL(new Blob([src], { type: 'text/javascript' })), wait = new Map();
    const ws = Array.from({ length: Math.max(2, Math.min(6, (navigator.hardwareConcurrency || 4) - 1)) }, () => {
      const w = new Worker(url);
      w.onmessage = e => { const p = wait.get(e.data.id); if (!p) return; wait.delete(e.data.id); if (e.data.err) p.no(new Error(e.data.err)); else p.ok(e.data); };
      w.onerror = () => { for (const p of wait.values()) p.no(new Error(tl('일꾼이 멈췄어요'))); wait.clear(); keyPool = false; };
      return w;
    });
    let seq = 0;
    keyPool = { key: (pic, w, h, clean) => new Promise((ok, no) => { const id = ++seq; wait.set(id, { ok, no }); ws[id % ws.length].postMessage({ id, pic, w, h, clean: !!clean }, [pic]); }) };
  } catch (e) { keyPool = false; }
  return keyPool;
}
async function mfFramesFast(buf, loop, clean) {
  const pool = typeof VideoDecoder === 'function' && typeof EncodedVideoChunk === 'function' && keyWorkers();
  if (!pool) return null;
  const tr = mp4Track(buf); if (!tr) return null;
  const cfg = { codec: tr.codec, codedWidth: tr.w, codedHeight: tr.h, description: tr.description };
  if (!(await VideoDecoder.isConfigSupported(cfg)).supported) return null;
  const all = Math.max(1, Math.round(tr.secs * 16)), n = loop !== 'off' && all > 2 ? all - 1 : all;
  const sc = Math.min(1, 640 / tr.h), w = Math.round(tr.w * sc), h = Math.round(tr.h * sc);
  const jobs = new Array(n).fill(null);
  let next = 0, bad = null;
  const dec = new VideoDecoder({
    output: f => { // 보이는 차례로 나옴 — 이 장면이 덮는 때에 든 칸((i+0.5)/16초)마다 일꾼에게 넘김
      try {
        const end = (f.timestamp + (f.duration || 0)) / 1e6;
        while (next < n && (next + 0.5) / 16 < end) { jobs[next] = pool.key(new VideoFrame(f), w, h, clean); next++; }
      } catch (e) { bad = e; } finally { f.close(); }
    },
    error: e => { bad = e; },
  });
  try {
    dec.configure(cfg);
    for (const x of tr.samples) dec.decode(new EncodedVideoChunk({ type: x.key ? 'key' : 'delta', timestamp: x.ts, duration: x.us, data: new Uint8Array(buf, x.off, x.size) }));
    await dec.flush();
  } finally { try { dec.close(); } catch (e) { /* 이미 닫힘 */ } }
  if (bad) throw bad;
  for (let i = 0; i < n; i++) if (!jobs[i]) { if (i === 0) throw new Error(tl('칸이 안 나왔어요')); jobs[i] = jobs[i - 1]; } // 끝이 조금 모자라면 앞 칸으로
  const res = await Promise.all(jobs), out = [];
  let bg = 1;
  for (let i = 0; i < n; i++) { // 칸은 그림 덩어리(ImageBitmap) 그대로 — 몸 틀은 일꾼이 재 둠. 화면 쪽은 잘라 그리기만 함(다 쓰면 mfCellsOf 가 닫음)
    res[i].out.box = res[i].box;
    out.push(res[i].out);
    if (i === 0 || i === (n >> 1) || i === n - 1) bg = Math.min(bg, res[i].bg);
  }
  out.bg = bg;
  return out;
}
async function mfFrames(url, loop, keep, clean) {
  // keep: 다 만든 영상은 바뀌지 않으니 브라우저에 둔 것을 다시 씀(펫을 다시 열 때 안 받음)
  const r = await fetch(url, { credentials: 'same-origin', cache: keep ? 'force-cache' : 'no-store' });
  if (!r.ok) throw new Error(tl('만든 영상을 못 받았어요({status})', { status: r.status }));
  const buf = await r.arrayBuffer();
  try { const fast = await mfFramesFast(buf, loop, clean); if (fast) return fast; } catch (e) { console.warn('빠른 길로 못 나눠 예전 길로', e); }
  const u = URL.createObjectURL(new Blob([buf], { type: 'video/mp4' }));
  const v = document.createElement('video');
  v.muted = true; v.playsInline = true; v.preload = 'auto';
  try {
    await new Promise((ok, no) => { v.onloadeddata = ok; v.onerror = () => no(new Error(tl('이 브라우저가 영상을 못 열었어요'))); v.src = u; });
    const all = Math.max(1, Math.round(v.duration * 16)), n = loop !== 'off' && all > 2 ? all - 1 : all, out = [];
    let bg = 1;
    const sc = Math.min(1, 640 / v.videoHeight); // 칸은 높이 256 이라 640 이면 넉넉 — 960 그대로 초록을 빼면 점이 2배 넘게 많아 느림
    for (let i = 0; i < n; i++) {
      await new Promise(ok => { v.addEventListener('seeked', ok, { once: true }); v.currentTime = Math.min(v.duration - 0.001, (i + 0.5) / 16); });
      const c = canvas(Math.round(v.videoWidth * sc), Math.round(v.videoHeight * sc));
      c.getContext('2d', { willReadFrequently: true }).drawImage(v, 0, 0, c.width, c.height);
      if (i === 0 || i === (n >> 1) || i === n - 1) bg = Math.min(bg, bgPure(c));
      out.push(keyBg(c, false, clean));
    }
    out.bg = bg;
    return out;
  } finally { URL.revokeObjectURL(u); v.removeAttribute('src'); v.load(); }
}
// 모든 칸에 같은 틀(전체 칸의 그림이 있는 곳을 합친 것)로 잘라 높이 256 칸 — 발은 칸 아래에 붙음
// 크기 지침(펫 크기는 처음부터 끝까지 같고, 당겨지거나 다리가 잘리면 안 됨):
// 영상 칸마다 몸 틀을 재서 첫 칸(시작 그림)보다 가로·세로가 함께 3할 넘게 커지거나 작아진 칸, 옆·아래 가장자리에 닿아 잘린 칸이 1할 넘으면 적어 둠
function mfOdd(frames) {
  const b0 = bboxOf(frames[0]); if (!b0) return '';
  const W = frames[0].width, Hh = frames[0].height;
  let big = 0, small = 0, cut = 0;
  for (const c of frames) {
    const b = bboxOf(c); if (!b) continue;
    if (b.w > b0.w * 1.3 && b.h > b0.h * 1.3) big++;
    else if (b.w < b0.w * 0.7 && b.h < b0.h * 0.7) small++;
    if (b.x <= 1 || b.x + b.w >= W - 1 || b.y + b.h >= Hh - 1) cut++;
  }
  const lim = Math.max(3, frames.length * 0.1), out = [];
  if (big >= lim) out.push(tl('갑자기 커져요'));
  if (small >= lim) out.push(tl('작아져요'));
  if (cut >= lim) out.push(tl('몸이 화면 밖으로 잘려요'));
  return out.join('·');
}
// 바닥 저절로 맞추기(무료): 바닥에 붙어 하는 동작은 칸마다 발줄(그림이 있는 가장 아래 줄)을 모든 칸 중 가장 낮은 발줄에 맞춰 다시 그림(floorFit).
// 예전엔 첫 칸 바닥과 앞뒤 7칸 가운데 값이 키의 4% 넘게 다를 때만 옮겨, 그보다 작게 뜨거나 가라앉은 칸이 남았음
// (잰 예: 부끄럼 107/160칸 9점 뜸·돌아서기 21/32칸 바닥 밑 5.9점·심심 바닥 밑 9점·걷기 8칸 2점 뜸).
// 아래로만 옮겨 머리가 위로 잘리지 않음. 바퀴·날개 몸은 떠 있는 게 그 표현일 수 있어(불꽃을 뿜으며 7점 떠서 쉬는 자동차 펫) 예전처럼 크게 어긋날 때만 맞춤.
// 옆 밀림은 제자리에서 하는 걷기만.
// 칸마다 크기를 바꾸는 일은 하지 않음 —
// 몸 틀(가로·세로)로는 앞발을 든 자세와 영상의 당김(줌)을 가릴 수 없어, 칸마다 줄였다 말았다 하면 반가움처럼 몸이 칸마다 커졌다 작아졌음.
// 크기는 동작마다 한 값(영상에서 잰 vs × 사람이 공방에서 정한 크기)만 — 영상이 스스로 당기면 mfOdd 가 "크기가 어색해요"로 알림.
// 첫 장면 모양이 시작 그림과 다르거나(힉스필드 Seedance 가 시작 그림을 첫 장면으로 안 쓴 일) 중간에 장면이 툭 바뀌면 까닭으로 적음
const MF_FLOOR = new Set(['idle', 'walk', 'turn', 'think', 'work', 'sleep', 'hello', 'sad', 'look', 'angry', 'shy', 'bored']); // 뛰는 동작(기쁨·놀람·춤·폴짝 …)은 바닥을 안 맞춤
function mfSteady(frames, id, aspect, legs) {
  const n = frames.length, boxes = frames.map(f => bboxOf(f)), b0 = boxes[0], info = { size: 0, floor: 0, side: 0, cut: '', start: '' };
  if (!b0) return { frames, info };
  if (aspect > 0 && Math.abs(Math.log((b0.w / b0.h) / aspect)) > 0.35) info.start = tl('첫 장면이 시작 그림과 달라요(모델이 시작 그림에서 시작하지 않음)');
  for (let i = 1; i + 2 < n; i++) {
    const a = boxes[i - 1], b = boxes[i], c2 = boxes[i + 2];
    if (!a || !b || !c2) continue;
    const ra = a.w / a.h, jump = x => Math.abs(Math.log((x.w / x.h) / ra)) > 0.4 && Math.abs(Math.log(x.h / a.h)) > 0.25;
    if (jump(b) && jump(c2)) { info.cut = tl('{n}번째 칸에서 장면이 툭 바뀌어요', { n: i + 1 }); break; }
  }
  if (n < 4) return { frames, info };
  const med = (arr, i) => { const v = []; for (let k = Math.max(0, i - 3); k <= Math.min(n - 1, i + 3); k++) if (arr[k] != null) v.push(arr[k]); v.sort((x, y) => x - y); return v.length ? v[v.length >> 1] : null; };
  const cx = boxes.map(b => (b ? b.x + b.w / 2 : null));
  // 좌우 되돌리기는 걷기만(제자리 걸음이 옆으로 흘러가는 것). 돌아서기는 몸이 돌며 가운데가 저절로 옮겨 가는데(옆 → 정면 → 반대 옆),
  // 문턱(폭 8%)을 넘은 칸만 통째로 되돌리니 몸이 약 25px 씩 왔다 갔다 했음(돌아서며 덜덜거림 — 잰 예: 5→6칸 +24·9→10칸 −31·24→25칸 +26·28→29칸 −29)
  const W = frames[0].width, Hh = frames[0].height, floor = MF_FLOOR.has(id), still = id === 'walk';
  const out = frames.slice(); out.bg = frames.bg;
  const hover = legs === 'wheel' || legs === 'wing', bot = boxes.map(b => (b ? b.y + b.h : null));
  const fy = floor && !hover ? floorFit(boxes) : null;
  for (let i = 0; i < n; i++) {
    const b = boxes[i]; if (!b) continue;
    let dy = 0, dx = 0;
    if (fy) dy = fy[i];
    else if (floor && i) { const mb = med(bot, i); if (Math.abs(mb - bot[0]) > b0.h * 0.04) dy = bot[0] - mb; }
    if (still && i) { const mc = med(cx, i); if (Math.abs(mc - cx[0]) > b0.w * 0.08) dx = cx[0] - mc; }
    if (!dy && !dx) continue;
    const c = canvas(W, Hh), g = c.getContext('2d');
    g.drawImage(frames[i], dx, dy); // 옮기기만 — 키우거나 줄이지 않음
    out[i] = c;
    if (dy) info.floor++; if (dx) info.side++;
  }
  return { frames: out, info };
}
// 칸마다 아래로 옮길 만큼(점): 발줄(그림이 있는 가장 아래 줄 다음 줄)을 모든 칸 중 가장 낮은 발줄에 맞춤.
// 바탕 찌꺼기로 홀로 훨씬 낮은 칸(가운데 값보다 키의 15% 넘게 아래)은 기준에서 빼고 그 칸은 그대로 둠. 이미 만든 묶음 고치기(scripts/pack/fix-pack.js)도 같은 규칙
function floorFit(boxes) {
  const bot = boxes.map(b => (b ? b.y + b.h : null)), ok = bot.filter(v => v != null).sort((x, y) => x - y);
  if (!ok.length) return null;
  const mid = ok[ok.length >> 1], hs = boxes.filter(Boolean).map(b => b.h).sort((x, y) => x - y), lim = mid + hs[hs.length >> 1] * 0.15;
  const T = Math.max(...ok.filter(v => v <= lim));
  return bot.map(v => (v == null || v > lim ? 0 : T - v));
}
// 벽 동작(매달리기·벽 타기): 칸마다 몸 위 절반(손)·아래 절반(발)의 가장 오른쪽 점을 벽(wall 열, 없으면 모든 칸 중 가장 오른쪽 끝)에 붙임
// (잰 예: 매달리기 뒷발이 벽에서 3점(화면 배율로 9점) 떨어짐 65/65칸). 벽은 늘 오른쪽(stripWall).
// 칸 전체를 두 쪽 중 가까운 쪽만큼 벽으로 옮기고, 남은 쪽은 가운데 줄부터 그 쪽 끝 줄까지 점점 더 옮겨(기울임) 닿게 함.
// 줄마다 그 줄의 벽 틈보다 더 옮기지 않아 벽 너머로 잘리지 않음. 남은 틈이 몸 너비의 8% 넘으면 정말 떨어진 자세라 기울이지 않음(영상을 다시 만들 일)
function wallPress(frames, wall) {
  const W = frames[0].width, H = frames[0].height, info = [];
  for (const f of frames) {
    const g = f.getContext('2d', { willReadFrequently: true }), d = g.getImageData(0, 0, W, H).data, rr = new Int32Array(H).fill(-1);
    let top = H, bot = -1, left = W;
    for (let y = 0; y < H; y++) for (let x = W - 1; x >= 0; x--) if (d[(y * W + x) * 4 + 3] > 40) { rr[y] = x; if (y < top) top = y; bot = y; break; }
    for (let y = top; y <= bot; y++) for (let x = 0; x < W; x++) if (d[(y * W + x) * 4 + 3] > 40) { if (x < left) left = x; break; }
    if (bot < 0) { info.push(null); continue; }
    const mid = (top + bot) / 2, rx = [-1, -1], ry = [top, bot];
    for (let y = top; y <= bot; y++) { const k = y < mid ? 0 : 1; if (rr[y] > rx[k]) { rx[k] = rr[y]; ry[k] = y; } }
    info.push({ rr, mid, rx, ry, bw: Math.max(1, Math.max(...rx) - left) });
  }
  const X = wall ?? Math.max(...info.filter(Boolean).map(v => Math.max(...v.rx)));
  let moved = 0;
  const out = frames.map((f, i) => {
    const v = info[i]; if (!v) return f;
    const gap = v.rx.map(x => (x < 0 ? 0 : X - x)), s0 = Math.max(0, Math.min(...gap)), far = gap[0] > gap[1] ? 0 : 1;
    let rest = Math.max(...gap) - s0; if (rest > v.bw * 0.08) rest = 0;
    if (!s0 && !rest) return f;
    const c = canvas(W, H), g = c.getContext('2d');
    for (let y = 0; y < H; y++) {
      if (v.rr[y] < 0) continue;
      const t = far ? (y - v.mid) / Math.max(1, v.ry[1] - v.mid) : (v.mid - y) / Math.max(1, v.mid - v.ry[0]);
      const dx = Math.min(X - v.rr[y], Math.round(s0 + rest * Math.min(1, Math.max(0, t))));
      g.drawImage(f, 0, y, W, 1, dx, y, W, 1); // 줄마다 옆으로만 — 키우거나 줄이지 않음
    }
    moved++;
    return c;
  });
  out.bg = frames.bg; out.pressed = moved;
  return out;
}
// ── 잔상·튀는 칸·이음·색 ──
// 공방이 영상을 칸으로 나눌 때(mfAfter)와 이미 만든 묶음 고치기(scripts/pack/fix-pack.js)가 같은 함수를 씀. 재기는 fix-pack.js --check.
// 칸 하나 재기: 보이는 점(알파 > 40)·반투명 점(41~215)·몸 틀·무게 중심·흰점(whitePt — 없으면 null)·24×24 모양
function cellStat(c) {
  const W = c.width, H = c.height, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, W, H).data;
  let n = 0, semi = 0, x0 = W, x1 = -1, y0 = H, y1 = -1, sx = 0, sy = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const a = d[(y * W + x) * 4 + 3];
    if (a <= 40) continue;
    n++; sx += x; sy += y; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
    if (a <= 215) semi++;
  }
  const t = canvas(24, 24), tg = t.getContext('2d', { willReadFrequently: true }); tg.drawImage(c, 0, 0, 24, 24);
  if (!n) return { n: 0, sig: tg.getImageData(0, 0, 24, 24).data, W, H };
  return { n, semi, ghost: semi / n, x0, x1, y0, y1, w: x1 - x0 + 1, h: y1 - y0 + 1, cx: sx / n, cy: sy / n, W, H,
    rgb: whitePt(neutralPx(d, 2)), sig: tg.getImageData(0, 0, 24, 24).data };
}
// 몸 색의 흰점: 불투명(> 215)·밝음(> 100)·채도 낮은(가장 센 채널과 가장 약한 채널 차이 < 25%) 점 = 흰·회색 털. 자세가 바뀌어도 덜 흔들림
// (몸 전체 평균은 배·발바닥·입이 보이고 안 보이는 데 따라 달라짐 — 복댕이 떨어지기 0번·쿡 찌르기 22번). 주황 털·검은 줄무늬는 빠짐(호랑이·판다)
function neutralPx(d, step, h = { n: 0, c: new Float64Array(256), r: new Float64Array(256), g: new Float64Array(256), b: new Float64Array(256) }) {
  for (let k = 0; k < d.length; k += 4 * step) {
    if (d[k + 3] <= 215) continue;
    const r = d[k], g = d[k + 1], b = d[k + 2], mx = Math.max(r, g, b), l = (0.299 * r + 0.587 * g + 0.114 * b) | 0;
    if (l > 100 && mx - Math.min(r, g, b) < mx * 0.25) { h.n++; h.c[l]++; h.r[l] += r; h.g[l] += g; h.b[l] += b; }
  }
  return h;
}
// 그 점들 가운데 밝은 쪽 절반의 평균 색(밝기 칸별로 모아 셈). 30점 안이면 null(흰·회색 털이 거의 없는 몸 — 색 맞추기 안 함)
function whitePt(h) {
  if (h.n < 30) return null;
  let N = 0, R = 0, G = 0, B = 0;
  for (let l = 255; l >= 0 && N < h.n / 2; l--) { N += h.c[l]; R += h.r[l]; G += h.g[l]; B += h.b[l]; }
  return [R / N, G / N, B / N];
}
const sigDiff = (a, b) => { let s = 0; for (let i = 0; i < a.length; i++) s += Math.abs(a[i] - b[i]); return s; };
const lumOf = c => 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
// 튀는 칸 찾기: 앞뒤 칸끼리는 닮았는데 이 칸만 다른 칸(끝 칸은 한쪽 두 칸과 견줌). 되풀이 영상의 첫 칸이 시작 그림이라 크기·소품이 다른 일(복댕이 일하기 0번 칸 — 노트북 없음·몸 9% 작음)
//  잔상: 반투명 점 몫이 그 동작 가운데 값의 2배(그리고 +0.02) 넘음 — 두 장면이 겹친 칸 · 모양: 24×24 모양 차이가 보통 한 칸 차이의 4배 넘게 양쪽 다(두 이웃끼리는 1.5배 안)
//  크기: 몸 틀 가로·세로가 같은 쪽으로 5% 넘게(두 이웃끼리는 2% 안) · 색: 흰점 밝기가 앞뒤 세 칸씩(여섯 칸) 가운데 값과 6 넘게 다름(여섯 칸끼리는 4 안 — 서서히 바뀌는 빛은 그대로)
// 결과 { ghost, shape, size, tint: 칸 번호들, tintRef: { 칸: 여섯 칸 평균 흰점 } }
function cellSpikes(S) {
  const n = S.length, out = { ghost: [], shape: [], size: [], tint: [], tintRef: {} };
  if (n < 5) return out;
  const ok = S.filter(v => v.n), gs = ok.map(v => v.ghost).sort((a, b) => a - b), gmed = gs[gs.length >> 1] || 0;
  const adj = []; for (let i = 1; i < n; i++) adj.push(sigDiff(S[i].sig, S[i - 1].sig)); adj.sort((a, b) => a - b);
  const med = adj[adj.length >> 1] || 1;
  for (let i = 0; i < n; i++) {
    const v = S[i]; if (!v.n) continue;
    const [a, b] = i === 0 ? [1, 2] : i === n - 1 ? [n - 2, n - 3] : [i - 1, i + 1], A = S[a], B = S[b];
    if (!A.n || !B.n) continue;
    // 잔상은 앞뒤 칸이 서로 닮은(천천히 움직이는) 곳에서만 — 빠른 동작의 흐린 칸(팔 휘두르기 등)은 반투명이 많아도 그대로
    if (v.ghost > Math.max(gmed * 2, gmed + 0.02) && sigDiff(A.sig, B.sig) < med * 2) { out.ghost.push(i); continue; }
    if (sigDiff(v.sig, A.sig) > med * 4 && sigDiff(v.sig, B.sig) > med * 4 && sigDiff(A.sig, B.sig) < med * 1.5) { out.shape.push(i); continue; }
    const hm = (A.h + B.h) / 2, wm = (A.w + B.w) / 2, hr = v.h / hm - 1, wr = v.w / wm - 1;
    if (Math.abs(A.h - B.h) / hm < 0.02 && Math.abs(A.w - B.w) / wm < 0.02 && Math.abs(hr) > 0.05 && Math.abs(wr) > 0.05 && hr * wr > 0 && Math.abs(hr - wr) < 0.04) { out.size.push(i); continue; }
    if (!v.rgb) continue;
    const nb = []; for (let j = i - 3; j <= i + 3; j++) if (j !== i && j >= 0 && j < n && S[j].rgb) nb.push(S[j].rgb);
    if (nb.length < 4) continue;
    const ls = nb.map(lumOf).sort((x, y) => x - y), lm = ls[ls.length >> 1];
    if (ls[ls.length - 1] - ls[0] < 4 && Math.abs(lumOf(v.rgb) - lm) > 6) { out.tint.push(i); out.tintRef[i] = [0, 1, 2].map(k => nb.reduce((t, c) => t + c[k], 0) / nb.length); }
  }
  return out;
}
// 튀는 칸 고치기: 잔상·모양·크기는 그 칸을 뺌(칸마다 키우거나 줄이지 않음), 색은 앞뒤 여섯 칸 평균 흰점에 맞춤. → { cells, note }
function spikeFix(cells, S = cells.map(cellStat)) {
  const sp = cellSpikes(S), drop = new Set([...sp.ghost, ...sp.shape, ...sp.size]);
  if (!drop.size && !sp.tint.length) return { cells, note: '', sp };
  const n = cells.length, out = [];
  for (let i = 0; i < n; i++) {
    if (drop.has(i)) continue;
    out.push(sp.tint.includes(i) ? tintTo(cells[i], S[i].rgb, sp.tintRef[i]) : cells[i]);
  }
  out.bg = cells.bg;
  const note = [sp.ghost.length ? tl('잔상 {n}칸 뺌', { n: sp.ghost.length }) : '', sp.shape.length + sp.size.length ? tl('튀는 칸 {n}칸 뺌', { n: sp.shape.length + sp.size.length }) : '', sp.tint.length ? tl('색 튀는 {n}칸 맞춤', { n: sp.tint.length }) : ''].filter(Boolean).join('·');
  return { cells: out.length >= 2 ? out : cells, note, sp };
}
// 색 맞추기: 채널마다 곱(from → to). 알파는 그대로
function tintTo(c, from, to) {
  const g = to.map((v, k) => (from[k] > 1 ? v / from[k] : 1));
  const o = canvas(c.width, c.height), og = o.getContext('2d', { willReadFrequently: true }); og.drawImage(c, 0, 0);
  const im = og.getImageData(0, 0, o.width, o.height), d = im.data;
  for (let k = 0; k < d.length; k += 4) if (d[k + 3]) { d[k] = Math.min(255, d[k] * g[0]); d[k + 1] = Math.min(255, d[k + 1] * g[1]); d[k + 2] = Math.min(255, d[k + 2] * g[2]); }
  og.putImageData(im, 0, 0);
  return o;
}
// 동작 하나의 흰점: 칸 여덟 장의 흰·회색 털 점(neutralPx, 세 점마다 하나)
function toneOf(cells) {
  let h, pick = [...new Set(Array.from({ length: 8 }, (_, k) => Math.round(k * (cells.length - 1) / 7)))];
  for (const i of pick) { const c = cells[i]; h = neutralPx(c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, c.width, c.height).data, 3, h); }
  return whitePt(h);
}
// 동작마다 색 맞추기: 영상마다 빛·색감이 달라(복댕이 매달리기 흰점 215·194·192 — 쉬기 234·228·217 보다 어둡고 분홍) 동작을 바꿀 때 털 색이 바뀌어 보임
// → 쉬기의 흰점에 채널마다 곱으로 맞춤. 2% 안이면 그대로. → { cells, note }
function toneMatch(cells, ref) {
  const cur = ref && toneOf(cells);
  if (!cur || cur.every((v, k) => Math.abs(ref[k] / v - 1) < 0.02)) return { cells, note: '' };
  const out = cells.map(c => tintTo(c, cur, ref)); out.bg = cells.bg;
  return { cells: out, note: tl('색 쉬기에 맞춤({from} → {to})', { from: cur.map(v => Math.round(v)).join('·'), to: ref.map(v => Math.round(v)).join('·') }) };
}
// 되풀이 이음(예전 loopBlend 대신): 끝 칸 그림을 첫 칸과 섞지 않음(섞으면 두 겹·잔상). 대신 한 바퀴 동안 몸이 한쪽으로 흘러가
// 되풀이마다 툭 돌아가는 것(복댕이 벽 타기: 한 바퀴에 머리가 6점 올라가 시작마다 아래로 툭)을 바퀴 전체에 고르게 나눠 되돌림.
// 툭(loopDrift) = 끝 칸 머리(첫 칸 몸 위 35%)를 첫 칸 머리에 맞추는 거리(loopSeam). 다리·꼬리는 걸음마다 모양이 달라 몸 전체로 재면 틀림(복댕이 걷기: 몸 전체 4점, 머리 0).
// 바닥 동작은 발줄이 세로를 잡으니 가로만, 매달리기·벽 타기는 손발이 벽에 붙어 있으니 세로만. 그 밖의 동작(점프·춤·날기 등)은 몸이 움직이는 게 동작이라 그대로.
// 툭이 2점 안이거나 머리가 잘 안 겹치면(가장 잘 겹친 어긋남이 그대로 둔 것의 85% 넘음 — 돌아보기처럼 머리 자세가 바뀜) 그대로.
// 옮겨도 칸 밖으로 잘리지 않게: 세로는 칸 위·아래 남는 자리 안에서만(모자라면 덜 되돌림), 가로는 모자라면 칸을 양쪽으로 넓힘 → { cells, note }
function loopJoin(cells, id, S = cells.map(cellStat)) {
  const n = cells.length, seam = loopDrift(cells, id, S), axis = seam.axis;
  if (Math.abs(seam.s) < 2) return { cells, note: '' };
  const W = cells[0].width, H = cells[0].height, lo0 = axis === 'x' ? 'x0' : 'y0', hi0 = axis === 'x' ? 'x1' : 'y1', D = axis === 'x' ? W : H;
  let f = 1, sh, c, P = 0;
  for (; f > 0.05; f -= 0.1) {
    sh = S.map((v, i) => (seam.s * f * i) / n);
    const mean = sh.reduce((a, b) => a + b, 0) / n;
    let lo = -Infinity, hi = Infinity;
    S.forEach((v, i) => { lo = Math.max(lo, -v[lo0] - sh[i]); hi = Math.min(hi, D - 1 - v[hi0] - sh[i]); });
    if (lo <= hi) { c = Math.min(hi, Math.max(lo, -mean)); break; }
    if (axis === 'x') { c = -mean; S.forEach((v, i) => { P = Math.max(P, Math.ceil(-(v.x0 + sh[i] + c)), Math.ceil(v.x1 + sh[i] + c - (W - 1))); }); break; }
  }
  if (c === undefined || Math.abs(seam.s * f) < 2) return { cells, note: '' };
  const out = cells.map((cell, i) => {
    const d = Math.round(sh[i] + c);
    if (!d && !P) return cell;
    const o = canvas(W + 2 * P, H); o.getContext('2d').drawImage(cell, axis === 'x' ? d + P : 0, axis === 'y' ? d : 0); return o;
  });
  out.bg = cells.bg;
  return { cells: out, note: tl('되풀이 이음 툭 {n}점 나눠 되돌림({axis})', { n: Math.abs(Math.round(seam.s * f)), axis: axis === 'x' ? tl('가로') : tl('세로') }) };
}
// 되풀이 한 바퀴 끝 → 첫 칸의 툭(점, 끝 칸을 첫 칸에 맞추려면 밀 거리). { axis: 'x'|'y'|'', s }
function loopDrift(cells, id, S = cells.map(cellStat)) {
  const n = cells.length, axis = MF_FLOOR.has(id) ? 'x' : id === 'climb' || id === 'cling' ? 'y' : '';
  if (n < 8 || !axis || !S[0].n) return { axis, s: 0 };
  const seam = loopSeam(cells[n - 1], cells[0], S[0]);
  return { axis, s: seam.gain <= 0.85 ? seam[axis] : 0 };
}
// 끝 칸 a 를 가로·세로로 밀어 첫 칸 b 의 머리(b 몸 틀 위 35%)에 가장 잘 맞는 x·y 와, 그 어긋남 ÷ 그대로 둔 어긋남(gain). 밝기 + 몸 있음·없음으로 견줌, 두 점마다 하나
function loopSeam(a, b, sb = cellStat(b)) {
  const W = Math.min(a.width, b.width), H = Math.min(a.height, b.height), R = Math.max(4, Math.round(Math.max(W, H) * 0.08));
  const lum = c => { const d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, W, H).data, m = new Float32Array(W * H); for (let k = 0; k < m.length; k++) m[k] = d[k * 4 + 3] > 40 ? 0.299 * d[k * 4] + 0.587 * d[k * 4 + 1] + 0.114 * d[k * 4 + 2] : -200; return m; };
  const A = lum(a), B = lum(b), y0 = sb.y0, y1 = Math.min(H - 1, sb.y0 + Math.round(sb.h * 0.35));
  const cost = (dx, dy) => { let e = 0; for (let y = y0; y <= y1; y += 2) for (let x = 0; x < W; x += 2) { const ax = x - dx, ay = y - dy; e += Math.abs((ax < 0 || ay < 0 || ax >= W || ay >= H ? -200 : A[ay * W + ax]) - B[y * W + x]); } return e; };
  const c0 = cost(0, 0); let best = { x: 0, y: 0 }, bc = c0;
  for (let dy = -R; dy <= R; dy++) for (let dx = -R; dx <= R; dx++) { if (!dx && !dy) continue; const e = cost(dx, dy); if (e < bc) { bc = e; best = { x: dx, y: dy }; } }
  return { ...best, gain: c0 ? bc / c0 : 1 };
}
// 예전 묶음 고치기 전용: 예전 loopBlend 가 끝 K칸(K = min(4, n/4))을 첫 칸과 (1-t):t 로 겹쳐 그린 것을 되돌려 원래 칸으로(곱한 알파 공간에서 빼기).
// 끝 K칸이 모두 반투명 몫이 튈 때만. → 되돌린 칸 수
function unblendTail(cells, S = cells.map(cellStat)) {
  const n = cells.length, K = Math.min(4, n >> 2);
  if (K < 1) return 0;
  const gs = S.filter(v => v.n).map(v => v.ghost).sort((x, y) => x - y), gmed = gs[gs.length >> 1] || 0; // 반투명 몫만 봄(겹친 끝 칸끼리는 앞뒤가 안 닮아 cellSpikes 잔상 조건엔 안 걸림)
  for (let i = n - K; i < n; i++) if (!S[i].n || S[i].ghost <= Math.max(gmed * 2, gmed + 0.02)) return 0;
  const W = cells[0].width, H = cells[0].height, f0 = cells[0].getContext('2d', { willReadFrequently: true }).getImageData(0, 0, W, H).data;
  for (let i = 0; i < K; i++) {
    const t = (i + 1) / (K + 1), c = cells[n - K + i], cg = c.getContext('2d', { willReadFrequently: true }), d = cg.getImageData(0, 0, W, H).data, o = new ImageData(W, H);
    for (let k = 0; k < d.length; k += 4) {
      const a = (d[k + 3] - t * f0[k + 3]) / (1 - t);
      if (a <= 2) continue;
      for (let j = 0; j < 3; j++) o.data[k + j] = Math.max(0, Math.min(255, (d[k + j] * d[k + 3] - t * f0[k + j] * f0[k + 3]) / (1 - t) / a));
      o.data[k + 3] = Math.min(255, a);
    }
    const nc = canvas(W, H); nc.getContext('2d').putImageData(o, 0, 0); cells[n - K + i] = nc;
  }
  return K;
}
// 남은 바탕 초록(몸에 보이는 점 가운데 초록 기운이 또렷한 점의 %) — 칸 여섯 장만 재서
function mfGreenLeft(frames) {
  let on = 0, green = 0;
  const pick = [...new Set([0, 1, 2, 3, 4, 5].map(i => Math.min(frames.length - 1, Math.round(i * (frames.length - 1) / 5))))];
  for (const i of pick) {
    const f = frames[i], c = canvas(f.width, f.height), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(f, 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    for (let j = 0; j < d.length; j += 8) { if (d[j + 3] <= 40) continue; on++; const gn = d[j + 1] - Math.max(d[j], d[j + 2]); if (gn > 14 && gn > d[j + 1] * 0.12) green++; }
  }
  return on ? (100 * green) / on : 0;
}
// start: 시작 그림의 몸 높이(이름에 적힌 "키NNN"), true = 예전 세로 맞춤(가장 긴 쪽 400), 없음 = 예전 보통(키 400·너비 560)
function mfCells(frames, start, opt = {}) {
  const st0 = mfSteady(frames, opt.id || '', opt.aspect || 0, opt.legs); frames = st0.frames;
  if (opt.id === 'cling' || opt.id === 'climb') { frames = wallPress(frames); st0.info.wall = frames.pressed; }
  let x0 = Infinity, y0 = Infinity, x1 = -1, y1 = -1;
  for (const c of frames) { const b = bboxOf(c); if (!b) continue; x0 = Math.min(x0, b.x); y0 = Math.min(y0, b.y); x1 = Math.max(x1, b.x + b.w); y1 = Math.max(y1, b.y + b.h); }
  if (x1 < 0) throw new Error(tl('초록을 빼니 아무것도 안 남았어요 — 바탕이 초록이 아닌 영상이에요'));
  const W = frames[0].width, pad = 2;
  x0 = Math.max(0, x0 - pad); y0 = Math.max(0, y0 - pad); x1 = Math.min(W, x1 + pad);
  const cells = frames.map(c => toCell(c, x1 - x0, y1 - y0, x0, y0));
  cells.odd = mfOdd(frames);
  // 같은 배율: vscale = 칸 높이 × z ÷ Hu — Hu 는 자른 틀 높이(640 바탕 환산), z 는 첫 장면 몸 높이 ÷ 시작 그림 몸 높이(mfStart: 높이 400, 너비 560 안)
  const Hv = frames[0].height, k640 = 640 / Hv, b0 = bboxOf(frames[0]);
  const z = b0 ? (b0.h * k640) / (typeof start === 'number' && start > 0 ? start : Math.min(400, 560 * b0.h / b0.w)) : 1;
  cells.z = z; cells.vs = H * z / ((y1 - y0) * k640);
  const cutAll = frames.every(c => { const b = bboxOf(c); return !b || b.y + b.h >= Hv - 2 || b.x <= 2 || b.x + b.w >= W - 2; });
  const top = frames.filter(c => { const b = bboxOf(c); return b && b.y <= 2; }).length; // 머리가 영상 위 끝에 닿은 칸 — 앱 0.9.5 는 이런 칸을 빼고, 4할 넘으면 그 동작을 안 넣음
  const green = mfGreenLeft(frames);
  cells.bad = [st0.info.start, st0.info.cut, frames.bg != null && frames.bg < 0.9 ? tl('바탕 초록이 탁해요') : '', green >= 1.5 ? tl('바탕 초록이 몸에 {pct}% 남았어요', { pct: green.toFixed(1) }) : '', top ? tl('머리가 위에서 잘린 칸 {n}개({total}칸 중)', { n: top, total: frames.length }) : '', cutAll ? tl('발(몸)이 화면 끝에서 잘렸어요') : ''].filter(Boolean).join('·');
  cells.fixed = [st0.info.size ? tl('크기 {n}칸', { n: st0.info.size }) : '', st0.info.floor ? tl('바닥 {n}칸', { n: st0.info.floor }) : '', st0.info.side ? tl('옆 밀림 {n}칸', { n: st0.info.side }) : '', st0.info.wall ? tl('벽 붙임 {n}칸', { n: st0.info.wall }) : ''].filter(Boolean).join('·');
  return cells;
}
// 한 번 나눈 영상은 이 브라우저에 칸 그림으로 둠 — 펫을 다시 열 때 영상을 받아 81칸씩 초록을 빼는 일을 안 함.
// 다 만든 영상은 안 바뀌니 주소가 열쇠. 150개(펫 6마리쯤)를 넘으면 비우고 다시 쌓음. 못 쓰는 브라우저면 그냥 예전처럼 나눔
const CELL_VER = 'c13', CELL_VER_ID = { turn: '.t1', climb: '.w1', cling: '.w1', wallplay: '.w1' }; // .t1: 돌아서기 좌우 되돌리기 뺌 · .w1: 벽 동작 칸마다 세로 줄 지움 — 그 동작만 영상에서 한 번 다시 나눔(다른 동작은 그대로)
// c13: 매달리기·벽 타기 칸마다 손발을 벽에 붙임(wallPress). c12: 바닥 동작 칸마다 발줄 맞춤(floorFit) — 예전 칸 그림은 영상에서 한 번 다시 나눔(크레딧 없음). c11: 칸마다 크기 바꾸기 뺌 — 예전 칸 그림(줄였다 말았다 한 것)은 영상에서 한 번 다시 나눔(크레딧 없음). c10: 그늘·빛 섞임 빼기(clean)·크기 바닥 맞추기 — 예전 칸 그림은 다시 나눔
let cellDbP = null;
const cellDb = () => cellDbP || (cellDbP = new Promise((ok, no) => { const r = indexedDB.open('petStudioCells', 1); r.onupgradeneeded = () => r.result.createObjectStore('cells'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); }));
const cellTx = async (mode, fn) => { const db = await cellDb(); return new Promise((ok, no) => { const t = db.transaction('cells', mode), q = fn(t.objectStore('cells')); t.oncomplete = () => ok(q && q.result); t.onerror = t.onabort = () => no(t.error); }); };
const mfStartOf = (id, prompt) => { const k = /· 키(\d+)/.exec(prompt || ''); return k ? +k[1] : 0; };
// 벽 동작: 영상이 그려 넣은 벽판의 경계 줄 지우기(벽판은 짙은 초록이라 빠지는데 왼쪽 끝의 가는 회색 줄이 위아래 끝까지 남아 몸 높이를 640 으로 잼).
// 모든 장면에서 위아래 9할 넘게 찬 세로 줄(이어진 폭 32점@640 까지)만 지움 — 앱 strip_wall 과 같은 규칙
function stripWall(frames) {
  const w = frames[0].width, h = frames[0].height, full = new Uint8Array(w).fill(1), pics = [];
  for (const f of new Set(frames)) {
    const c = canvas(w, h), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(f, 0, 0);
    const im = g.getImageData(0, 0, w, h), d = im.data;
    for (let x = 0; x < w; x++) { if (!full[x]) continue; let n = 0; for (let y = 0; y < h; y++) if (d[(y * w + x) * 4 + 3] > 40) n++; if (n < h * 0.9) full[x] = 0; }
    pics.push([f, c, g, im]);
  }
  const cols = [];
  for (let x = 0; x < w; x++) { if (!full[x]) continue; let e = x; while (e + 1 < w && full[e + 1]) e++; if (e - x + 1 <= Math.ceil(w * 0.05)) for (let i = Math.max(0, x - 2); i <= Math.min(w - 1, e + 2); i++) cols.push(i); x = e; }
  if (!cols.length) return frames;
  for (let x = Math.min(...cols); x < w; x++) if (!cols.includes(x)) cols.push(x); // 벽은 늘 오른쪽 — 줄 왼쪽 끝부터 오른쪽 끝까지 다 지움(줄 옆 열이 장면마다 3~9할씩 남아 깜빡이는 세로줄이 됨)
  const map = new Map();
  for (const [f, c, g, im] of pics) { for (const x of cols) for (let y = 0; y < h; y++) im.data[(y * w + x) * 4 + 3] = 0; g.putImageData(im, 0, 0); map.set(f, c); }
  const out = frames.map(f => map.get(f)); out.bg = frames.bg; return out;
}
// 벽 동작의 가는 세로 줄을 칸마다 지움(잰 예: 벽 타기 오른쪽 끝 진한 회색 줄, 85/98/98·폭 5~7점·살짝 기울고 몇 칸엔 없음).
// stripWall 은 모든 장면에 다 찬 줄만 지워 이런 줄이 남았음. 앱 pack.rs strip_wall_lines 와 같은 규칙:
// 오른쪽 3할 안에서 위나 아래 끝 3줄에 닿고 높이 85% 넘게 찬 가는 줄(폭 12% 까지) → 그 줄 색 가운데 값에서 48 안쪽인 점과 불투명도 40 이하인 점을 양옆 6줄까지 투명하게
function stripWallLines(frames) {
  const w = frames[0].width, h = frames[0].height;
  if (w < 8 || h < 8) return frames;
  const x0 = Math.floor(w * 7 / 10), maxRun = Math.max(3, Math.floor(w * 12 / 100)), need = Math.floor(h * 85 / 100), map = new Map();
  for (const f of new Set(frames)) {
    const c = canvas(w, h), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(f, 0, 0);
    const im = g.getImageData(0, 0, w, h), d = im.data, cols = new Uint8Array(w);
    for (let x = x0; x < w; x++) { let n = 0, edge = false; for (let y = 0; y < h; y++) if (d[(y * w + x) * 4 + 3] > 40) { n++; if (y < 3 || y >= h - 3) edge = true; } cols[x] = edge && n >= need ? 1 : 0; }
    let hit = false;
    for (let x = x0; x < w;) {
      if (!cols[x]) { x++; continue; }
      const s0 = x; while (x < w && cols[x]) x++;
      if (x - s0 > maxRun) continue; // 넓은 벽판은 stripWall 이 봄
      const px = [[], [], []];
      for (let cx = s0; cx < x; cx++) for (let y = 0; y < h; y++) { const i = (y * w + cx) * 4; if (d[i + 3] > 200) for (let k = 0; k < 3; k++) px[k].push(d[i + k]); }
      if (!px[0].length) continue;
      const col = px.map(v => { v.sort((p, q) => p - q); return v[v.length >> 1]; });
      for (let cx = Math.max(0, s0 - 6); cx < Math.min(w, x + 6); cx++) for (let y = 0; y < h; y++) {
        const i = (y * w + cx) * 4;
        if (d[i + 3] > 0 && (d[i + 3] <= 40 || (Math.abs(d[i] - col[0]) <= 48 && Math.abs(d[i + 1] - col[1]) <= 48 && Math.abs(d[i + 2] - col[2]) <= 48))) d[i] = d[i + 1] = d[i + 2] = d[i + 3] = 0;
      }
      hit = true;
    }
    if (hit) { g.putImageData(im, 0, 0); map.set(f, c); }
  }
  if (!map.size) return frames;
  const out = frames.map(f => map.get(f) || f); out.bg = frames.bg; out.lines = map.size; return out;
}
async function mfCellsOf(url, loop, keep, wallFit, wall, opt = {}) {
  const key = `${CELL_VER}${CELL_VER_ID[opt.id] || ''}|${url}|${loop}|${opt.clean ? 'k' : ''}|${opt.id || ''}|${opt.aspect ? opt.aspect.toFixed(2) : ''}|${opt.legs || ''}`;
  try {
    const hit = await cellTx('readonly', s => s.get(key));
    if (hit && hit.sheet && hit.n) {
      const cells = cutSheet(await loadImg(hit.sheet), hit.cols, Math.ceil(hit.n / hit.cols), hit.n);
      return Object.assign(cells, hit.info);
    }
  } catch (e) { /* 기억을 못 읽으면 새로 나눔 */ }
  const frames = await mfFrames(url, loop, keep, opt.clean), cells = mfCells(wall ? stripWallLines(stripWall(frames)) : frames, wallFit, opt);
  for (const f of new Set(frames)) if (f.close) f.close();
  (async () => {
    const n = cells.length, w = cells[0].width, cols = Math.max(1, Math.min(n, 16, Math.floor(8192 / w))), sh = canvas(cols * w, Math.ceil(n / cols) * H), g = sh.getContext('2d');
    cells.forEach((c, i) => g.drawImage(c, (i % cols) * w, Math.floor(i / cols) * H));
    const sheet = await new Promise(ok => sh.toBlob(ok, 'image/png'));
    if (!sheet) return;
    if ((await cellTx('readonly', s => s.count())) > 150) await cellTx('readwrite', s => s.clear());
    await cellTx('readwrite', s => s.put({ sheet, n, cols, info: { odd: cells.odd, vs: cells.vs, z: cells.z, bad: cells.bad, fixed: cells.fixed } }, key));
  })().catch(() => {});
  return cells;
}
// 되풀이를 못 맞춘 영상(정면에서 걷기 시작·힉스필드 영상 등): 처음과 끝이 가장 닮은 한 주기를 잘라 냄.
// 주기는 영상의 4할(5초 영상이면 2초) 이상 — 10칸으로 두면 바로 옆 칸끼리가 늘 가장 닮아 0.6초짜리로 잘렸음
// 영상 칸 다듬기(공방이 영상을 넣을 때마다): 되풀이 자르기 → 튀는 칸 → 되풀이 이음 → 돌아서기 → 색(쉬기가 먼저 있을 때만 — 쉬기를 나중에 다시 만들면 다른 동작 색은 그대로). → { cells, note(저절로 고친 것) }
// 되풀이 이음매는 예전엔 끝 4칸에 첫 칸을 겹쳐 그렸는데(loopBlend) 그게 두 겹·잔상으로 보였음
// → 그림은 섞지 않고 몸 자리만 되돌림(loopJoin)
function mfAfter(cells, id, loopOn, loop) {
  const notes = [];
  if (loopOn && loop === 'off' && cells.length > 2) cells = loopCut(cells, LOOP_STEP.has(id));
  let r = spikeFix(cells); cells = r.cells; notes.push(r.note); // 되풀이 자르기 뒤(칸을 빼도 한 주기 자리가 안 밀림)
  if (loopOn) { r = loopJoin(cells, id); cells = r.cells; notes.push(r.note); }
  if (id === 'turn') cells = turnCut(cells, 16, walkRef());
  const idle = id !== 'idle' && st.motions.idle && !st.motions.idle.ph && st.motions.idle.frames;
  if (idle && idle.length) { r = toneMatch(cells, toneOf(idle)); cells = r.cells; notes.push(r.note); }
  return { cells, note: notes.filter(Boolean).join('·') };
}
// step: 발을 번갈아 딛는 동작(걷기·벽 타기·춤)은 되감으면 뒷걸음이 되니 늘 한 주기만 자름
const LOOP_STEP = new Set(['walk', 'climb', 'dance', 'sleep']); // 잠: 되감으면 누웠다가 거꾸로 일어남 — 누운 구간에서 한 주기만
function loopCut(cells, step) {
  const n = cells.length;
  if (n < 24) return cells;
  const sig = cells.map(c => { const t = canvas(24, 24), g = t.getContext('2d', { willReadFrequently: true }); g.drawImage(c, 0, 0, 24, 24); return g.getImageData(0, 0, 24, 24).data; });
  const diff = (a, b) => { let s = 0; for (let i = 0; i < a.length; i++) s += Math.abs(a[i] - b[i]); return s; };
  const min = Math.max(16, Math.round(n * 0.4));
  let best = null;
  for (let a = 0; a + min < n; a++)
    for (let b = a + min; b < n; b++) { const d = diff(sig[a], sig[b]); if (!best || d < best.d) best = { a, b, d }; }
  if (!best) return cells;
  if (step) return cells.slice(best.a, best.b);
  // 고른 주기가 영상의 큰 움직임을 놓치면(시무룩: 4초 영상에서 가만히 있는 앞 2초만 잘렸음: 고개는 그 뒤에 숙임)
  // 자르지 않고 통째로 씀. 끝 자세가 처음과 다르면 거꾸로 되감아 붙여 이음매 없이 되풀이(앱이 받는 240칸을 넘으면 고르게 솎음)
  let all = 0, cut = 0;
  for (let i = 1; i < n; i++) all = Math.max(all, diff(sig[0], sig[i]));
  for (let i = best.a + 1; i < best.b; i++) cut = Math.max(cut, diff(sig[best.a], sig[i]));
  if (cut >= all * 0.5) return cells.slice(best.a, best.b);
  let out = cells.slice();
  if (diff(sig[0], sig[n - 1]) > all * 0.25) out = out.concat(cells.slice(1, n - 1).reverse());
  if (out.length > 240) { const k = out.length / 240; out = Array.from({ length: 240 }, (_, i) => out[Math.floor(i * k)]); }
  return out;
}
// 돌아서기: 아이콘펫은 돌아서기를 0.6~0.8초만 보임 — 영상은 5초쯤이고 실제로 도는 곳은 가운데라
// 앞머리(아직 오른쪽을 보는 곳)만 나오고 바로 뒤집혔음 → 처음 자세·끝 자세와 달라지는 구간만 남기고, TURN_SECS 를 넘으면 고르게 솎음(앱 0.9.15 trim_turn 과 같은 셈)
const TURN_SECS = 2.0; // 3.4초(54칸) 도는 영상을 1.1초로 줄이면 3배 빨라 휙 도는 것처럼 보임 → 2초(앱 0.9.25 와 같게)
// 몸 둘레에 맞춘 24×24 그림(색·투명) — 자세 견주기용. flip: 좌우로 뒤집어서
function poseOf(c, flip) {
  const t = canvas(64, 64), g = t.getContext('2d', { willReadFrequently: true }); g.drawImage(c, 0, 0, 64, 64);
  const d = g.getImageData(0, 0, 64, 64).data; let x0 = 64, y0 = 64, x1 = -1, y1 = -1;
  for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) if (d[(y * 64 + x) * 4 + 3] > 40) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
  if (x1 < x0) return null;
  const o = canvas(24, 24), og = o.getContext('2d', { willReadFrequently: true });
  if (flip) { og.translate(24, 0); og.scale(-1, 1); }
  og.drawImage(t, x0, y0, x1 - x0 + 1, y1 - y0 + 1, 0, 0, 24, 24);
  const q = og.getImageData(0, 0, 24, 24).data, v = new Float32Array(q.length);
  for (let i = 0; i < q.length; i += 4) { const a = q[i + 3] / 255; v[i] = q[i] * a; v[i + 1] = q[i + 1] * a; v[i + 2] = q[i + 2] * a; v[i + 3] = q[i + 3]; }
  return v;
}
const poseDiff = (a, b) => { let k = 0; for (let i = 0; i < a.length; i++) k += Math.abs(a[i] - b[i]); return k / a.length; };
// 걷기 그림이 있으면: 돌아서기 영상에서 "걷기처럼 오른쪽을 보는 장면"부터 "걷기를 뒤집은 것처럼 왼쪽을 보는 장면"까지만 씀
// (정면에서 한 바퀴 돌아 정면으로 끝나는 영상이면, 다 돌고 걷기로 넘어갈 때 그림이 홱 뒤집혀 보임).
// 왼쪽 → 오른쪽으로 도는 영상이면 거꾸로 돌려 씀. 그런 장면을 못 찾으면 null(예전 방식으로)
function turnSpan(cells, walk) {
  if (!walk || !walk.length || cells.length < 6) return null;
  const refs = [...new Set([0, 1, 2, 3].map(k => Math.floor(k * walk.length / 4)))].map(i => walk[i]);
  const R = refs.map(w => poseOf(w, false)).filter(Boolean), L = refs.map(w => poseOf(w, true)).filter(Boolean);
  if (!R.length) return null;
  const dR = [], dL = [];
  for (const c of cells) { const v = poseOf(c, false); dR.push(v ? Math.min(...R.map(r => poseDiff(v, r))) : Infinity); dL.push(v ? Math.min(...L.map(l => poseDiff(v, l))) : Infinity); }
  const arg = d => d.reduce((m, v, i) => (v < d[m] ? i : m), 0), a = arg(dR), b = arg(dL);
  const all = [...dR, ...dL].filter(Number.isFinite).sort((x, y) => x - y), med = all[all.length >> 1] || 0;
  if (Math.abs(a - b) < 3 || !(dR[a] < med * 0.85) || !(dL[b] < med * 0.85)) return null;
  const out = []; for (let i = a; i !== b; i += a < b ? 1 : -1) out.push(i); out.push(b);
  return out;
}
function turnCut(cells, fps = 16, walk = null) {
  const n = cells.length, cap = Math.max(4, Math.floor(TURN_SECS * fps));
  const span = turnSpan(cells, walk);
  if (span) return (span.length > cap ? Array.from({ length: cap }, (_, k) => span[Math.round(k * (span.length - 1) / (cap - 1))]) : span).map(i => cells[i]);
  if (n <= cap) return cells;
  const sig = cells.map(c => { const t = canvas(32, 32), g = t.getContext('2d', { willReadFrequently: true }); g.drawImage(c, 0, 0, 32, 32); const d = g.getImageData(0, 0, 32, 32).data, m = new Uint8Array(1024); for (let i = 0; i < 1024; i++) m[i] = d[i * 4 + 3] > 128 ? 1 : 0; return m; });
  const area = Math.max(1, sig[0].reduce((a, b) => a + b, 0)), thr = Math.max(4, area / 25); // 그려진 넓이의 4% 넘게 바뀌면 움직임
  const differ = (a, b) => { let k = 0; for (let i = 0; i < 1024; i++) if (sig[a][i] !== sig[b][i]) k++; return k > thr; };
  let first = 0, last = n - 1;
  for (let i = 1; i < n; i++) if (differ(i, 0)) { first = i - 1; break; }
  for (let i = n - 2; i >= first; i--) if (differ(i, n - 1)) { last = i + 1; break; }
  if (last < first + 2) { first = 0; last = n - 1; } // 움직임을 못 찾음 → 통째로 솎음
  const keep = []; for (let i = first; i <= last; i++) keep.push(i);
  const pick = keep.length > cap ? Array.from({ length: cap }, (_, k) => keep[Math.round(k * (keep.length - 1) / (cap - 1))]) : keep;
  return pick.map(i => cells[i]);
}
// 한 동작 만들기 — kind: 시작 그림이 어디서 왔나(self·idle·photo)
// 동작 하나의 판정 글: 사람이 정한 것이 들어가는 부분만(표현·수정사항·몸 모양·움직임) — 모두 만들기는 이 글들을 한 번에 물어 둠
function mfGuardText(id) { const a = mfAct(id), p = mfPlan() || {}, fix = [mf.fixAll, mf.fix[id]].map(v => (v || '').trim()).filter(Boolean).join('. '); return [`${BY[id].ko}: ${a[0]}`, a[1], fix, p.shape, p.shapeKo, p.moves, p.movesKo].filter(Boolean).join('\n'); }
// 동작 만들기 [멈추기]: 앱이 그 AI 실행을 끝냄. 아직 보내기 전이면 보내지 않음. 멈추면 그 동작 단추가 바로 살아남
const mfStoppable = id => { const j = mf.jobs[id]; return !!(j && j.busy && mfBusy(id)); };
async function mfStop(ids) {
  for (const id of ids) {
    const j = mf.jobs[id];
    if (!j || !j.busy) continue;
    if (j.id) { const why = await jobStop(j.id); if (why) { j.stage = tl('멈추지 못했어요 — {why}', { why }); continue; } }
    j.stopped = tl('멈췄어요 — 다시 만들 수 있어요'); j.err = j.stopped; j.busy = false;
  }
  refresh(); renderMf();
}
// 영상 모델에 가는 문장 전체(만들기와 더하기 창 미리 보기가 같은 글) — x: 아직 안 더한 감정·행동(창에서)
function mfRefined(id, x, loop, has, fix) {
  const act = x ? extraAct(x) : mfAct(id), legs = mfBase().legs, body = MF_BODY[legs] || MF_BODY.two, once = x ? !x.loop : !(BY[id] || {}).loop;
  const negs = mfNeg(act, body, mfSideView(id, x)), negLine = has('negative_prompt') ? '' : ` Never show any of these: ${[...new Set(negs.split(', '))].filter(w => w !== 'zoom in').join(', ')}.`;
  return { negs, text: `${mfHead(legs)} ${act[1]}${mfBaseLine(id, x)} ${body.tail}${loop === 'on' || (once && id !== 'turn') ? MF_LOOP : ''}${fix ? ` Additional direction from the owner (follow it, but keep the size and framing rules): ${fix}.` : ''}${negLine}` };
}
const mfHas = () => { const f = mf.hfFields; return k => !!(f && f.has(k)); }; // 고른 모델이 가진 설정 칸인가
async function mfMake(id, src, kind) {
  const meta = BY[id], act = mfAct(id), legs = mfBase().legs, seq = st.loadSeq, model = mf.eng;
  const has = mfHas(), fieldList = mf.hfFieldList;
  const pet = ($('pet-name').value || '').trim() || '펫';
  const job = mf.jobs[id] = { busy: true, seq, pet: ($('pet-name').value || '').trim(), stage: tl('시작 그림 올리는 중'), t0: Date.now() };
  const show = () => { if (id === st.sel) renderMf(); };
  renderList(); show();
  try {
    // 수정사항: 모든 동작에 적은 것 + 이 동작에 적은 것
    const fix = [mf.fixAll, mf.fix[id]].map(v => (v || '').trim()).filter(Boolean).join('. ');
    const start = mfStart(src, id), png = await new Promise(ok => start.toBlob(ok, 'image/png'));
    const ref = await mfApi(`${MF}api/refs?name=${encodeURIComponent(`펫 공방 ${pet} ${meta.ko} 첫 장면`)}`, { body: png });
    // 되풀이: 끝 장면 = 시작 그림(돌아서기는 좌우 뒤집은 시작 그림). 걷기는 옆모습(걷기 칸·캐릭터 옆)에서 시작할 때만 — 정면에서 시작하면 뒤에서 한 주기를 잘라 냄
    // 한 번 도는 동작(놀람·아야·폴짝·착지…)도 끝 장면이 시작 자세여야 쉬기로 돌아갈 때 안 튐 → 켬. 잠은 다시 일어나지 않게 끔(누운 구간에서 한 주기를 잘라 돌림)
    let loop = id === 'turn' ? 'flip' : id === 'sleep' ? 'off' : !meta.loop || id !== 'walk' || kind === 'self' || kind === 'char' ? 'on' : 'off';
    if (!has('loop')) loop = 'off';
    const params = mfHfParams(fieldList, id);
    if (has('loop')) params.loop = loop;
    if (has('polish')) params.polish = 'high';
    // 빼기 글: 모델에 칸이 있으면 그 칸에, 없으면(힉스필드 Seedance 2.5 — 빼기 글이 아예 안 감) 문장 끝에 "Never show" 로
    const { negs, text: refined } = mfRefined(id, null, loop, has, fix);
    if (has('negative_prompt')) params.negative_prompt = negs;
    const plan = {
      kind: 'video', model, keep_model: true, refine: false,
      prompt: `펫 공방 ${pet} ${meta.ko} — ${act[0]}${MF_WALL.has(id) ? WALL_MARK : ''} · 키${start.bodyH}${start.rot ? ' · 돌림' : ''} · 기준 ${BASE_KO[legs]}${fix ? ` · 수정: ${fix}` : ''}`,
      refined, params, refs: [ref.id], ref_role: 'start_image', external_ok: true,
    };
    { job.stage = tl('안전 기준 확인 중'); show(); const g = await guardText(mfGuardText(id)); if (g) throw new Error(guardSay(g)); } // ② 보내기 전에
    if (job.stopped) throw new Error(job.stopped); // 보내기 전에 [멈추기]
    const made = await mfApi(`${MF}api/jobs`, { json: plan });
    job.id = made.job.id; job.stage = made.job.stage || tl('차례 기다리는 중'); show();
    if (job.stopped) { await jobStop(job.id); throw new Error(job.stopped); } // 보내는 사이 [멈추기]
    let file = null, miss = 0;
    while (!file) {
      await mfWait(5000);
      if (job.stopped) throw new Error(job.stopped);
      let v;
      try { v = (await mfApi(`${MF}api/jobs/${job.id}`)).job; miss = 0; }
      catch (e) {
        if (e.status === 404 || ++miss > 36) throw e; // 망이 3분 넘게 끊기면 그만
        continue;
      }
      if (v.status === 'failed') throw new Error(v.error || tl('AI 가 만들지 못했어요'));
      if (v.status === 'done') {
        hfLeft(true);
        file = (v.files || []).find(f => f.kind === 'video');
        if (!file) throw new Error(tl('다 됐다는데 영상 파일이 없어요'));
      } else { job.stage = v.stage || tl('만드는 중'); show(); }
    }
    { job.stage = tl('만든 영상 확인 중'); show(); const g = await guardResult(job.id); if (g) throw new Error(guardSay(g, '넣지 않았어요')); } // ③ 첫 장면을 보고
    if (seq !== st.loadSeq) throw new Error(tl('그사이 다른 펫을 열어서 넣지 않았어요 — 영상은 [전에 만든 영상 찾기]에 있어요(일 #{id})', { id: job.id }));
    job.stage = tl('칸으로 나누는 중'); show();
    const run = mf.queue.catch(() => {}).then(() => mfCellsOf(MF + file.url, loop, false, mfStartOf(id, plan.prompt), MF_WALL.has(id), { id, clean: kind === 'char' && mfClean(), aspect: start.aspect, legs: mfBase().legs })); // 여럿이 끝나도 하나씩 나눔
    mf.queue = run;
    let cells = await run;
    const wf = kind === 'char' ? mfWorldFix(id, plan.prompt) : 1, odd = cells.odd, more = { vs: cells.vs ? cells.vs * wf : cells.vs, wf, z: cells.z, bad: cells.bad, fixed: [cells.fixed, wf !== 1 ? tl('앞모습과 같은 배율(×{x})', { x: (1 / wf).toFixed(2) }) : ''].filter(Boolean).join('·'), job: job.id };
    { const fx = cells.fixed, r = mfAfter(cells, id, meta.loop, loop); cells = r.cells; cells.fixed = [fx, r.note].filter(Boolean).join('·'); more.fixed = [more.fixed, r.note].filter(Boolean).join('·'); }
    { job.stage = tl('만든 영상 확인 중'); show(); const g = await guardResult(job.id); if (g) throw new Error(guardSay(g, '넣지 않았어요')); } // ③ 첫 장면을 보고
    if (seq !== st.loadSeq) throw new Error(tl('그사이 다른 펫을 열어서 넣지 않았어요 — 영상은 [전에 만든 영상 찾기]에 있어요(일 #{id})', { id: job.id }));
    mf.undo[id] = { seq, prev: st.motions[id] || null };
    st.mine = true;
    setMotion(id, cells, { fps: 16, loop: meta.loop, odd, ...more });
    job.done = tl('{n}칸 넣었어요 · 칸 {w}×{h} · 일 #{id}', { n: cells.length, w: st.motions[id].w, h: H, id: job.id }) + (cells.fixed ? tl(' · 저절로 맞춤: {fixed}', { fixed: cells.fixed }) : '');
    mfFit(id, job.id, act[1]); // 문장대로 움직였나 — AI 판정(크레딧 없음)
  } catch (e) {
    job.err = job.stopped || e.message || tl('만들지 못했어요');
  } finally {
    job.busy = false;
    refresh();
  }
}
