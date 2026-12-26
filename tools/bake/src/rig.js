// 캐릭터 틀 — glb 하나를 같은 크기(키 1)·같은 자리(발 = 바닥 0, 가운데 = 0)·같은 앞(+Z)으로 맞추고,
// 뼈대 동작(clip)·절차 동작·표정(모양 키)·효과 자리를 한 곳에서 다룬다. 굽기(bake.js)와 실시간(live.js)이 같이 쓴다.
//
// 장면 짜임: pivot(보는 방향·위치) → pose(기울기·찌그러짐) → fix(크기·앞 맞춤) → model
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { boneMap, ROLES, CHILD } from './humanoid.js';
import { simplifyScene } from './simplify.js';
import { rigQuad } from './quadrig.js';

const D = THREE.MathUtils.degToRad;
/** 보는 방향(카메라는 늘 정면 +Z 에서 봄): 정면 = 카메라를 봄, q34 = 오른쪽으로 30° 튼 3/4(가는 쪽이 있는 날기·떨어짐 — 앱이 왼쪽이면 뒤집음), q60 = 60°(네 발 날기), 옆 = 오른쪽을 봄
 *  정면을 30° 튼 3/4 로 구우면 늘 오른쪽만 보는 것 같아 카메라 쪽으로 */
export const VIEW = { front: 0, q34: D(30), q60: D(60), side: D(90), left: D(-90) };

// 캐릭터 기준 축(앞 +Z). left(+X) 로 + 만큼 돌리면 앞을 가리키던 뼈는 내려가고(고개 숙임) 뒤를 가리키던 뼈는 올라감(꼬리 듦)
const AX = { up: new THREE.Vector3(0, 1, 0), left: new THREE.Vector3(1, 0, 0), fwd: new THREE.Vector3(0, 0, 1) };
const _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion(), _v = new THREE.Vector3(), _a = new THREE.Vector3();
const _m = new THREE.Matrix4(), _p = new THREE.Vector3(), _s = new THREE.Vector3();
/** 흔들림 키우기(동작 표 amp: { 묶음 또는 뼈 이름: 배 }) 묶음 — 사람형은 표준 이름, 네 발(quadrig)은 역할 이름 */
const AMP_GROUP = {
  legs: ['LeftUpLeg', 'RightUpLeg', 'LeftLeg', 'RightLeg'],
  arms: ['LeftArm', 'RightArm', 'LeftForeArm', 'RightForeArm'],
  quadLegs: ['legFL', 'legFR', 'legBL', 'legBR', 'shinFL', 'shinFR', 'shinBL', 'shinBR'],
};
/** 키운 흔들림의 관절 각 한계(도, 처음 자세에서 부모 뼈 대비 돌아간 각) — 키우기 전 각이 이보다 크면 그 각까지만(원래 동작은 그대로).
 *  판다 걷기에서 발이 찌그러짐: 무릎을 2.8배 굽혀 정강이·발이 배 속으로 접힘(정강이 상자 0.22배) → 무릎 55° 등으로 막음 */
const JOINT_MAX = { UpLeg: 60, Leg: 55, Foot: 30, Arm: 85, ForeArm: 90, legF: 60, legB: 60, shinF: 55, shinB: 55 };
const jointMax = n => { const m = /^(?:Left|Right)?(UpLeg|Leg|Foot|Arm|ForeArm)$|^(leg[FB]|shin[FB])/.exec(n || ''); return m ? THREE.MathUtils.degToRad(JOINT_MAX[m[1] || m[2]]) : Infinity; };
/** 회전 q 를 기준 b 에서 돌아간 만큼(b 기준 각)의 k 배로: (q·b⁻¹)^k·b. lim(라디안)을 주면 키운 각은 max(원래 각, lim) 까지 */
function ampQ(q, b, k, lim = Infinity) {
  const d = q.clone().multiply(b.clone().invert());
  if (d.w < 0) { d.x = -d.x; d.y = -d.y; d.z = -d.z; d.w = -d.w; }
  const ang = 2 * Math.acos(Math.min(1, d.w)), s = Math.sqrt(1 - d.w * d.w);
  if (s < 1e-6) return q;
  _a.set(d.x / s, d.y / s, d.z / s);
  return q.copy(_q2.setFromAxisAngle(_a, Math.min(ang * k, Math.max(ang, lim))).multiply(b));
}

/** buf: 캐릭터 glb. animBufs: 동작만 가져올 다른 glb 들(같은 사람형 뼈대 — 뼈 이름이 달라도 됨, humanoid.js).
 *  donorBuf: asset.rigFrom(뼈대 없는 네 발 모양에 붙일 네 발 뼈대·동작 재료 glb — quadrig.js) */
