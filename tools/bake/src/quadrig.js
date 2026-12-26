// 네 발 뼈대 붙이기 — 뼈대 없는 네 발 모양(힉스필드 Tripo 호랑이처럼 모양만 있는 3D, 앞 +X·위 +Y)에
// 공개 네 발 동작 재료(Quaternius Animal Pack Vol.2 고양이·강아지, CC0 — 둘 다 같은 뼈대)의 동작을 쓸 수 있게 뼈를 세우고 무게를 준다.
//
//  1) 모양에서 자리 찾기: 바닥 가까운 점을 앞·뒤(x 가 가장 크게 벌어진 곳)·왼·오른(z 가운데)으로 나눠 발 네 곳, 두 발 사이의 배 높이·등 높이,
//     등보다 높은 앞쪽 덩어리 = 머리, 엉덩이 뒤 = 꼬리(x 칸마다 가운데를 이은 줄)
//  2) 뼈 세우기(이름 = 역할): hips → spine → neck → head, hips → tail…tail4, 다리마다 leg(어깨·엉덩이) → shin(무릎·팔꿈치) → paw
//  3) 점마다 무게: 배 아래 점은 그 다리(앞뒤·좌우 칸) 뼈만, 머리 덩어리는 목·머리만, 엉덩이 뒤는 꼬리·엉덩이만, 나머지 몸은 몸통 뼈 + 같은 쪽 다리 윗뼈.
//     고른 뼈 가운데 가까운 넷을 거리⁴ 의 역수로 나눔 — 왼 다리가 오른 다리를, 앞다리가 얼굴을 끌지 않게
//  4) 동작 옮기기: 재료 동작의 뼈마다 '쉬기 첫 칸에서 돌아간 만큼'(모델 기준)을 이 뼈에 줌 → 이 모양의 쉬는 자세가 재료의 쉬기와 같은 자리.
//     엉덩이 위치는 엉덩이 높이 비만큼. 30칸/초로 구워 보통 동작(AnimationClip)으로 돌려줌
import * as THREE from 'three';

/** 재료(Quaternius 네 발) 뼈 이름 → 역할. 고양이·강아지·늑대가 같음(앞 +X 일 때 -Z 가 왼쪽) */
const DONOR = {
  hips: 'Bone', spine: 'Bone001', neck: 'Bone002', head: 'Bone003',
  tail: 'Bone004', tail2: 'Bone005', tail3: 'Bone006', tail4: 'Bone007',
  legBL: 'Bone008', shinBL: 'Bone009', pawBL: 'Bone010',
  legBR: 'Bone011', shinBR: 'Bone012', pawBR: 'Bone013',
  legFR: 'Bone014', shinFR: 'Bone015', pawFR: 'Bone016',
  legFL: 'Bone017', shinFL: 'Bone018', pawFL: 'Bone019',
};
const PARENT = {
  spine: 'hips', neck: 'spine', head: 'neck', tail: 'hips', tail2: 'tail', tail3: 'tail2', tail4: 'tail3',
  legBL: 'hips', shinBL: 'legBL', pawBL: 'shinBL', legBR: 'hips', shinBR: 'legBR', pawBR: 'shinBR',
  legFL: 'spine', shinFL: 'legFL', pawFL: 'shinFL', legFR: 'spine', shinFR: 'legFR', pawFR: 'shinFR',
};
/** 부모 먼저 차례 */
const ORDER = ['hips', 'spine', 'neck', 'head', 'tail', 'tail2', 'tail3', 'tail4',
  'legBL', 'shinBL', 'pawBL', 'legBR', 'shinBR', 'pawBR', 'legFL', 'shinFL', 'pawFL', 'legFR', 'shinFR', 'pawFR'];
const LEGS = ['FL', 'FR', 'BL', 'BR'];
const FPS = 30;

