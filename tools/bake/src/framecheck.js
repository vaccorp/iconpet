// 칸마다 그림으로 재기(눈으로 하나씩 찾지 않게) — 뼈 없는 영상 펫도 구운 펫과 같은 셈.
// 구운 묶음(pet.json + 칸 그림)과 앱에 깔린 펫(char.json + move-*.png 움직이는 PNG)을 모두 읽음. 칸마다
//   (a) 바닥에 서는 동작(STAND): 가장 낮은 불투명 줄(알파 > 40)과 바닥선 사이 — 뜸(+)·바닥 밑(−). 바닥선 = 묶음 motions[id].foot · 앱 fit[id][0](칸 아래에서 몫)
//   (b) 실루엣 넓이: ① 앞 칸 대비 한 칸 만에 35% 넘게 바뀜(|ln 비| > 0.3) — 장면이 끊기거나(붕붕이 날기 #83 옆→정면) 배경이 새는(붕붕이 생각 #21 초록) 깨짐.
//       일부러 자세가 바뀌는 것은 칸마다 11% 안쪽으로 천천히 바뀜(복댕이 돌아서기·심심), 굽는 펫의 가장 큰 것은 판다 점프 웅크림→뜀 0.23
//       ② 그 동작 가운데값 대비 0.7~1.4 밖 — 다만 자세가 일부러 바뀌는 동작(POSE: 돌아서기 정면↔옆, 심심 앉기↔눕기, 화남 털 부풂)은 ①만 봄
//       (쉬기와 견주면 보는 방향만 달라도 넓이가 크게 달라 동작 안에서만 견줌)
//   (c) 벽 타기·매달리기: 칸 오른쪽 끝(벽)과 몸 위 절반(손)·아래 절반(발)의 가장 오른쪽 점 사이. 벽에서 놀기는 동작 안에서 위 절반이 한 번이라도 닿는지
// 값의 단위 '점' = 칸 높이 256 기준 점을 쉬기와 같은 화면 배율로 고친 것(묶음 vscale·scale, 앱 fit 넷째 값). 문턱: 뜸·바닥 밑 1.5점, 벽 3점
// 결과: { frames, bad, motions: { id: { n, bad, gap:[최소,최대], area, step(앞 칸 대비 가장 큰 |ln 비|), wall:[위,아래], tap, why, gaps:[칸마다 뜸 — 발 보정에 씀], areas:[칸마다 넓이 비] } }, list: [[동작, 칸, [까닭, 값]…]] }
const SOLID = 40;
/** 바닥에 서는 동작 — 일부러 뛰는 동작(화남 발 구르기·기쁨·점프·춤 등)은 뺌 */
export const STAND = new Set(['idle', 'walk', 'turn', 'think', 'work', 'sleep', 'hello', 'sad', 'look', 'love', 'shy', 'bored']);
const WALL = { climb: ['hand', 'foot'], cling: ['hand', 'foot'] };
const TAP = new Set(['wallplay']);
export const LIM = { float: 1.5, wall: 3, area: [0.7, 1.4], step: 0.3 };
/** 자세가 일부러 바뀌어 넓이가 크게 달라지는 동작 — 가운데값 견주기는 빼고 한 칸 만의 큰 변화만 봄 */
export const POSE = new Set(['turn', 'turnin', 'turnout', 'bored', 'angry']);

/** 한 칸 RGBA → { n 불투명 점 수, bot 가장 낮은 줄(위에서), rx [위 절반, 아래 절반의 가장 오른쪽 열] } 또는 null */
function frameOf(d, w, h) {
  let n = 0, top = h, bot = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > SOLID) { n++; if (y < top) top = y; if (y > bot) bot = y; }
  if (!n) return null;
  const mid = (top + bot) / 2, rx = [-1, -1];
  for (let y = top; y <= bot; y++) for (let x = w - 1; x >= 0; x--) if (d[(y * w + x) * 4 + 3] > SOLID) { const k = y < mid ? 0 : 1; if (x > rx[k]) rx[k] = x; break; }
  return { n, bot, rx, w, h };
}

/** 구운 묶음 root(…/pet.json 이 있는 길) → { 이름, 동작: { frames, foot(몫), k(쉬기 대비 화면 배율) } } */
async function packOf(root) {
  const pet = await (await fetch(root + 'pet.json')).json();
  const vs = m => (m.vscale || 1) / (m.scale || 1), idle = pet.motions.idle || Object.values(pet.motions)[0];
  const out = {};
  for (const [id, m] of Object.entries(pet.motions)) {
    const bmp = await createImageBitmap(await (await fetch(root + m.file)).blob());
    const H = pet.h || bmp.height / Math.ceil(m.frames / m.cols);
    const c = new OffscreenCanvas(m.w, H), g = c.getContext('2d', { willReadFrequently: true });
    const fr = [];
    for (let i = 0; i < m.frames; i++) {
      g.clearRect(0, 0, m.w, H);
      g.drawImage(bmp, (i % m.cols) * m.w, Math.floor(i / m.cols) * H, m.w, H, 0, 0, m.w, H);
      fr.push(frameOf(g.getImageData(0, 0, m.w, H).data, m.w, H));
    }
    bmp.close();
    out[id] = { frames: fr, foot: m.foot ?? pet.foot ?? 0, k: vs(idle) / vs(m) };
  }
  return { name: pet.name, motions: out };
}

