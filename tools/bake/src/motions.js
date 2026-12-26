// 공용 동작 표 — 몸 기준 넷(두 발·네 발·바퀴·발 없음) × 펫 묶음 24동작.
// 같은 몸 기준의 펫은 모두 이 표를 같이 쓴다(캐릭터만 바꿔 끼움). 문서 docs/공용동작표.md 의 표도 이 파일에서 뽑는다.
//
// 칸 하나:
//   clip     뼈대 동작(재료의 일반 이름 — assets.json clips 가 실제 이름으로 바꿈). 없으면 절차만
//   speed·cycles  되풀이 길이 = cycles × clip 길이 ÷ speed (clip 이 재료마다 길이가 달라도 이음매 없게)
//   len      clip 이 없거나 한 번 도는 동작의 길이(초)
//   at(u, d) clip 시각을 직접 정함(d = clip 길이) — 멈춘 자세·일부만 쓰기
//   view     front(카메라를 봄 — 제자리 동작은 정면) · q34(오른쪽으로 30° — 가는 쪽이 있는 날기·떨어짐, 앱이 왼쪽으로 갈 때 뒤집음) · q60(60° — 네 발 날기: 30° 에선 앞뒤로 뻗은 다리가 줄어 엎드린 것처럼 보임)
//            · side(오른쪽 — 걷기·벽·옆 점프·공격) · 함수(u → 라디안)
//   run(r, u, t)  절차 동작(rig.js 손잡이: hop·squash·lean·turn·spin·chassis·slide·view·face)
//   face     표정(모양 키 → 세기)  fx  효과(u → FX 목록)  still  정지 칸(진행 몫)
//   air(u)   공중 높이(키 1 기준) — run 뒤에 더함. 재료 동작으로 바꿔도(asset.motions) 남음. 점프·날기·떨어짐·착지는 이 높이 때문에 창이 커지지 않게 동작마다 배율(vscale)을 따로 씀(bake.js AIR)
//   eyes(u)  눈 감는 정도(0 뜸 ~ 1 감음) — 없으면 되풀이 동작에서 몇 초마다 깜빡임(eyes.js). 잠은 늘 1
//   doc      표에 적을 말: p 절차, src = pub(공개 동작 그대로)·mix(공개 동작 + 덧댐)·proc(절차만으로 됨)·new(새로 만들어야 — 지금은 임시 절차)
import { FX } from './fx.js';

const TAU = Math.PI * 2;
const sin = Math.sin, cos = Math.cos;
const wave = (u, n, ph = 0) => sin(TAU * (u * n + ph));
const clamp01 = x => (x < 0 ? 0 : x > 1 ? 1 : x);
const ease = x => { x = clamp01(x); return x * x * (3 - 2 * x); };
/** 0~1 → 포물선 높이(0 → 1 → 0) */
const arc = p => 4 * clamp01(p) * (1 - clamp01(p));
/** n번 통통(바닥에 닿을 때 찌그러짐) */
/** 사람형 벽 자세(옆모습, 벽 = 오른쪽): 팔(먼·가까운)을 벽 쪽 위로, 허벅지를 앞으로 들고 무릎을 굽혀 발바닥을 벽에, 몸은 조금 뒤로 젖혀 배보다 손발이 벽에 먼저 닿게.
 *  예전엔 서서 손만 벽에 대고 발은 바닥에 있어 이상했음. 칸마다 굽기가 몸의 가장 오른쪽을 벽에 붙이고 손·발이 닿았나 잼(bake.js checkFrame) */
function wallBody(r, armFar, armNear, legFar, legNear) {
  // 각은 판다(2등신·배 나옴)로 손·발과 벽 사이·가까운 팔이 얼굴을 가리는 몫을 여러 벌 재어 고름(가까운 팔을 더 들면 얼굴을 덮고, 허벅지를 더 들면 쪼그려 앉은 것처럼 보임)
  r.turn('armL', 'left', armFar); r.turn('armR', 'left', armNear);
  r.turn('forearmL', 'left', -0.2); r.turn('forearmR', 'left', -0.2);
  r.turn('legL', 'left', legFar); r.turn('legR', 'left', legNear);
  r.turn('shinL', 'left', 0.25); r.turn('shinR', 'left', 0.25); // 무릎을 조금 굽혀 발끝이 벽에
  r.turn('head', 'up', -0.8); r.turn('head', 'fwd', 0.12); r.lean(-0.15, 0);
}
function bounce(r, u, n, h, sq = 0.12) {
  const p = (u * n) % 1;
  r.hop(h * arc(p));
  const g = Math.max(0, 1 - Math.min(p, 1 - p) * 8); // 바닥 가까이 1
  r.squash(1 - sq * g + sq * 0.6 * (1 - g) * arc(p));
}
/** 점프 높이(키 1 기준) — 복댕이 점프처럼 몸 높이의 반 넘게 뜸(발이 안 움직이거나 뒤로 뛰는 것처럼 보이지 않게) */
const JUMP_H = 0.6;
/** 점프 시간 나눔: 0~0.25 웅크림 · 0.25~0.75 공중 · 0.75~1 닿아 웅크렸다 폄 → [공중 진행 p, 공중 높이 몫 air, 웅크림 몫 dn] */
const jumpPhase = u => { const p = clamp01((u - 0.25) / 0.5); return [p, arc(p), u < 0.25 ? arc(u / 0.5) : u > 0.75 ? arc((u - 0.75) / 0.5) : 0]; };
/** 착지: 처음 0.25 동안 위에서 떨어져 바닥에 닿음 */
const landAir = (h = 0.45) => u => h * (1 - ease(u / 0.25));
/** 두 발 점프(side = 옆모습): 웅크리며 팔 뒤로 → 정면은 만세하며 위로 높이(무릎 당김), 옆은 팔을 앞으로 뻗고 다리를 앞뒤로 벌려 멀리뛰기처럼 → 닿으며 찌그러짐
 *  옆에서 무릎을 당기고 만세하면 동그란 공처럼 보임 → 옆은 몸을 펴서 뛰는 쪽으로 */
const jumpBiped = side => ({
  clip: 'idle', at: () => 0, len: 1.1, loop: false, still: 0.45, armOut: false, ...(side ? { view: 'side' } : {}),
  air: u => (side ? 0.5 : JUMP_H) * jumpPhase(u)[1],
  run(r, u) {
    const [p, air, dn] = jumpPhase(u), tuck = arc(clamp01((p - 0.05) / 0.9));
    r.squash(1 - 0.18 * dn + 0.06 * air);
    r.turn('armL', 'left', 0.6 * dn); r.turn('armR', 'left', 0.6 * dn);
    if (side) {
      r.turn('armL', 'left', -1.9 * air); r.turn('armR', 'left', -1.6 * air);
      r.turn('legL', 'left', -0.9 * tuck); r.turn('legR', 'left', 0.55 * tuck);
      r.lean(0.25 * dn + 0.18 * air, 0);
    } else {
      r.turn('armL', 'fwd', 2.5 * air); r.turn('armR', 'fwd', -2.5 * air);
      r.turn('legL', 'left', -0.95 * tuck); r.turn('legR', 'left', -0.7 * tuck);
      r.lean(0.12 * dn, 0);
    }
  },
  doc: { p: side ? '옆모습: 웅크렸다 팔을 앞으로 뻗고 다리를 앞뒤로 벌려 뛰어오름 → 닿음' : '웅크렸다 만세하며 높이 폴짝(무릎 당김) → 닿으며 찌그러짐', src: 'new' },
});
/** 돌아서기: 옆(오른쪽) → 정면 → 옆(왼쪽) — 펫 화면이 정면에서 둘로 나눠 씀(pack.rs turn_parts) */
const turnView = u => Math.PI / 2 - Math.PI * ease(u);
/** 돌아서며 발 디디기: 반마다 두 걸음(왼·오른), 옆(처음·끝)·정면(가운데)에서는 두 발을 다 디딤
 *  → 펫 화면이 정면에서 잘라 쓰는 turnin·turnout 도 각각 두 걸음씩. 걸음 = 0~1 들어 올림 [왼(앞 왼·뒤 오른), 오른] */
const turnSteps = u => { const s = Math.sin(4 * Math.PI * u); return [Math.max(0, s), Math.max(0, -s)]; };
/** 두 발: 허벅지를 앞으로 들고 무릎을 굽혀 발을 뗌 */
function bipedTurnSteps(r, u, k = 1) {
  const [L, R] = turnSteps(u);
  r.turn('legL', 'left', -0.85 * k * L); r.turn('shinL', 'left', 1.2 * k * L);
  r.turn('legR', 'left', -0.85 * k * R); r.turn('shinR', 'left', 1.2 * k * R);
}