/** 모양 자리 찾기(모델 기준 점들 P: [x,y,z,…]) → 뼈 자리·끝 자리와 무게 나눌 때 쓸 경계 */
export function landmarks(P) {
  const n = P.length / 3;
  const mn = [Infinity, Infinity, Infinity], mx = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { const v = P[i * 3 + k]; if (v < mn[k]) mn[k] = v; if (v > mx[k]) mx[k] = v; }
  const H = mx[1] - mn[1], y0 = mn[1], zc = (mn[2] + mx[2]) / 2;
  // 발: 바닥에서 키의 6% 아래 점 → x 가 가장 크게 벌어진 곳에서 앞·뒤로, z 가운데로 왼·오른
  const low = [];
  for (let i = 0; i < n; i++) if (P[i * 3 + 1] - y0 < 0.06 * H) low.push(i);
  if (low.length < 40) throw new Error('네 발 자리를 못 찾음(바닥에 닿은 점이 적음)');
  const xs = low.map(i => P[i * 3]).sort((a, b) => a - b);
  let gap = 0, split = (xs[0] + xs[xs.length - 1]) / 2;
  for (let i = 1; i < xs.length; i++) if (xs[i] - xs[i - 1] > gap) { gap = xs[i] - xs[i - 1]; split = (xs[i] + xs[i - 1]) / 2; }
  if (gap < 0.05 * H) throw new Error('앞발·뒷발이 붙어 있어 나누지 못함');
  const paw = {};
  for (const L of LEGS) paw[L] = { x: 0, z: 0, n: 0, x0: Infinity, x1: -Infinity };
  for (const i of low) {
    const x = P[i * 3], z = P[i * 3 + 2];
    const L = (x > split ? 'F' : 'B') + (z < zc ? 'L' : 'R');
    const p = paw[L];
    p.x += x; p.z += z; p.n++; p.x0 = Math.min(p.x0, x); p.x1 = Math.max(p.x1, x);
  }
  for (const L of LEGS) {
    const p = paw[L];
    if (!p.n) throw new Error('발 하나를 못 찾음: ' + L);
    p.x /= p.n; p.z /= p.n;
  }
  // 다리 굵기: 발 점들이 가운데에서 떨어진 거리(가로) 중 큰 쪽 — 배 밑 점을 다리에 묶지 않게(다리 기둥 안의 점만 다리)
  for (const L of LEGS) paw[L].r = 0;
  for (const i of low) {
    const x = P[i * 3], z = P[i * 3 + 2], p = paw[(x > split ? 'F' : 'B') + (z < zc ? 'L' : 'R')];
    p.r = Math.max(p.r, Math.hypot(x - p.x, z - p.z));
  }
  const xB = (paw.BL.x + paw.BR.x) / 2, xF = (paw.FL.x + paw.FR.x) / 2;
  // 배·등 높이: 뒷발과 앞발 사이의 가운데 반(다리 윗부분·머리가 끼지 않게), 배는 몸 가운데 줄만
  const xa0 = Math.max(paw.BL.x1, paw.BR.x1), xb0 = Math.min(paw.FL.x0, paw.FR.x0);
  const xa = xa0 + (xb0 - xa0) * 0.25, xb = xb0 - (xb0 - xa0) * 0.25;
  let belly = Infinity, back = -Infinity;
  for (let i = 0; i < n; i++) {
    const x = P[i * 3];
    if (x < xa || x > xb) continue;
    const y = P[i * 3 + 1] - y0;
    if (Math.abs(P[i * 3 + 2] - zc) < 0.06 * H) belly = Math.min(belly, y);
    back = Math.max(back, y);
  }
  if (!isFinite(belly)) { belly = 0.25 * H; back = 0.6 * H; }
  // 머리: 등보다 높고(키의 5% 넘게) 앞발 쪽(가운데보다 앞)인 점의 가운데
  const head = new THREE.Vector3(); let hn = 0, hx1 = -Infinity, hy1 = -Infinity;
  for (let i = 0; i < n; i++) {
    const x = P[i * 3], y = P[i * 3 + 1] - y0;
    if (y > back + 0.05 * H && x > (xB + xF) / 2) { head.x += x; head.y += y; head.z += P[i * 3 + 2]; hn++; hx1 = Math.max(hx1, x); hy1 = Math.max(hy1, y); }
  }
  if (hn) head.divideScalar(hn); else head.set(mx[0] - 0.15 * H, back, zc);
  // 엉덩이 끝: 뒤에서 앞으로 x 칸을 보며 세로 폭이 키의 40% 를 넘는 첫 칸(그 뒤는 꼬리)
  const BINS = 48, bw = (mx[0] - mn[0]) / BINS, col = Array.from({ length: BINS }, () => ({ lo: Infinity, hi: -Infinity, y: 0, z: 0, n: 0 }));
  for (let i = 0; i < n; i++) {
    const c = col[Math.min(BINS - 1, Math.floor((P[i * 3] - mn[0]) / bw))], y = P[i * 3 + 1] - y0;
    c.lo = Math.min(c.lo, y); c.hi = Math.max(c.hi, y); c.y += y; c.z += P[i * 3 + 2]; c.n++;
  }
  let rumpBin = 0;
  while (rumpBin < BINS - 1 && !(col[rumpBin].n && col[rumpBin].hi - col[rumpBin].lo > 0.4 * H)) rumpBin++;
  const rumpX = mn[0] + rumpBin * bw;
  // 꼬리 줄: 엉덩이 끝 뒤 칸마다 가운데(점이 있는 칸만)
  const tail = [];
  for (let b = rumpBin - 1; b >= 0; b--) if (col[b].n > 3) tail.push(new THREE.Vector3(mn[0] + (b + 0.5) * bw, col[b].y / col[b].n, col[b].z / col[b].n));
  const yBody = (belly + back) / 2;
  return { H, y0, zc, mn, mx, split, paw, xB, xF, belly, back, yBody, head, headTop: hy1, headFront: hx1, rumpX, tail };
}

