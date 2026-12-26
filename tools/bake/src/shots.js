// 사진 — 펫마다 1980×1186 한 장: 왼쪽 24동작 칸 띠(동작마다 고르게 뽑은 칸), 오른쪽 크기 겹쳐 보기(모든 동작의 정지 칸을 앱처럼 같은 화면 크기로 겹침)
// + 네 펫 한눈에 한 장. 바탕은 옅은 회색 체크(투명이 보이게).
import { ORDER, KO, BODY_NAME } from './motions.js';

const W = 1980, HH = 1186;
const FONT = 'system-ui, "Apple SD Gothic Neo", sans-serif';

function checker(g, x, y, w, h, s = 12) {
  g.fillStyle = '#f3f4f6';
  g.fillRect(x, y, w, h);
  g.fillStyle = '#e7e9ee';
  for (let j = 0; j * s < h; j++) for (let i = (j % 2); i * s < w; i += 2) g.fillRect(x + i * s, y + j * s, Math.min(s, w - i * s), Math.min(s, h - j * s));
}

async function sheetsOf(id) {
  const root = `/target/bake/${id}/`;
  const pet = await (await fetch(root + 'pet.json')).json();
  const bmp = {};
  for (const [mid, m] of Object.entries(pet.motions)) bmp[mid] = await createImageBitmap(await (await fetch(root + m.file)).blob());
  let report = null;
  try { report = await (await fetch(root + 'report.json')).json(); } catch {}
  return { pet, bmp, report };
}

/** 칸 i 를 (x, y) 에 높이 h 로 */
function cell(g, s, mid, i, x, y, h) {
  const m = s.pet.motions[mid], b = s.bmp[mid];
  const H = s.pet.h;
  const k = h / H;
  g.drawImage(b, (i % m.cols) * m.w, Math.floor(i / m.cols) * H, m.w, H, x, y, m.w * k, h);
  return m.w * k;
}

/** 앱처럼 그림: 발 줄(floorY)에 맞추고, vscale 이 1 보다 작으면 그만큼 크게 */
function asApp(g, s, mid, i, cx, floorY, box) {
  const m = s.pet.motions[mid], b = s.bmp[mid], H = s.pet.h;
  const k = box / H / (m.vscale || 1);
  const dh = H * k, dw = m.w * k;
  const wall = /^(climb|cling|wallplay)$/.test(mid);
  const x = wall ? cx + box * 0.25 - dw : cx - dw / 2;
  g.drawImage(b, (i % m.cols) * m.w, Math.floor(i / m.cols) * H, m.w, H, x, floorY + m.foot * box - dh, dw, dh);
}