export async function makeRig(buf, asset, animBufs = [], donorBuf = null) {
  const g = await new GLTFLoader().parseAsync(buf, '');
  // 너무 무거운 모양은 굽기 전에 면을 줄임(기본 5만 — 칸 높이 256 에서는 차이가 안 보임)
  const slim = await simplifyScene(g.scene, asset.maxTris ?? 50000);
  const srcs = [];
  for (const b of animBufs) srcs.push(await new GLTFLoader().parseAsync(b, ''));
  let anims = g.animations, quad = null;
  if (asset.rigFrom) {
    if (!donorBuf) throw new Error('네 발 뼈대 재료(rigFrom)를 못 받음: ' + asset.rigFrom);
    quad = rigQuad(g.scene, await new GLTFLoader().parseAsync(donorBuf, ''));
    anims = quad.clips;
  }
  const rig = new Rig(g.scene, anims, asset, srcs);
  rig.slim = slim;
  rig.quad = quad?.report || null;
  return rig;
}

export class Rig {
  constructor(model, animations, asset, srcs = []) {
    this.asset = asset;
    this.model = model;
    // 뼈대 없는 모양(rigless): 힉스필드 Tripo·Hunyuan·Rodin 처럼 모양만 있는 3D — 뼈·동작·바퀴·차체 이름을 모두 쓰지 않고 몸 전체를 절차로 움직임
    this.rigless = !!asset.rigless;
    this.autoRig = !!asset.rigFrom; // 뼈를 quadrig 가 세움: 뼈 이름 = 역할 이름(legFL·tail …)
    this.clips = new Map(this.rigless ? [] : animations.map(a => [a.name, a]));
    this.pivot = new THREE.Group();
    this.pose = new THREE.Group();
    this.fix = new THREE.Group();
    this.pivot.add(this.pose);
    this.pose.add(this.fix);
    this.fix.add(model);
    this.fix.rotation.y = D(asset.yaw || 0);
    this.mixer = new THREE.AnimationMixer(model);

    model.traverse(o => {
      if (o.isMesh) {
        o.frustumCulled = false; // 뼈로 움직인 몸이 처음 상자 밖으로 나가도 그림
        for (const m of [].concat(o.material)) if (m.map) m.map.anisotropy = 4;
      }
    });
    // 바퀴: 바퀴 가운데를 축으로 돌게 감쌈
    this.wheels = [];
    if (asset.wheels && !this.rigless) {
      const re = new RegExp(asset.wheels);
      const list = [];
      model.traverse(o => { if (o.isMesh && re.test(o.name)) list.push(o); });
      for (const w of list) {
        w.geometry.computeBoundingBox();
        const c = w.geometry.boundingBox.getCenter(new THREE.Vector3()).multiply(w.scale).applyQuaternion(w.quaternion);
        const hub = new THREE.Group();
        hub.name = w.name + '-hub';
        hub.position.copy(w.position).add(c);
        w.parent.add(hub);
        hub.add(w);
        w.position.copy(c).negate(); // hub 자리 = 원래 자리 + c 이므로, hub 안에서는 -c(처음 모습 그대로)
        this.wheels.push(hub);
      }
    }
    this.body = asset.bodyNode && !this.rigless ? model.getObjectByName(asset.bodyNode) : null;

    // 되돌릴 처음 모습(매 칸 여기서 시작 — 앞 칸의 덧댐이 쌓이지 않게)
    this.rest = [];
    model.traverse(o => this.rest.push([o, o.position.clone(), o.quaternion.clone(), o.scale.clone()]));
    this.restOf = new Map(this.rest.map(([o, , q]) => [o, q]));
    this.bones = new Map();
    if (!this.rigless) model.traverse(o => { if (o.isBone) this.bones.set(o.name, o); });
    // 사람형 뼈(이름이 Mixamo·Rigify·Unreal 무엇이든): 역할 자동 찾기 + 다른 glb 동작 옮겨 붙이기
    this.hum = this.rigless ? new Map() : boneMap(model);
    this.ext = new Map(); // 동작 이름 → { src, clip }
    if (this.hum.size >= 10) {
      const rel = (root, b) => { b.updateWorldMatrix(true, false); _m.copy(root.matrixWorld).invert().multiply(b.matrixWorld); _m.decompose(_p, _q, _s); return { q: _q.clone(), p: _p.clone() }; };
      model.updateWorldMatrix(true, true);
      this.tRest = new Map([...this.hum].map(([c, b]) => [c, rel(model, b)]));
      // 부모 먼저 차례(옮겨 붙일 때 부모 자세가 먼저 정해져야 함)
      this.canonOf = new Map([...this.hum].map(([c, b]) => [b, c]));
      this.order = [];
      model.traverse(o => { if (o.isBone && this.canonOf.has(o)) this.order.push(this.canonOf.get(o)); });
      for (const g of srcs) {
        const map = boneMap(g.scene);
        if (map.size < 10) continue;
        g.scene.updateWorldMatrix(true, true);
        const local = []; g.scene.traverse(o => local.push([o, o.position.clone(), o.quaternion.clone(), o.scale.clone()]));
        const src = { scene: g.scene, map, mixer: new THREE.AnimationMixer(g.scene), rest: new Map([...map].map(([c, b]) => [c, rel(g.scene, b)])), local, rel };
        const hipH = c => (c.get('Hips')?.p.y || 1);
        src.k = hipH(this.tRest) / hipH(src.rest); // 엉덩이 높이 비 — 엉덩이 움직임(위아래·좌우)을 키에 맞춤
        // 쉬는 자세 맞춤(A자세 ↔ T자세): 위팔·아래팔만 이 뼈 방향(부모 → 자식)을 원본 뼈 방향으로 돌리는 회전을 둠. 손·손가락은 아래팔 것을 이어 씀.
        //  몸통·목·머리·어깨·다리는 맞추지 않음(0°) — 통통한 몸은 쉬는 자세의 허리 굽음·벌린 다리가 몸 모양이라, 사람 인형 방향에 맞추면
        //  몸 전체가 앞으로 23° 숙고 다리가 36° 오므라듦(힉스필드 판다로 확인). 그 뼈들은 쉬는 자세에서 돌아간 만큼만 옮김
        src.A = new Map();
        for (const c of this.order) {
          const k = (CHILD[c] || []).find(x => src.rest.has(x) && this.tRest.has(x));
          if (/^(Left|Right)Hand/.test(c)) {
            let up = this.hum.get(c).parent;
            while (up && !src.A.has(this.canonOf.get(up))) up = up.parent;
            src.A.set(c, up ? src.A.get(this.canonOf.get(up)).clone() : new THREE.Quaternion());
          } else if (/^(Left|Right)(Arm|ForeArm)$/.test(c) && k && src.rest.has(c)) {
            const ds = src.rest.get(k).p.clone().sub(src.rest.get(c).p).normalize();
            const dt = this.tRest.get(k).p.clone().sub(this.tRest.get(c).p).normalize();
            src.A.set(c, new THREE.Quaternion().setFromUnitVectors(dt, ds));
          } else src.A.set(c, new THREE.Quaternion());
        }
        for (const a of g.animations) if (!this.clips.has(a.name) && !this.ext.has(a.name)) this.ext.set(a.name, { src, clip: a });
      }
    }
    this.morphs = [];
    model.traverse(o => { if (o.morphTargetDictionary) this.morphs.push(o); });

    this.normalize();
    this.weightFix = this.fixWeights();
  }

