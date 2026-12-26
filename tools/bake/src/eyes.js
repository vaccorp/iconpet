// 눈 깜빡임 — 눈 모양 키가 없는 재료도 눈을 깜빡이고, 잘 때 감게
//
// 힉스필드 Meshy·Tripo 같은 3D 는 눈꺼풀 모양 키가 없다. 그래서
//   1) 쉬기 첫 칸을 정면에서 빛 없이(텍스처 색 그대로) 그려 두 눈을 찾고(동공 → 밝은 눈 몫 → 눈 테두리),
//   2) 텍스처 위 눈 자리에 눈꺼풀을 그린 판(반쯤 감음·다 감음)을 만들어 두었다가
//   3) 칸마다 set(k) 로 바꿔 낀다(k: 0 뜸 · 0.5 반 · 1 감음). 눈꺼풀 색 = 눈 바로 위(아래) 털 색을 끌어내린 것, 감은 줄 = 털보다 어둡게(검은 털이면 밝게).
// 재료에 eyes: [[x, y, r], [x, y, r]](정면 쉬기 첫 칸, 키 1 기준 자리) 를 적으면 찾기 대신 그것을 씀. eyes: false 면 하지 않음.
// 못 찾으면 깜빡임 없이 굽고 까닭을 남김(되는 척 하지 않음).
import * as THREE from 'three';

const SHOT_W = 640; // 찾기 그림 너비(점)
const LEVELS = [0.5, 1];
const sm = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

// 뼈로 움직인 모양 그대로 월드 자리를 내는 그리기 재질(정면 z · 텍스처 자리)
const SKIN_HEAD = `#include <common>
#include <skinning_pars_vertex>
varying vec4 vOut;
void main() {
  #include <skinbase_vertex>
  #include <begin_vertex>
  #include <beginnormal_vertex>
  #include <skinning_vertex>
  #include <skinnormal_vertex>
  vec4 wp = modelMatrix * vec4(transformed, 1.0);
  vec3 wn = normalize(mat3(modelMatrix) * objectNormal);
`;
const OUT_FRAG = 'varying vec4 vOut; void main() { gl_FragColor = vOut; }';
const zMat = () => new THREE.ShaderMaterial({ vertexShader: SKIN_HEAD + 'vOut = vec4(wp.z, 0.0, 0.0, 1.0); gl_Position = projectionMatrix * viewMatrix * wp; }', fragmentShader: OUT_FRAG });
const uvMat = () => new THREE.ShaderMaterial({ vertexShader: SKIN_HEAD + 'vOut = vec4(wp.xyz, 2.0 + wn.z); gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }', fragmentShader: OUT_FRAG, side: THREE.DoubleSide, depthTest: false, depthWrite: false });

/** scene 의 메시 재질을 잠깐 바꿔(또는 숨겨) 한 장 그림 → 점(RGBA, 아래 → 위 줄) */
function shoot(renderer, scene, cam, w, h, matOf, float) {
  const rt = new THREE.WebGLRenderTarget(w, h, float ? { type: THREE.FloatType } : {});
  if (!float) rt.texture.colorSpace = THREE.SRGBColorSpace;
  const back = [];
  scene.traverse(o => {
    if (!o.isMesh && !o.isPoints && !o.isLine && !o.isSprite) return;
    back.push([o, o.material, o.visible]);
    const m = o.isMesh ? matOf(o) : null;
    if (m) o.material = m; else o.visible = false;
  });
  const clear = renderer.getClearAlpha(), cc = renderer.getClearColor(new THREE.Color());
  renderer.setClearColor(0x000000, 0);
  renderer.setRenderTarget(rt);
  renderer.clear();
  renderer.render(scene, cam);
  const px = float ? new Float32Array(w * h * 4) : new Uint8Array(w * h * 4);
  renderer.readRenderTargetPixels(rt, 0, 0, w, h, px);
  renderer.setRenderTarget(null);
  renderer.setClearColor(cc, clear);
  for (const [o, m, v] of back) { if (o.material !== m && o.material.dispose) o.material.dispose(); o.material = m; o.visible = v; }
  rt.dispose();
  return px;
}

