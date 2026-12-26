// 굽기 — 3D 캐릭터(glb) 하나를 같은 카메라·조명·크기로 그려 펫 묶음 v1(pet.json + motions/*.png 칸 그림)으로 뽑는다.
// 브라우저에서만 돈다(WebGL + 2D 캔버스). 서버가 필요 없어 펫 공방 화면에서도 같은 코드를 부르면 된다:
//   const { pet, files } = await bake(glb바이트, 재료정보)   → files: [{ name, bytes }], zip = zipStore(files)
//
// 같은 크기 약속(펫묶음_규격 v1):
//   - 칸 높이 256, 모든 동작이 같은 배율(1단위 = S점)·같은 바닥선(발 = 아래에서 foot 몫). vscale 은 1 → 앱이 크기를 다시 맞추지 않음
//     (몸을 세우는 벽 동작이 창보다 높을 때만 그 동작의 점 배율을 낮추고 vscale 로 알림 — 앱이 같은 화면 크기로 되돌려 그림)
//   - 카메라는 하나(정사영, 수평, 정면) — 동작마다 바뀌는 것은 캐릭터 몸 방향(정면 3/4·옆)뿐
//   - 창 크기는 먼저 모든 동작·모든 칸을 작게 그려(재기) 가장 높이 뛰는 칸·효과까지 들어가게 정함 → 몸 전체가 늘 칸 안(발 잘림 없음)
//   - 그림은 오른쪽을 봄. 벽 동작(climb·cling·wallplay)은 몸 오른쪽 끝 = 칸 오른쪽 끝(벽)
import * as THREE from 'three';
import { makeRig } from './rig.js';
import { makeArmCheck } from './armcheck.js';
import { HANDS, BODY, ORDER, EXTRA, EXTRA_ORDER } from './motions.js';
import { FxLayer } from './fx.js';
import { setupEyes, blinkLevel } from './eyes.js';
import { setupParts, PART, SUPPORT } from './parts.js';
import { zipStore } from './zip.js';

export const H = 256, FPS = 16, MAXW = 512, MAXSHEET = 8192, PAD = 3, SS = 2;
const WALL = new Set(['climb', 'cling', 'wallplay']);
/** 바닥에 닿지 않는 동작(벽에 붙음·공중) — 이것 말고는 가장 낮은 점을 바닥에 딱 맞춤 */
const OFF_GROUND = new Set(['climb', 'cling', 'fly', 'fall']);
/** 높이 뜨는 동작(점프·날기·떨어짐·착지): 창 높이를 정하는 데서 빼고(넣으면 모든 동작의 캐릭터가 작아짐) 벽 동작처럼 그 동작만 점 배율을 낮춤(vscale) */
const AIR = new Set(['jump', 'fly', 'fall', 'land', 'x-jump-side']);
/** 칸마다 발 붙이기(바닥에 서는 모든 동작): 동작 하나를 통째로 올리고 내리는 lift 는 가장 낮은 칸 하나만 바닥에 닿게 해서
 *  기울이거나(판다 놀람 — 뒤로 젖히면 발이 8px 뜸) 재료 동작이 몸을 올리면 발이 뜸 → 칸마다 몸(꼬리·효과 빼고)의 가장 낮은 점을 바닥선 + 일부러 뛴 높이(표 hop·air)에 맞춤.
 *  재료에 footLock: [동작…] 을 적으면 그 동작만([] = 끔). 앱이 돌아서기를 반씩 잘라 쓰는 turnin·turnout 도 함께 맞음 */
const FOOT_LOCK = null;
/** 발 붙이기에서 '그려진 점'으로 치는 불투명도(0~255) — 앱 다듬기·재기와 같은 문턱 */
const FOOT_ALPHA = 40;
/** 되풀이 이음매 잇기: 끝·처음 자세 차이가 이 각(라디안)보다 크면 끝 LOOP_BLEND 몫을 처음과 섞음 */
const LOOP_GAP = 0.05, LOOP_BLEND = 0.25;
const LEGS = { biped: 'two', quad: 'four', wheel: 'wheel', none: 'none' };
/** 재기 창(카메라 단위, 키 1 기준): 가장 큰 동작도 넉넉히 들어감 */
const PROBE = { x0: -2.4, x1: 2.4, y0: -0.6, y1: 3.0, w: 640, h: 480 }; // 점 하나 = 키의 0.0075(마지막 칸에서 1점쯤)

/** 무대: 렌더러·카메라·빛 하나 — 모든 동작·모든 펫이 같은 것을 씀 */
export function makeStage(canvas) {
  const renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: false, preserveDrawingBuffer: true, premultipliedAlpha: true });
  renderer.setPixelRatio(1);
  renderer.setClearColor(0x000000, 0);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.NeutralToneMapping;
  renderer.toneMappingExposure = 1;
  const scene = new THREE.Scene();
  // 빛은 카메라 기준으로 고정(캐릭터가 돌아도 빛은 그대로): 왼쪽 위 앞 주광 + 하늘·땅 빛 + 오른쪽 뒤 테두리 빛
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8f8377, 1.7));
  const key = new THREE.DirectionalLight(0xffffff, 2.0);
  key.position.set(-1.2, 2.2, 2.4);
  scene.add(key);
  const rim = new THREE.DirectionalLight(0xffffff, 0.9);
  rim.position.set(2, 1.5, -1.5);
  scene.add(rim);
  // 정사영·수평 카메라: 멀고 가까움으로 크기가 바뀌지 않고, 바닥(y = 0)이 늘 같은 줄
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.01, 100);
  camera.position.set(0, 0, 20);
  camera.lookAt(0, 0, 0);
  return { renderer, scene, camera };
}