// ------------------------------------------------------------ 두 발(사람꼴)
const BIPED = {
  idle: { clip: 'idle', cycles: 1, loop: true, still: 0, doc: { src: 'pub' } },
  walk: { clip: 'walk', cycles: 2, loop: true, view: 'side', still: 0, doc: { src: 'pub' } },
  turn: { clip: 'idle', len: 2, loop: false, view: turnView, still: 0.5, run(r, u) { bipedTurnSteps(r, u); }, doc: { p: '몸 방향 오른쪽 → 정면 → 왼쪽(2초), 발을 번갈아 디디며', src: 'mix' } },
  think: {
    clip: 'idle', cycles: 1, loop: true, still: 0.3,
    run(r, u) { r.turn('head', 'fwd', 0.28 + 0.05 * wave(u, 1)); r.turn('head', 'left', -0.15); r.turn('armR', 'left', -1.1); r.turn('forearmR', 'left', -1.2); },
    fx: u => FX.dots(u, 1), doc: { p: '고개 갸웃·손 턱에', src: 'new' },
  },
  work: { // 주먹 지르기를 정면으로 굽자 두 팔을 벌려 힘주는 모양 → 고개 숙여 두 손을 앞으로 모아 번갈아 톡톡(타자)
    clip: 'idle', cycles: 1, loop: true, still: 0.25, armOut: false, // 팔 벌림 보정을 하면 앞으로 모은 두 손이 다시 옆으로 벌어짐
    run(r, u) { const a = wave(u, 8), b = wave(u, 8, 0.5); r.turn('head', 'left', 0.3); r.turn('armL', 'left', -0.5); r.turn('armR', 'left', -0.5); r.turn('armL', 'fwd', -0.2); r.turn('armR', 'fwd', 0.2); r.turn('forearmL', 'left', -1.0 - 0.25 * a); r.turn('forearmR', 'left', -1.0 - 0.25 * b); },
    fx: u => FX.sparks(u, 4), doc: { p: '고개 숙여 두 손으로 번갈아 톡톡(타자)', src: 'new' },
  },
  sleep: { eyes: () => 1,
    clip: 'sit', at: (u, d) => d * 0.999, len: 3, loop: true, still: 0.2,
    run(r, u) { r.turn('head', 'left', 0.55 + 0.04 * wave(u, 1)); r.squash(1 + 0.015 * wave(u, 1)); },
    face: { Sad: 0.35 }, fx: u => FX.zzz(u, 2), doc: { p: '앉은 자세 멈춤·고개 떨굼·숨쉬기', src: 'mix' },
  },
  hello: {
    clip: 'wave', cycles: 1, loop: true, still: 0.35, doc: { src: 'pub' },
    alt(r, u) { r.turn('armR', 'fwd', -2.5); r.turn('forearmR', 'fwd', -0.45 * wave(u, 2)); }, // 손 흔들기 동작이 없는 재료: 오른팔 들어 흔들기
  },
  cheer: {
    clip: 'thumbs', cycles: 1, loop: true, still: 0.5, fx: u => FX.sparkle(u, 2), doc: { src: 'pub' },
    alt(r, u) { const a = 0.25 * wave(u, 2); r.turn('armL', 'fwd', 2.6 + a); r.turn('armR', 'fwd', -(2.6 + a)); r.hop(0.02 * (1 + wave(u, 2))); }, // 엄지척이 없는 재료: 두 팔 번쩍
  },
  sad: {
    clip: 'idle', cycles: 1, loop: true, still: 0.3,
    run(r) { r.turn('head', 'left', 0.45); r.turn('armL', 'fwd', -0.1); r.turn('armR', 'fwd', 0.1); r.lean(0.08, 0); },
    face: { Sad: 1 }, fx: u => FX.tear(u, 2), doc: { p: '고개 숙임·어깨 처짐', src: 'mix' },
  },
  // 옆모습에서 고개를 돌려야 돌린 게 보임(정면 3/4 에서는 이미 거의 보는 사람 쪽이라 쉬기와 같아 보임)
  look: {
    clip: 'idle', cycles: 1, loop: true, still: 0.3,
    run(r, u) { r.turn('head', 'left', -0.15); r.turn('head', 'fwd', 0.22 * wave(u, 1)); r.turn('head', 'up', 0.2 * wave(u, 1, 0.25)); },
    doc: { p: '정면에서 보는 사람을 보며 갸웃·두리번', src: 'mix' },
  },
  // 벽 동작(옆모습, 벽 = 오른쪽): 팔을 머리 위로 들면 큰 머리(2등신)의 얼굴을 가림 → 팔은 앞(벽 쪽)으로 뻗고 고개는 보는 사람 쪽으로
  // 판다 벽 동작이 팔을 가슴 앞에 모으고 무릎을 올려 쪼그려 앉은 것처럼 보임 → 몸을 세우고 팔은 머리 위로 벽에, 다리는 아래로(복댕이 매달리기처럼)
  climb: {
    clip: 'idle', at: () => 0, len: 2, loop: true, view: 'side', still: 0.25, armOut: false,
    run(r, u) {
      const a = wave(u, 2), b = wave(u, 2, 0.25);
      wallBody(r, -(2.2 + 0.25 * a), -(1.35 - 0.2 * a), -(0.75 + 0.1 * b), -(0.45 - 0.1 * b));
      r.hop(0.04 * Math.abs(wave(u, 2)));
    },
    doc: { p: '벽을 보고 몸을 조금 젖혀 먼 팔은 머리 위·가까운 팔은 가슴 높이로 벽을 번갈아 짚고, 발끝도 벽에 대고 번갈아 올림·고개는 보는 사람 쪽', src: 'new' },
  },
  cling: {
    clip: 'idle', len: 2, loop: true, view: 'side', still: 0, armOut: false,
    run(r, u) {
      const s = wave(u, 1);
      wallBody(r, -2.2 - 0.06 * s, -1.35 + 0.06 * s, -0.75 - 0.05 * s, -0.45 + 0.05 * s);
    },
    doc: { p: '두 팔·발끝을 벽에 대고 매달려 살랑·고개는 보는 사람 쪽', src: 'new' },
  },
  // 옆모습 + 뛴 자세는 몸이 공처럼 말려 보임(2등신) → 정면 3/4 에서 팔을 날개처럼 옆으로 펄럭·다리는 늘어뜨려 버둥
  fly: {
    clip: 'idle', cycles: 1, len: 1.5, loop: true, view: 'q34', still: 0.25,
    run(r, u) {
      // 선 채 팔만 펄럭이면 나는 것 같지 않음 → 복댕이 날기처럼 몸을 앞으로 눕혀(보는 사람 쪽) 팔다리를 활짝 벌리고 고개는 듦
      const f = wave(u, 3), k = wave(u, 3, 0.25);
      r.turn('armL', 'fwd', 1.25 + 0.35 * f); r.turn('armR', 'fwd', -(1.25 + 0.35 * f));
      r.turn('forearmL', 'fwd', 0.2 * f); r.turn('forearmR', 'fwd', -0.2 * f);
      r.turn('legL', 'fwd', 0.45 + 0.08 * k); r.turn('legR', 'fwd', -(0.45 + 0.08 * k));
      r.turn('legL', 'left', 0.35 + 0.15 * k); r.turn('legR', 'left', 0.35 - 0.15 * k);
      r.turn('head', 'left', -0.45);
      r.lean(0.65 + 0.04 * wave(u, 1), 0);
    },
    air: u => 0.45 + 0.05 * wave(u, 1),
    doc: { p: '몸을 앞으로 눕혀 팔다리를 활짝 벌리고 팔을 날개처럼 펄럭·고개 듦(떠 있음)', src: 'new' },
  },
  surprised: {
    clip: 'idle', len: 1.2, loop: false, still: 0.25,
    run(r, u) { r.hop(0.1 * arc(u * 2.2)); r.lean(-0.12 * arc(u * 1.4), 0); r.turn('armL', 'fwd', 0.9 * arc(u * 1.4)); r.turn('armR', 'fwd', -0.9 * arc(u * 1.4)); },
    face: { Surprised: 1 }, fx: u => FX.bang(u), doc: { p: '뒤로 움찔·팔 벌림', src: 'mix' },
  },
  angry: { clip: 'no', cycles: 1, loop: true, still: 0.3, run(r) { r.lean(0.1, 0); }, face: { Angry: 1 }, fx: u => FX.anger(u, 3), doc: { p: '앞으로 숙임', src: 'mix' } },
  love: { clip: 'yes', cycles: 2, loop: true, still: 0.2, run(r, u) { r.lean(0, 0.08 * wave(u, 2)); }, fx: u => FX.hearts(u, 2), doc: { p: '좌우로 흔들', src: 'mix' } },
  shy: {
    clip: 'idle', cycles: 1, loop: true, still: 0.3, armOut: false,
    run(r, u) {
      const a = wave(u, 1); // 한 손씩 내려 살짝 엿봄
      r.turn('armL', 'left', -(1.3 + 0.15 * a)); r.turn('armR', 'left', -(1.3 - 0.15 * a));
      r.turn('armL', 'fwd', -0.2); r.turn('armR', 'fwd', 0.2); r.turn('forearmL', 'left', -0.7); r.turn('forearmR', 'left', -0.7);
      r.turn('head', 'left', 0.3); r.turn('head', 'fwd', 0.2 * a); r.lean(0.05, 0.07 * wave(u, 2));
    },
    face: { Sad: 0.3 }, fx: u => FX.blush(u), doc: { p: '두 손으로 얼굴 가리고 한 손씩 엿보기·몸 꼬기', src: 'new' },
  },
  bored: {
    clip: 'sit', at: (u, d) => d * 0.999, len: 3.2, loop: true, still: 0.5,
    run(r, u) { r.turn('head', 'fwd', 0.3 * wave(u, 1)); r.turn('head', 'left', 0.2); },
    fx: u => FX.steam(u, 1), doc: { p: '앉아 고개 까딱·한숨', src: 'mix' },
  },
  ouch: {
    clip: 'no', len: 1.2, loop: false, still: 0.2,
    run(r, u) { r.lean(-0.25 * arc(u * 1.6), 0); r.turn('armL', 'fwd', 0.6 * arc(u * 1.6)); r.turn('armR', 'fwd', -0.6 * arc(u * 1.6)); },
    face: { Sad: 1 }, fx: u => FX.stars(u, 2), doc: { p: '뒤로 휘청', src: 'mix' },
  },
  // 공개 Jump_Start 는 뛰어오르는 첫 순간뿐이라 높이 뜨지 않음 → 절차 점프(정면). 옆 점프는 더한 동작 x-jump-side
  jump: jumpBiped(false),
  fall: {
    clip: 'jump', at: (u, d) => d * 0.5, len: 1, loop: true, view: 'q34', still: 0.25, air: u => 0.4 + 0.04 * wave(u, 2),
    run(r, u) { const f = wave(u, 4); r.turn('armL', 'fwd', 2.3 + 0.4 * f); r.turn('armR', 'fwd', -(2.3 - 0.4 * f)); r.turn('legL', 'left', 0.4 * f); r.turn('legR', 'left', -0.4 * f); },
    face: { Surprised: 0.8 }, fx: u => FX.sweat(u, 2), doc: { p: '팔다리 허우적', src: 'new' },
  },
  land: {
    clip: 'idle', len: 0.7, loop: false, still: 0.8,
    air: landAir(),
    run(r, u) { const k = arc(clamp01((u - 0.2) / 0.6)); r.squash(1 - 0.2 * k); r.turn('armL', 'fwd', 0.6 * k + 1.2 * (1 - ease(u / 0.25))); r.turn('armR', 'fwd', -(0.6 * k + 1.2 * (1 - ease(u / 0.25)))); r.lean(0.12 * k, 0); },
    doc: { p: '위에서 떨어져 닿으며 찌그러짐·팔 벌림', src: 'new' },
  },
  dance: { clip: 'dance', cycles: 1, loop: true, still: 0.3, fx: u => FX.notes(u, 2), doc: { src: 'pub' } },
  wallplay: {
    clip: 'idle', len: 2, loop: true, view: 'side', still: 0.25,
    run(r, u) { const a = wave(u, 2); r.turn('armL', 'left', -(1.45 + 0.3 * a)); r.turn('armR', 'left', -(1.45 - 0.3 * a)); r.turn('head', 'up', -0.6); r.lean(0.12, 0); },
    doc: { p: '선 채 두 손으로 벽 톡톡·고개는 보는 사람 쪽', src: 'new' },
  },
  // 게임 모드 더한 동작(공방 EXTRA_WHEN attack·jump — 앱이 F·스페이스에 씀)
  'x-jump-side': jumpBiped(true),
  'x-attack-hit': {
    clip: 'punch', cycles: 2, at: (u, d) => ((u * 2) % 1) * d * 0.999, loop: false, view: 'side', still: 0.3, armOut: false,
    alt(r, u) { const s = Math.max(0, wave(u, 2, -0.25)); r.turn('armR', 'fwd', -1.5 * s); r.turn('forearmR', 'left', -0.4 * (1 - s)); r.lean(0.12 * s, 0); },
    doc: { p: '옆모습으로 주먹 두 번 지르기(공개 Punch_Jab, 없으면 팔 뻗기)', src: 'mix' },
  },
};