/** 쉬기 첫 칸 정면: 텍스처 색 그림(찾기·눈꺼풀 색)과 앞 면 z(가려진 텍스처 자리 거르기) */
function frontShots(rig, renderer, scene) {
  rig.reset();
  const idle = rig.asset.clips?.idle;
  if (idle) rig.clip(idle, 0);
  rig.view('front');
  rig.pivot.updateMatrixWorld(true);
  const hx = Math.max(0.25, (rig.size?.x || 0.8) * 0.55);
  const rect = { x0: -hx, x1: hx, y0: 0.35, y1: 1.04 };
  const w = SHOT_W, h = Math.round(w * (rect.y1 - rect.y0) / (rect.x1 - rect.x0));
  const cam = new THREE.OrthographicCamera(rect.x0, rect.x1, rect.y1, rect.y0, 0.01, 100);
  cam.position.set(0, 0, 20);
  cam.lookAt(0, 0, 0);
  cam.updateProjectionMatrix();
  const flat = o => {
    const m = Array.isArray(o.material) ? o.material[0] : o.material;
    return new THREE.MeshBasicMaterial({ map: m.map || null, color: m.map ? 0xffffff : m.color, toneMapped: false, side: m.side, transparent: m.transparent, alphaTest: m.alphaTest });
  };
  const px = shoot(renderer, scene, cam, w, h, flat, false);
  const z = shoot(renderer, scene, cam, w, h, () => zMat(), true);
  return { px, z, w, h, rect };
}

