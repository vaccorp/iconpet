// 재기 — 동작끼리 몸 높이·바닥선·평균 색이 얼마나 같은지 숫자로.
// 구운 묶음(target/bake/<id>/pet.json + 칸 그림)과 이 컴퓨터에 깔린 영상 펫(앱이 넣은 move-*.png 움직이는 PNG)을 같은 셈으로 잰다.
//   몸 높이: 칸마다 불투명 점(알파 > 40)의 위아래 끝 → 동작마다 가운데값. 화면 크기로 견주려 vscale(앱 fit 넷째 값)을 되돌림. 쉬기 = 1
//   바닥선: 동작마다 가장 낮은 점(발이 닿는 줄)의 칸 아래로부터 거리(점). 영상 펫은 앱이 fit 첫째 값으로 따로 맞추므로 그 값도 함께 적음
//   색: 동작마다 진한 점(알파 > 200)의 평균 색을 Lab 으로 → 쉬기와의 차이 ΔE(CIE76).
//       구운 펫은 효과 없이 구운 같은 칸(target/bake-nofx)으로 재서 하트·Zzz 가 섞이지 않음. 영상 펫은 효과가 그림에 박혀 있어 섞인 채로
// 공정하게 견주려 셋으로 나눔:
//   서는 동작(STAND) — 자세가 비슷해 몸 높이가 같아야 하는 동작. 높이 비는 이것으로
//   바닥 동작 — 벽·공중 동작(OFF)을 뺀 것. 바닥선은 이것으로
//   모든 동작 — 참고로 함께 적음(눕기·벽 타기처럼 자세가 바뀌는 높이 차이도 섞임)
const SOLID = 40, OPAQUE = 200;
const WALL = new Set(['climb', 'cling', 'wallplay']);
const STAND = new Set(['idle', 'walk', 'turn', 'think', 'work', 'hello', 'cheer', 'sad', 'look', 'surprised', 'angry', 'love', 'shy', 'ouch', 'dance']);
const OFF = new Set(['climb', 'cling', 'wallplay', 'fly', 'fall']);

function srgbToLab([r, g, b]) {
  const lin = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
  const R = lin(r), G = lin(g), B = lin(b);
  const X = (0.4124 * R + 0.3576 * G + 0.1805 * B) / 0.95047, Y = 0.2126 * R + 0.7152 * G + 0.0722 * B, Z = (0.0193 * R + 0.1192 * G + 0.9505 * B) / 1.08883;
  const f = t => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  return [116 * f(Y) - 16, 500 * (f(X) - f(Y)), 200 * (f(Y) - f(Z))];
}
/** 두 칸의 점마다 차이(RGBA 절댓값 합)의 평균 */
function frameDiff(a, b) {
  let t = 0;
  for (let i = 0; i < a.length; i++) t += Math.abs(a[i] - b[i]);
  return t / (a.length / 4);
}
/** 되풀이 이음매 = d(끝 → 첫) ÷ 이웃 칸 차이 가운데값 (1 근처면 이음매가 안 보임, 클수록 튐) */
function seamOf(diffs, wrap) {
  const m = med(diffs), top = Math.max(...diffs);
  // jump: 끝 → 첫 차이가 동작 안에서 가장 큰 이웃 칸 차이보다도 1.1배 넘게 큼 = 되풀이할 때 눈에 띄게 튐
  return { r: m < 0.05 ? (wrap < 0.05 ? 1 : 99) : wrap / m, jump: wrap > top * 1.1 + 0.05 };
}
const dE = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const med = a => { const s = [...a].sort((x, y) => x - y); return s.length ? s[s.length >> 1] : 0; };
const r2 = v => Math.round(v * 100) / 100;

/** 칸 하나(ImageData) → { h, bottom(아래 빈 점), sum[r,g,b], n } */
function frameStats(d, w, h) {
  let y0 = h, y1 = -1, x0 = w, x1 = -1;
  const sum = [0, 0, 0];
  let n = 0;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const p = (y * w + x) * 4, a = d[p + 3];
      if (a > SOLID) { if (y < y0) y0 = y; if (y > y1) y1 = y; if (x < x0) x0 = x; if (x > x1) x1 = x; }
      if (a > OPAQUE) { sum[0] += d[p]; sum[1] += d[p + 1]; sum[2] += d[p + 2]; n++; }
    }
  }
  return y1 < 0 ? null : { h: y1 - y0 + 1, bottom: h - 1 - y1, sum, n, top: y0 === 0, left: x0 === 0, right: x1 === w - 1 };
}

