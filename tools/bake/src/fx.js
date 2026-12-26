// 효과(파티클) — 하트·땀·Zzz·불꽃 등. 캐릭터와 같은 장면에서 같은 카메라로 그려 칸 그림에 함께 굽는다.
// 모양은 2D 캔버스로 그린 작은 그림(스프라이트)이라 몇 번을 구워도 같다. 움직임은 진행(u, 0~1)의 주기 함수라 되풀이 동작에서 이음매가 없다.
import * as THREE from 'three';

const OUT = '#2b2b2b'; // 어떤 바탕화면에서도 보이게 얇은 테두리
// 효과가 머리 위로 높이 오르면 칸 창이 커져 모든 동작의 캐릭터가 작아짐 → 오르는 높이·크기를 한 곳에서 줄임
const FX_RISE = 0.6, FX_SIZE = 0.85;

/** 효과 그림 한 장(128×128) */
function draw(kind) {
  const c = document.createElement('canvas');
  c.width = c.height = 128;
  const g = c.getContext('2d');
  g.lineJoin = 'round';
  g.lineCap = 'round';
  const stroke = (fill, w = 7) => { g.fillStyle = fill; g.fill(); g.lineWidth = w; g.strokeStyle = OUT; g.stroke(); };
  const text = (s, fill, size = 92) => {
    g.font = `900 ${size}px system-ui, sans-serif`;
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.lineWidth = 10;
    g.strokeStyle = OUT;
    g.strokeText(s, 64, 68);
    g.fillStyle = fill;
    g.fillText(s, 64, 68);
  };
  g.beginPath();
  switch (kind) {
    case 'heart':
      g.moveTo(64, 112);
      g.bezierCurveTo(10, 74, 8, 30, 38, 22);
      g.bezierCurveTo(54, 18, 62, 30, 64, 38);
      g.bezierCurveTo(66, 30, 74, 18, 90, 22);
      g.bezierCurveTo(120, 30, 118, 74, 64, 112);
      stroke('#ff4d7d');
      g.beginPath(); g.ellipse(42, 42, 9, 6, -0.6, 0, Math.PI * 2); g.fillStyle = 'rgba(255,255,255,.85)'; g.fill();
      break;
    case 'drop': // 땀·눈물
      g.moveTo(64, 10);
      g.bezierCurveTo(70, 34, 100, 62, 100, 82);
      g.arc(64, 82, 36, 0, Math.PI);
      g.bezierCurveTo(28, 62, 58, 34, 64, 10);
      stroke('#6ec6ff');
      g.beginPath(); g.ellipse(52, 84, 7, 12, 0.3, 0, Math.PI * 2); g.fillStyle = 'rgba(255,255,255,.8)'; g.fill();
      break;
    case 'z': text('Z', '#7f8cff', 104); break;
    case 'bang': text('!', '#ff5a3c', 112); break;
    case 'ask': text('?', '#ffb02e', 108); break;
    case 'note': text('♪', '#a46bff', 104); break;
    case 'flame': {
      g.moveTo(64, 6);
      g.bezierCurveTo(84, 36, 112, 56, 104, 88);
      g.bezierCurveTo(98, 112, 80, 122, 64, 122);
      g.bezierCurveTo(48, 122, 30, 112, 24, 88);
      g.bezierCurveTo(18, 62, 44, 50, 46, 26);
      g.bezierCurveTo(56, 40, 60, 44, 64, 6);
      const gr = g.createLinearGradient(0, 10, 0, 122);
      gr.addColorStop(0, '#ffe14d'); gr.addColorStop(0.55, '#ff8a1f'); gr.addColorStop(1, '#ff3d1f');
      stroke(gr);
      g.beginPath(); g.moveTo(64, 60); g.bezierCurveTo(80, 80, 82, 108, 64, 110); g.bezierCurveTo(46, 108, 48, 80, 64, 60); g.fillStyle = '#fff3a0'; g.fill();
      break;
    }
    case 'spark': // 네 갈래 반짝이
      for (let i = 0; i < 8; i++) {
        const a = (i / 8) * Math.PI * 2 - Math.PI / 2, r = i % 2 ? 16 : 56;
        g.lineTo(64 + Math.cos(a) * r, 64 + Math.sin(a) * r);
      }
      g.closePath();
      stroke('#ffd84d', 6);
      break;
    case 'star': // 아야 — 머리 위 도는 별
      for (let i = 0; i < 10; i++) {
        const a = (i / 10) * Math.PI * 2 - Math.PI / 2, r = i % 2 ? 24 : 54;
        g.lineTo(64 + Math.cos(a) * r, 66 + Math.sin(a) * r);
      }
      g.closePath();
      stroke('#ffe14d', 7);
      break;
    case 'anger': // 💢 비슷한 화남 표시
      g.lineWidth = 16; g.strokeStyle = OUT;
      for (const [a, b, c, d] of [[30, 50, 50, 30], [78, 30, 98, 50], [98, 78, 78, 98], [50, 98, 30, 78]]) { g.moveTo(a, b); g.quadraticCurveTo(64, 64, c, d); }
      g.stroke();
      g.beginPath(); g.lineWidth = 9; g.strokeStyle = '#ff3d3d';
      for (const [a, b, c, d] of [[30, 50, 50, 30], [78, 30, 98, 50], [98, 78, 78, 98], [50, 98, 30, 78]]) { g.moveTo(a, b); g.quadraticCurveTo(64, 64, c, d); }
      g.stroke();
      break;
    case 'blush': // 볼 빨개짐(빗금 셋)
      g.ellipse(64, 64, 52, 30, 0, 0, Math.PI * 2);
      g.fillStyle = 'rgba(255,120,150,.75)'; g.fill();
      g.beginPath(); g.lineWidth = 6; g.strokeStyle = 'rgba(200,40,80,.9)';
      for (const x of [40, 64, 88]) { g.moveTo(x - 6, 80); g.lineTo(x + 6, 48); }
      g.stroke();
      break;
    case 'dots': // 생각 거품
      g.arc(64, 60, 50, 0, Math.PI * 2);
      stroke('#ffffff', 7);
      g.beginPath();
      g.fillStyle = OUT;
      for (const x of [38, 64, 90]) { g.moveTo(x + 8, 60); g.arc(x, 60, 8, 0, Math.PI * 2); }
      g.fill();
      break;
    case 'puff': // 김(화남·한숨)
      for (const [x, y, r] of [[44, 74, 28], [74, 60, 32], [86, 86, 22]]) { g.moveTo(x + r, y); g.arc(x, y, r, 0, Math.PI * 2); }
      stroke('#eef2f6', 6);
      break;
    default:
      throw new Error('모르는 효과 ' + kind);
  }
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  return t;
}