/** 정면 그림에서 두 눈(점 단위 cx, cy(아래 기준), R) 찾기 → { eyes, why } */
function detect(sh) {
  const { w, h, px } = sh;
  const L = new Float32Array(w * h), A = new Uint8Array(w * h);
  for (let j = 0; j < w * h; j++) {
    A[j] = px[j * 4 + 3] > 200 ? 1 : 0;
    L[j] = (0.2126 * px[j * 4] + 0.7152 * px[j * 4 + 1] + 0.0722 * px[j * 4 + 2]) / 255;
  }
  const lum = (x, y) => (x < 0 || y < 0 || x >= w || y >= h || !A[y * w + x] ? -1 : L[y * w + x]);
  const DARK = 0.25;
  // 1) 씨앗: 아주 밝은 점인데 둘레가 거의 어두운 곳(눈 반짝임·판다 흰 눈 몫)
  const radii = [0.004, 0.007, 0.011, 0.016].map(k => k * w);
  const DIRS = 16, cs = [], sn = [];
  for (let a = 0; a < DIRS; a++) { cs.push(Math.cos((a / DIRS) * Math.PI * 2)); sn.push(Math.sin((a / DIRS) * Math.PI * 2)); }
  const seed = new Float32Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const j = y * w + x;
    if (!A[j] || L[j] < 0.88) continue;
    let best = 0;
    for (const r of radii) {
      let dk = 0;
      for (let a = 0; a < DIRS; a++) { const v = lum(Math.round(x + r * cs[a]), Math.round(y + r * sn[a])); if (v >= 0 && v < DARK) dk++; }
      best = Math.max(best, dk / DIRS);
    }
    if (best >= 0.6) seed[j] = best;
  }
  // 2) 씨앗 묶기
  const lab = new Int32Array(w * h).fill(-1), groups = [];
  for (let j = 0; j < w * h; j++) {
    if (!seed[j] || lab[j] >= 0) continue;
    const g = { n: 0, sx: 0, sy: 0, s: 0 }, st = [j];
    lab[j] = groups.length;
    while (st.length) {
      const k = st.pop(), x = k % w, y = (k / w) | 0;
      g.n++; g.sx += x; g.sy += y; g.s += seed[k];
      for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
        const xx = x + dx, yy = y + dy;
        if (xx < 0 || yy < 0 || xx >= w || yy >= h) continue;
        const q = yy * w + xx;
        if (seed[q] && lab[q] < 0) { lab[q] = groups.length; st.push(q); }
      }
    }
    groups.push({ x: g.sx / g.n, y: g.sy / g.n, n: g.n, s: g.s / g.n });
  }
  const G = groups.filter(g => g.n >= 3 && g.n < 0.01 * w * w);
  if (G.length < 2) return { why: '눈 반짝임·흰 눈 몫을 못 찾음' };
  // 3) 좌우 짝: 높이가 비슷하고 가운데 줄(x = w/2)을 사이에 둔 둘
  const mid = w / 2;
  let pair = null, pbest = 0;
  for (const a of G) for (const b of G) {
    if (!(a.x < mid && b.x > mid)) continue;
    const iod = b.x - a.x, dy = Math.abs(a.y - b.y), off = Math.abs((a.x + b.x) / 2 - mid);
    if (iod < 0.06 * w || iod > 0.7 * w || dy > 0.04 * w || off > 0.06 * w) continue;
    const sc = Math.min(a.s, b.s) * (1 - dy / (0.05 * w)) * (1 - off / (0.08 * w)) * Math.min(1, Math.sqrt(Math.min(a.n, b.n) / 6));
    if (sc > pbest) { pbest = sc; pair = [a, b]; }
  }
  if (!pair) return { why: '좌우 한 쌍인 눈을 못 찾음' };
  const iod = pair[1].x - pair[0].x;
  // 4) 눈마다 가운데·반지름: 가운데 후보에서 사방으로 나가며 [어두움(동공)] → 밝음(눈동자·흰자) → 어두움(테두리·눈 둘레) 이 시작되는 곳(+테두리 두께, 반지름의 25% 까지)
  const RD = 32, rcs = [], rsn = [];
  for (let a = 0; a < RD; a++) { rcs.push(Math.cos((a / RD) * Math.PI * 2)); rsn.push(Math.sin((a / RD) * Math.PI * 2)); }
  const rmax = 0.45 * iod;
  //  호랑이처럼 홍채 가장자리(어두운 띠) → 흰자 → 눈 테두리(어두운 띠)면, 첫 띠에서 멀지 않은(첫 띠의 0.7배 안) 다음 어두운 띠까지 눈으로 봄
  const ray = (cx, cy, a) => {
    let ph = 0, first = 0, start = 0, end = 0;
    for (let r = 1; r <= rmax; r += 0.75) {
      const v = lum(Math.round(cx + r * rcs[a]), Math.round(cy + r * rsn[a]));
      const dark = v >= 0 && v < DARK;
      if (ph === 0) { if (!dark) ph = 1; continue; }
      if (ph === 1) { if (dark || v < 0) { ph = 2; first = start = r; if (v < 0) return r; } continue; }
      if (ph === 2) { // 어두운 띠 안
        if (r - start > 0.25 * start) return start * 1.25; // 긴 어둠(판다 눈 둘레·줄무늬) — 띠 처음 + 조금
        if (!dark) { ph = 3; end = r; }
        continue;
      }
      // ph 3: 띠 다음 밝은 곳 — 가까이에 또 어두운 띠가 있으면 그것이 눈 테두리
      if (dark && r < first * 1.7 && r - end < 0.35 * first) { ph = 2; start = r; continue; }
      if (r - end > 0.35 * first || r >= first * 1.7) return end;
    }
    return ph >= 2 ? Math.min(rmax, ph === 2 ? start * 1.25 : end) : 0;
  };
  const eyes = [];
  for (const g of pair) {
    let best = null;
    const span = Math.round(0.12 * iod);
    for (let dy = -span; dy <= span; dy += 1) for (let dx = -span; dx <= span; dx += 1) {
      const cx = g.x + dx, cy = g.y + dy, c = lum(Math.round(cx), Math.round(cy));
      if (c < 0 || c >= DARK) continue; // 가운데는 동공(어두움)
      const rs = [];
      for (let a = 0; a < RD; a++) { const r = ray(cx, cy, a); if (r > 0) rs.push(r); }
      if (rs.length < RD * 0.3) continue;
      rs.sort((p, q) => p - q);
      const med = rs[rs.length >> 1], mad = rs.map(r => Math.abs(r - med)).sort((p, q) => p - q)[rs.length >> 1];
      if (med < 0.06 * iod || Math.hypot(dx, dy) > 0.85 * med) continue; // 너무 작은 원·찾은 반짝임(흰 눈 몫)을 품지 못한 원은 아님
      const sc = (rs.length / RD) * Math.max(0, 1 - (2 * mad) / med);
      if (!best || sc > best.sc) best = { cx, cy, R: rs[Math.floor(rs.length * 0.7)], sc }; // 반지름은 7할 자리(흰자가 안 보이는 쪽은 테두리 안에서 끊김)
    }
    if (!best) return { why: '눈 테두리를 못 찾음' };
    eyes.push(best);
  }
  const [e0, e1] = eyes, rr = e0.R / e1.R;
  if (rr > 1.6 || rr < 1 / 1.6) return { why: `두 눈 크기가 너무 다름(${e0.R.toFixed(1)}·${e1.R.toFixed(1)}점)`, eyes };
  for (const e of eyes) if (e.R < 0.05 * iod || e.R > 0.42 * iod) return { why: `눈 크기가 이상함(눈 사이 ${iod.toFixed(0)}점, 반지름 ${e.R.toFixed(1)}점)`, eyes };
  return { eyes, iod };
}