/** 칸들 → 동작 하나의 숫자 */
function motionStats(frames, k, wall, seam) {
  const fs = frames.filter(Boolean);
  if (!fs.length) return null;
  const sum = [0, 0, 0];
  let n = 0;
  for (const f of fs) { sum[0] += f.sum[0]; sum[1] += f.sum[1]; sum[2] += f.sum[2]; n += f.n; }
  const rgb = n ? sum.map(v => v / n) : [0, 0, 0];
  const cut = fs.filter(f => f.top || f.left || (f.right && !wall)).length;
  return { seam, cut, hPx: med(fs.map(f => f.h)), hScreen: med(fs.map(f => f.h)) * k, floorPx: Math.min(...fs.map(f => f.bottom)), lab: srgbToLab(rgb), rgb: rgb.map(Math.round), frames: fs.length };
}

async function bitmapOf(url) {
  const b = await (await fetch(url)).blob();
  return createImageBitmap(b);
}

export async function all(baked, video, dir = 'bake') {
  const out = [];
  for (const id of baked) {
    const root = `/target/${dir}/${id}/`;
    let pet;
    try { pet = await (await fetch(root + 'pet.json')).json(); } catch { continue; }
    const ms = {};
    for (const [mid, m] of Object.entries(pet.motions)) {
      const bmp = await bitmapOf(root + m.file);
      const H = bmp.height / Math.ceil(m.frames / m.cols);
      const c = new OffscreenCanvas(m.w, H), g = c.getContext('2d', { willReadFrequently: true });
      const fs = [], diffs = [];
      let first = null, prev = null;
      for (let i = 0; i < m.frames; i++) {
        g.clearRect(0, 0, m.w, H);
        g.drawImage(bmp, (i % m.cols) * m.w, Math.floor(i / m.cols) * H, m.w, H, 0, 0, m.w, H);
        const d = g.getImageData(0, 0, m.w, H).data;
        fs.push(frameStats(d, m.w, H));
        if (prev) diffs.push(frameDiff(prev, d));
        first ??= d;
        prev = d;
      }
      ms[mid] = motionStats(fs, 1 / (m.vscale || 1), WALL.has(mid), m.loop && diffs.length > 2 ? seamOf(diffs, frameDiff(prev, first)) : null);
    }
    out.push(summarize('구움', pet.name, ms));
  }
  for (const v of video) {
    let char;
    try { char = await (await fetch(`/pets/${v.id}/char.json`)).json(); } catch { continue; }
    const ms = {};
    for (const mid of char.moves) {
      if (/^turn(in|out)$/.test(mid)) continue;
      const fit = char.fit?.[mid];
      const k = Array.isArray(fit) && fit.length >= 4 ? fit[3] : 1;
      try {
        const buf = await (await fetch(`/pets/${v.id}/move-${mid}.png`)).arrayBuffer();
        const dec = new ImageDecoder({ data: buf, type: 'image/png' });
        await dec.tracks.ready;
        const n = dec.tracks.selectedTrack.frameCount;
        const fs = [], diffs = [];
        let first = null, prev = null;
        for (let i = 0; i < n; i++) {
          const { image } = await dec.decode({ frameIndex: i });
          const w = image.displayWidth, h = image.displayHeight;
          const c = new OffscreenCanvas(w, h), g = c.getContext('2d', { willReadFrequently: true });
          g.drawImage(image, 0, 0);
          image.close();
          const d = g.getImageData(0, 0, w, h).data;
          if (prev && prev.length === d.length) diffs.push(frameDiff(prev, d));
          first ??= d;
          prev = d;
          const st = frameStats(d, w, h);
          // 화면 크기는 칸 높이 기준 몫이라 칸 높이가 달라도 견줄 수 있게 256 으로 환산
          if (st) { st.h = st.h * 256 / h; st.bottom = st.bottom * 256 / h; }
          fs.push(st);
        }
        dec.close();
        const loop = !(char.once || []).includes(mid);
        ms[mid] = motionStats(fs, k, WALL.has(mid), loop && diffs.length > 2 && prev.length === first.length ? seamOf(diffs, frameDiff(prev, first)) : null);
        if (ms[mid] && Array.isArray(fit)) ms[mid].appFoot = r2(fit[0] * 256);
      } catch (e) { console.warn(v.name, mid, e.message); }
    }
    out.push(summarize('영상', v.name, ms));
  }
  return out;
}

