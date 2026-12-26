// 몸 부위 나누기 + 칸마다 재기 — 꼬리로 바닥을 잡아 발이 뜨는 것, 걸을 때 발이 찌그러지는 것, 벽에서 손발이 떨어지는 것을 잡음
//   1) 정점마다 부위(몸·늘어지는 것(꼬리)·손·발)를 뼈 무게로 정해 aPart 로 붙이고, 재질에 '보일 부위' 거르개(uPartMask)를 넣음
//      → 굽기가 꼬리를 뺀 몸으로 바닥을 잡고(발 붙이기), 손·발만 그려 벽에 닿았나 잼 — 그림 점 그대로라 칸 그림과 같은 셈
//   2) 부위마다 그려지는 면(삼각형)을 몇백 개 골라 넓이를 쉬는 자세와 견줌 → 찌그러짐(접혀 줄어듦)·늘어남.
//      뼈 기준 상자로 재면 여러 뼈에 걸친 부위(몸통·꼬리·손가락)가 굽기만 해도 달라져 면 넓이로 함(뼈 축과 상관없음)
import * as THREE from 'three';

/** 부위 번호(비트): 몸 1 · 늘어지는 것 2 · 손(앞발) 4 · 발(뒷발) 8 */
export const PART = { body: 1, dangle: 2, hand: 4, foot: 8 };
export const SUPPORT = PART.body | PART.hand | PART.foot; // 바닥에 닿는 것(꼬리 빼고)
const KIND_NO = { body: 0, dangle: 1, hand: 2, foot: 3 };
/** 손발 쪽 재기 묶음(접힘·늘어남까지 봄). 허벅지·위팔·몸통은 관절이 굽으면 살이 접히는 게 자연스러워 넓이만 봄 */
const END = /^(shin|foot|forearm|hand|paw)/;

/** 뼈 → [부위 종류, 재기 묶음 이름]. 사람형은 표준 이름(손가락처럼 이름 없는 뼈는 위로 올라가 찾음), 네 발(quadrig)은 역할 이름 */
function boneKind(rig, b) {
  if (rig.quad) {
    const n = b.name;
    if (/^tail/.test(n)) return ['dangle', 'tail'];
    if (/^pawF/.test(n)) return ['hand', n];
    if (/^pawB/.test(n)) return ['foot', n];
    if (/^(leg|shin)/.test(n)) return ['body', n];
    if (n === 'head' || n === 'neck') return ['body', 'head'];
    return ['body', 'torso'];
  }
  for (let o = b, dangle = false; o; o = o.parent) {
    if (/tail/i.test(o.name)) dangle = true;
    const c = rig.canonOf?.get(o);
    if (!c) continue;
    if (dangle) return ['dangle', 'tail'];
    const m = /^(Left|Right)(Shoulder|Arm|ForeArm|Hand|UpLeg|Leg|Foot|Toe)/.exec(c);
    if (!m) return ['body', /Head|Neck/.test(c) ? 'head' : 'torso'];
    const s = m[1][0];
    if (m[2] === 'Hand') return ['hand', 'hand' + s];
    if (m[2] === 'Foot' || m[2] === 'Toe') return ['foot', 'foot' + s];
    if (m[2] === 'Shoulder') return ['body', 'torso'];
    return ['body', { Arm: 'arm', ForeArm: 'forearm', UpLeg: 'thigh', Leg: 'shin' }[m[2]] + s];
  }
  return ['body', 'torso'];
}

/**
 * rig → { count, has(kind), mask(bits), probe(), groups } — 뼈대가 없거나 손·발·꼬리를 못 나누면 null.
 *  mask(bits): 다음 그리기에서 보일 부위(PART 비트 합, 기본 15 = 전부). probe(): 지금 자세에서 부위마다 면 넓이 비(쉬는 자세 = 1)·접힘·늘어남
 */
