// 면 줄이기 — 힉스필드 Tripo 처럼 면 수 제한 없이 만든 3D(삼각형 150만)는 굽기·공방·실시간 그리기에 무거움 → 굽기 전에 줄임.
// meshoptimizer(MIT, zeux) 의 simplify: 정점은 그대로 두고 삼각형 목록만 다시 짬 → 텍스처 좌표·뼈 무게가 그대로 남음.
// 텍스처 이음매(같은 자리 다른 정점)는 simplify 가 알아서 함께 줄임.
import * as THREE from 'three';
import { mergeVertices } from 'three/addons/utils/BufferGeometryUtils.js';
import { MeshoptSimplifier } from 'meshoptimizer';

const trisOf = g => (g.index ? g.index.count : g.attributes.position.count) / 3;

/** 장면 안 삼각형 수 */
export function countTris(root) {
  let n = 0;
  root.traverse(o => { if (o.isMesh) n += trisOf(o.geometry); });
  return n;
}

/** 장면 전체 삼각형이 max 를 넘으면 조각마다 같은 비율로 줄임. 돌려줌: { before, after, ms } */
export async function simplifyScene(root, max) {
  const before = countTris(root);
  if (!max || before <= max) return { before, after: before, ms: 0 };
  const t0 = performance.now();
  await MeshoptSimplifier.ready;
  const ratio = max / before;
  root.traverse(o => {
    if (!o.isMesh) return;
    let g = o.geometry;
    if (!g.index) g = mergeVertices(g); // 같은 자리 정점을 합쳐 이웃을 알게
    const pos = g.attributes.position;
    const P = new Float32Array(pos.count * 3);
    for (let i = 0; i < pos.count; i++) { P[i * 3] = pos.getX(i); P[i * 3 + 1] = pos.getY(i); P[i * 3 + 2] = pos.getZ(i); }
    const all = g.index.array;
    // 재질 조각(group)이 여럿이면 조각마다 따로 줄이고 조각·재질을 그대로 둠(눈·몸 재질이 따로인 재료)
    const grouped = g.groups.length > 0;
    const parts = grouped ? g.groups.map(q => ({ ...q, count: Math.min(q.count, all.length - q.start) })) : [{ start: 0, count: all.length, materialIndex: 0 }];
    const outs = parts.map(q => {
      const idx = new Uint32Array(all.subarray(q.start, q.start + q.count));
      const target = Math.max(3, Math.floor((idx.length * ratio) / 3) * 3);
      return MeshoptSimplifier.simplify(idx, P, 3, target, 0.05, [])[0];
    });
    const out = new Uint32Array(outs.reduce((s, x) => s + x.length, 0));
    g = g.clone();
    g.clearGroups();
    let at = 0;
    outs.forEach((x, i) => { out.set(x, at); if (grouped) g.addGroup(at, x.length, parts[i].materialIndex); at += x.length; });
    g.setIndex(new THREE.BufferAttribute(out, 1));
    o.geometry = g;
  });
  return { before, after: countTris(root), ms: Math.round(performance.now() - t0) };
}