/**
 * 이 재료가 쓸 동작 표.
 *   rigless(뼈대 없는 모양 — 힉스필드 Tripo·Hunyuan·Rodin 결과처럼 모양만): 바퀴면 바퀴 표(바퀴 돌리기는 빠지고 몸 전체 흔들기), 그 밖은 발 없음 표(통통·찌그러짐·기울기)
 *   asset.motions: { 동작: 동작 묶음의 동작 이름 } — 힉스필드처럼 공개 동작 묶음에 그 동작이 있으면 표의 절차 대신 그것을 그대로 씀(보는 쪽·효과·정지 칸은 표 것)
 *   asset.procs: ['angry','ouch','jump'] — 그 동작을 두 발 손 동작(HANDS) 절차로
 *   asset.tune: { 동작: { amp, view, speed, cycles … } } — 그 캐릭터만 표 값 바꾸기
 */
export function tableOf(asset) {
  const base = asset.rigless ? (asset.body === 'wheel' ? BODY.wheel : BODY.none) : asset.body === 'quad' && asset.rigFrom ? BODY.quadLegs : BODY[asset.body];
  if (!base || (!asset.motions && !asset.tune && !asset.procs)) return base;
  const t = { ...base };
  for (const [id, clip] of Object.entries(asset.motions || {})) {
    const m = base[id];
    if (!m) continue;
    t[id] = { clip, cycles: 1, loop: m.loop, view: m.view, still: m.still, fx: m.fx, face: m.face, air: m.air, eyes: m.eyes, doc: { src: 'pub', p: '' } };
  }
  // asset.tune: { 동작: { amp·view·speed·cycles … } } — 그 캐릭터만 표 값을 바꿈(2등신 걸음 키우기처럼). 절차(run)는 그대로
  // asset.procs: ['angry','ouch','jump'] — 두 발 손 동작(HANDS)으로 바꿈
  for (const id of asset.procs || []) if (HANDS[id] && t[id]) t[id] = HANDS[id];
  for (const [id, patch] of Object.entries(asset.tune || {})) if (t[id]) t[id] = { ...t[id], ...patch };
  return t;
}

/** 뼈대 종류(pet.json 기록): none = 뼈 없는 모양, own = 재료 자체 뼈·동작, humanoid = 사람형 뼈(이름표 없이 역할 찾음), humanoid+moved = 다른 파일 동작을 옮겨 붙임 */
const rigKind = rig => (!rig.bones.size ? 'none' : rig.quad ? 'quad+moved' : rig.ext.size ? 'humanoid+moved' : rig.hum.size >= 10 ? 'humanoid' : 'own');

/** 동작 하나의 길이·칸 수·시각 */
export function timing(rig, m) {
  const d = m.clip ? rig.clipSecs(m.clip) : 0;
  const len = m.len ?? (d ? ((m.cycles || 1) * d) / (m.speed || 1) : 2);
  const n = Math.max(2, Math.round(len * FPS));
  return { d, len, n };
}