const frac = x => x - Math.floor(x);
const bell = p => Math.sin(Math.PI * Math.min(1, Math.max(0, p))); // 0 → 1 → 0

/**
 * 효과 묶음. 하나마다 (u, 이름표) → [{ k: 그림, x, y: 머리 위 기준 자리(몸 높이 1 단위, 화면 오른쪽·위가 +), s: 크기, o: 진하기, r: 돌림 }]
 * n: 동작 길이 동안 몇 번 되풀이(정수 — 되풀이 동작 이음매 없게)
 */
export const FX = {
  zzz: (u, n = 2) => [0, 1, 2].map(i => { const p = frac(u * n + i / 3); return { k: 'z', x: 0.08 + 0.22 * p, y: 0.02 + 0.3 * p, s: 0.07 + 0.08 * p, o: bell(p), r: -0.2 }; }),
  hearts: (u, n = 2) => [0, 1, 2].map(i => { const p = frac(u * n + i / 3); return { k: 'heart', x: (i - 1) * 0.16 + 0.04 * Math.sin(p * 6.283 * 2), y: 0.04 + 0.3 * p, s: 0.1 + 0.04 * bell(p), o: bell(p) }; }),
  sweat: (u, n = 2) => [0, 1].map(i => { const p = frac(u * n + i / 2); return { k: 'drop', x: 0.16 + 0.03 * i, y: -0.06 - 0.18 * p, s: 0.07, o: bell(p * 1.2) }; }),
  tear: (u, n = 2) => [{ k: 'drop', x: 0.1, y: -0.12 - 0.22 * frac(u * n), s: 0.06, o: bell(frac(u * n)) }],
  flame: (u, n = 4) => [0, 1].map(i => { const p = frac(u * n + i / 2); return { k: 'flame', x: -0.08 + 0.16 * i, y: 0.02 + 0.06 * p, s: 0.12 + 0.05 * Math.sin(p * 6.283), o: 0.95 }; }),
  anger: (u, n = 3) => [{ k: 'anger', x: 0.14, y: 0.02, s: 0.1 + 0.03 * Math.abs(Math.sin(u * n * Math.PI)), o: 1 }, ...FX.flame(u, n + 1)],
  steam: (u, n = 2) => [0, 1].map(i => { const p = frac(u * n + i / 2); return { k: 'puff', x: (i ? 0.18 : -0.18) * (0.6 + p), y: 0.02 + 0.12 * p, s: 0.07 + 0.06 * p, o: bell(p) }; }),
  sparks: (u, n = 4) => [0, 1, 2, 3].map(i => { const p = frac(u * n + i / 4); const a = i * 1.7 + 0.6; return { k: 'spark', x: 0.22 + Math.cos(a) * 0.12 * p, y: -0.38 + Math.sin(a) * 0.12 * p + 0.06 * p, s: 0.05 + 0.03 * bell(p), o: bell(p), r: p * 2 }; }),
  sparkle: (u, n = 2) => [0, 1, 2, 3].map(i => { const p = frac(u * n + i / 4); const a = i * 1.57 + 0.4; return { k: 'spark', x: Math.cos(a) * 0.3, y: -0.1 + Math.sin(a) * 0.22 + 0.05 * p, s: 0.05 + 0.05 * bell(p), o: bell(p), r: p }; }),
  bang: u => [{ k: 'bang', x: 0.14, y: 0.06 + 0.04 * bell(Math.min(1, u * 4)), s: 0.05 + 0.1 * Math.min(1, u * 5), o: u < 0.85 ? 1 : (1 - u) / 0.15 }],
  ask: (u, n = 1) => [{ k: 'ask', x: 0.14, y: 0.08 + 0.02 * Math.sin(u * n * 6.283), s: 0.12, o: 1, r: 0.15 * Math.sin(u * n * 6.283) }],
  dots: (u, n = 1) => [{ k: 'dots', x: 0.2, y: 0.12 + 0.015 * Math.sin(u * n * 6.283), s: 0.16, o: 1 }],
  stars: (u, n = 2) => [0, 1, 2].map(i => { const a = (u * n + i / 3) * 6.283; return { k: 'star', x: Math.cos(a) * 0.18, y: 0.03 + Math.sin(a) * 0.05, s: 0.07, o: 0.6 + 0.4 * (Math.sin(a) * 0.5 + 0.5), r: a }; }),
  blush: u => [{ k: 'blush', x: 0.05, y: -0.16, s: 0.11, o: 0.65 + 0.3 * bell(u) }],
  notes: (u, n = 2) => [0, 1].map(i => { const p = frac(u * n + i / 2); return { k: 'note', x: (i ? 0.2 : -0.2) + 0.05 * Math.sin(p * 9), y: 0.02 + 0.26 * p, s: 0.09, o: bell(p), r: (i ? 0.2 : -0.2) }; }),
};