// ------------------------------------------------------------ 네 발(짐승꼴) — 공개 재료는 쉬기·걷기뿐이라 나머지는 다리 자세(앉기·엎드리기·앞발 들기·뒷다리로 서기) + 머리·꼬리 절차
// 다리 역할(legFL·shinFL·pawFL …, hips·spine·neck·head·tail)은 quadrig.js 가 세운 뼈 이름이거나 재료 roles 에 적은 뼈. 없는 역할은 건너뜀(몸 기울기·머리·꼬리만 움직임)
// 'left' 축 + = 아래로 뻗은 다리는 뒤로, 앞을 보는 목·머리는 아래로, 뒤로 뻗은 꼬리는 위로
const tailWag = (r, u, n = 6, a = 0.6) => { r.turn('tail', 'up', a * wave(u, n)); r.turn('tail2', 'up', 0.6 * a * wave(u, n, 0.1)); };
const FRONT = ['FL', 'FR'], BACK = ['BL', 'BR'];
const legs = (r, sides, leg, shin = 0, paw = 0) => { for (const s of sides) { r.turn('leg' + s, 'left', leg); r.turn('shin' + s, 'left', shin); r.turn('paw' + s, 'left', paw); } };
/** 앉기(k 0~1): 엉덩이를 내리고 앞이 들리게, 앞다리는 몸 기울기만큼 되돌려 곧게, 뒷다리는 접음, 꼬리는 바닥에 옆으로 감음
 *  (정면으로 굽자 곧게 내린 꼬리가 정면에서 두 다리 사이로 늘어져 보임 → 고양이처럼 옆으로 돌려 발 쪽으로 감음) */