export function setupParts(rig) {
  if (rig.rigless) return null;
  const uMask = { value: 15 };
  const meshes = [];
  rig.model.traverse(o => { if (o.isMesh) meshes.push(o); });
  const count = { body: 0, dangle: 0, hand: 0, foot: 0 };
  const groups = new Map(); // 재기 묶음 → { tris: [[mesh, a, b, c]], rest: [넓이] }
  const grpOf = new Map(); // mesh → 정점마다 묶음 이름(무게 0.6 이상인 것, 없으면 null)
  for (const o of meshes) {
    const g = o.geometry, pos = g.attributes.position, part = new Float32Array(pos.count);
    const vg = new Array(pos.count).fill(null);
    grpOf.set(o, vg);
    if (o.isSkinnedMesh) {
      const si = g.attributes.skinIndex, sw = g.attributes.skinWeight, kinds = o.skeleton.bones.map(b => boneKind(rig, b));
      for (let i = 0; i < pos.count; i++) {
        const w = { body: 0, dangle: 0, hand: 0, foot: 0 }, gw = new Map();
        for (let k = 0; k < 4; k++) {
          const x = sw.getComponent(i, k);
          if (!x) continue;
          const [kind, grp] = kinds[si.getComponent(i, k)];
          w[kind] += x;
          gw.set(grp, (gw.get(grp) || 0) + x);
        }
        const kind = Object.keys(w).reduce((a, b) => (w[b] > w[a] ? b : a), 'body');
        part[i] = KIND_NO[kind];
        count[kind]++;
        let best = null, bw = 0;
        for (const [grp, x] of gw) if (x > bw) { best = grp; bw = x; }
        if (best && bw >= 0.6) vg[i] = best;
      }
    } else count.body += pos.count;
    g.setAttribute('aPart', new THREE.BufferAttribute(part, 1));
  }
  if (!count.hand && !count.foot && !count.dangle) return null;
  // 재질: 보일 부위만 그림(나머지는 버림). 같은 재질을 여러 메시가 써도 됨(값은 정점마다)
  const done = new Set();
  for (const o of meshes) for (const m of Array.isArray(o.material) ? o.material : [o.material]) {
    if (!m || done.has(m)) continue;
    done.add(m);
    const prev = m.onBeforeCompile;
    m.onBeforeCompile = (sh, r) => {
      prev?.call(m, sh, r);
      sh.uniforms.uPartMask = uMask;
      sh.vertexShader = 'attribute float aPart;\nvarying float vPart;\n' + sh.vertexShader.replace('void main() {', 'void main() {\n  vPart = aPart;');
      sh.fragmentShader = 'uniform int uPartMask;\nvarying float vPart;\n' + sh.fragmentShader.replace('void main() {', 'void main() {\n  if (((1 << int(vPart + 0.5)) & uPartMask) == 0) discard;');
    };
    const key = m.customProgramCacheKey?.bind(m);
    m.customProgramCacheKey = () => (key ? key() : '') + '|parts';
    m.needsUpdate = true;
  }
  // 재기 묶음: 세 꼭짓점이 모두 같은 묶음인 그려지는 면(색인 기준 — 면 줄이기 뒤 남은 것만), 고르게 400개까지
  for (const o of meshes) {
    if (!o.isSkinnedMesh) continue;
    const vg = grpOf.get(o), idx = o.geometry.index, n = idx ? idx.count : o.geometry.attributes.position.count;
    for (let t = 0; t + 2 < n; t += 3) {
      const a = idx ? idx.getX(t) : t, b = idx ? idx.getX(t + 1) : t + 1, c = idx ? idx.getX(t + 2) : t + 2;
      const name = vg[a];
      if (!name || vg[b] !== name || vg[c] !== name) continue;
      if (!groups.has(name)) groups.set(name, { tris: [] });
      groups.get(name).tris.push([o, a, b, c]);
    }
  }
  // 뼈 행렬은 그릴 때만 갱신됨 → 재기 전에 직접 갱신(안 하면 앞 칸 자세로 잼)
  const skel = () => { for (const o of meshes) if (o.isSkinnedMesh) o.skeleton.update(); };
  rig.reset();
  rig.pivot.updateMatrixWorld(true);
  skel();
  const A = new THREE.Vector3(), B = new THREE.Vector3(), C = new THREE.Vector3();
  const world = (o, i, v) => o.getVertexPosition(i, v).applyMatrix4(o.matrixWorld);
  const areas = gp => gp.tris.map(([o, a, b, c]) => { world(o, a, A); world(o, b, B); world(o, c, C); return B.sub(A).cross(C.sub(A)).length() / 2; });
  for (const [name, gp] of groups) {
    if (gp.tris.length < 12) { groups.delete(name); continue; }
    const step = Math.max(1, Math.floor(gp.tris.length / 400));
    gp.tris = gp.tris.filter((_, j) => j % step === 0);
    gp.rest = areas(gp);
    const keep = gp.rest.map(x => x > 1e-12); // 넓이 0 인 면은 뺌
    gp.tris = gp.tris.filter((_, j) => keep[j]);
    gp.rest = gp.rest.filter((_, j) => keep[j]);
    gp.sum = gp.rest.reduce((a, b) => a + b, 0);
  }
  return {
    count,
    has: kind => count[kind] > 0,
    mask(bits = 15) { uMask.value = bits; },
    /** 지금 자세(pivot.updateMatrixWorld 뒤)에서 부위마다 면 넓이를 쉬는 자세와 견줌 →
     *  [{ g 이름, end 손발 쪽(정강이·발·아래팔·손·앞뒤 발), area 넓이 합 비, fold 반 넘게 줄어든(접힌) 면 몫, grow 두 배 넘게 늘어난 면 몫 }] */
    probe() {
      skel();
      const out = [];
      for (const [name, gp] of groups) {
        const now = areas(gp);
        let sum = 0, fold = 0, grow = 0;
        for (let j = 0; j < now.length; j++) {
          sum += now[j];
          const r = now[j] / gp.rest[j];
          if (r < 0.5) fold += gp.rest[j];
          else if (r > 2) grow += gp.rest[j];
        }
        out.push({ g: name, end: END.test(name), area: +(sum / gp.sum).toFixed(2), fold: +(fold / gp.sum).toFixed(2), grow: +(grow / gp.sum).toFixed(2) });
      }
      return out;
    },
    groups: [...groups.keys()],
  };
}