/** i번 칸 자세로 맞춤 */
export function poseAt(rig, fxl, m, i, tm, lift = 0) {
  const { d, len, n } = tm;
  const u = m.loop ? i / n : i / (n - 1);
  const t = u * len;
  const gap = m.clip && d && m.loop && !m.at ? rig.loopGap(m.clip) : 0; // reset 앞에서(재는 동안 자세를 바꿈)
  rig.yawFix = m.clip && d ? rig.clipYaw(m.clip, m.amp) : 0; // 재료 동작이 몸을 튼 만큼 view 에서 뺌(rig.clipYaw)
  rig.reset();
  rig.lastView = typeof m.view === 'function' ? m.view(u) : m.view || 'front';
  rig.view(rig.lastView);
  if (m.clip && d) {
    rig.setAmp(m.amp); // 흔들림 키우기(동작 표 amp — 2등신은 사람 걸음이 배·머리에 묻혀 안 보임)
    let ct;
    if (m.at) ct = m.at(u, d);
    else if (m.loop) {
      const k = Math.max(1, Math.round((len * (m.speed || 1)) / d)); // 되풀이 끝 = 처음(이음매 없음)
      if (gap > LOOP_GAP) {
        // 재료 동작의 끝 자세가 처음과 다르면(강아지 Idle): 길이를 B 만큼 줄이고, 앞 B 동안 끝 쪽 자세(ct + L)에서 처음 자세로 서서히 넘어감
        // → 끝 칸 다음 첫 칸이 이어짐(ct = 0 일 때 자세 = 동작의 L 자리 = 마지막 칸 바로 다음)
        const B = d * LOOP_BLEND, L = d - B;
        const c = ((u * k) % 1) * L;
        if (c < B) { rig.clip(m.clip, c, c + L, 1 - c / B); ct = null; }
        else ct = c;
      } else ct = ((u * k) % 1) * d;
    } else ct = Math.min(d * 0.999, (m.speed || 1) * t);
    try { if (ct != null) rig.clip(m.clip, ct); } finally { rig.setAmp(null); }
  }
  if (m.face) for (const [k, v] of Object.entries(m.face)) rig.face(k, v);
  // 재료에 그 동작이 없으면(사람형 공개 묶음에 손 흔들기가 없는 것처럼) 쉬기 + alt 절차로
  (m.alt && m.clip && rig.found(m.clip) == null ? m.alt : m.run)?.(rig, u, t);
  rig.eyes?.set(blinkLevel(m, i, n, len)); // 눈 깜빡임·잠은 감음(eyes.js — 눈꺼풀을 그린 텍스처로 바꿔 낌)
  if (m.armOut !== false) rig.armsOut(); // 2등신 팔 벌림 보정(값이 0 이면 아무것도 안 함). 벽 동작은 끔 — 앞으로 뻗은 팔을 보는 쪽으로 벌리면 얼굴을 가림
  rig.pivot.position.y += lift + (m.air ? m.air(u) : 0); // 공중 높이(표 air) — 재료 동작으로 바꾼 칸에도
  rig.pivot.updateMatrixWorld(true);
  if (m.fx) fxl.set(m.fx(u), rig.anchor(), RIGHT, UP);
  else fxl.clear();
}
/** 굽기 기록: 재료 동작마다 몸 튼 각을 바로잡은 만큼(°) — 없으면 null */
function yawRep(rig) {
  const o = {};
  for (const [k, v] of rig.yawCache || []) if (v) o[k.slice(0, k.lastIndexOf('|'))] = Math.round((v * 180) / Math.PI);
  return Object.keys(o).length ? o : null;
}
/** 칸마다 재기 문턱(칸 256 기준 점): 발 뜸·꺼짐, 꼬리가 바닥 밑, 벽에서 손발 떨어짐, 부위 상자 비 */
/** 찌그러짐 문턱은 눈으로 맞춤: 판다 옛 걷기(정강이가 배 속으로 접혀 찢어져 보임) 정강이 넓이 0.50·접힘 0.57,
 *  고친 걷기 0.74·0.08, 호랑이 앞발 뻗기(멀쩡) 0.68·0.27. 손발 쪽은 접힘·늘어남 0.3 까지, 모든 부위는 넓이 0.6~1.6 */
export const CHECK = { float: 1.5, under: 1.5, wall: 3, area: [0.6, 1.6], fold: 0.3, grow: 0.3 };
/** 벽 동작에서 칸마다 벽(칸 오른쪽 끝)에 닿아야 할 부위 — 벽 타기·매달리기(칸마다 벽에 붙임 wallShift).
 *  벽에서 놀기(톡톡)는 손이 벽에서 떨어졌다 닿는 동작이라 칸마다 붙이면 손을 뗄 때 몸이 벽 쪽으로 미끄러짐 → 동작 안에서 한 번이라도 닿는지만 봄(WALL_TAP) */
const WALL_TOUCH = { climb: ['hand', 'foot'], cling: ['hand', 'foot'] };
const WALL_TAP = new Set(['wallplay']);

/** 한 칸 재기 → check 에 더함. 바닥 동작: 꼬리 뺀 몸의 가장 낮은 점 − 바닥선 = 일부러 뛴 높이(hop)여야 함. 꼬리는 바닥 밑으로 가면 안 됨.
 *  벽 동작: 손(·발)의 가장 오른쪽이 벽에 닿아야 함. 모든 동작: 부위 상자가 쉬는 자세와 크게 다르면 찌그러짐 */