/** 앱에 깔린 펫 root(…/char.json 이 있는 길) → packOf 와 같은 모양. 칸은 움직이는 PNG 를 ImageDecoder 로 한 장씩 */
async function appOf(root) {
  const char = await (await fetch(root + 'char.json')).json();
  const k0 = char.fit?.idle?.[3] || 1, out = {};
  for (const id of char.moves) {
    const fit = char.fit?.[id];
    try {
      const dec = new ImageDecoder({ data: await (await fetch(`${root}move-${id}.png`)).arrayBuffer(), type: 'image/png' });
      await dec.tracks.ready;
      const fr = [];
      for (let i = 0; i < dec.tracks.selectedTrack.frameCount; i++) {
        const { image } = await dec.decode({ frameIndex: i });
        const w = image.displayWidth, h = image.displayHeight, c = new OffscreenCanvas(w, h), g = c.getContext('2d', { willReadFrequently: true });
        g.drawImage(image, 0, 0);
        image.close();
        fr.push(frameOf(g.getImageData(0, 0, w, h).data, w, h));
      }
      dec.close();
      out[id] = { frames: fr, foot: Array.isArray(fit) ? fit[0] : 0, k: (Array.isArray(fit) && fit[3] ? fit[3] : 1) / k0 };
    } catch (e) { console.warn(char.name, id, e.message); }
  }
  return { name: char.name, motions: out };
}

/** 한 펫 재기 */
function judge(motions) {
  const res = { frames: 0, bad: 0, motions: {}, list: [] };
  for (const [id, { frames, foot, k: kk }] of Object.entries(motions)) {
    const row = { n: 0, bad: 0, gap: [Infinity, -Infinity], area: [Infinity, -Infinity], step: 0, wall: [0, 0], gaps: [], areas: [] };
    let prev = null;
    const as = frames.filter(Boolean).map(f => f.n).sort((a, b) => a - b), A0 = as[as.length >> 1];
    frames.forEach((f, i) => {
      if (!f) { row.gaps.push(null); return; }
      const k = (256 / f.h) * kk; // 칸 256 기준 점 · 쉬기 화면 배율
      row.n++; res.frames++;
      const bad = [];
      const gap = +((f.h * (1 - foot) - 1 - f.bot) * k).toFixed(1); // 바닥선 바로 위 줄 − 가장 낮은 줄
      row.gaps.push(gap);
      if (STAND.has(id)) {
        row.gap = [Math.min(row.gap[0], gap), Math.max(row.gap[1], gap)];
        if (gap > LIM.float) bad.push(['뜸', gap]);
        if (gap < -LIM.float) bad.push(['바닥 밑', gap]);
      }
      const a = +(f.n / A0).toFixed(2);
      row.areas[i] = +(f.n / A0).toFixed(4);
      row.area = [Math.min(row.area[0], a), Math.max(row.area[1], a)];
      if (!POSE.has(id) && (a < LIM.area[0] || a > LIM.area[1])) bad.push(['넓이', a]);
      if (prev) {
        const st = +Math.log(f.n / prev.n).toFixed(2);
        row.step = Math.max(row.step, Math.abs(st));
        if (Math.abs(st) > LIM.step) bad.push([st > 0 ? '한 칸 만에 커짐' : '한 칸 만에 작아짐', +(f.n / prev.n).toFixed(2)]);
      }
      prev = f;
      if (WALL[id]) WALL[id].forEach((kind, h) => {
        const g = +((f.w - 1 - f.rx[h]) * k).toFixed(1);
        row.wall[h] = Math.max(row.wall[h], g);
        if (g > LIM.wall) bad.push([kind === 'hand' ? '위(손)가 벽에서 뜸' : '아래(발)가 벽에서 뜸', g]);
      });
      if (TAP.has(id)) row.tap = Math.min(row.tap ?? Infinity, +((f.w - 1 - f.rx[0]) * k).toFixed(1));
      if (bad.length) {
        row.bad++; res.bad++;
        row.why ||= [];
        for (const b of bad) if (!row.why.includes(b[0])) row.why.push(b[0]);
        res.list.push([id, i, ...bad]);
      }
    });
    if (row.tap > LIM.wall) { res.bad += row.n - row.bad; row.bad = row.n; (row.why ||= []).push('위(손)가 벽에 한 번도 안 닿음'); res.list.push([id, -1, ['위(손)가 벽에 한 번도 안 닿음', row.tap]]); }
    if (!STAND.has(id)) row.gap = null;
    res.motions[id] = row;
  }
  return res;
}

/** srcs: [{ name, kind: 'pack' | 'app', root }] → { 이름: 결과 } */
export async function check(srcs) {
  const out = {};
  for (const s of srcs) {
    const p = await (s.kind === 'app' ? appOf(s.root) : packOf(s.root));
    out[s.name || p.name] = judge(p.motions);
  }
  return out;
}
