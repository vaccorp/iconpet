// 펫 공방 화면용 입구 — esbuild 로 three·meshoptimizer 와 함께 site/vendor/bake3d.js 한 파일로 묶음(npm run studio).
// 공방(일반 스크립트, site/js/45-d3.js)이 3D 길을 열 때만 import() 로 불러옴 — 영상 펫만 쓰는 사람은 받지 않음.
//   makeViewer(캔버스, glb, 재료) → 끌어 돌려 보는 3D 보기(굽기와 같은 무대·빛·바닥선)
//   assetFor(몸, 정보) → 굽기 재료 정보(두 발 + 사람형 뼈 = 공개 동작 묶음, 그 밖은 뼈대 없는 모양 절차 동작)
//   bake(glb, 재료, { anims, fixed, onProgress }) → 펫 묶음 v1 파일들(bake.js 그대로)
import * as THREE from 'three';
import { bake, makeStage, tableOf, timing, poseAt, H, FPS } from './bake.js';
import { makeRig, VIEW } from './rig.js';
import { FxLayer } from './fx.js';
import { ORDER } from './motions.js';
import { zipStore } from './zip.js';

export { bake, zipStore, ORDER, H, FPS };

/** 사람형 공개 동작 묶음(ual-anims.glb, CC0)의 동작 이름 — 두 발 + 사람형 뼈(Meshy 뼈대 등)일 때 */
const UAL = {
  clips: { idle: 'Idle_Loop', walk: 'Walk_Loop', jump: 'Jump_Start', punch: 'Punch_Jab', dance: 'Dance_Loop', sit: 'Sitting_Idle_Loop' },
  motions: { work: 'Fixing_Kneeling', ouch: 'Hit_Head', land: 'Jump_Land' },
};
/** 힉스필드 Meshy 가 뼈대와 함께 넣어 주는 기쁨 동작(animation_action_id 298) — glb 에 있을 때만 씀 */
const OWN = { cheer: /Cheer_with_Both_Hands_Up/ };
const BODY_OF = { two: 'biped', four: 'quad', wheel: 'wheel' };

/**
 * 공방 몸 기준(legs: two·four·none·wheel·wing·other) + 3D 정보 → 굽기 재료 정보.
 * info: { id, name, yaw(앞 맞춤 도), humanoid(사람형 뼈가 있나), clips(glb 안 동작 이름들), license }
 */
export function assetFor(legs, info = {}) {
  const base = { id: info.id || 'studio', name: info.name || '펫', yaw: info.yaw || 0, license: info.license || '' };
  if (legs === 'two' && info.humanoid) {
    const motions = { ...UAL.motions };
    for (const [id, re] of Object.entries(OWN)) { const n = (info.clips || []).find(c => re.test(c)); if (n) motions[id] = n; }
    // 2등신(다리가 키의 32% 아래 — look 의 legShare)은 사람 걸음이 배에 묻힘 → 다리 2.8배·팔 1.4배(판다 걷기와 같은 값, README tune —
    // 팔을 더 키우면 등 뒤로 넘어가 뒷모습처럼 보임, 몸 방향은 rig.clipYaw 가 옆 90° 로 바로잡음). 보통 비율 사람형은 그대로(키우면 걸음이 과해짐)
    const chibi = info.legShare > 0 && info.legShare < 0.32;
    return { ...base, body: 'biped', anims: ['ual-anims.glb'], clips: { ...UAL.clips }, motions, ...(chibi ? { tune: { walk: { amp: { legs: 2.8, arms: 1.4 } } } } : {}) };
  }
  // 뼈대 없는 네 발 모양(Tripo 등): 모양에 네 발 뼈를 세우고 CC0 고양이 쉬기·걷기를 옮겨 붙임(quadrig) — 다리가 움직임.
  // 이것 없이 굽으면 몸만 움직이는 표라 다리가 안 움직였음(호랑이 #69). 뼈가 이미 있거나 붙이기가 안 되면(noRig) 예전처럼 몸 전체 절차
  if (legs === 'four' && !info.bones && !info.noRig) return { ...base, body: 'quad', rigFrom: 'cat.glb', clips: { idle: 'Idle', walk: 'Walking' } };
  // 뼈대 없는 모양(Tripo 등) 또는 사람형이 아닌 뼈: 몸 전체를 절차로(바퀴는 바퀴 표, 그 밖은 발 없음 표 — bake.js tableOf)
  return { ...base, body: BODY_OF[legs] || 'none', rigless: true };
}