function checkFrame(check, id, i, c) {
  const { renderer, scene, camera, fxl, parts, W, Hs, floorSS, s, sx, hop } = c;
  const r = (check.motions[id] ||= { n: 0, bad: 0, gap: [0, 0], wall: 0, squash: null });
  r.n++;
  check.frames++;
  const bad = [];
  if (!OFF_GROUND.has(id)) { // 바닥에 서는 동작(벽에서 놀기도 발은 바닥)
    const b = scanPart(renderer, scene, camera, fxl, parts, SUPPORT, W, Hs);
    if (b) {
      const gap = (b.y - floorSS) / SS - s - Math.max(0, hop); // 일부러 뛴 만큼 빼고 남은 뜸(+)·꺼짐(−)
      r.gap = [Math.min(r.gap[0], +gap.toFixed(1)), Math.max(r.gap[1], +gap.toFixed(1))];
      if (gap > CHECK.float) bad.push(['뜸', +gap.toFixed(1)]);
      if (gap < -CHECK.float) bad.push(['꺼짐', +gap.toFixed(1)]);
    }
    if (parts.has('dangle')) {
      const t = scanPart(renderer, scene, camera, fxl, parts, PART.dangle, W, Hs);
      const under = t ? (floorSS - t.y) / SS + s : 0;
      if (under > CHECK.under) bad.push(['꼬리 바닥 밑', +under.toFixed(1)]);
    }
  }
  if (WALL_TOUCH[id]) for (const kind of WALL_TOUCH[id]) {
    if (!parts.has(kind)) continue;
    const b = scanPart(renderer, scene, camera, fxl, parts, PART[kind], W, Hs);
    const gap = b ? (W - 1 - b.x) / SS - sx : Infinity;
    r.wall = Math.max(r.wall, +gap.toFixed(1));
    if (gap > CHECK.wall) bad.push([kind === 'hand' ? '손이 벽에서 뜸' : '발이 벽에서 뜸', +gap.toFixed(1)]);
  }
  if (WALL_TAP.has(id) && parts.has('hand')) { // 가장 가까이 간 칸의 손과 벽 사이(동작 끝에 tapDone 이 봄)
    const b = scanPart(renderer, scene, camera, fxl, parts, PART.hand, W, Hs);
    const gap = b ? (W - 1 - b.x) / SS - sx : Infinity;
    r.tap = Math.min(r.tap ?? Infinity, +gap.toFixed(1));
  }
  // 부위마다 쉬는 자세 대비 면 넓이 — 가장 많이 바뀐 것을 동작 기록에, 문턱을 넘은 것 중 가장 나쁜 것을 어긋난 칸에
  const sc = x => Math.max(Math.abs(Math.log(x.area)), x.end ? Math.max(x.fold, x.grow) * 2 : 0);
  let over = null;
  for (const q of parts.probe()) {
    if (!r.squash || sc(q) > sc(r.squash)) r.squash = q;
    const off = q.area < CHECK.area[0] || q.area > CHECK.area[1] || (q.end && (q.fold > CHECK.fold || q.grow > CHECK.grow));
    if (off && (!over || sc(q) > sc(over))) over = q;
  }
  if (over) bad.push(['찌그러짐 ' + over.g, over]);
  if (bad.length) {
    r.why ||= [];
    for (const x of bad) if (!r.why.includes(x[0])) r.why.push(x[0]);
    r.bad++;
    check.bad++;
    if (check.list.length < 300) check.list.push([id, i, ...bad]);
  }
}
/** 동작 하나를 다 잰 뒤: 벽에서 놀기는 손이 한 번도 벽에 닿지 않으면 모든 칸을 어긋남으로 */
function tapDone(check, id) {
  const r = check.motions[id];
  if (!r || r.tap == null || r.tap <= CHECK.wall) return;
  check.bad += r.n - r.bad;
  r.bad = r.n;
  (r.why ||= []).push('손이 벽에 한 번도 안 닿음');
  if (check.list.length < 300) check.list.push([id, -1, ['손이 벽에 한 번도 안 닿음', r.tap]]);
}
const RIGHT = new THREE.Vector3(1, 0, 0), UP = new THREE.Vector3(0, 1, 0);

/** 그린 그림(RGBA, 아래→위 줄)에서 불투명 점의 상자 → [x0, x1, y0, y1](점) 또는 null */
function alphaBox(px, w, h, min = 8) {
  let x0 = w, x1 = -1, y0 = h, y1 = -1;
  for (let y = 0; y < h; y++) {
    const row = y * w * 4;
    for (let x = 0; x < w; x++) {
      if (px[row + x * 4 + 3] > min) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
      }
    }
  }
  return x1 < 0 ? null : [x0, x1, y0, y1];
}

/** 효과를 감추고 부위 bits(parts.js PART — 없으면 몸 전체)만 그려(캔버스 W×Hs) → { y: 가장 낮은 불투명 줄(아래에서), x: 가장 오른쪽 열 } 또는 null */
function scanPart(renderer, scene, camera, fxl, parts, bits, W, Hs, wantTop = false) {
  const was = fxl.group.visible;
  fxl.group.visible = false;
  parts?.mask(bits);
  renderer.render(scene, camera);
  parts?.mask();
  fxl.group.visible = was;
  const gl = renderer.getContext(), px = new Uint8Array(W * Hs * 4);
  gl.readPixels(0, 0, W, Hs, gl.RGBA, gl.UNSIGNED_BYTE, px); // 아래 → 위 줄
  let y = -1, x = -1, top = -1;
  for (let r = 0; r < Hs; r++) {
    const row = r * W * 4;
    for (let c = W - 1; c > x; c--) if (px[row + c * 4 + 3] > FOOT_ALPHA) { if (y < 0) y = r; x = c; break; }
  }
  if (wantTop && y >= 0) for (let r = Hs - 1; r >= y && top < 0; r--) { const row = r * W * 4; for (let c = 0; c < W; c++) if (px[row + c * 4 + 3] > FOOT_ALPHA) { top = r; break; } }
  return y < 0 ? null : { y, x, top };
}