  /**
   * 사람형 뼈 가중치 바로잡기 — 움직일 때 몸이 찌그러지는 것을 막음.
   *  자동 리깅(힉스필드 Meshy 등)은 머리가 큰 몸에서 머리·가슴 점을 어깨·팔 뼈에, 배 점을 넓적다리 뼈에 나눠 걸어 둠
   *  (판다: 머리 점 2800개 중 55% 가 팔 뼈에 20% 넘게 걸림) → 팔을 들면 머리가 좁게 눌리고, 걸으면 배·등이 끌려 찌그러짐.
   *  쉬는 자세에서 팔·다리 자리 밖(머리·가슴 가운데·배 가운데)에 있는 점의 팔·다리 몫을 그 높이의 몸통 뼈(엉덩이·척추·목·머리)로 옮김.
   *  경계는 부드럽게(겨드랑이·엉덩이 옆은 그대로). 재료에 keepWeights: true 면 하지 않음. 돌려줌: { verts 바꾼 점 수, moved 옮긴 몫 평균 }
   */
  fixWeights() {
    if (this.rigless || this.autoRig || this.asset.keepWeights || !(this.hum?.size >= 10)) return null;
    const H = this.hum, at = c => (H.get(c) ? H.get(c).getWorldPosition(new THREE.Vector3()) : null);
    const hips = at('Hips');
    if (!hips) return null;
    this.reset();
    this.pivot.updateMatrixWorld(true);
    const sm = (a, b, x) => { const t = THREE.MathUtils.clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
    // 갈래 정보: 팔(어깨 뼈부터 손가락까지)·다리(넓적다리부터 발가락까지)
    const limb = {};
    for (const s of ['Left', 'Right']) {
      const a = at(s + 'Arm'), f = at(s + 'ForeArm'), u = at(s + 'UpLeg');
      if (a && f) limb['arm' + s] = { a, dir: f.clone().sub(a).normalize(), sx: Math.sign(a.x - hips.x) || 1, w: Math.abs(a.x - hips.x) || 0.1 };
      if (u) limb['leg' + s] = { u, sx: Math.sign(u.x - hips.x) || 1, w: Math.abs(u.x - hips.x) || 0.05 };
    }
    const core = ['Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head'].filter(c => H.has(c)).map(c => [H.get(c), at(c).y]);
    const kindOf = b => { // 뼈 → 갈래 이름(팔·다리) 또는 null(몸통·그 밖)
      for (let o = b; o; o = o.parent) {
        const c = this.canonOf?.get(o);
        if (!c) continue;
        const m = /^(Left|Right)(Shoulder|Arm|ForeArm|Hand|UpLeg|Leg|Foot|Toe)/.exec(c);
        return m ? (/Shoulder|Arm|Hand/.test(m[2]) ? 'arm' : 'leg') + m[1] : null;
      }
      return null;
    };
    let verts = 0, moved = 0;
    const v = new THREE.Vector3(), d = new THREE.Vector3();
    this.model.traverse(o => {
      if (!o.isSkinnedMesh) return;
      const bones = o.skeleton.bones, kinds = bones.map(kindOf);
      const coreIdx = core.map(([b, y]) => [bones.indexOf(b), y]).filter(([i]) => i >= 0);
      if (!coreIdx.length) return;
      const si = o.geometry.attributes.skinIndex, sw = o.geometry.attributes.skinWeight;
      for (let i = 0; i < si.count; i++) {
        o.getVertexPosition(i, v);
        v.applyMatrix4(o.matrixWorld);
        const w = new Map();
        let out = 0;
        for (let k = 0; k < 4; k++) {
          const bi = si.getComponent(i, k), wk = sw.getComponent(i, k);
          if (!wk) continue;
          const L = limb[kinds[bi]];
          let keep = 1;
          if (L && L.a) { // 팔: 가슴 가운데(옆으로 덜 나감)·어깨보다 위이면서 팔 방향이 아닌 곳(머리) → 빼냄
            const lat = (v.x - hips.x) * L.sx / L.w, up = v.y - L.a.y, t = d.copy(v).sub(L.a).dot(L.dir);
            keep = sm(0.45, 0.8, lat) * (1 - sm(0.02, 0.08, up) * (1 - sm(-0.01, 0.05, t)));
          } else if (L) { // 다리: 넓적다리 뿌리보다 꽤 위이면서 가운데 쪽(배·엉덩이 가운데) → 빼냄
            const lat = (v.x - hips.x) * L.sx / L.w;
            keep = 1 - sm(0.03, 0.12, v.y - L.u.y) * (1 - sm(0.6, 1.2, lat));
          }
          w.set(bi, (w.get(bi) || 0) + wk * keep);
          out += wk * (1 - keep);
        }
        if (out < 0.01) continue;
        // 옮길 곳: 이 점 높이 바로 아래 몸통 뼈(없으면 엉덩이)
        let tgt = coreIdx[0][0];
        for (const [bi, y] of coreIdx) if (y <= v.y) tgt = bi;
        w.set(tgt, (w.get(tgt) || 0) + out);
        const top = [...w].sort((p, q) => q[1] - p[1]).slice(0, 4);
        const sum = top.reduce((s, [, x]) => s + x, 0) || 1;
        for (let k = 0; k < 4; k++) { si.setComponent(i, k, top[k] ? top[k][0] : 0); sw.setComponent(i, k, top[k] ? top[k][1] / sum : 0); }
        verts++;
        moved += out;
      }
      si.needsUpdate = sw.needsUpdate = true;
    });
    return { verts, moved: verts ? +(moved / verts).toFixed(3) : 0 };
  }

  /** 쉬기 첫 칸 모습으로 키 = 1, 발 = 0, 가운데 = 0 */
  normalize() {
    this.reset();
    const idle = this.asset.clips?.idle;
    if (idle) this.clip(idle, 0);
    this.pivot.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(this.fix, true);
    const size = box.getSize(new THREE.Vector3()), c = box.getCenter(new THREE.Vector3());
    const s = 1 / size.y;
    this.fix.scale.setScalar(s);
    this.fix.position.set(-c.x * s, -box.min.y * s, -c.z * s);
    this.size = size.multiplyScalar(s); // 키 1 기준 너비·깊이
    this.pivot.updateMatrixWorld(true);
    // 머리 위 자리(효과 기준): 머리 뼈가 있으면 그 뼈에서 위로, 없으면 몸 맨 위 앞쪽
    const hb = this.role('head');
    if (hb) {
      hb.getWorldPosition(_v);
      this.headUp = 1.02 - _v.y; // 쉬기에서 머리 뼈 → 머리 끝 높이
    }
    // 팔 벌림 보정 값(도): 재료에 적었으면 그것, 아니면 다른 파일 동작을 옮겨 붙이는 사람형만 머리 크기로 정함
    //  머리가 키의 15% 이하(보통 몸)면 0, 35% 이상(2등신)이면 내린 팔 15°·든 팔 35° 벌림.
    //  셋째 값(팔을 아래에서 몇 도까지 드나)은 재료에 적을 때만 — 판다로 재 보니 앞으로 든 팔을 내리면 얼굴 앞을 가려 오히려 나빠서 기본은 안 씀
    const auto = this.ext.size && this.headUp ? THREE.MathUtils.clamp((this.headUp - 0.15) / 0.2, 0, 1) : 0;
    const deg = this.asset.armOut ?? [15 * auto, 35 * auto];
    this.armFix = { down: D(deg[0]), up: D(deg[1]), maxUp: D(deg[2] ?? 180), deg: deg.map(v => +v.toFixed(1)) };
    this.topLocal = new THREE.Vector3(0, 1.02, 0);
  }

  /** 역할 → 뼈(asset.roles: head·armL·armR·legL·legR·tail·neck …) */
  role(r) {
    if (this.rigless) return null;
    if (this.autoRig && !this.asset.roles?.[r]) return this.bones.get(r) || null;
    if (this.asset.roles) { const n = this.asset.roles[r]; return n ? this.bones.get(n) || this.model.getObjectByName(n) : null; }
    return ROLES[r] ? this.hum.get(ROLES[r]) || null : null; // 사람형 뼈면 이름표 없이도 찾음
  }

  /** 이 칸의 흔들림 키우기(동작 표 amp) → 뼈 → 배. null = 그대로 */
  setAmp(amp) {
    this.ampOf = null;
    if (!amp) return;
    this.ampOf = new Map();
    for (const [k, v] of Object.entries(amp)) for (const n of AMP_GROUP[k] || [k]) {
      const b = this.hum.get(n) || this.role(n) || this.bones.get(n);
      if (b && v !== 1) this.ampOf.set(b, [v, jointMax(n)]);
    }
  }
  /** 매 칸 처음으로 */
  reset() {
    this.mixer.stopAllAction();
    for (const [o, p, q, s] of this.rest) { o.position.copy(p); o.quaternion.copy(q); o.scale.copy(s); }
    for (const m of this.morphs) m.morphTargetInfluences.fill(0);
    this.pivot.position.set(0, 0, 0);
    this.pivot.rotation.set(0, VIEW.front, 0);
    this.pose.position.set(0, 0, 0);
    this.pose.rotation.set(0, 0, 0);
    this.pose.scale.set(1, 1, 1);
  }

  /** 뼈대 동작 name(asset.clips 의 일반 이름 또는 원래 이름)을 t초 자리로. 없으면 쉬기로(T 자세로 굳지 않게)
   *  t2·w2 를 주면 같은 동작의 t2 자리와 w2 만큼 섞음(되풀이 이음매 잇기 — bake.js poseAt) */
  clip(name, t, t2 = null, w2 = 0) {
    const real = this.found(name) ?? this.found('idle');
    if (real == null) return false;
    if (t2 == null || w2 <= 0) { this.sample(real, t); return true; }
    this.sample(real, t2);
    const b = [...this.bones.values()].map(o => [o.quaternion.clone(), o.position.clone()]);
    this.sample(real, t);
    let i = 0;
    for (const o of this.bones.values()) { const [q, p] = b[i++]; o.quaternion.slerp(q, w2); o.position.lerp(p, w2); }
    return true;
  }
  /** 일반 이름 → 이 재료에 있는 동작 이름(없으면 null) */
  found(name) {
    const real = this.asset.clips?.[name] || name;
    return this.clips.has(real) || this.ext.has(real) ? real : null;
  }
  sample(real, t) {
    const c = this.clips.get(real);
    if (c) {
      const a = this.mixer.clipAction(c);
      a.reset();
      a.play();
      a.time = ((t % c.duration) + c.duration) % c.duration;
      this.mixer.update(0);
      if (this.ampOf) for (const [b, [k, lim]] of this.ampOf) { const r = this.restOf.get(b); if (r) ampQ(b.quaternion, r, k, lim); } // 부모 대비 각(지역 회전)을 키움
      return;
    }
    this.retarget(this.ext.get(real), t);
  }
  /** 다른 glb 의 동작을 이 뼈대로 옮김: 뼈마다 처음 자세에서 돌아간 만큼(모델 기준 공간)을 같은 이름 뼈에 줌 — 처음 자세·뼈 축이 달라도 됨.
   *  엉덩이는 옮겨 간 만큼 × 엉덩이 높이 비. 두 모델은 같은 쪽(앞 +Z)을 본다고 봄(Mixamo·Meshy 사람형) */
  retarget({ src, clip }, t) {
    src.mixer.stopAllAction(); // 앞 동작이 섞이지 않게, 동작에 없는 뼈는 처음 자세로
    for (const [o, p, q, s] of src.local) { o.position.copy(p); o.quaternion.copy(q); o.scale.copy(s); }
    const a = src.mixer.clipAction(clip);
    a.reset();
    a.play();
    a.time = ((t % clip.duration) + clip.duration) % clip.duration;
    src.mixer.update(0);
    src.scene.updateWorldMatrix(true, true);
    const model = this.model;
    model.updateWorldMatrix(true, false);
    const inv = new THREE.Matrix4().copy(model.matrixWorld).invert();
    const dqs = this.ampOf ? new Map() : null; // 표준 이름 → [원래 모델 기준 회전, 키운 것]
    for (const c of this.order) {
      const sb = src.map.get(c), tb = this.hum.get(c);
      if (!sb) continue;
      const now = src.rel(src.scene, sb), sr = src.rest.get(c), tr = this.tRest.get(c);
      // 모델 기준 회전: 지금 = (원본 지금 · 원본 처음⁻¹) · 쉬는 자세 맞춤 · 이 뼈 처음
      let dq = now.q.clone().multiply(sr.q.clone().invert());
      if (dqs) {
        // 흔들림 키우기는 부모 대비 돌아간 만큼(관절 각)만 — 모델 기준 회전을 통째로 키우면 부모(허벅지)의 흔들림이 자식(정강이)에 또 곱해져
        // 무릎이 접힘(판다 걷기). 키우지 않는 뼈(발·손)는 부모를 따라감. 키운 각은 관절 한계(JOINT_MAX)까지
        let up = tb.parent;
        while (up && !dqs.has(this.canonOf.get(up))) up = up.parent;
        const P = up ? dqs.get(this.canonOf.get(up)) : null, orig = dq.clone();
        const rel = P ? P[0].clone().invert().multiply(dq) : dq;
        const a = this.ampOf.get(tb);
        if (a) ampQ(rel, new THREE.Quaternion(), a[0], a[1]);
        dq = P ? P[1].clone().multiply(rel) : rel;
        dqs.set(c, [orig, dq.clone()]);
      }
      const want = dq.multiply(src.A.get(c)).multiply(tr.q);
      tb.parent.updateWorldMatrix(true, false);
      _m.copy(inv).multiply(tb.parent.matrixWorld);
      _m.decompose(_p, _q, _s);
      tb.quaternion.copy(_q.clone().invert().multiply(want));
      if (c === 'Hips') {
        const pos = tr.p.clone().add(now.p.clone().sub(sr.p).multiplyScalar(src.k));
        tb.position.copy(pos.applyMatrix4(_m.clone().invert()));
      }
      tb.updateWorldMatrix(false, false);
    }
  }
  clipSecs(name) {
    const real = this.found(name) ?? this.found('idle');
    if (real == null) return 0;
    return (this.clips.get(real) || this.ext.get(real).clip).duration;
  }
  /**
   * 재료 동작이 몸을 옆으로 튼 각(라디안, 앞 +Z 에서 +X 쪽이 +) = 엉덩이 선과 머리가 보는 쪽의 평균 — 사람형만, 동작마다 8칸 평균(재고 나면 자세가 바뀜 → reset 앞에서).
   *  판다 옆 칸이 3/4 뒷모습으로 나오던 까닭: 판다 쉬기(UAL Idle)는 엉덩이 -13°·어깨 -18° 로 틀고 머리만 앞(-2°)을 봐서 옆 90° 가 한쪽은 3/4 앞, 한쪽(돌아서기 끝·걷기 시작)은 3/4 뒤로 보였음.
   *  몸통만 맞추면 주먹 지르기(어깨 -64°, 머리는 앞)처럼 머리가 반대로 돌아 뒷모습이 됨 → 엉덩이·머리 평균. 빙글 도는 동작(칸끼리 35° 넘게 다름)·2° 안쪽은 0
   */
  clipYaw(name, amp) {
    const real = this.found(name) ?? this.found('idle');
    const J = ['LeftUpLeg', 'RightUpLeg', 'Head'].map(c => this.hum?.get(c));
    if (real == null || this.quad || !J.every(Boolean)) return 0;
    const key = real + '|' + JSON.stringify(amp || null);
    this.yawCache ??= new Map();
    if (this.yawCache.has(key)) return this.yawCache.get(key);
    const d = this.clipSecs(name), at = b => this.pivot.worldToLocal(b.getWorldPosition(new THREE.Vector3()));
    const line = (l, r) => { const v = at(l).sub(at(r)); return Math.atan2(-v.z, v.x); };
    if (!this.headRest) { this.reset(); this.pivot.updateMatrixWorld(true); this.headRest = J[2].getWorldQuaternion(new THREE.Quaternion()).invert(); }
    const look = () => { const f = new THREE.Vector3(0, 0, 1).applyQuaternion(J[2].getWorldQuaternion(new THREE.Quaternion()).multiply(this.headRest)); return Math.atan2(f.x, f.z); };
    const ys = [];
    for (let i = 0; i < 8; i++) {
      this.reset();
      this.setAmp(amp);
      this.sample(real, (d * i) / 8);
      this.setAmp(null);
      this.pivot.updateMatrixWorld(true);
      const a = line(J[0], J[1]), b = look();
      ys.push(Math.atan2(Math.sin(a) + Math.sin(b), Math.cos(a) + Math.cos(b)));
    }
    this.reset();
    const mean = Math.atan2(ys.reduce((s, y) => s + Math.sin(y), 0), ys.reduce((s, y) => s + Math.cos(y), 0));
    const off = Math.max(...ys.map(y => Math.abs(Math.atan2(Math.sin(y - mean), Math.cos(y - mean)))));
    const v = off > D(35) || Math.abs(mean) < D(2) ? 0 : mean;
    this.yawCache.set(key, v);
    return v;
  }
  /** 되풀이 이음매: 동작 끝 자세와 처음 자세의 뼈 각도 차이 중 가장 큰 것(라디안). 공개 재료 중엔 끝 ≠ 처음인 것이 있음(강아지 Idle) */
  loopGap(name) {
    if (!this.gaps) this.gaps = new Map();
    if (this.gaps.has(name)) return this.gaps.get(name);
    const d = this.clipSecs(name);
    const snap = t => { this.reset(); this.clip(name, t); return [...this.bones.values()].map(b => b.quaternion.clone()); };
    const q0 = snap(0), q1 = snap(d * 0.9999);
    const gap = d ? Math.max(0, ...q0.map((q, i) => q.angleTo(q1[i]))) : 0;
    this.reset();
    this.gaps.set(name, gap);
    return gap;
  }

  // ---- 절차 동작에 쓰는 손잡이

  /** 몸 방향(VIEW 이름 또는 라디안). 재료 동작이 몸을 튼 만큼(yawFix — clipYaw)을 빼서 몸이 정한 쪽을 보게 */
  view(a) { this.pivot.rotation.y = (typeof a === 'string' ? VIEW[a] : a) - (this.yawFix || 0); }
  hop(h) { this.pivot.position.y = h; }
  slide(x) { this.pivot.position.x = x; }
  /** 위아래 찌그러짐(부피 그대로) */
  squash(sy) { const k = 1 / Math.sqrt(sy); this.pose.scale.set(k, sy, k); }
  /** 앞으로·옆으로 기울기(발 자리 축) */
  lean(fwd = 0, side = 0) {
    this.pose.rotation.x = fwd;
    this.pose.rotation.z = side;
    // 발 가운데를 축으로 기울면 앞·뒤 끝이 바닥 밑으로 들어감 → 그만큼 들어 올림(벽 타기처럼 크게 세울 때)
    this.pose.position.y = (this.size.z / 2) * Math.abs(Math.sin(fwd)) + (this.size.x / 2) * Math.abs(Math.sin(side));
  }
  /** 뼈 맞춤 목록(보고용): 표준 이름 → [이 재료 뼈, 첫 동작 파일 뼈, 쉬는 자세 맞춤 각(도)] */
  boneReport() {
    const src = this.ext.size ? [...this.ext.values()][0].src : null;
    return Object.fromEntries((this.order || []).map(c => [c, [this.hum.get(c).name, src?.map.get(c)?.name || null, src ? +THREE.MathUtils.radToDeg(2 * Math.acos(Math.min(1, Math.abs(src.A.get(c).w)))).toFixed(1) : null]]));
  }

  /** 팔 벌림 보정(2등신처럼 배·머리가 큰 몸): 위팔을 제 쪽 바깥으로 down~up 라디안 돌림.
   *  내린 팔은 배에서, 든 팔은 머리에서 떨어짐(팔 방향 → 바깥 방향 쪽으로 도는 축이라 어느 자세든 바깥으로). 이미 옆으로 벌린 팔은 덜 돌림 */
  armsOut() {
    const f = this.armFix;
    if (!f || !this.hum || (!f.down && !f.up && f.maxUp >= Math.PI)) return; // 사람형 뼈가 없으면(뼈대 없는 모양 등) 아무것도 안 함
    this.pivot.updateMatrixWorld(true);
    for (const [arm, fore, side] of [['LeftArm', 'LeftForeArm', 1], ['RightArm', 'RightForeArm', -1]]) {
      const a = this.hum.get(arm), e = this.hum.get(fore);
      if (!a || !e) continue;
      const pa = this.pivot.worldToLocal(a.getWorldPosition(new THREE.Vector3()));
      const pe = this.pivot.worldToLocal(e.getWorldPosition(new THREE.Vector3()));
      const dir = pe.sub(pa).normalize(), out = new THREE.Vector3(side, 0, 0);
      const axis = new THREE.Vector3().crossVectors(dir, out);
      if (axis.lengthSq() < 1e-6) continue; // 이미 바로 옆으로 벌림
      const lift = THREE.MathUtils.clamp((dir.y + 1) / 2, 0, 1); // 0 = 내림, 1 = 듦
      const ang = Math.min(f.down + (f.up - f.down) * lift, dir.angleTo(out));
      const spin = (ax, an) => {
        _a.copy(ax).normalize().applyQuaternion(this.pivot.quaternion);
        a.parent.getWorldQuaternion(_q);
        _q2.setFromAxisAngle(_a, an);
        a.quaternion.premultiply(_q.clone().invert().multiply(_q2).multiply(_q));
        a.updateMatrixWorld(true);
      };
      spin(axis, ang);
      // 든 팔 높이 제한: 아래 방향에서 maxUp 보다 더 들었으면 그만큼 내림
      dir.applyAxisAngle(axis.normalize(), ang);
      const down = new THREE.Vector3(0, -1, 0), over = dir.angleTo(down) - f.maxUp;
      const ax2 = new THREE.Vector3().crossVectors(dir, down);
      if (over > 0 && ax2.lengthSq() > 1e-6) spin(ax2, over);
    }
  }

  /** 뼈를 캐릭터 기준으로 옮김(키 1 단위: 위 +, 앞 +, 왼 +) — 네 발 앉기·엎드리기에서 엉덩이를 내릴 때 */
  move(role, up = 0, fwd = 0, left = 0) {
    const b = typeof role === 'string' ? this.role(role) : role;
    if (!b || (!up && !fwd && !left)) return;
    this.pose.getWorldQuaternion(_q);
    const w = b.getWorldPosition(new THREE.Vector3()).add(_v.set(left, up, fwd).applyQuaternion(_q));
    b.parent.updateWorldMatrix(true, false);
    b.position.copy(b.parent.worldToLocal(w));
  }
  /** 뼈를 캐릭터 기준 축(up·left·fwd)으로 돌림 — 뼈마다 다른 자체 축을 몰라도 되게 world 에서 돌림 */
  turn(role, axis, angle) {
    const b = typeof role === 'string' ? this.role(role) : role;
    if (!b || !angle) return;
    this.pivot.updateMatrixWorld(true);
    _a.copy(AX[axis]).applyQuaternion(this.pivot.quaternion).normalize();
    b.parent.getWorldQuaternion(_q);
    _q2.setFromAxisAngle(_a, angle);
    // local' = P⁻¹·R·P·local
    b.quaternion.premultiply(_q.clone().invert().multiply(_q2).multiply(_q));
  }
  /** 표정(모양 키) */
  face(key, v) {
    for (const m of this.morphs) {
      const i = m.morphTargetDictionary[key];
      if (i !== undefined) m.morphTargetInfluences[i] = v;
    }
  }
  hasFace(key) { return this.morphs.some(m => m.morphTargetDictionary[key] !== undefined); }
  /** 바퀴 돌리기(라디안, 앞으로 굴러가는 쪽이 +) */
  spin(a) { for (const h of this.wheels) h.rotation.x = a; }
  /** 차체만 흔들기(바퀴는 그대로): 위아래·앞뒤 끄덕임 */
  chassis(dy = 0, pitch = 0, roll = 0) {
    if (!this.body && !this.rigless) return;
    if (!this.body) { this.pose.position.y += dy; this.pose.rotation.x += pitch; this.pose.rotation.z += roll; return; } // 뼈대 없는 모양: 몸 전체를
    const r = this.rest.find(([o]) => o === this.body);
    this.body.position.copy(r[1]);
    this.body.position.y += dy / this.fix.scale.y;
    this.body.quaternion.copy(r[2]);
    this.body.rotateX(pitch);
    this.body.rotateZ(roll);
  }

  /** 머리 위 자리(world)와 화면 오른쪽·위 방향 — 효과를 놓는 곳 */
  anchor(out = new THREE.Vector3()) {
    this.pivot.updateMatrixWorld(true);
    const hb = this.role('head');
    if (hb) return hb.getWorldPosition(out).add(_v.set(0, this.headUp * this.pose.scale.y, 0));
    return this.pose.localToWorld(out.copy(this.topLocal));
  }
}