/** glb 를 살펴봄(공방이 몸·만든 곳에 맞는 재료를 고르게): 사람형 뼈·동작 이름·면 수 */
export async function look(buf) {
  const rig = await makeRig(buf, { id: 'look', body: 'biped', yaw: 0 }, []);
  return { humanoid: rig.hum.size >= 10, bones: rig.bones.size, clips: [...rig.clips.keys()], tris: rig.slim, legShare: legShare(rig) };
}
// 다리 길이(엉덩이 다리뼈 → 발) ÷ 몸 키(쉬는 자세 상자). 사람형 뼈가 없으면 0
function legShare(rig) {
  const up = rig.hum.get('LeftUpLeg') || rig.hum.get('RightUpLeg'), foot = rig.hum.get('LeftFoot') || rig.hum.get('RightFoot');
  if (!up || !foot) return 0;
  rig.model.updateMatrixWorld(true);
  const box = new THREE.Box3().setFromObject(rig.model), h = box.max.y - box.min.y;
  const y = b => new THREE.Vector3().setFromMatrixPosition(b.matrixWorld).y;
  return h > 0 ? Math.max(0, (y(up) - y(foot)) / h) : 0;
}

/**
 * 3D 보기 — 굽기와 같은 무대(정사영·수평·같은 빛)에 쉬기 동작을 되풀이하고, 끌면 돌려 봄.
 * canvas: 화면 캔버스(크기는 CSS 로, 그리는 점은 화면 배율대로 맞춤). anims: 동작 glb 바이트들(사람형일 때), donor: asset.rigFrom 바이트(네 발)
 * → { view(앞|옆|뒤|바로 앞|라디안), front(도 — 재료 앞 맞춤), dispose() }
 */
export async function makeViewer(canvas, buf, asset, anims = [], donor = null) {
  const { renderer, scene, camera } = makeStage(canvas);
  renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
  const rig = await makeRig(buf, asset, anims, donor);
  scene.add(rig.pivot);
  const fxl = new FxLayer(scene);
  // 바닥선(발 = 0) — 굽기 칸의 바닥과 같은 줄
  const floor = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(-4, 0, 0), new THREE.Vector3(4, 0, 0)]), new THREE.LineBasicMaterial({ color: 0x6b7499, transparent: true, opacity: 0.8 }));
  floor.position.z = 3;
  scene.add(floor);
  const table = tableOf(asset), m = table && table.idle;
  const tm = m ? timing(rig, m) : null;
  let yaw = VIEW.front, spin = 0, raf = 0, dead = false;
  const t0 = performance.now();
  const fit = () => {
    const w = Math.max(1, canvas.clientWidth), h = Math.max(1, canvas.clientHeight), dpr = renderer.getPixelRatio();
    renderer.setSize(Math.round(w * dpr), Math.round(h * dpr), false);
    // 키 1 이 높이의 약 60% — 위로 여유, 바닥선 아래 조금
    const top = 1.45, bottom = -0.2, half = ((top - bottom) * w) / h / 2;
    Object.assign(camera, { left: -half, right: half, bottom, top });
    camera.updateProjectionMatrix();
  };
  const ro = new ResizeObserver(fit);
  ro.observe(canvas);
  fit();
  const draw = now => {
    if (dead) return;
    raf = requestAnimationFrame(draw);
    if (document.hidden) return;
    if (m && tm) poseAt(rig, fxl, m, Math.floor(((now - t0) / 1000) * FPS) % tm.n, tm);
    else rig.reset();
    fxl.clear();
    rig.pivot.rotation.y = yaw + spin;
    rig.pivot.updateMatrixWorld(true);
    renderer.render(scene, camera);
  };
  raf = requestAnimationFrame(draw);
  // 끌어 돌리기(마우스·손가락) — 놓으면 그 자리
  let drag = null;
  const down = e => { drag = { x: e.clientX, s: spin }; canvas.setPointerCapture?.(e.pointerId); };
  const move = e => { if (drag) spin = drag.s + ((e.clientX - drag.x) / Math.max(1, canvas.clientWidth)) * Math.PI * 2; };
  const up = () => { drag = null; };
  canvas.addEventListener('pointerdown', down);
  canvas.addEventListener('pointermove', move);
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);
  const D = THREE.MathUtils.degToRad;
  return {
    view(v) { spin = 0; yaw = typeof v === 'number' ? v : v === 'back' ? Math.PI + VIEW.front : v === 'face' ? 0 : VIEW[v] ?? VIEW.front; },
    front(deg) { rig.fix.rotation.y = D(deg || 0); asset.yaw = deg || 0; },
    dispose() { dead = true; cancelAnimationFrame(raf); ro.disconnect(); canvas.removeEventListener('pointerdown', down); canvas.removeEventListener('pointermove', move); canvas.removeEventListener('pointerup', up); canvas.removeEventListener('pointercancel', up); fxl.dispose(); renderer.dispose(); renderer.forceContextLoss(); },
  };
}