/** ids: 구운 재료들 → 재료마다 한 장 + 모아 보기 한 장(name.png) */
export async function make(ids, dir, name = 'all') {
  const saved = [];
  const sets = {};
  for (const id of ids) sets[id] = await sheetsOf(id);
  for (const id of ids) {
    const s = sets[id];
    const c = new OffscreenCanvas(W, HH), g = c.getContext('2d');
    g.fillStyle = '#ffffff';
    g.fillRect(0, 0, W, HH);
    const body = Object.keys(BODY_NAME).find(k => s.pet.character?.base?.legs === { biped: 'two', quad: 'four', wheel: 'wheel', none: 'none' }[k]);
    g.fillStyle = '#111827';
    g.font = `700 30px ${FONT}`;
    g.fillText(`${s.pet.name} · ${BODY_NAME[body] || ''} · 24동작 칸 띠`, 24, 46);
    g.font = `400 18px ${FONT}`;
    g.fillStyle = '#4b5563';
    const r = s.report;
    g.fillText(`칸 높이 ${s.pet.h} · 배율 ${s.pet.character?.bake?.scale}점/키 · 바닥 ${Math.round(s.pet.foot * s.pet.h)}점${r ? ` · 굽기 ${(r.wallMs / 1000).toFixed(1)}초 · ${r.frames}칸 · 묶음 ${(r.zipBytes / 1048576).toFixed(1)}MB` : ''} · ${s.pet.character?.bake?.license || ''}`, 24, 76);
    // 왼쪽: 두 단 × 12줄
    const colW = 690, rowH = 87, top = 96, ch = 78;
    ORDER.forEach((mid, n) => {
      const m = s.pet.motions[mid];
      if (!m) return;
      const x0 = 20 + (n >= 12 ? colW + 20 : 0), y0 = top + (n % 12) * rowH;
      checker(g, x0 + 96, y0, colW - 96, ch);
      g.fillStyle = '#111827';
      g.font = `600 17px ${FONT}`;
      g.fillText(KO[mid], x0, y0 + 30);
      g.font = `400 13px ${FONT}`;
      g.fillStyle = '#6b7280';
      g.fillText(`${mid} ${m.frames}칸`, x0, y0 + 50);
      if (m.vscale !== 1) g.fillText(`vscale ${m.vscale}`, x0, y0 + 68);
      const cw = m.w * ch / s.pet.h;
      const fit = Math.max(2, Math.min(m.frames, Math.floor((colW - 100) / (cw + 4))));
      for (let j = 0; j < fit; j++) {
        const i = Math.round((j * (m.frames - 1)) / Math.max(1, fit - 1));
        cell(g, s, mid, i, x0 + 98 + j * (cw + 4), y0, ch);
      }
      // 칸 끝·바닥 줄(1px)
      g.strokeStyle = 'rgba(17,24,39,.18)';
      g.lineWidth = 1;
      const fy = Math.round(y0 + ch - m.foot * ch) + 0.5;
      g.beginPath(); g.moveTo(x0 + 96, fy); g.lineTo(x0 + colW, fy); g.stroke();
    });
    // 오른쪽: 크기 겹쳐 보기
    const px = 1440, pw = 520, box = 300, floorY = 560;
    g.fillStyle = '#111827';
    g.font = `700 20px ${FONT}`;
    g.fillText('크기 겹쳐 보기(앱이 그리는 크기)', px, 118);
    g.font = `400 14px ${FONT}`;
    g.fillStyle = '#6b7280';
    g.fillText('모든 동작의 정지 칸을 같은 바닥에 겹침 · 붉은 줄 = 바닥, 파란 줄 = 쉬기 머리', px, 140);
    checker(g, px, 160, pw, 470);
    g.globalAlpha = 0.16;
    for (const mid of ORDER) if (s.pet.motions[mid] && !/^(climb|cling|wallplay)$/.test(mid)) asApp(g, s, mid, s.pet.motions[mid].still, px + pw / 2, floorY, box);
    g.globalAlpha = 1;
    asApp(g, s, 'idle', s.pet.motions.idle.still, px + pw / 2, floorY, box);
    g.strokeStyle = '#ef4444';
    g.beginPath(); g.moveTo(px, floorY + 0.5); g.lineTo(px + pw, floorY + 0.5); g.stroke();
    // 쉬기 머리 줄: 정지 칸의 가장 높은 점
    const im = s.pet.motions.idle, oc = new OffscreenCanvas(im.w, s.pet.h), og = oc.getContext('2d');
    og.drawImage(s.bmp.idle, (im.still % im.cols) * im.w, Math.floor(im.still / im.cols) * s.pet.h, im.w, s.pet.h, 0, 0, im.w, s.pet.h);
    const d = og.getImageData(0, 0, im.w, s.pet.h).data;
    let topRow = 0;
    while (topRow < s.pet.h && ![...Array(im.w).keys()].some(x => d[(topRow * im.w + x) * 4 + 3] > 40)) topRow++;
    const headY = floorY + im.foot * box - (s.pet.h - topRow) * box / s.pet.h;
    g.strokeStyle = '#3b82f6';
    g.beginPath(); g.moveTo(px, Math.round(headY) + 0.5); g.lineTo(px + pw, Math.round(headY) + 0.5); g.stroke();
    // 아래: 벽 동작 셋(벽 = 오른쪽 선)
    g.fillStyle = '#111827';
    g.font = `700 20px ${FONT}`;
    g.fillText('벽 동작(오른쪽 선 = 벽)', px, 668);
    checker(g, px, 684, pw, 330);
    const wy = 990, wb = 150;
    ['climb', 'cling', 'wallplay'].forEach((mid, j) => {
      const m = s.pet.motions[mid];
      if (!m) return;
      const cx = px + 60 + j * 165;
      asApp(g, s, mid, m.still, cx, wy, wb);
      g.strokeStyle = '#111827';
      g.beginPath(); g.moveTo(Math.round(cx + wb * 0.25) + 0.5, 690); g.lineTo(Math.round(cx + wb * 0.25) + 0.5, wy + 10); g.stroke();
      g.fillStyle = '#4b5563';
      g.font = `400 14px ${FONT}`;
      g.fillText(KO[mid], cx - 40, 1036);
    });
    g.strokeStyle = '#ef4444';
    g.beginPath(); g.moveTo(px, wy + 0.5); g.lineTo(px + pw, wy + 0.5); g.stroke();
    const file = `${dir}/${id}.png`;
    await save(c, file);
    saved.push(file);
  }
  // 재료 모두 한눈에: 재료마다 한 줄, 주요 동작 12개 정지 칸을 같은 화면 크기로(줄 높이는 재료 수로 나눔)
  const c = new OffscreenCanvas(W, HH), g = c.getContext('2d');
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, W, HH);
  g.fillStyle = '#111827';
  g.font = `700 30px ${FONT}`;
  g.fillText(`재료 ${ids.length}개 · 같은 카메라·빛·배율로 구운 공용 동작(정지 칸)`, 24, 46);
  const pick = ['idle', 'walk', 'think', 'work', 'sleep', 'hello', 'cheer', 'sad', 'love', 'angry', 'jump', 'dance'];
  const rowH = Math.min(268, Math.floor((HH - 70 - 28) / ids.length));
  const BOX = Math.min(190, rowH - 60); // 한 줄에 들어가는 가장 큰 그림 높이(뛰기·효과 자리 남김)
  ids.forEach((id, r) => {
    const s = sets[id], y = 70 + r * rowH;
    checker(g, 160, y, W - 180, rowH - 12);
    g.fillStyle = '#111827';
    g.font = `600 20px ${FONT}`;
    g.fillText(s.pet.name, 20, y + 40);
    // 칸 사이 150점에 가장 넓은 칸이 들어가게 줄마다 그리는 크기를 정함(자동차처럼 옆으로 긴 몸) — 한 줄 안에서는 모든 동작이 같은 크기
    const wide = Math.max(...pick.filter(mid => s.pet.motions[mid]).map(mid => { const m = s.pet.motions[mid]; return m.w / s.pet.h / (m.vscale || 1); }));
    const box = Math.min(BOX, 146 / wide);
    if (box < BOX) { g.fillStyle = '#6b7280'; g.font = `400 13px ${FONT}`; g.fillText(`${Math.round((box / BOX) * 100)}% 크기`, 20, y + 64); }
    pick.forEach((mid, j) => {
      const m = s.pet.motions[mid];
      if (!m) return;
      asApp(g, s, mid, m.still, 160 + 75 + j * 150, y + rowH - 30, box);
      if (r === 0) { g.fillStyle = '#4b5563'; g.font = `400 14px ${FONT}`; }
    });
    g.strokeStyle = '#ef4444';
    g.beginPath(); g.moveTo(160, y + rowH - 30 + 0.5); g.lineTo(W - 20, y + rowH - 30 + 0.5); g.stroke();
  });
  g.fillStyle = '#4b5563';
  g.font = `400 15px ${FONT}`;
  pick.forEach((mid, j) => g.fillText(KO[mid], 160 + 50 + j * 150, HH - 10));
  const file = `${dir}/${name}.png`;
  await save(c, file);
  saved.push(file);
  return saved;
}

async function save(c, file) {
  const b = new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer());
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  await window.saveFile(file, btoa(s));
}