/** 칸마다 발 붙이기: 꼬리처럼 늘어지는 것과 효과를 빼고(parts.js SUPPORT — 꼬리로 바닥을 잡으면 발이 뜸) 몸만 그려
 *  가장 낮은 불투명 줄을 찾아 → 바닥선(아래에서 floorSS 줄)까지 내릴 점 수(칸 256 기준 정수, + = 아래로). 올리는 것은 PAD 까지(위 여백을 넘지 않게). 빈 칸이면 0 */
function footShift(renderer, scene, camera, fxl, parts, W, Hs, floorSS, hopSS = 0) {
  const b = scanPart(renderer, scene, camera, fxl, parts, SUPPORT, W, Hs);
  if (!b) return 0;
  const t = scanPart(renderer, scene, camera, fxl, null, 15, W, Hs, true); // 올릴 수 있는 만큼 = 위 빈 줄(머리가 잘리지 않게)
  return Math.max(-Math.max(PAD, t ? Math.floor((Hs - 1 - t.top) / SS) : PAD), Math.round((b.y - floorSS - hopSS) / SS));
}

/** 벽 동작 칸마다 벽 붙이기: 효과 빼고 몸의 가장 오른쪽 점을 칸 오른쪽 끝(벽)에 맞출 점 수(+ = 오른쪽으로) */
function wallShift(renderer, scene, camera, fxl, parts, W, Hs) {
  const b = scanPart(renderer, scene, camera, fxl, parts, SUPPORT, W, Hs); // 꼬리 빼고(꼬리가 벽에 닿고 손발이 뜨지 않게)
  return b ? Math.max(0, Math.round((W - 1 - b.x) / SS)) : 0;
}

const heapMB = () => (performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1048576) : 0);

/**
 * 굽기. asset: { id, name, body: biped|quad|wheel|none, yaw, clips, roles, wheels, bodyNode, license }
 * opt: { only: [동작…], noFx(재기용 — 창은 같고 효과만 안 그림), onProgress(글), anims: [동작 glb…], fixed: { scale, bottom }(앞서 구운 stats.fixed — 같은 크기·발 자리로) }
 * → { pet(pet.json 객체), files: [{ name, bytes }], stats }
 */