function summarize(kind, name, ms) {
  const ids = Object.keys(ms).filter(k => ms[k]);
  const idle = ms.idle || ms[ids[0]];
  const span = (keys, f) => { const v = keys.map(f); return { min: r2(Math.min(...v)), max: r2(Math.max(...v)), ratio: r2(Math.max(...v) / Math.max(1e-6, Math.min(...v))), spread: r2(Math.max(...v) - Math.min(...v)) }; };
  const rel = k => ms[k].hScreen / idle.hScreen;
  const stand = ids.filter(k => STAND.has(k)), ground = ids.filter(k => !OFF.has(k));
  const des = ids.filter(k => k !== 'idle').map(k => dE(ms[k].lab, idle.lab));
  const desStand = stand.filter(k => k !== 'idle').map(k => dE(ms[k].lab, idle.lab));
  const mean = a => r2(a.reduce((x, y) => x + y, 0) / Math.max(1, a.length));
  return {
    kind, name, motions: ids.length, stand: stand.length, ground: ground.length,
    height: { stand: span(stand, rel), all: span(ids, rel), idlePx: Math.round(idle.hPx) },
    floor: { ground: span(ground, k => ms[k].floorPx), all: span(ids, k => ms[k].floorPx) },
    color: { meanDE: mean(des), maxDE: r2(Math.max(0, ...des)), standMeanDE: mean(desStand), standMaxDE: r2(Math.max(0, ...desStand)) },
    cut: ids.reduce((a, k) => a + ms[k].cut, 0),
    seam: (() => { const ss = ids.filter(k => ms[k].seam != null).map(k => ms[k].seam), v = ss.map(x => x.r); return { loops: v.length, median: r2(med(v)), max: r2(Math.max(0, ...v)), over2: v.filter(x => x > 2).length, jumps: ss.filter(x => x.jump).length, jumpIds: ids.filter(k => ms[k].seam?.jump) }; })(),
    per: Object.fromEntries(ids.map(k => [k, { h: r2(rel(k)), floor: r2(ms[k].floorPx), dE: r2(dE(ms[k].lab, idle.lab)), cut: ms[k].cut, seam: ms[k].seam == null ? null : r2(ms[k].seam.r), jump: ms[k].seam?.jump || false, rgb: ms[k].rgb, ...(ms[k].appFoot !== undefined ? { appFoot: ms[k].appFoot } : {}) }])),
  };
}

/** 두 구운 묶음(같은 재료를 다르게 구운 것 — 면 줄이기 전·뒤 같은)을 칸마다 견줌.
 *  → { pixels, alphaDiffPct(불투명 여부가 다른 점 %), meanDE·p99DE(둘 다 불투명한 점의 색 차이 ΔE76) } */
export async function compare(a, b, dir = 'bake') {
  const pa = await (await fetch(`/target/${dir}/${a}/pet.json`)).json(), pb = await (await fetch(`/target/${dir}/${b}/pet.json`)).json();
  let n = 0, alpha = 0, des = [];
  const ka = Object.keys(pa.motions).sort().join(), kb = Object.keys(pb.motions).sort().join();
  if (ka !== kb) return { error: '동작 목록이 다름' };
  for (const id of Object.keys(pa.motions)) {
    const ma = pa.motions[id], mb = pb.motions[id];
    if (!mb || ma.w !== mb.w || ma.frames !== mb.frames) return { error: `${id}: 칸 크기·수가 다름` };
    const ia = await bitmapOf(`/target/${dir}/${a}/${ma.file}`), ib = await bitmapOf(`/target/${dir}/${b}/${mb.file}`);
    const c = new OffscreenCanvas(ia.width, ia.height), g = c.getContext('2d', { willReadFrequently: true });
    g.drawImage(ia, 0, 0);
    const da = g.getImageData(0, 0, c.width, c.height).data;
    g.clearRect(0, 0, c.width, c.height);
    g.drawImage(ib, 0, 0);
    const db = g.getImageData(0, 0, c.width, c.height).data;
    for (let i = 0; i < da.length; i += 4) {
      const oa = da[i + 3] >= OPAQUE, ob = db[i + 3] >= OPAQUE;
      if (!oa && !ob) continue;
      n++;
      if (oa !== ob) { alpha++; continue; }
      if ((n & 3) !== 0) continue; // 색은 네 점에 하나만(빠르게)
      const x = srgbToLab([da[i], da[i + 1], da[i + 2]]), y = srgbToLab([db[i], db[i + 1], db[i + 2]]);
      des.push(Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]));
    }
  }
  des.sort((p, q) => p - q);
  if (!n || !des.length) return { pixels: n, alphaDiffPct: n ? +((100 * alpha) / n).toFixed(2) : 0, meanDE: null, p99DE: null };
  return { pixels: n, alphaDiffPct: +((100 * alpha) / n).toFixed(2), meanDE: +(des.reduce((s, v) => s + v, 0) / des.length).toFixed(2), p99DE: +des[Math.floor(des.length * 0.99)].toFixed(2) };
}