function sit(r, k = 1) {
  const a = 0.5 * k;
  r.move('hips', -0.17 * k);
  r.turn('hips', 'left', -a);
  legs(r, FRONT, a);
  r.turn('neck', 'left', 0.55 * a);
  legs(r, BACK, -1.15 * k, 1.9 * k, -0.75 * k);
  r.turn('tail', 'left', -0.8 * k);
  r.turn('tail', 'fwd', 1.0 * k); // 앉으면 꼬리가 거의 아래를 봐서 세로축으로 돌리면 안 움직임 → 앞뒤 축으로 돌려 옆으로 뺌
  r.turn('tail2', 'up', 0.9 * k); // 끝은 발 쪽으로 감음
  // 재 보니 위 각만으로는 꼬리 끝(tail4)이 바닥보다 47점 밑(발이 바닥에 붙자 칸 아래로 잘림) → 더 들고 옆으로 돌려 바닥에 눕힘(여러 각을 재어 고른 것, 바닥 위 0점)
  r.turn('tail', 'left', -0.4 * k);
  r.turn('tail', 'fwd', 0.6 * k);
}
/** 엎드리기: 몸을 바닥으로, 앞다리는 앞으로 뻗어 바닥에, 뒷다리는 접어 배 밑에 */
function lie(r, k = 1) {
  r.move('hips', -0.24 * k);
  legs(r, FRONT, -1.25 * k, 0.25 * k, 0.6 * k);
  legs(r, BACK, -1.2 * k, 2.1 * k, -0.9 * k);
  r.turn('tail', 'left', -0.6 * k);
  // 재 보니 꼬리 끝이 바닥보다 26점 밑 → 옆으로 돌리고 가운데·끝을 들어 바닥에 눕힘(바닥 위 4점)
  r.turn('tail', 'fwd', -0.6 * k);
  r.turn('tail2', 'left', -0.6 * k);
  r.turn('tail3', 'left', -0.3 * k);
}
/** 웅크리기(뛰기 전·닿을 때·화남): 네 다리를 굽혀 몸을 낮춤 */
function crouch(r, k = 1) {
  r.move('hips', -0.1 * k);
  legs(r, FRONT, -0.45 * k, 0.75 * k, -0.3 * k);
  legs(r, BACK, -0.55 * k, 1.0 * k, -0.45 * k);
}
/** 뒷다리로 서기(k 0~1): 몸을 a 만큼 세우고 뒷다리는 되돌려 곧게, 앞다리는 앞(벽 쪽)으로 */
function rear(r, k = 1, a = 1.05) {
  r.turn('hips', 'left', -a * k);
  legs(r, BACK, a * k * 0.8);
  r.turn('neck', 'left', 0.45 * a * k);
}
/** 앞발 하나 들기(s = 'FR' 등, k = 들어 올림 라디안, bend = 발목 굽힘) */
const paw = (r, s, k, bend = 0.6) => { r.turn('leg' + s, 'left', -k); r.turn('shin' + s, 'left', bend * Math.min(1, k)); };
/** 네 발 돌아서며 디디기: 대각선 짝(앞 왼·뒤 오른 ↔ 앞 오른·뒤 왼)을 번갈아 듦 — 걷기와 같은 짝 */
function quadTurnSteps(r, u, k = 1) {
  const [A, B] = turnSteps(u);
  paw(r, 'FL', 0.7 * k * A, 0.9); paw(r, 'FR', 0.7 * k * B, 0.9);
  r.turn('legBR', 'left', -0.45 * k * A); r.turn('shinBR', 'left', 0.9 * k * A);
  r.turn('legBL', 'left', -0.45 * k * B); r.turn('shinBL', 'left', 0.9 * k * B);
}
const QUAD = {
  idle: {
    clip: 'idle', cycles: 2, loop: true, still: 0,
    // 재료 쉬기는 숨쉬기뿐이라 굳어 보임 → 고개를 천천히 둘러보고 꼬리를 살랑
    run(r, u) { r.turn('neck', 'up', 0.22 * wave(u, 1)); r.turn('head', 'fwd', 0.12 * wave(u, 1, 0.3)); r.turn('neck', 'left', 0.08 * wave(u, 2)); tailWag(r, u, 3, 0.35); },
    doc: { p: '숨쉬기 + 고개 둘러보기·꼬리 살랑', src: 'mix' },
  },
  walk: { clip: 'walk', cycles: 1, loop: true, view: 'side', still: 0, doc: { src: 'pub' } },
  turn: { clip: 'idle', len: 2, loop: false, view: turnView, still: 0.5, run(r, u) { quadTurnSteps(r, u); }, doc: { p: '몸 방향 오른쪽 → 정면 → 왼쪽, 대각선 발을 번갈아 디디며', src: 'mix' } },
  think: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { sit(r); r.turn('head', 'fwd', 0.32 + 0.06 * wave(u, 1)); tailWag(r, u, 2, 0.3); }, fx: u => FX.dots(u, 1), doc: { p: '앉아 고개 갸웃', src: 'new' } },
  work: {
    clip: 'idle', len: 1.5, loop: true, still: 0.2,
    run(r, u) { crouch(r, 0.35); const t = Math.max(0, wave(u, 4)); paw(r, 'FR', 0.4 + 0.8 * t, 1.0); r.turn('neck', 'left', 0.35); tailWag(r, u, 3, 0.3); },
    fx: u => FX.sparks(u, 4), doc: { p: '앞발로 톡톡(고개 숙여 보며)', src: 'new' },
  },
  sleep: { eyes: () => 1,
    clip: 'idle', at: () => 0, len: 3, loop: true, still: 0.2,
    run(r, u) { lie(r); r.turn('neck', 'left', 0.45); r.turn('head', 'left', 0.25); r.squash(1 + 0.02 * wave(u, 1)); },
    fx: u => FX.zzz(u, 2), doc: { p: '엎드려 앞발에 턱 괴고 숨쉬기', src: 'new' },
  },
  hello: {
    clip: 'idle', cycles: 2, loop: true, still: 0.25,
    run(r, u) { sit(r); const w = wave(u, 4); paw(r, 'FR', 1.85 + 0.45 * w, 0.35 + 0.55 * wave(u, 4, 0.2)); r.turn('head', 'fwd', 0.12 + 0.1 * w); r.turn('head', 'up', -0.25); r.lean(0, 0.03 * w); tailWag(r, u, 6); },
    doc: { p: '앉아 앞발 흔들기·꼬리 흔들', src: 'new' },
  },
  cheer: {
    clip: 'idle', len: 1.5, loop: true, still: 0.25,
    run(r, u) { const p = (u * 3) % 1; rear(r, 0.55 * arc(p), 0.9); paw(r, 'FL', 0.9 * arc(p), 0.4); paw(r, 'FR', 0.9 * arc(p), 0.4); r.hop(0.12 * arc(p)); tailWag(r, u, 9, 0.8); },
    fx: u => FX.sparkle(u, 2), doc: { p: '앞발 들고 세 번 폴짝·꼬리 흔들', src: 'new' },
  },
  sad: {
    clip: 'idle', speed: 0.5, cycles: 1, loop: true, still: 0.3,
    run(r) { crouch(r, 0.45); r.turn('neck', 'left', 0.55); r.turn('head', 'left', 0.2); r.turn('tail', 'left', -0.6); r.turn('tail2', 'left', -0.3); },
    fx: u => FX.tear(u, 2), doc: { p: '몸 낮추고 고개·꼬리 내림', src: 'new' },
  },
  look: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { r.turn('neck', 'left', -0.12); r.turn('head', 'fwd', 0.2 * wave(u, 1)); r.turn('head', 'up', 0.18 * wave(u, 1, 0.25)); tailWag(r, u, 2, 0.3); }, doc: { p: '정면에서 보는 사람을 보며 갸웃·두리번', src: 'mix' } },
  // 재기: 몸을 77°만 세우면 엉덩이가 벽에서 멀어 뒷발이 26점 떠 있음 → 각·뒷다리·걸음 흔들림을 여러 벌 재어 고름(앞발·뒷발 모두 벽에서 3점 안)
  climb: { clip: 'walk', amp: { quadLegs: 0.4 }, speed: 1.2, cycles: 2, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-1.62, 0); legs(r, BACK, 0.45, 0.2); r.hop(0.04 * wave(u, 4)); r.turn('neck', 'up', -0.4); }, doc: { p: '몸을 곧게 세워(머리 위) 앞발·뒷발로 벽을 붙잡고 기어오르기', src: 'mix' } },
  cling: {
    clip: 'idle', len: 2, loop: true, view: 'side', still: 0,
    run(r, u) { r.lean(-1.57, 0.04 * wave(u, 1)); legs(r, FRONT, -0.55, 0.5); legs(r, BACK, -0.35, 0.6); r.turn('neck', 'up', -0.5); tailWag(r, u, 2, 0.4); },
    doc: { p: '몸을 세워 네 발로 벽을 붙잡음·꼬리 살랑·고개는 보는 사람 쪽', src: 'new' },
  },
  fly: {
    // 3/4(30°)에선 앞뒤로 뻗은 다리가 보는 쪽으로 줄어 엎드린 것처럼 보임 → 가는 쪽으로 60° 틀고 코를 들어 날아오르는 모양
    clip: 'idle', len: 1.5, loop: true, view: 'q60', still: 0.25, air: u => 0.45 + 0.05 * wave(u, 1),
    run(r, u) { const f = wave(u, 3); r.lean(-0.22, 0); legs(r, FRONT, -1.35 - 0.2 * f, 0.1); legs(r, BACK, 1.15 + 0.2 * f, -0.2, -0.3); r.turn('tail', 'left', 0.35 + 0.2 * f); },
    doc: { p: '가는 쪽으로 몸을 틀고 앞발은 앞으로·뒷발은 뒤로 쭉 뻗어 날기', src: 'new' },
  },
  surprised: {
    clip: 'idle', len: 1.2, loop: false, still: 0.25,
    run(r, u) { const p = arc(u * 2.2); r.hop(0.14 * p); legs(r, FRONT, -0.6 * p, 0.3 * p); legs(r, BACK, 0.5 * p); r.lean(-0.2 * arc(u * 1.4), 0); r.turn('neck', 'left', -0.35 * arc(u * 1.4)); r.turn('tail', 'left', 1.0 * arc(u * 1.4)); },
    fx: u => FX.bang(u), doc: { p: '네 다리 쭉 펴고 펄쩍·꼬리 번쩍', src: 'new' },
  },
  angry: {
    clip: 'idle', len: 1.5, loop: true, still: 0.3,
    run(r, u) { r.move('hips', 0.04); r.turn('spine', 'left', -0.3); r.turn('neck', 'left', 0.75); legs(r, FRONT, 0.3); r.turn('tail', 'left', 1.2); r.turn('tail2', 'left', 0.4); r.lean(0, 0.03 * wave(u, 12)); },
    fx: u => FX.anger(u, 3), doc: { p: '등 세우고 고개 숙여 으르렁·꼬리 곧추·떨기', src: 'new' },
  },
  love: { clip: 'idle', cycles: 2, loop: true, still: 0.2, run(r, u) { sit(r); tailWag(r, u, 8); r.turn('head', 'fwd', 0.25 * wave(u, 1)); }, fx: u => FX.hearts(u, 2), doc: { p: '앉아 꼬리 흔들·고개 갸웃갸웃', src: 'new' } },
  shy: {
    clip: 'idle', cycles: 2, loop: true, still: 0.3,
    run(r, u) { sit(r); paw(r, 'FR', 1.7, 1.5); paw(r, 'FL', 1.2, 1.3); r.turn('neck', 'left', 0.45); r.turn('head', 'left', 0.25); r.turn('head', 'up', 0.45 + 0.05 * wave(u, 1)); r.turn('tail', 'up', -0.4); },
    fx: u => FX.blush(u), doc: { p: '앉아 앞발로 얼굴 가리기·고개 돌림', src: 'new' },
  },
  bored: {
    clip: 'idle', at: () => 0, len: 3.2, loop: true, still: 0.5,
    run(r, u) { lie(r); const y = arc(clamp01((u - 0.3) / 0.4)); r.turn('neck', 'left', 0.35 - 0.6 * y); r.turn('head', 'left', -0.3 * y); tailWag(r, u, 1, 0.25); },
    fx: u => FX.steam(u, 1), doc: { p: '엎드려 고개 들어 하품', src: 'new' },
  },
  ouch: {
    clip: 'idle', len: 1.2, loop: false, still: 0.2,
    run(r, u) { const p = arc(u * 1.6); crouch(r, 0.4 * p); paw(r, 'FL', 0.7 * p, 0.5); r.lean(-0.15 * p, 0.08 * wave(u, 4) * (1 - u)); r.turn('head', 'up', 0.4 * wave(u, 3) * (1 - u)); },
    fx: u => FX.stars(u, 2), doc: { p: '움찔·앞발 들고 고개 털기', src: 'new' },
  },
  // 옆모습에서 낮게(0.22) 뜨며 앞을 들어 뒷다리로 서거나 뒤로 뛰는 것처럼 보였음 → 정면에서 위로 높이, 몸은 기울이지 않음. 옆으로 뛰는 것은 x-jump-side
  jump: {
    clip: 'idle', at: () => 0, len: 1.1, loop: false, still: 0.5, air: u => JUMP_H * jumpPhase(u)[1],
    run(r, u) {
      const [, air, dn] = jumpPhase(u);
      if (dn) crouch(r, 1.2 * dn);
      r.squash(1 - 0.14 * dn + 0.04 * air);
      legs(r, FRONT, -0.75 * air, 1.2 * air, -0.4 * air); legs(r, BACK, 0.3 * air, -0.15 * air); // 앞발은 가슴 밑으로 접고 뒷발은 아래로
      r.turn('neck', 'left', -0.2 * air); r.turn('tail', 'left', 0.9 * air);
    },
    doc: { p: '웅크림 → 위로 높이 폴짝(앞발 접고 뒷발 쭉) → 닿으며 웅크림', src: 'new' },
  },
  fall: {
    clip: 'idle', at: () => 0, len: 1, loop: true, view: 'q34', still: 0.25, air: u => 0.4 + 0.04 * wave(u, 2),
    run(r, u) { const f = wave(u, 4), g = wave(u, 4, 0.25); r.lean(0.3, 0.08 * wave(u, 2)); paw(r, 'FL', 0.9 + 0.5 * f, 0.3); paw(r, 'FR', 0.9 - 0.5 * f, 0.3); legs(r, ['BL'], 0.5 + 0.4 * g); legs(r, ['BR'], 0.5 - 0.4 * g); r.turn('neck', 'left', -0.35); r.turn('tail', 'left', 0.9 + 0.3 * f); },
    fx: u => FX.sweat(u, 2), doc: { p: '떠서 네 다리 허우적·꼬리 번쩍', src: 'new' },
  },
  land: {
    clip: 'idle', at: () => 0, len: 0.9, loop: false, still: 0.8, air: landAir(),
    run(r, u) { const fall = 1 - ease(u / 0.25), k = arc(clamp01((u - 0.2) / 0.6)); legs(r, FRONT, -0.5 * fall, 0.1 * fall); legs(r, BACK, 0.35 * fall); if (k) crouch(r, 1.3 * k); r.squash(1 - 0.2 * k); r.turn('tail', 'left', 0.7 * fall); },
    doc: { p: '위에서 앞발 뻗고 떨어져 닿으며 네 다리 깊게 굽혔다 폄', src: 'new' },
  },
  dance: {
    clip: 'idle', len: 2, loop: true, still: 0.3,
    run(r, u) { const p = (u * 4) % 1; rear(r, 0.45 * arc(p), 0.9); paw(r, Math.floor(u * 4) % 2 ? 'FL' : 'FR', 1.2 * arc(p), 0.5); r.hop(0.06 * arc(p)); r.view(0.52 + 0.35 * wave(u, 2)); tailWag(r, u, 8, 0.7); },
    fx: u => FX.notes(u, 2), doc: { p: '몸 틀며 앞발 번갈아 들고 통통', src: 'new' },
  },
  wallplay: {
    clip: 'idle', len: 2, loop: true, view: 'side', still: 0.25,
    run(r, u) { rear(r, 1, 1.05); const a = wave(u, 2); paw(r, 'FL', 0.55 + 0.3 * a, 0.5); paw(r, 'FR', 0.55 - 0.3 * a, 0.5); r.turn('neck', 'up', -0.45); tailWag(r, u, 6);
      r.turn('tail', 'fwd', -1.3); // 서 있으면 꼬리가 바닥 밑 27점까지 처짐(칸 아래에서 잘림) → 뒤로 들어 바닥 위로(쪽 재기로 고름)
    },
    doc: { p: '뒷다리로 서서 앞발로 벽 톡톡', src: 'new' },
  },
  // 게임 모드 더한 동작 — 옆 점프: 웅크렸다 앞발은 앞으로·뒷발은 뒤로 쭉 뻗어 높이, 오를 땐 머리 살짝 위·내릴 땐 살짝 아래(작게 — 크게 들면 뒤로 서는 것처럼 보임)
  'x-jump-side': {
    clip: 'idle', at: () => 0, len: 1.2, loop: false, view: 'side', still: 0.5, air: u => 0.55 * jumpPhase(u)[1],
    run(r, u) {
      const [p, air, dn] = jumpPhase(u);
      if (dn) crouch(r, 1.2 * dn);
      r.squash(1 - 0.12 * dn);
      legs(r, FRONT, -1.15 * air, 0.25 * air); legs(r, BACK, 0.95 * air, -0.2 * air);
      r.lean(0.16 * (p - 0.5) * 2 * air, 0); r.turn('tail', 'left', 0.5 * air);
    },
    doc: { p: '옆모습: 웅크렸다 앞발 앞·뒷발 뒤로 쭉 뻗어 높이 → 앞발부터 닿음', src: 'new' },
  },
  // 공격(냥냥펀치): 앞을 살짝 세워 앞발 둘을 번갈아 세 번 휘두름(높이 들었다 앞으로 내리침), 칠 때마다 몸이 앞으로
  'x-attack-hit': {
    clip: 'idle', at: () => 0, len: 1.3, loop: false, view: 'side', still: 0.3,
    run(r, u) {
      const env = ease(u / 0.12) * ease((1 - u) / 0.12), q = (u * 3) % 1, s = Math.floor(u * 3) % 2 ? 'FL' : 'FR';
      const k = q < 0.35 ? 0.4 + 1.8 * ease(q / 0.35) : q < 0.55 ? 2.2 - 1.4 * ease((q - 0.35) / 0.2) : 0.8 - 0.4 * ease((q - 0.55) / 0.45);
      const hit = q > 0.35 && q < 0.7 ? arc((q - 0.35) / 0.35) : 0;
      rear(r, 0.3 * env); paw(r, s, k * env, (q < 0.35 ? 1.2 : 0.2) * env); paw(r, s === 'FR' ? 'FL' : 'FR', 0.3 * env, 0.8 * env);
      r.lean(0.08 * hit * env, 0); r.slide(0.05 * hit * env); r.turn('neck', 'left', 0.15 * env); r.turn('tail', 'left', 0.6 * env);
    },
    doc: { p: '옆모습: 앞을 살짝 세워 앞발 둘을 번갈아 세 번 휘두름(칠 때마다 앞으로)', src: 'new' },
  },
};