/** 그림 점 → 월드(정면 그림의 rect) */
const toWorld = (sh, e) => {
  const sx = (sh.rect.x1 - sh.rect.x0) / sh.w, sy = (sh.rect.y1 - sh.rect.y0) / sh.h;
  return { x: sh.rect.x0 + (e.cx + 0.5) * sx, y: sh.rect.y0 + (e.cy + 0.5) * sy, r: e.R * sx };
};

/** 정면 그림 색(sRGB 0~255) 두 줄 사이 보간으로 읽기, 월드 자리 */
function colorAt(sh, x, y, out) {
  const fx = ((x - sh.rect.x0) / (sh.rect.x1 - sh.rect.x0)) * sh.w - 0.5, fy = ((y - sh.rect.y0) / (sh.rect.y1 - sh.rect.y0)) * sh.h - 0.5;
  const x0 = Math.max(0, Math.min(sh.w - 2, Math.floor(fx))), y0 = Math.max(0, Math.min(sh.h - 2, Math.floor(fy)));
  const tx = Math.min(1, Math.max(0, fx - x0)), ty = Math.min(1, Math.max(0, fy - y0));
  out[0] = out[1] = out[2] = 0;
  let wsum = 0;
  for (const [dx, dy, ww] of [[0, 0, (1 - tx) * (1 - ty)], [1, 0, tx * (1 - ty)], [0, 1, (1 - tx) * ty], [1, 1, tx * ty]]) {
    const j = ((y0 + dy) * sh.w + x0 + dx) * 4;
    if (sh.px[j + 3] < 128) continue;
    for (let c = 0; c < 3; c++) out[c] += sh.px[j + c] * ww;
    wsum += ww;
  }
  if (wsum > 0) for (let c = 0; c < 3; c++) out[c] /= wsum;
  return wsum > 0;
}
/** 앞 면 z(월드) — 그 자리를 가장 앞에서 덮는 면 */
function zAt(sh, x, y) {
  const ix = Math.round(((x - sh.rect.x0) / (sh.rect.x1 - sh.rect.x0)) * sh.w - 0.5), iy = Math.round(((y - sh.rect.y0) / (sh.rect.y1 - sh.rect.y0)) * sh.h - 0.5);
  if (ix < 0 || iy < 0 || ix >= sh.w || iy >= sh.h) return -Infinity;
  const j = (iy * sh.w + ix) * 4;
  return sh.z[j + 3] > 0.5 ? sh.z[j] : -Infinity;
}