/** 자리 → 뼈 자리(모델 기준, 역할 → Vector3)와 끝 자리(자식 없는 뼈) */
function joints(L) {
  const { H, y0, zc, paw, xB, xF, belly, yBody, head, rumpX, tail } = L;
  const V = (x, y, z) => new THREE.Vector3(x, y0 + y, z);
  const J = {}, E = {};
  J.hips = V(xB, yBody, zc);
  J.spine = V((xB + xF) / 2, yBody, zc);
  J.neck = V(xF, yBody + 0.06 * H, zc);
  const hc = head.clone(); hc.y += y0;
  J.head = J.neck.clone().lerp(hc, 0.55);
  E.head = hc.clone().add(hc.clone().sub(J.neck).multiplyScalar(0.6));
  for (const S of LEGS) {
    const p = paw[S], back = S[0] === 'B', zIn = p.z * 0.85 + zc * 0.15;
    const top = Math.min(yBody - 0.04 * H, belly + 0.18 * H);
    J['leg' + S] = V(p.x, top, zIn);
    J['shin' + S] = V(p.x + (back ? 0.03 : 0) * H, belly * 0.85, p.z);
    J['paw' + S] = V(p.x - (back ? 0.02 : 0) * H, 0.07 * H, p.z);
    E['paw' + S] = V(p.x + 0.07 * H, 0.015 * H, p.z);
  }
  // 꼬리: 엉덩이 끝 바로 앞(몸 안)에서 시작, 꼬리 줄을 길이로 넷 나눔
  const line = [V(rumpX + 0.04 * H, yBody + 0.08 * H, zc), ...tail.map(t => new THREE.Vector3(t.x, y0 + t.y, t.z))];
  if (line.length < 3) line.push(line[0].clone().add(new THREE.Vector3(-0.3 * H, 0, 0)));
  const len = [0];
  for (let i = 1; i < line.length; i++) len.push(len[i - 1] + line[i].distanceTo(line[i - 1]));
  const at = s => { const d = s * len[len.length - 1]; let i = 1; while (i < len.length - 1 && len[i] < d) i++; const k = (d - len[i - 1]) / Math.max(1e-9, len[i] - len[i - 1]); return line[i - 1].clone().lerp(line[i], k); };
  ['tail', 'tail2', 'tail3', 'tail4'].forEach((t, i) => { J[t] = at(i / 4); });
  E.tail4 = at(1);
  return { J, E };
}