// ------------------------------------------------------------ 바퀴(차꼴) — 바퀴 돌리기 + 차체 흔들기(절차)
const WHEEL = {
  idle: { len: 2, loop: true, still: 0, run(r, u) { r.chassis(0.004 * wave(u, 16), 0, 0.006 * wave(u, 2)); }, doc: { p: '시동 떨림', src: 'proc' } },
  walk: { len: 1, loop: true, view: 'side', still: 0, run(r, u) { r.spin(TAU * 2 * u); r.chassis(0.01 * wave(u, 4), 0.01 * wave(u, 2)); }, doc: { p: '바퀴 굴리기·차체 통통', src: 'proc' } },
  turn: { len: 2, loop: false, view: turnView, still: 0.5, run(r, u) { r.spin(TAU * 0.5 * u); }, doc: { p: '제자리 돌기', src: 'proc' } },
  think: { len: 3, loop: true, still: 0.3, run(r, u) { r.chassis(0, 0, 0.05 + 0.02 * wave(u, 1)); }, fx: u => FX.dots(u, 1), doc: { p: '차체 기울임', src: 'proc' } },
  work: { len: 1.5, loop: true, still: 0.2, run(r, u) { r.spin(TAU * 6 * u); r.chassis(0.01 * wave(u, 24), 0.02 * wave(u, 6)); }, fx: u => FX.sparks(u, 4), doc: { p: '바퀴 헛돌기·떨림', src: 'proc' } },
  sleep: { eyes: () => 1, len: 3, loop: true, still: 0.2, run(r, u) { r.chassis(-0.035 + 0.006 * wave(u, 1), -0.03); }, fx: u => FX.zzz(u, 2), doc: { p: '차체 내려앉음·숨쉬기', src: 'proc' } },
  hello: { len: 1.6, loop: true, still: 0.3, run(r, u) { const p = arc((u * 2) % 1); r.lean(-0.16 * p, 0); r.spin(TAU * u); }, doc: { p: '앞바퀴 들기(인사)', src: 'proc' } },
  cheer: { len: 1.5, loop: true, still: 0.25, run(r, u) { bounce(r, u, 3, 0.12, 0.1); r.spin(TAU * 3 * u); }, fx: u => FX.sparkle(u, 2), doc: { p: '세 번 폴짝', src: 'proc' } },
  sad: { len: 3, loop: true, still: 0.3, run(r, u) { r.chassis(-0.03, -0.06 + 0.01 * wave(u, 1)); }, fx: u => FX.tear(u, 2), doc: { p: '앞이 처짐', src: 'proc' } },
  look: { len: 3, loop: true, still: 0.3, run(r, u) { r.view(0.08); r.chassis(0, 0.02 * wave(u, 1)); }, doc: { p: '보는 사람 쪽으로 틂', src: 'proc' } },
  climb: { len: 1, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-1.45, 0); r.spin(TAU * 2 * u); r.hop(0.02 * wave(u, 2)); }, doc: { p: '앞을 세워 벽에 붙여 바퀴 굴리기', src: 'new' } },
  cling: { len: 2, loop: true, view: 'side', still: 0, run(r, u) { r.lean(-1.5, 0.03 * wave(u, 1)); r.spin(TAU * 0.5 * wave(u, 1)); }, doc: { p: '벽에 붙어 버팀', src: 'new' } },
  fly: { len: 1.5, loop: true, view: 'q34', still: 0.25, air: u => 0.4 + 0.04 * wave(u, 1), run(r, u) { r.lean(-0.1, 0); r.spin(TAU * 3 * u); }, doc: { p: '떠서 바퀴 헛돌기', src: 'proc' } },
  surprised: { len: 1.2, loop: false, still: 0.25, run(r, u) { r.hop(0.12 * arc(u * 2.2)); r.lean(-0.15 * arc(u * 1.4), 0); }, fx: u => FX.bang(u), doc: { p: '펄쩍', src: 'proc' } },
  angry: { len: 1.5, loop: true, still: 0.3, run(r, u) { r.chassis(0, -0.04, 0.04 * wave(u, 12)); r.spin(TAU * 4 * u); }, fx: u => FX.anger(u, 3), doc: { p: '부르르 떨기·바퀴 헛돌기', src: 'proc' } },
  love: { len: 2, loop: true, still: 0.2, run(r, u) { r.chassis(0.01 * (1 + wave(u, 4)), 0, 0.03 * wave(u, 2)); }, fx: u => FX.hearts(u, 2), doc: { p: '살랑살랑', src: 'proc' } },
  shy: { len: 3, loop: true, still: 0.3, run(r, u) { r.view(0.75); r.chassis(-0.01, -0.03, 0.03 * wave(u, 2)); }, fx: u => FX.blush(u), doc: { p: '고개(앞) 돌림', src: 'proc' } },
  bored: { len: 3.2, loop: true, still: 0.5, run(r, u) { r.chassis(-0.03, -0.02, 0.03 * wave(u, 1)); }, fx: u => FX.steam(u, 1), doc: { p: '내려앉아 좌우로 흔들', src: 'proc' } },
  ouch: { len: 1.2, loop: false, still: 0.2, run(r, u) { r.lean(-0.18 * arc(u * 1.6), 0.06 * wave(u, 4) * (1 - u)); }, fx: u => FX.stars(u, 2), doc: { p: '뒤로 들림·흔들', src: 'proc' } },
  jump: { len: 1, loop: false, still: 0.5, air: u => JUMP_H * jumpPhase(u)[1], run(r, u) { const [, air, dn] = jumpPhase(u); r.squash(1 - 0.14 * dn + 0.05 * air); r.spin(TAU * air); }, doc: { p: '움츠림 → 위로 높이 폴짝 → 닿음', src: 'proc' } },
  fall: { len: 1, loop: true, view: 'q34', still: 0.25, air: u => 0.35 + 0.03 * wave(u, 2), run(r, u) { r.lean(0.25, 0.05 * wave(u, 2)); r.spin(TAU * 4 * u); }, fx: u => FX.sweat(u, 2), doc: { p: '떠서 앞으로 기울어 바퀴 헛돌기', src: 'proc' } },
  land: { len: 0.8, loop: false, still: 0.8, air: landAir(0.4), run(r, u) { r.squash(1 - 0.18 * arc(clamp01((u - 0.2) / 0.6))); }, doc: { p: '위에서 떨어져 닿는 순간 찌그러짐', src: 'proc' } },
  'x-jump-side': { len: 1, loop: false, view: 'side', still: 0.5, air: u => 0.5 * jumpPhase(u)[1], run(r, u) { const [p, air, dn] = jumpPhase(u); r.squash(1 - 0.12 * dn + 0.04 * air); r.lean(-0.18 * (0.5 - p) * 2 * air, 0); r.spin(TAU * 2 * u); }, doc: { p: '옆모습: 움츠림 → 앞을 살짝 들며 높이 → 닿음', src: 'proc' } },
  'x-attack-hit': { len: 0.9, loop: false, view: 'side', still: 0.3, run(r, u) { const s = arc(clamp01((u - 0.15) / 0.5)), b = u < 0.15 ? arc(u / 0.3) : 0; r.slide(0.12 * s - 0.04 * b); r.lean(0.12 * s - 0.08 * b, 0); r.squash(1 - 0.08 * b); r.spin(TAU * 2 * s); }, doc: { p: '옆모습: 뒤로 움츠렸다 앞으로 들이받기', src: 'proc' } },
  dance: { len: 2, loop: true, still: 0.3, run(r, u) { bounce(r, u, 4, 0.06, 0.08); r.chassis(0, 0.04 * wave(u, 2), 0.05 * wave(u, 4)); r.view(0.52 + 0.3 * wave(u, 1)); }, fx: u => FX.notes(u, 2), doc: { p: '앞뒤·좌우로 들썩', src: 'proc' } },
  wallplay: { len: 2, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-0.5 - 0.06 * wave(u, 2), 0); r.spin(TAU * 2 * u); }, doc: { p: '앞바퀴를 벽에 대고 들썩', src: 'new' } },
};