/** 감는 정도 k 에서 눈 안 자리(ex, ey: 눈 반지름 1 기준, y 위) → [덮음 0~1, 감은 줄 0~1, 위 꺼풀이면 true] */
function lidAt(k, ex, ey) {
  const c = -0.12 - 0.28 * (1 - Math.min(1, ex * ex)); // 다 감았을 때 줄(가운데가 처진 ◡)
  const yU = 1.15 + k * (c - 1.15), yL = -1.15 + k * (c + 1.15), f = 0.07;
  const up = sm(yU - f, yU + f, ey), lo = 1 - sm(yL - f, yL + f, ey);
  const line = k >= 0.4 ? (1 - sm(0.05, 0.12, Math.abs(ey - yU))) * (1 - sm(0.85, 1.05, Math.abs(ex))) : 0;
  return [Math.max(up, lo), line, ey >= (yU + yL) / 2];
}

/**
 * 눈 찾기 + 눈꺼풀 판 만들기. → { set(k), report } (못 하면 set 은 아무것도 안 함, report 에 까닭)
 */
export function setupEyes(rig, renderer, scene) {
  const asset = rig.asset;
  const none = why => ({ set() {}, report: { found: false, why } });
  if (asset.eyes === false) return none('재료에서 끔');
  const sh = frontShots(rig, renderer, scene);
  let eyes;
  if (Array.isArray(asset.eyes)) eyes = asset.eyes.map(([x, y, r]) => ({ x, y, r }));
  else {
    const d = detect(sh);
    if (!d.eyes || d.why) return none(d.why || '눈을 못 찾음');
    eyes = d.eyes.map(e => toWorld(sh, e));
  }
  // 메시마다: 텍스처 자리(uv) → 월드 자리 그림을 한 번 그려 눈 둘레 칸을 모음
  const rasters = new Map(); // 메시 → { N, NH, ras, cell(칸 → 눈 번호), box }
  const rasterOf = o => {
    if (rasters.has(o)) return rasters.get(o);
    const N = 2048, NH = 2048;
    const ras = shoot(renderer, scene, new THREE.OrthographicCamera(), N, NH, x => (x === o ? uvMat() : null), true);
    const cell = new Map();
    let bx0 = 1, bx1 = 0, by0 = 1, by1 = 0;
    for (let j = 0; j < N * NH; j++) {
      const a = ras[j * 4 + 3];
      if (a < 1 || a - 2 < 0.12) continue; // 빈 칸·뒤를 보는 면
      const x = ras[j * 4], y = ras[j * 4 + 1], z = ras[j * 4 + 2];
      let e = -1, dmin = 1.15;
      for (let q = 0; q < eyes.length; q++) { const d = Math.hypot(x - eyes[q].x, y - eyes[q].y) / eyes[q].r; if (d < dmin) { dmin = d; e = q; } }
      if (e < 0 || z < zAt(sh, x, y) - 0.015) continue; // 눈 밖·앞에서 가려진 곳(머리 속·뒤)
      cell.set(j, e);
      const u = (j % N) / N, v = Math.floor(j / N) / NH;
      bx0 = Math.min(bx0, u); bx1 = Math.max(bx1, u + 1 / N); by0 = Math.min(by0, v); by1 = Math.max(by1, v + 1 / NH);
    }
    const R = cell.size ? { N, NH, ras, cell, box: [bx0, bx1, by0, by1] } : null;
    rasters.set(o, R);
    return R;
  };
  const col = [0, 0, 0];
  // 판 하나: 텍스처 점마다 눈 자리·꺼풀 덮음을 셈해 paint(data, q, …) 로 고침(텍스처 위 줄 = 캔버스 위 줄: flipY 없이 올리는 glTF 그대로)
  const variant = (map, R, k, paint) => {
    const img = map.image, W = img.width, Hh = img.height;
    const X0 = Math.floor(R.box[0] * W), X1 = Math.ceil(R.box[1] * W), Y0 = Math.floor(R.box[2] * Hh), Y1 = Math.ceil(R.box[3] * Hh);
    const cv = document.createElement('canvas');
    cv.width = W; cv.height = Hh;
    const ctx = cv.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(img, 0, 0);
    const data = ctx.getImageData(X0, Y0, X1 - X0, Y1 - Y0);
    let n = 0;
    for (let ty = Y0; ty < Y1; ty++) for (let tx = X0; tx < X1; tx++) {
      const j = Math.min(R.NH - 1, Math.floor(((ty + 0.5) / Hh) * R.NH)) * R.N + Math.min(R.N - 1, Math.floor(((tx + 0.5) / W) * R.N));
      const e = R.cell.get(j);
      if (e === undefined) continue;
      const x = R.ras[j * 4], y = R.ras[j * 4 + 1], E = eyes[e];
      const ex = (x - E.x) / E.r, ey = (y - E.y) / E.r;
      const inside = 1 - sm(0.95, 1.1, Math.hypot(ex, ey));
      if (inside <= 0) continue;
      const [cov, line, upper] = lidAt(k, ex, ey);
      if (cov <= 0.001 && line <= 0.001) continue;
      if (paint(data.data, ((ty - Y0) * data.width + (tx - X0)) * 4, cov * inside, line * inside, upper, x, E, ex)) n++;
    }
    ctx.putImageData(data, X0, Y0);
    const t = new THREE.CanvasTexture(cv);
    for (const key of ['flipY', 'colorSpace', 'wrapS', 'wrapT', 'magFilter', 'minFilter', 'anisotropy', 'channel', 'generateMipmaps']) t[key] = map[key];
    t.offset.copy(map.offset); t.repeat.copy(map.repeat); t.center.copy(map.center); t.rotation = map.rotation;
    t.needsUpdate = true;
    return [t, n];
  };
  // 색: 눈마다 꺼풀 색 하나 = 눈 테두리 바로 바깥 위(아래) 띠의 가운데 값(밝기 차례). 감은 줄 = 털보다 어둡게(검은 털이면 밝게)
  //  (자리마다 읽으면 줄무늬·눈 테두리가 섞인 곳에서 세로 줄이 생김 — 호랑이 왼눈)
  const lidCol = eyes.map(E => [true, false].map(upper => {
    const got = [];
    for (const rr of [1.12, 1.22, 1.32]) for (let a = 25; a <= 155; a += 10) {
      const t = (a * Math.PI) / 180;
      if (colorAt(sh, E.x + Math.cos(t) * rr * E.r, E.y + (upper ? 1 : -1) * Math.sin(t) * rr * E.r, col)) got.push([col[0], col[1], col[2], 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2]]);
    }
    if (!got.length) return null;
    got.sort((p, q) => p[3] - q[3]);
    return got[got.length >> 1];
  }));
  const paintColor = (d, q, a, l, upper, x, E) => {
    const c3 = lidCol[eyes.indexOf(E)][upper ? 0 : 1];
    if (!c3) return false;
    const lumT = c3[3] / 255;
    for (let c = 0; c < 3; c++) {
      const lineC = lumT > 0.3 ? c3[c] * 0.22 : Math.min(255, c3[c] + 95);
      d[q + c] = (d[q + c] * (1 - a) + c3[c] * a) * (1 - l) + lineC * l;
    }
    return true;
  };
  // 거칠기·금속(glTF ORM: 초록 = 거칠기, 파랑 = 금속): 꺼풀은 털처럼 거칠고 금속이 아님 — 반들한 눈알 빛이 꺼풀에 비치지 않게
  //  빨강 = 가림(AO): 눈구멍 그늘이 꺼풀을 회색으로 만들지 않게 밝힘
  const paintRough = (d, q, a) => { d[q] = d[q] * (1 - a) + 255 * a; d[q + 1] = d[q + 1] * (1 - a) + 235 * a; d[q + 2] = d[q + 2] * (1 - a); return true; };
  // 결(노멀): 눈알의 반들한 굴곡·홍채 결을 평평하게
  const paintNormal = (d, q, a) => { d[q] = d[q] * (1 - a) + 128 * a; d[q + 1] = d[q + 1] * (1 - a) + 128 * a; d[q + 2] = d[q + 2] * (1 - a) + 255 * a; return true; };
  const swaps = []; // [재질, 칸 이름, {0: 원래, 0.5: …, 1: …}]
  const done = new Map(); // 원래 텍스처 → 판들(같은 텍스처를 여러 재질이 쓰면 한 번만)
  let texels = 0;
  rig.model.traverse(o => {
    if (!o.isMesh) return;
    for (const m of [].concat(o.material)) {
      for (const [slot, paint] of [['map', paintColor], ['roughnessMap', paintRough], ['metalnessMap', paintRough], ['aoMap', paintRough], ['normalMap', paintNormal]]) {
        const map = m[slot];
        if (!map?.image?.width) continue;
        if ((slot === 'metalnessMap' || slot === 'aoMap') && map === m.roughnessMap) { swaps.push([m, slot, done.get(map)]); continue; } // 같은 ORM 이면 한 번
        if (slot === 'aoMap' && map !== m.roughnessMap && done.has(map)) { swaps.push([m, slot, done.get(map)]); continue; }
        let tex = done.get(map);
        if (!tex) {
          const R = rasterOf(o);
          if (!R) continue;
          tex = { 0: map };
          for (const k of LEVELS) { const [t, n] = variant(map, R, k, paint); tex[k] = t; if (slot === 'map' && k === 1) texels += n; }
          done.set(map, tex);
        }
        swaps.push([m, slot, tex]);
      }
    }
  });
  rig.reset();
  if (!swaps.some(([, slot, t]) => slot === 'map' && t)) return none('눈 자리에 텍스처가 없음');
  let cur = 0;
  return {
    set(k) {
      const lv = k >= 0.75 ? 1 : k >= 0.25 ? 0.5 : 0;
      if (lv === cur) return;
      cur = lv;
      for (const [m, slot, t] of swaps) if (t) m[slot] = t[lv];
    },
    report: { found: true, from: Array.isArray(asset.eyes) ? 'asset' : 'auto', eyes: eyes.map(e => [+e.x.toFixed(3), +e.y.toFixed(3), +e.r.toFixed(3)]), texels },
  };
}

/** 깜빡임: 되풀이 동작에서 몇 초마다(3.2초에 한 번꼴, 적어도 한 번) 반 → 감음 → 반 세 칸. 되풀이가 아니거나 짧으면 안 함. 표에 eyes(u) 가 있으면 그것(잠 = 늘 감음) */
export function blinkLevel(m, i, n, len) {
  if (m.eyes) return m.eyes(i / n);
  if (!m.loop || len < 1.4 || n < 12) return 0;
  const times = Math.max(1, Math.round(len / 3.2)), still = Math.round((m.still || 0) * (n - 1));
  for (let b = 0; b < times; b++) {
    let s = Math.floor(((b + 0.55) / times) * n);
    if (still >= s - 1 && still <= s + 3) s = (still + 3) % n; // 멈춘 칸(미리보기·제자리 그림)은 늘 뜬 눈
    const d = (i - s + n) % n; // 끝 근처에서 시작한 깜빡임은 처음 칸으로 이어짐(되풀이)
    if (d === 0 || d === 2) return 0.5;
    if (d === 1) return 1;
  }
  return 0;
}