/** 점과 선분(a → b) 거리 */
function segDist(px, py, pz, a, b) {
  const ux = b.x - a.x, uy = b.y - a.y, uz = b.z - a.z, wx = px - a.x, wy = py - a.y, wz = pz - a.z;
  const l2 = ux * ux + uy * uy + uz * uz;
  const t = l2 > 0 ? Math.max(0, Math.min(1, (wx * ux + wy * uy + wz * uz) / l2)) : 0;
  const dx = wx - ux * t, dy = wy - uy * t, dz = wz - uz * t;
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

/** 점 하나에 쓸 수 있는 뼈(역할) — 자리별로 나눠 다른 다리·얼굴이 끌려가지 않게 */
function candidates(L, x, y, z) {
  const yr = y - L.y0;
  const S = (x > L.split ? 'F' : 'B') + (z < L.zc ? 'L' : 'R'), p = L.paw[S];
  // 배 아래 + 그 다리 기둥 안(발 굵기의 1.3배) = 다리만 — 엉덩이 끝보다 뒤로 나온 뒷발도 다리로(꼬리보다 먼저 봄).
  // 기둥 밖의 배 밑은 몸통(다리를 벌려도 배 밑이 판처럼 딸려 나오지 않게)
  if (yr < L.belly * 1.05 && Math.hypot(x - p.x, z - p.z) < p.r * 1.3) return ['leg' + S, 'shin' + S, 'paw' + S];
  if (x < L.rumpX) return ['tail', 'tail2', 'tail3', 'tail4', 'hips'];
  if (yr > L.back - 0.02 * L.H && x > L.xF - 0.05 * L.H) return ['neck', 'head'];
  const side = z < L.zc ? 'L' : 'R';
  return ['hips', 'spine', 'neck', 'head', 'tail', 'legF' + side, 'legB' + side, 'shinF' + side, 'shinB' + side];
}

/**
 * model: 뼈대 없는 네 발 모양(glTF 장면, 면 줄인 뒤). donor: 네 발 재료 glTF({ scene, animations }).
 * model 안의 메시를 SkinnedMesh 로 바꾸고 → { clips: [Idle, Walking …], report }
 */
export function rigQuad(model, donor) {
  model.updateMatrixWorld(true);
  const inv = new THREE.Matrix4().copy(model.matrixWorld).invert();
  const meshes = [];
  model.traverse(o => { if (o.isMesh && !o.isSkinnedMesh) meshes.push(o); });
  if (!meshes.length) throw new Error('메시가 없음');
  // 모든 점(모델 기준) — 자리 찾기는 7점에 하나만 봐도 충분
  const P = [], v = new THREE.Vector3();
  const geoms = meshes.map(m => {
    const g = m.geometry.clone();
    g.applyMatrix4(new THREE.Matrix4().multiplyMatrices(inv, m.matrixWorld));
    const a = g.attributes.position;
    for (let i = 0; i < a.count; i += 7) { v.fromBufferAttribute(a, i); P.push(v.x, v.y, v.z); }
    return g;
  });
  const L = landmarks(P);
  const { J, E } = joints(L);

  // 뼈 세우기(돌림 없음 — 모델 축 그대로)
  const bone = {};
  for (const r of ORDER) { const b = new THREE.Bone(); b.name = r; bone[r] = b; }
  for (const r of ORDER) {
    const p = PARENT[r];
    if (p) { bone[p].add(bone[r]); bone[r].position.copy(J[r]).sub(J[p]); }
    else bone[r].position.copy(J[r]);
  }
  model.add(bone.hips);
  // 선분(뼈 → 자식 또는 끝 자리)
  const child = { hips: 'spine', spine: 'neck', neck: 'head', tail: 'tail2', tail2: 'tail3', tail3: 'tail4' };
  for (const S of LEGS) Object.assign(child, { ['leg' + S]: 'shin' + S, ['shin' + S]: 'paw' + S });
  const seg = {};
  for (const r of ORDER) seg[r] = [J[r], child[r] ? J[child[r]] : E[r] || J[r]];
  const idx = Object.fromEntries(ORDER.map((r, i) => [r, i]));
  const eps = 0.02 * L.H;

  // 메시 → SkinnedMesh(모델 바로 아래, 모델 기준 점)
  model.updateMatrixWorld(true);
  const skeleton = new THREE.Skeleton(ORDER.map(r => bone[r]));
  const counts = Object.fromEntries(ORDER.map(r => [r, 0]));
  meshes.forEach((m, mi) => {
    const g = geoms[mi], a = g.attributes.position, N = a.count;
    const si = new Uint16Array(N * 4), sw = new Float32Array(N * 4);
    for (let i = 0; i < N; i++) {
      const x = a.getX(i), y = a.getY(i), z = a.getZ(i);
      const c = candidates(L, x, y, z).map(r => [r, 1 / Math.pow(segDist(x, y, z, seg[r][0], seg[r][1]) + eps, 4)]).sort((p, q) => q[1] - p[1]).slice(0, 4);
      const sum = c.reduce((s, p) => s + p[1], 0);
      c.forEach(([r, w], k) => { si[i * 4 + k] = idx[r]; sw[i * 4 + k] = w / sum; });
      counts[c[0][0]]++;
    }
    g.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(si, 4));
    g.setAttribute('skinWeight', new THREE.Float32BufferAttribute(sw, 4));
    const s = new THREE.SkinnedMesh(g, m.material);
    s.name = m.name;
    s.frustumCulled = false;
    m.parent.remove(m);
    model.add(s);
    s.updateMatrixWorld(true);
    s.bind(skeleton);
  });

  // 재료 동작 → 이 뼈 동작(30칸/초)
  const dScene = donor.scene;
  const dBone = {};
  for (const r of ORDER) {
    const b = dScene.getObjectByName(DONOR[r]);
    if (!b) throw new Error('재료에 없는 뼈: ' + DONOR[r]);
    dBone[r] = b;
  }
  const local = []; dScene.traverse(o => local.push([o, o.position.clone(), o.quaternion.clone(), o.scale.clone()]));
  const mixer = new THREE.AnimationMixer(dScene);
  const pose = (clip, t) => {
    mixer.stopAllAction();
    for (const [o, p, q, s] of local) { o.position.copy(p); o.quaternion.copy(q); o.scale.copy(s); }
    const act = mixer.clipAction(clip); act.reset(); act.play(); act.time = t; mixer.update(0);
    dScene.updateMatrixWorld(true);
    const out = {};
    for (const r of ORDER) {
      const p = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3();
      dBone[r].matrixWorld.decompose(p, q, s);
      out[r] = { p, q };
    }
    return out;
  };
  const idle = donor.animations.find(a => /idle/i.test(a.name)) || donor.animations[0];
  const ref = pose(idle, 0);
  const dGround = new THREE.Box3().setFromObject(dScene).min.y;
  const k = (J.hips.y - L.y0) / Math.max(1e-6, ref.hips.p.y - dGround); // 엉덩이 높이 비
  const clips = donor.animations.map(a => {
    const n = Math.max(2, Math.round(a.duration * FPS) + 1), times = new Float32Array(n);
    const qv = Object.fromEntries(ORDER.map(r => [r, new Float32Array(n * 4)])), pv = new Float32Array(n * 3);
    for (let f = 0; f < n; f++) {
      const t = Math.min(a.duration, f / FPS);
      times[f] = t;
      const now = pose(a, t), world = {};
      for (const r of ORDER) {
        // 모델 기준 회전 = (재료 지금 · 재료 쉬기⁻¹) · 이 뼈 처음(돌림 없음)
        world[r] = now[r].q.clone().multiply(ref[r].q.clone().invert());
        const lq = PARENT[r] ? world[PARENT[r]].clone().invert().multiply(world[r]) : world[r];
        lq.toArray(qv[r], f * 4);
      }
      const hp = J.hips.clone().add(now.hips.p.clone().sub(ref.hips.p).multiplyScalar(k));
      hp.toArray(pv, f * 3);
    }
    const tracks = ORDER.map(r => new THREE.QuaternionKeyframeTrack(`${r}.quaternion`, times, qv[r]));
    tracks.push(new THREE.VectorKeyframeTrack('hips.position', times, pv));
    return new THREE.AnimationClip(a.name.replace(/^.*\|/, ''), a.duration, tracks);
  });
  mixer.stopAllAction();
  const r3 = x => +(x / L.H).toFixed(3);
  return {
    clips,
    report: {
      clips: clips.map(c => c.name), hipK: +k.toFixed(4),
      // 키 1 기준 자리(보고·확인용): 발 [앞뒤 x, 가운데에서 z], 배·등 높이, 엉덩이 끝, 머리 가운데
      paws: Object.fromEntries(LEGS.map(S => [S, [r3(L.paw[S].x - L.mn[0]), r3(L.paw[S].z - L.zc)]])),
      belly: r3(L.belly), back: r3(L.back), rump: r3(L.rumpX - L.mn[0]), head: [r3(L.head.x - L.mn[0]), r3(L.head.y)],
      tailPts: L.tail.length,
      mainBone: counts, // 뼈마다 가장 큰 무게를 받은 점 수
    },
  };
}