// ------------------------------------------------------------ 발 없음(화분·돌·물건) — 통통 튀기·찌그러졌다 펴지기·흔들기(절차)
const NONE = {
  idle: { len: 3, loop: true, still: 0, run(r, u) { r.lean(0, 0.035 * wave(u, 1)); r.squash(1 + 0.02 * wave(u, 2)); }, doc: { p: '살랑·숨쉬기', src: 'proc' } },
  walk: { len: 1, loop: true, view: 'side', still: 0, run(r, u) { bounce(r, u, 2, 0.08, 0.14); r.lean(0.08, 0); }, doc: { p: '통통 튀며 가기', src: 'proc' } },
  turn: { len: 2, loop: false, view: turnView, still: 0.5, run(r, u) { r.hop(0.04 * arc(u)); }, doc: { p: '제자리 돌기', src: 'proc' } },
  think: { len: 3, loop: true, still: 0.3, run(r, u) { r.lean(0, 0.14 + 0.03 * wave(u, 1)); }, fx: u => FX.dots(u, 1), doc: { p: '옆으로 기울임', src: 'proc' } },
  work: { len: 1.5, loop: true, still: 0.2, run(r, u) { bounce(r, u, 6, 0.03, 0.1); }, fx: u => FX.sparks(u, 4), doc: { p: '잔걸음 통통', src: 'proc' } },
  sleep: { eyes: () => 1, len: 3, loop: true, still: 0.2, run(r, u) { r.lean(0.16, 0.06); r.squash(0.92 + 0.02 * wave(u, 1)); }, fx: u => FX.zzz(u, 2), doc: { p: '숙여 늘어짐·숨쉬기', src: 'proc' } },
  hello: { len: 1.6, loop: true, still: 0.3, run(r, u) { bounce(r, u, 2, 0.07, 0.12); r.lean(0, 0.14 * wave(u, 2)); }, doc: { p: '통통·좌우 흔들', src: 'proc' } },
  cheer: { len: 1.5, loop: true, still: 0.25, run(r, u) { bounce(r, u, 3, 0.14, 0.16); }, fx: u => FX.sparkle(u, 2), doc: { p: '세 번 폴짝(찌그러졌다 펴짐)', src: 'proc' } },
  sad: { len: 3, loop: true, still: 0.3, run(r, u) { r.lean(0.18, 0); r.squash(0.9 + 0.01 * wave(u, 1)); }, fx: u => FX.tear(u, 2), doc: { p: '숙여 처짐', src: 'proc' } },
  look: { len: 3, loop: true, still: 0.3, run(r, u) { r.view(0); r.lean(0.08, 0.03 * wave(u, 1)); }, doc: { p: '보는 사람 쪽으로 기울임', src: 'proc' } },
  climb: { len: 1, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-1.4, 0); bounce(r, u, 2, 0.05, 0.08); }, doc: { p: '벽에 붙어 통통 오르기', src: 'proc' } },
  cling: { len: 2, loop: true, view: 'side', still: 0, run(r, u) { r.lean(-1.5, 0.05 * wave(u, 1)); }, doc: { p: '벽에 붙어 미끄러지기·흔들', src: 'proc' } },
  fly: { len: 1.5, loop: true, view: 'q34', still: 0.25, air: u => 0.4 + 0.04 * wave(u, 1), run(r, u) { r.lean(0, 0.1 * wave(u, 1)); r.squash(1.04); }, doc: { p: '떠서 살랑', src: 'proc' } },
  surprised: { len: 1.2, loop: false, still: 0.25, run(r, u) { r.hop(0.12 * arc(u * 2.2)); r.squash(1 + 0.12 * arc(u * 2.2)); }, fx: u => FX.bang(u), doc: { p: '쭉 늘며 펄쩍', src: 'proc' } },
  angry: { len: 1.5, loop: true, still: 0.3, run(r, u) { r.lean(0, 0.06 * wave(u, 12)); r.squash(0.92); }, fx: u => FX.anger(u, 3), doc: { p: '부르르 떨기', src: 'proc' } },
  love: { len: 2, loop: true, still: 0.2, run(r, u) { r.lean(0, 0.1 * wave(u, 2)); r.squash(1 + 0.03 * wave(u, 4)); }, fx: u => FX.hearts(u, 2), doc: { p: '살랑살랑', src: 'proc' } },
  shy: { len: 3, loop: true, still: 0.3, run(r, u) { r.lean(0.06, -0.12 + 0.03 * wave(u, 2)); r.squash(0.95); }, fx: u => FX.blush(u), doc: { p: '몸 꼬기', src: 'proc' } },
  bored: { len: 3.2, loop: true, still: 0.5, run(r, u) { r.lean(0.12, 0.08 * wave(u, 1)); r.squash(0.9); }, fx: u => FX.steam(u, 1), doc: { p: '늘어져 좌우로', src: 'proc' } },
  ouch: { len: 1.2, loop: false, still: 0.2, run(r, u) { r.squash(1 - 0.18 * arc(u * 1.6)); r.lean(0, 0.08 * wave(u, 4) * (1 - u)); }, fx: u => FX.stars(u, 2), doc: { p: '찌그러짐·흔들', src: 'proc' } },
  jump: { len: 1, loop: false, still: 0.5, air: u => JUMP_H * jumpPhase(u)[1], run(r, u) { const [, air, dn] = jumpPhase(u); r.squash(1 - 0.2 * dn + 0.1 * air); }, doc: { p: '움츠림 → 쭉 늘며 높이 폴짝 → 닿음', src: 'proc' } },
  fall: { len: 1, loop: true, view: 'q34', still: 0.25, air: u => 0.35 + 0.03 * wave(u, 2), run(r, u) { r.squash(1.12); r.lean(0, 0.08 * wave(u, 2)); }, fx: u => FX.sweat(u, 2), doc: { p: '떠서 쭉 늘어 흔들', src: 'proc' } },
  land: { len: 0.8, loop: false, still: 0.8, air: landAir(0.4), run(r, u) { r.squash(1 - 0.25 * arc(clamp01((u - 0.2) / 0.6))); }, doc: { p: '위에서 떨어져 닿는 순간 납작', src: 'proc' } },
  'x-jump-side': { len: 1, loop: false, view: 'side', still: 0.5, air: u => 0.5 * jumpPhase(u)[1], run(r, u) { const [p, air, dn] = jumpPhase(u); r.squash(1 - 0.2 * dn + 0.1 * air); r.lean(0.15 * (p - 0.5) * 2 * air, 0); }, doc: { p: '옆모습: 움츠림 → 쭉 늘며 높이 → 닿음', src: 'proc' } },
  'x-attack-hit': { len: 0.9, loop: false, view: 'side', still: 0.3, run(r, u) { const s = arc(clamp01((u - 0.15) / 0.5)), b = u < 0.15 ? arc(u / 0.3) : 0; r.slide(0.12 * s - 0.04 * b); r.lean(0.18 * s - 0.1 * b, 0); r.squash(1 - 0.12 * b + 0.05 * s); }, doc: { p: '옆모습: 움츠렸다 앞으로 몸통 박치기', src: 'proc' } },
  dance: { len: 2, loop: true, still: 0.3, run(r, u) { bounce(r, u, 4, 0.06, 0.12); r.lean(0, 0.14 * wave(u, 2)); }, fx: u => FX.notes(u, 2), doc: { p: '좌우로 흔들며 통통', src: 'proc' } },
  wallplay: { len: 2, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(0.3 + 0.08 * wave(u, 2), 0); }, doc: { p: '벽에 기대 톡톡', src: 'proc' } },
};