/** 장면에 붙는 효과 그리개. set(목록, 머리 위 자리(world), 몸 높이 단위) 하면 스프라이트를 그 자리에 둔다 */
export class FxLayer {
  constructor(scene) {
    this.group = new THREE.Group();
    this.group.renderOrder = 10;
    scene.add(this.group);
    this.tex = new Map();
    this.pool = [];
  }
  texOf(k) {
    if (!this.tex.has(k)) this.tex.set(k, draw(k));
    return this.tex.get(k);
  }
  /** items: FX 결과, at: 머리 위 world 자리, right·up: 화면 오른쪽·위 world 방향 */
  set(items, at, right, up) {
    items = items.filter(it => it.o > 0.01 && it.s > 0.001);
    while (this.pool.length < items.length) {
      const m = new THREE.SpriteMaterial({ transparent: true, depthTest: false, depthWrite: false, toneMapped: false });
      const s = new THREE.Sprite(m);
      s.renderOrder = 10;
      this.group.add(s);
      this.pool.push(s);
    }
    this.pool.forEach((s, i) => {
      const it = items[i];
      s.visible = !!it;
      if (!it) return;
      if (s.material.map !== this.texOf(it.k)) { s.material.map = this.texOf(it.k); s.material.needsUpdate = true; }
      s.material.opacity = Math.min(1, it.o);
      s.material.rotation = it.r || 0;
      s.scale.setScalar(it.s * 2 * FX_SIZE);
      s.position.copy(at).addScaledVector(right, it.x).addScaledVector(up, it.y * FX_RISE);
    });
  }
  clear() { this.pool.forEach(s => (s.visible = false)); }
  dispose() {
    this.tex.forEach(t => t.dispose());
    this.pool.forEach(s => s.material.dispose());
    this.group.removeFromParent();
  }
}