export async function bake(buf, asset, opt = {}) {
  const T0 = performance.now();
  const table = tableOf(asset);
  if (!table) throw new Error('몸 기준을 몰라요: ' + asset.body);
  const ids = [...ORDER, ...EXTRA_ORDER].filter(id => table[id] && (!opt.only || opt.only.includes(id))); // 24동작 + 게임 모드 더한 동작(x-…)
  const canvas = document.createElement('canvas');
  const stage = makeStage(canvas);
  const { renderer, scene, camera } = stage;
  const rig = await makeRig(buf, asset, opt.anims || [], opt.donor || null);
  // 이름을 적은 동작이 재료에 없으면 멈춤(오타·묶음에 없는 동작이 조용히 쉬기로 구워지지 않게)
  const named = [...Object.values(asset.clips || {}), ...Object.values(asset.motions || {})];
  const miss = named.filter(n => !rig.clips.has(n) && !rig.ext.has(n));
  if (miss.length) throw new Error('재료에 없는 동작: ' + miss.join(', '));
  scene.add(rig.pivot);
  rig.eyes = opt.noEyes ? null : setupEyes(rig, renderer, scene); // 눈 찾기·눈꺼풀 판(효과 겹 만들기 전 — 찾는 그림에 효과가 섞이지 않게)
  const parts = setupParts(rig); // 부위(몸·꼬리·손·발) — 바닥은 꼬리 빼고 잡고, 칸마다 발·벽·찌그러짐을 잼(parts.js)
  const fxl = new FxLayer(scene);
  let heap = heapMB();
  const stats = { asset: asset.id, motions: {} };

  // 1) 재기: 모든 동작·모든 칸을 작게 그려 몸·효과가 닿는 끝을 잼(카메라 단위)
  const tP = performance.now();
  const probe = new THREE.WebGLRenderTarget(PROBE.w, PROBE.h);
  const ppx = new Uint8Array(PROBE.w * PROBE.h * 4);
  Object.assign(camera, { left: PROBE.x0, right: PROBE.x1, bottom: PROBE.y0, top: PROBE.y1 });
  camera.updateProjectionMatrix();
  const ux = (PROBE.x1 - PROBE.x0) / PROBE.w, uy = (PROBE.y1 - PROBE.y0) / PROBE.h;
  const ext = {};
  const all = { x: 0, y0: Infinity, y1: -Infinity };
  for (const id of ids) {
    const m = table[id], tm = timing(rig, m);
    const e = { x0: Infinity, x1: -Infinity, y0: Infinity, y1: -Infinity, tm };
    for (let i = 0; i < tm.n; i++) {
      poseAt(rig, fxl, m, i, tm);
      renderer.setRenderTarget(probe);
      renderer.clear();
      renderer.render(scene, camera);
      renderer.readRenderTargetPixels(probe, 0, 0, PROBE.w, PROBE.h, ppx);
      const b = alphaBox(ppx, PROBE.w, PROBE.h);
      if (!b) continue;
      e.x0 = Math.min(e.x0, PROBE.x0 + b[0] * ux);
      e.x1 = Math.max(e.x1, PROBE.x0 + (b[1] + 1) * ux);
      e.y0 = Math.min(e.y0, PROBE.y0 + b[2] * uy);
      e.y1 = Math.max(e.y1, PROBE.y0 + (b[3] + 1) * uy);
      if (b[0] === 0 || b[1] === PROBE.w - 1 || b[3] === PROBE.h - 1) e.edge = true; // 재기 창도 넘음(이상한 동작)
      if (parts?.has('dangle') && !OFF_GROUND.has(id)) { // 바닥에 닿는 점은 꼬리를 빼고 잼
        parts.mask(SUPPORT);
        renderer.clear();
        renderer.render(scene, camera);
        parts.mask();
        renderer.readRenderTargetPixels(probe, 0, 0, PROBE.w, PROBE.h, ppx);
        const s = alphaBox(ppx, PROBE.w, PROBE.h);
        if (s) e.ys0 = Math.min(e.ys0 ?? Infinity, PROBE.y0 + s[2] * uy);
      }
    }
    renderer.setRenderTarget(null);
    // 바닥선 맞춤: 뼈대 동작마다 몸 높이가 조금씩 다르고(강아지 걷기는 쉬기보다 키의 0.12 낮음) 기울이면 끝이 뜨거나 묻힘 →
    // 바닥에 서는 동작은 모든 칸 중 가장 낮은 점이 바닥(0)에 딱 닿게 그 동작만 올리거나 내림.
    // 벽·공중 동작은 바닥 밑으로 들어갈 때만 올림
    // 꼬리가 바닥 밑으로 늘어져도 몸(꼬리 뺀 것)으로 바닥을 잡음 — 꼬리를 바닥에 대면 발이 뜸. 창 아래 끝도 몸으로
    e.lift = !OFF_GROUND.has(id) ? -(e.ys0 ?? e.y0) : e.y0 < -uy ? -e.y0 : 0;
    if (e.ys0 != null) e.y0 = e.ys0;
    e.y0 += e.lift;
    e.y1 += e.lift;
    ext[id] = e;
    all.x = Math.max(all.x, WALL.has(id) ? e.x1 - e.x0 : 2 * Math.max(-e.x0, e.x1));
    all.y0 = Math.min(all.y0, e.y0);
    // 벽 동작은 몸을 세워(차·짐승은 키의 두 배 가까이) 창 높이를 정하는 데서 뺌 — 넣으면 다른 모든 동작의 캐릭터가 반쯤으로 작아짐
    // 높이 뜨는 동작도 같음(AIR) — 그 동작만 vscale 로 줄여 굽고 앱이 되돌려 그림
    if (!WALL.has(id) && !AIR.has(id)) all.y1 = Math.max(all.y1, e.y1);
  }
  probe.dispose();
  const probeMs = performance.now() - tP;

  // 2) 배율 하나: 벽 동작 말고 가장 높은 칸(뛰기·효과 포함)이 256 안에, 가장 넓은 칸이 512 안에
  const floor = 0; // 발 = world y 0 = 카메라 y 0(수평 정사영)
  const yLo = Math.min(all.y0, floor) - uy; // 재기 점 하나만큼 넉넉히
  const yHi = all.y1 + uy;
  let S = Math.min((H - 2 * PAD) / (yHi - yLo), (MAXW - 2 * PAD) / (all.x + 2 * ux));
  let bottom = yLo - PAD / S;
  // 고정 창: 처음 구울 때 정한 배율·바닥 자리를 다시 구울 때 그대로 — 재기는 동작별 띄움(lift)·폭에만 씀
  const fx = opt.fixed;
  if (fx && fx.scale > 0 && Number.isFinite(fx.bottom)) { S = fx.scale; bottom = fx.bottom; }
  const top = bottom + H / S;
  const foot = +((floor - bottom) * S / H).toFixed(4);
  // 벽 동작이 이 창보다 높으면 그 동작만 점 배율을 낮춤(발 자리 몫은 같게) → vscale = 그 배율 ÷ S.
  // 앱은 vscale 로 그림 높이를 되돌려(fit 넷째 값 = 1/vscale) 화면에서는 다른 동작과 같은 크기로 그린다(펫묶음_규격 vscale)
  const scaleOf = id => {
    const e = ext[id];
    if ((!WALL.has(id) && !AIR.has(id)) || e.y1 + uy <= top - PAD / S) return S;
    return Math.min(S, (H * (1 - foot) - PAD) / (e.y1 + uy - floor));
  };

  // 3) 굽기: 동작마다 칸 그림 한 장
  const lockSet = asset.footLock || FOOT_LOCK ? new Set(asset.footLock || FOOT_LOCK) : null; // null = 바닥에 서는 모든 동작
  const check = !parts ? null : { frames: 0, bad: 0, motions: {}, list: [], parts: { ...parts.count, groups: parts.groups } };
  const armCheck = makeArmCheck(rig); // 사람형이면 칸마다 팔이 배에 묻혔나·머리를 덮나 셈(보고용)
  const arm = { frames: 0, belly: 0, cover: 0, coverFront: 0, coverSide: 0, motions: {} }; // 머리 덮음은 보는 쪽(정면 3/4·옆)으로도 나눠 셈
  renderer.setSize(MAXW * SS, H * SS, false);
  const files = [];
  const motions = {};
  for (const id of ids) {
    const tM = performance.now();
    const m = table[id], e = ext[id], { n } = e.tm;
    const Sm = scaleOf(id);
    const bot = floor - (foot * H) / Sm, tp = bot + H / Sm;
    let x0, x1;
    if (WALL.has(id)) { x1 = e.x1; x0 = e.x0 - (PAD + 1) / Sm; } // 벽 = 칸 오른쪽 끝
    else { const half = Math.max(-e.x0, e.x1) + ux + PAD / Sm; x0 = -half; x1 = half; }
    let w = Math.ceil((x1 - x0) * Sm);
    w += w % 2;
    w = Math.max(16, Math.min(MAXW, w));
    if (WALL.has(id)) x0 = x1 - w / Sm;
    else { x0 = -w / 2 / Sm; x1 = w / 2 / Sm; }
    const cols = Math.min(16, n, Math.floor(MAXSHEET / w));
    const rows = Math.ceil(n / cols);
    const sheet = document.createElement('canvas');
    sheet.width = cols * w;
    sheet.height = rows * H;
    const g = sheet.getContext('2d');
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = 'high';
    renderer.setSize(w * SS, H * SS, false);
    Object.assign(camera, { left: x0, right: x1, bottom: bot, top: tp });
    camera.updateProjectionMatrix();
    // 바닥에 서는 동작은 칸마다 발 붙이기(점프·착지처럼 뜨는 동작도 — 일부러 뛴 높이만큼은 띄움, 벽에서 놀기도 발은 바닥). 벽 타기·매달리기·공중은 빼고
    const lock = !OFF_GROUND.has(id) && (lockSet ? lockSet.has(id) && !AIR.has(id) : true);
    const shifts = [], wshifts = [];
    for (let i = 0; i < n; i++) {
      poseAt(rig, fxl, m, i, e.tm, e.lift);
      if (opt.noFx) fxl.clear();
      const hop = Math.max(0, rig.pivot.position.y - e.lift) * Sm; // 표가 일부러 띄운 높이(hop·air, 칸 256 기준 점)
      const s = lock ? footShift(renderer, scene, camera, fxl, parts, w * SS, H * SS, foot * H * SS, hop * SS) : 0;
      if (lock) shifts.push(s);
      const sx = WALL_TOUCH[id] ? wallShift(renderer, scene, camera, fxl, parts, w * SS, H * SS) : 0; // 벽 타기·매달리기는 칸마다 벽에 붙임
      if (WALL_TOUCH[id]) wshifts.push(sx);
      if (parts) checkFrame(check, id, i, { renderer, scene, camera, fxl, parts, W: w * SS, Hs: H * SS, floorSS: foot * H * SS, s, sx, hop });
      renderer.render(scene, camera);
      // s 점만큼 내려(음수면 올려)·sx 점만큼 오른쪽으로 칸에 그림 — 칸 밖으로 밀리는 줄·열은 잘라 옆 칸에 번지지 않게
      const dn = Math.max(0, s), up = Math.max(0, -s), hh = H - dn - up;
      g.drawImage(canvas, 0, up * SS, (w - sx) * SS, hh * SS, (i % cols) * w + sx, Math.floor(i / cols) * H + dn, w - sx, hh);
      if (armCheck) {
        const r = armCheck(camera), am = (arm.motions[id] ||= [0, 0, 0]);
        arm.frames++; am[0]++;
        if (r.belly) { arm.belly++; am[1]++; }
        if (r.cover) { arm.cover++; am[2]++; if (rig.lastView === 'side') arm.coverSide++; else arm.coverFront++; }
      }
    }
    const tE = performance.now();
    const png = new Uint8Array(await (await new Promise(r => sheet.toBlob(r, 'image/png'))).arrayBuffer());
    const still = Math.round((m.still || 0) * (n - 1));
    files.push({ name: `motions/${id}.png`, bytes: png });
    motions[id] = { file: `motions/${id}.png`, frames: n, w, cols, fps: FPS, loop: !!m.loop, still, foot, vscale: +(Sm / S).toFixed(4) };
    if (id === 'idle') {
      const pv = document.createElement('canvas');
      pv.width = w;
      pv.height = H;
      pv.getContext('2d').drawImage(sheet, (still % cols) * w, Math.floor(still / cols) * H, w, H, 0, 0, w, H);
      files.push({ name: 'preview.png', bytes: new Uint8Array(await (await new Promise(r => pv.toBlob(r, 'image/png'))).arrayBuffer()) });
    }
    heap = Math.max(heap, heapMB());
    stats.motions[id] = { frames: n, w, cols, vscale: motions[id].vscale, y: [+e.y0.toFixed(3), +e.y1.toFixed(3)], lift: +e.lift.toFixed(3), renderMs: Math.round(tE - tM), pngMs: Math.round(performance.now() - tE), bytes: png.length, edge: !!e.edge };
    if (lock) stats.motions[id].footLock = { min: Math.min(...shifts), max: Math.max(...shifts), moved: shifts.filter(Boolean).length }; // 칸마다 내린 점(256 칸 기준)
    if (parts) tapDone(check, id);
    if (wshifts.length) stats.motions[id].wallLock = { max: Math.max(...wshifts), moved: wshifts.filter(Boolean).length }; // 칸마다 벽 쪽으로 민 점
    opt.onProgress?.(`${id} ${n}칸`);
    sheet.width = sheet.height = 0;
  }

  const locked = ids.filter(id => stats.motions[id].footLock); // 칸마다 발을 붙인 동작
  const made = new Date();
  const ymd = `${made.getFullYear()}-${String(made.getMonth() + 1).padStart(2, '0')}-${String(made.getDate()).padStart(2, '0')}`;
  const pet = {
    format: 'iconpet-pet', version: 1, name: asset.name, made: ymd,
    h: H, foot, preview: 'preview.png', motions,
    // 게임 모드 더한 동작(공방 extras 와 같은 꼴 — 앱 게임 모드가 x-attack-…·x-jump-… 을 F·스페이스에 씀)
    ...(ids.some(id => EXTRA[id]) ? { extras: ids.filter(id => EXTRA[id]).map(id => ({ id, ...EXTRA[id], when: id.split('-')[1] })) } : {}),
    character: {
      base: { legs: LEGS[asset.body], pose: 'stand', view: 'front' },
      // 굽기 기록(앱은 읽지 않음): 같은 캐릭터·같은 배율로 다시 구울 때 견줌
      bake: { tool: 'mypet tools/bake', asset: asset.id, rig: rigKind(rig), ...(rig.armFix?.deg.some(v => v) ? { armOut: rig.armFix.deg } : {}), ...(rig.slim.after < rig.slim.before ? { tris: [rig.slim.before, rig.slim.after] } : {}), ...(rig.ext.size ? { moved: rig.ext.size } : {}), ...(rig.quad ? { rigFrom: asset.rigFrom } : {}), ...(rig.weightFix?.verts ? { weightFix: rig.weightFix } : {}), ...(rig.eyes ? { eyes: rig.eyes.report } : {}), ...(yawRep(rig) ? { bodyYaw: yawRep(rig) } : {}), ...(locked.length ? { footLock: locked } : {}), scale: +S.toFixed(3), window: [+bottom.toFixed(4), +top.toFixed(4)], camera: 'ortho·level·front', license: asset.license || '' },
    },
  };
  files.unshift({ name: 'pet.json', bytes: new TextEncoder().encode(JSON.stringify(pet, null, 1)) });

  fxl.dispose();
  renderer.dispose();
  renderer.forceContextLoss();
  Object.assign(stats, {
    motionCount: ids.length,
    tris: rig.slim, // 면 수(줄이기 전·뒤·걸린 ms)
    check, // 칸마다 재기(parts.js·checkFrame): 발 뜸·꼬리가 바닥 밑·벽에 손발·부위 찌그러짐 — 어긋난 칸 수와 목록
    arm: armCheck ? arm : null, // 팔 겹침: 칸 수·배에 묻힌 칸·머리를 덮은 칸, 동작마다 [칸, 배, 머리]
    armOut: rig.armFix?.deg,
    bones: rig.boneReport(), // 표준 이름 → [이 뼈, 동작 파일 뼈, 쉬는 자세 맞춤 각(도)]
    ...(rig.quad ? { quad: rig.quad } : {}), // 네 발 뼈대 붙이기: 찾은 자리·뼈마다 점 수
    frames: Object.values(motions).reduce((a, m) => a + m.frames, 0),
    probeMs: Math.round(probeMs), totalMs: Math.round(performance.now() - T0), heapMB: Math.max(heap, heapMB()),
    scale: +S.toFixed(2), foot, window: { bottom: +bottom.toFixed(3), top: +top.toFixed(3), widest: +all.x.toFixed(3) },
    fixed: { scale: S, bottom }, // 다시 구울 때 opt.fixed 로 넘기면 크기·발 자리가 그대로(줄이지 않은 값)
  });
  return { pet, files, stats };
}

/** 굽기 → 파일로(화면 없는 실행용: run.mjs 가 건넨 saveFile 로 target/ 아래에 씀) */
export async function bakeToDisk(buf, asset, dir, opt = {}) {
  const { pet, files, stats } = await bake(buf, asset, opt);
  const b64 = b => { let s = ''; for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000)); return btoa(s); };
  for (const f of files) await window.saveFile(`${dir}/${f.name}`, b64(f.bytes));
  const zip = zipStore(files);
  await window.saveFile(`${dir}/${asset.id}.zip`, b64(zip));
  stats.zipBytes = zip.length;
  stats.name = pet.name;
  return stats;
}