const tailWagBody = (r, u, n = 6, a = 0.6) => r.turn('tail', 'up', a * wave(u, n));
const QUAD_BODY = {
  idle: { clip: 'idle', cycles: 2, loop: true, still: 0, doc: { src: 'pub' } },
  walk: { clip: 'walk', cycles: 1, loop: true, view: 'side', still: 0, doc: { src: 'pub' } },
  turn: { clip: 'idle', len: 2, loop: false, view: turnView, still: 0.5, doc: { p: '몸 방향 오른쪽 → 정면 → 왼쪽', src: 'mix' } },
  think: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { r.turn('head', 'fwd', 0.35 + 0.05 * wave(u, 1)); }, fx: u => FX.dots(u, 1), doc: { p: '고개 갸웃', src: 'mix' } },
  work: { clip: 'walk', speed: 2.2, cycles: 4, loop: true, still: 0.2, run(r) { r.turn('head', 'left', 0.5); r.lean(0.12, 0); }, fx: u => FX.sparks(u, 4), doc: { p: '고개 숙여 파기(걷기를 빠르게 제자리)', src: 'new' } },
  sleep: { eyes: () => 1,
    clip: 'idle', at: () => 0, len: 3, loop: true, still: 0.2,
    run(r, u) { r.squash(0.78 + 0.015 * wave(u, 1)); r.turn('head', 'left', 0.5); r.turn('tail', 'up', 0.3); },
    fx: u => FX.zzz(u, 2), doc: { p: '엎드림(몸 낮춤)·숨쉬기', src: 'new' },
  },
  hello: { clip: 'idle', cycles: 2, loop: true, still: 0.25, run(r, u) { bounce(r, u, 2, 0.06, 0.08); tailWagBody(r, u, 8); r.turn('head', 'left', -0.2); }, doc: { p: '통통·꼬리 흔들·고개 듦', src: 'proc' } },
  cheer: { clip: 'idle', cycles: 2, loop: true, still: 0.25, run(r, u) { bounce(r, u, 3, 0.12); tailWagBody(r, u, 9, 0.8); }, fx: u => FX.sparkle(u, 2), doc: { p: '세 번 폴짝·꼬리 흔들', src: 'proc' } },
  sad: { clip: 'idle', speed: 0.5, cycles: 1, loop: true, still: 0.3, run(r) { r.turn('head', 'left', 0.45); r.turn('tail', 'left', -0.5); r.squash(0.94); }, fx: u => FX.tear(u, 2), doc: { p: '고개·꼬리 내림', src: 'mix' } },
  look: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { r.turn('head', 'up', -0.6); r.turn('head', 'fwd', 0.1 * wave(u, 1)); }, doc: { p: '고개를 보는 사람 쪽으로', src: 'mix' } },
  climb: { clip: 'walk', speed: 1.2, cycles: 2, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-1.35, 0); r.hop(0.04 * wave(u, 4)); }, doc: { p: '몸을 세워(머리 위) 벽에 붙여 걷기', src: 'new' } },
  cling: { clip: 'idle', len: 2, loop: true, view: 'side', still: 0, run(r, u) { r.lean(-1.45, 0.04 * wave(u, 1)); tailWagBody(r, u, 2, 0.4); }, doc: { p: '몸을 세워 매달림·꼬리 살랑', src: 'new' } },
  fly: { clip: 'walk', speed: 2, cycles: 2, loop: true, view: 'q60', still: 0.25, air: u => 0.4 + 0.04 * wave(u, 1), run(r, u) { r.lean(-0.15, 0); }, doc: { p: '공중에서 다리 젓기', src: 'new' } },
  surprised: { clip: 'idle', len: 1.2, loop: false, still: 0.25, run(r, u) { r.hop(0.12 * arc(u * 2.2)); r.lean(-0.2 * arc(u * 1.4), 0); r.turn('head', 'left', -0.3 * arc(u * 1.4)); }, fx: u => FX.bang(u), doc: { p: '뒤로 펄쩍', src: 'proc' } },
  angry: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { r.lean(0.12, 0.03 * wave(u, 12)); r.squash(0.93); r.turn('head', 'left', 0.25); }, fx: u => FX.anger(u, 3), doc: { p: '몸 낮춰 으르렁·떨기', src: 'proc' } },
  love: { clip: 'idle', cycles: 2, loop: true, still: 0.2, run(r, u) { tailWagBody(r, u, 8); r.turn('head', 'fwd', 0.25 * wave(u, 1)); }, fx: u => FX.hearts(u, 2), doc: { p: '꼬리 흔들·고개 갸웃갸웃', src: 'proc' } },
  shy: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r) { r.turn('head', 'left', 0.4); r.turn('head', 'up', 0.4); r.turn('tail', 'left', -0.4); }, fx: u => FX.blush(u), doc: { p: '고개 돌려 숙임', src: 'proc' } },
  bored: { clip: 'idle', at: () => 0, len: 3.2, loop: true, still: 0.5, run(r, u) { r.squash(0.8); r.turn('head', 'fwd', 0.25 * wave(u, 1)); }, fx: u => FX.steam(u, 1), doc: { p: '엎드려 고개 까딱·한숨', src: 'new' } },
  ouch: { clip: 'idle', len: 1.2, loop: false, still: 0.2, run(r, u) { r.lean(-0.2 * arc(u * 1.6), 0.08 * wave(u, 4) * (1 - u)); r.turn('head', 'up', 0.4 * wave(u, 3) * (1 - u)); }, fx: u => FX.stars(u, 2), doc: { p: '뒤로 휘청·고개 털기', src: 'proc' } },
  jump: { clip: 'walk', at: (u, d) => d * 0.25, len: 1, loop: false, still: 0.5, air: u => JUMP_H * jumpPhase(u)[1], run(r, u) { const [, air, dn] = jumpPhase(u); r.squash(1 - 0.15 * dn + 0.06 * air); }, doc: { p: '움츠림 → 위로 높이 폴짝 → 닿음', src: 'new' } },
  fall: { clip: 'walk', speed: 2.5, cycles: 2, loop: true, view: 'q34', still: 0.25, air: u => 0.35 + 0.03 * wave(u, 2), run(r) { r.lean(0.2, 0); r.turn('head', 'left', -0.3); }, fx: u => FX.sweat(u, 2), doc: { p: '떠서 다리 허우적', src: 'new' } },
  land: { clip: 'idle', len: 0.8, loop: false, still: 0.8, air: landAir(0.4), run(r, u) { r.squash(1 - 0.2 * arc(clamp01((u - 0.2) / 0.6))); }, doc: { p: '위에서 떨어져 닿는 순간 찌그러짐', src: 'proc' } },
  'x-jump-side': { clip: 'walk', at: (u, d) => d * 0.25, len: 1, loop: false, view: 'side', still: 0.5, air: u => 0.5 * jumpPhase(u)[1], run(r, u) { const [p, air, dn] = jumpPhase(u); r.squash(1 - 0.15 * dn + 0.06 * air); r.lean(0.12 * (p - 0.5) * 2 * air, 0); }, doc: { p: '옆모습: 움츠림 → 높이 → 닿음', src: 'new' } },
  'x-attack-hit': { clip: 'idle', len: 0.9, loop: false, view: 'side', still: 0.3, run(r, u) { const s = arc(clamp01((u - 0.15) / 0.5)), b = u < 0.15 ? arc(u / 0.3) : 0; r.slide(0.1 * s - 0.04 * b); r.lean(0.15 * s - 0.08 * b, 0); r.squash(1 - 0.1 * b); r.turn('head', 'left', 0.2 * s); }, fx: u => FX.anger(u, 1), doc: { p: '옆모습: 움츠렸다 앞으로 덤비기', src: 'proc' } },
  dance: { clip: 'idle', cycles: 2, loop: true, still: 0.3, run(r, u) { bounce(r, u, 4, 0.06, 0.08); r.view(0.52 + 0.35 * wave(u, 2)); tailWagBody(r, u, 8, 0.7); }, fx: u => FX.notes(u, 2), doc: { p: '좌우로 몸 틀며 통통', src: 'proc' } },
  wallplay: { clip: 'idle', len: 2, loop: true, view: 'side', still: 0.25, run(r, u) { r.lean(-0.75, 0); r.hop(0.02 * (1 + wave(u, 2))); tailWagBody(r, u, 6); }, doc: { p: '뒷다리로 서서 앞발로 벽 짚기', src: 'new' } },
};

