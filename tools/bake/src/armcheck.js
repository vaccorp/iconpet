// 팔 겹침 재기(2등신 보정 확인용) — 칸마다 팔(팔꿈치·아래팔 가운데·손)이
//   배: 몸통 안으로 묻혔나(같은 높이 몸통 단면 타원의 90% 안)
//   머리: 카메라에서 볼 때 머리 위를 덮나(머리 화면 타원의 85% 안 + 머리 가운데보다 카메라 쪽)
// 를 센다. 몸통·머리 모양은 쉬는 자세의 정점을 가장 무게가 큰 뼈에 붙여 두고 칸마다 그 뼈로 옮겨 씀(살이 늘어나는 것은 무시).
import * as THREE from 'three';

const TORSO = new Set(['Hips', 'Spine', 'Spine1', 'Spine2']);

/** rig(사람형) → check(camera) 함수, 사람형이 아니면 null */
export function makeArmCheck(rig) {
  const H = rig.hum;
  if (!H || !H.get('LeftForeArm') || !H.get('RightForeArm') || !H.get('Head')) return null;
  rig.reset();
  rig.pivot.updateMatrixWorld(true);
  const torso = [], head = [];
  const v = new THREE.Vector3();
  rig.model.traverse(o => {
    if (!o.isSkinnedMesh) return;
    const pos = o.geometry.attributes.position, si = o.geometry.attributes.skinIndex, sw = o.geometry.attributes.skinWeight;
    const step = Math.max(1, Math.floor(pos.count / 6000));
    for (let i = 0; i < pos.count; i += step) {
      let best = 0;
      for (let k = 1; k < 4; k++) if (sw.getComponent(i, k) > sw.getComponent(i, best)) best = k;
      const bone = o.skeleton.bones[si.getComponent(i, best)];
      const c = rig.canonOf?.get(bone);
      if (!c || (!TORSO.has(c) && c !== 'Head')) continue;
      v.fromBufferAttribute(pos, i);
      o.applyBoneTransform(i, v);
      o.localToWorld(v);
      (c === 'Head' ? head : torso).push([bone, bone.worldToLocal(v.clone())]);
    }
  });
  if (torso.length < 50 || head.length < 20) return null;
  const pts = [], P = new THREE.Vector3(), Q = new THREE.Vector3();
  const armPts = () => {
    pts.length = 0;
    for (const s of ['Left', 'Right']) {
      const e = H.get(s + 'ForeArm').getWorldPosition(new THREE.Vector3());
      const h = (H.get(s + 'Hand') || H.get(s + 'ForeArm')).getWorldPosition(new THREE.Vector3());
      pts.push(e, e.clone().lerp(h, 0.5), h);
    }
    return pts;
  };
  return camera => {
    rig.pivot.updateMatrixWorld(true);
    const arms = armPts();
    // 배: 높이 띠마다 몸통 단면
    const tw = torso.map(([b, l]) => b.localToWorld(P.copy(l)).clone());
    let belly = false;
    for (const p of arms) {
      const sl = tw.filter(t => Math.abs(t.y - p.y) < 0.03);
      if (sl.length < 8) continue;
      let cx = 0, cz = 0;
      for (const t of sl) { cx += t.x; cz += t.z; }
      cx /= sl.length; cz /= sl.length;
      let rx = 0, rz = 0;
      for (const t of sl) { rx = Math.max(rx, Math.abs(t.x - cx)); rz = Math.max(rz, Math.abs(t.z - cz)); }
      if (((p.x - cx) / rx) ** 2 + ((p.z - cz) / rz) ** 2 < 0.81) { belly = true; break; }
    }
    // 머리: 카메라 공간에서
    camera.updateMatrixWorld();
    const inv = camera.matrixWorldInverse;
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity, zc = 0;
    for (const [b, l] of head) {
      b.localToWorld(Q.copy(l)).applyMatrix4(inv);
      x0 = Math.min(x0, Q.x); x1 = Math.max(x1, Q.x); y0 = Math.min(y0, Q.y); y1 = Math.max(y1, Q.y); zc += Q.z;
    }
    zc /= head.length;
    const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, rx = (x1 - x0) / 2, ry = (y1 - y0) / 2;
    let cover = false;
    for (const p of arms) {
      Q.copy(p).applyMatrix4(inv);
      if (((Q.x - cx) / rx) ** 2 + ((Q.y - cy) / ry) ** 2 < 0.72 && Q.z > zc) { cover = true; break; }
    }
    return { belly, cover };
  };
}