// 두 발 손 동작(재료 procs 로 고름 — 2등신처럼 동작 파일의 화남·아야·뛰기가 묻히는 캐릭터용). 표 기본은 동작 파일(robot 의 Jump·No 등)
export const HANDS = {
  angry: {
    clip: 'idle', len: 1.5, loop: true, still: 0.3, armOut: false,
    run(r, u) {
      const s = Math.max(0, wave(u, 4)); // 발 구르기 4번
      r.turn('armL', 'fwd', 0.35); r.turn('armR', 'fwd', -0.35); r.turn('armL', 'left', -0.45); r.turn('armR', 'left', -0.45);
      r.turn('forearmL', 'left', -1.35); r.turn('forearmR', 'left', -1.35);
      r.turn('head', 'left', 0.2); r.lean(0.14, 0.04 * wave(u, 8)); r.hop(0.03 * s); r.squash(1 - 0.05 * (1 - s));
    },
    face: { Angry: 1 }, fx: u => FX.anger(u, 3), doc: { p: '주먹 쥐고 앞으로 숙여 발 구르기·씩씩', src: 'new' },
  },  ouch: {
    clip: 'idle', len: 1.2, loop: false, still: 0.2, armOut: false,
    run(r, u) {
      const p = arc(clamp01(u * 1.3)); // 머리 감쌌다 풂
      r.turn('armL', 'left', -1.7 * p); r.turn('armR', 'left', -1.7 * p); r.turn('armL', 'fwd', 0.5 * p); r.turn('armR', 'fwd', -0.5 * p);
      r.turn('forearmL', 'left', -1.3 * p); r.turn('forearmR', 'left', -1.3 * p);
      r.lean(-0.15 * p, 0.06 * wave(u, 3) * (1 - u)); r.turn('head', 'up', 0.25 * p); r.squash(1 - 0.08 * arc(clamp01(u * 4)));
    },
    face: { Sad: 1 }, fx: u => FX.stars(u, 2), doc: { p: '움찔하며 두 손으로 머리 감싸기', src: 'new' },
  },
  jump: jumpBiped(false),
};

// 네 발: quadrig 로 뼈를 세운 재료(rigFrom — 다리 역할 legFL… 이 있음)는 다리 자세 표(QUAD), 다리 역할이 없는 재료(dog.glb 처럼 머리·목·꼬리만)는 몸 전체 표(QUAD_BODY)
export const BODY = { biped: BIPED, quad: QUAD_BODY, quadLegs: QUAD, wheel: WHEEL, none: NONE };
export const BODY_NAME = { biped: '두 발', quad: '네 발', quadLegs: '네 발(뼈 붙임)', wheel: '바퀴', none: '발 없음' };
/** 게임 모드 더한 동작(묶음 extras · motions 의 x-<언제>-<이름>) — 공방 EXTRA_WHEN 의 attack(F)·jump(스페이스). 24동작 뒤에 구움 */
export const EXTRA = {
  'x-jump-side': { ko: '옆모습 점프', what: '오른쪽을 본 옆모습에서 웅크렸다가 높이 뛰어올라 공중에서 몸을 쭉 펴고, 내려와 닿으며 웅크렸다 처음 자세로 돌아온다.', en: 'Seen from the side facing right, it crouches, leaps high, stretches out in the air, lands, crouches to absorb it and returns to its starting pose.', loop: false, view: 'side' },
  'x-attack-hit': { ko: '공격', what: '오른쪽을 본 옆모습에서 몸을 낮추고 앞(오른쪽)을 향해 빠르게 친다(앞발·주먹·몸통). 친 뒤 처음 자세로 돌아온다.', en: 'Seen from the side facing right, it lowers its body and strikes quickly forward (paw, fist or body), then returns to its starting pose.', loop: false, view: 'side' },
};
export const EXTRA_ORDER = Object.keys(EXTRA);
/** 펫 묶음 v1 동작 24개(펫묶음_규격.md 순서) */
export const ORDER = ['idle', 'walk', 'turn', 'think', 'work', 'sleep', 'hello', 'cheer', 'sad', 'look', 'climb', 'cling', 'fly', 'surprised', 'angry', 'love', 'shy', 'bored', 'ouch', 'jump', 'fall', 'land', 'dance', 'wallplay'];
export const KO = { idle: '쉬기', walk: '걷기', turn: '돌아서기', think: '생각', work: '일하기', sleep: '잠', hello: '반가움', cheer: '기쁨', sad: '시무룩', look: '쳐다보기', climb: '벽 타기', cling: '매달리기', fly: '날기', surprised: '놀람', angry: '화남', love: '좋아함', shy: '부끄럼', bored: '심심', ouch: '아야', jump: '폴짝', fall: '떨어짐', land: '착지', dance: '춤', wallplay: '벽에서 놀기', 'x-jump-side': '옆 점프', 'x-attack-hit': '공격' };
/** 효과 이름 → 문서용 말 */
export const FX_KO = { dots: '생각 거품', sparks: '불꽃(일)', zzz: 'Zzz', sparkle: '반짝이', tear: '눈물', bang: '!', anger: '화남 표시+불꽃', hearts: '하트', blush: '볼 빨개짐', steam: '한숨 김', stars: '도는 별', sweat: '땀', notes: '음표' };
