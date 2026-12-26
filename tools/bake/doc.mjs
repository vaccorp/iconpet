#!/usr/bin/env node
// 공용 동작 표 문서 뽑기 — src/motions.js(굽기가 실제로 쓰는 표)에서 docs/공용동작표.md 를 만든다.
// 표를 고치면 motions.js 를 고치고 이것을 다시 돌린다(문서를 손으로 고치지 않음).
//   node tools/bake/doc.mjs
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { BODY, BODY_NAME, ORDER, EXTRA_ORDER, KO, FX_KO } from './src/motions.js';
const ALL = [...ORDER, ...EXTRA_ORDER]; // 24동작 + 게임 모드 더한 동작

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '../..');
const assets = JSON.parse(await readFile(path.join(HERE, 'assets/assets.json'), 'utf8'));
// 표의 "뼈대 동작" 칸은 몸 기준마다 처음 재료(뼈대 있는 것)의 동작 이름으로 적음
const byBody = {};
for (const a of assets) if (!a.rigless && !byBody[a.body]) byBody[a.body] = a;
const LEGS = { biped: 'two', quad: 'four', wheel: 'wheel', none: 'none' };
const SRC = { pub: '● 공개', mix: '◐ 덧댐', proc: '○ 절차', new: '✕ 새로' };
const FACE_KO = { Sad: '슬픔', Angry: '화남', Surprised: '놀람' };
const bodies = Object.keys(BODY);

const fxOf = m => (m.fx ? [...new Set([...m.fx.toString().matchAll(/FX\.(\w+)/g)].map(x => FX_KO[x[1]] || x[1]))].join('·') : '');
const faceOf = m => (m.face ? Object.entries(m.face).map(([k, v]) => `${FACE_KO[k] || k}${v < 1 ? ` ${v}` : ''}`).join('·') : '');
function clipOf(body, m) {
  if (!m.clip) return '';
  const real = byBody[body]?.clips?.[m.clip] || m.clip;
  const how = m.at ? (m.at.toString().includes('u * d') ? '' : ' 한 자세 멈춤') : m.speed && m.speed !== 1 ? ` ×${m.speed} 빠르기` : '';
  return `${real.replace(/^.*\|/, '')}${how}`;
}
const cell = s => (s || '—').replace(/\|/g, '/');

const L = [];
L.push('# 공용 동작 표', '');
L.push('> 이 문서는 `node tools/bake/doc.mjs` 가 `tools/bake/src/motions.js`(굽기가 실제로 쓰는 표)에서 뽑아요. 표를 바꾸려면 motions.js 를 고치고 다시 뽑아요.', '');
L.push('몸 기준 넷(두 발·네 발·바퀴·발 없음) × 펫 묶음 24동작이에요. 같은 몸 기준의 펫은 이 표를 함께 써요 — 캐릭터(glb)만 바꿔 끼우면 24동작이 같은 카메라·조명·크기·바닥선으로 구워져요(`tools/bake/`).', '');
L.push('- **● 공개** — CC0 재료에 든 뼈대 동작을 그대로 써요.');
L.push('- **◐ 덧댐** — 공개 뼈대 동작 위에 절차(고개·팔 돌리기, 몸 기울이기, 멈춘 자세)를 덧대요.');
L.push('- **○ 절차** — 뼈대 동작 없이 코드로 충분해요(바퀴 돌리기·차체 흔들기, 통통 튀기·찌그러졌다 펴지기).');
L.push('- **✕ 새로** — 지금은 임시 절차로 구워요. 제대로 하려면 새 뼈대 동작이 있어야 해요(아래 "새로 만들어야 하는 것").');
L.push('- **효과**(하트·땀·Zzz·불꽃…)는 캐릭터와 같은 장면·같은 카메라로 **칸 그림에 함께 구워요**. 앱이 따로 겹쳐 그리지 않아요. 효과는 2D 로 그린 작은 그림이라 몇 번을 구워도 같아요.', '');

L.push('## 몸 기준과 시제품 재료', '');
L.push('| 몸 기준 | pet.json `character.base.legs` | 시제품 재료(CC0) | 뼈대 | 재료에 든 뼈대 동작 |', '|---|---|---|---|---|');
const RIG = a => (a.rigless ? '없음(모양만 — 몸 전체 절차)' : a.anims ? `사람형(이름표 없이 역할 찾음) + 다른 파일 동작 옮겨 붙임(${a.anims.join(', ')})` : a.clips ? '재료 자체 뼈·동작' : '없음(절차만)');
for (const b of bodies) for (const a of assets.filter(x => x.body === b)) {
  const clips = a.clips ? Object.values(a.clips).map(c => c.replace(/^.*\|/, '')).join(', ') + (a.motions ? ` · 통째로 쓰는 동작: ${Object.entries(a.motions).map(([k, v]) => `${k}=${v}`).join(', ')}` : '') : '—';
  L.push(`| ${BODY_NAME[b]} | \`${LEGS[b]}\` | ${a.name} — ${a.license} | ${RIG(a)} | ${clips} |`);
}
L.push('', '### 힉스필드 결과물을 굽는 두 길', '');
L.push('- **두 발 = 사람형 뼈대 + 동작 옮겨 붙이기.** 힉스필드 Meshy 자동 뼈대는 Mixamo 식 사람형이에요. 굽기 도구는 뼈 이름을 Mixamo·Meshy·Rigify(Quaternius)·Unreal 어느 식이든 같은 자리로 맞춰(`src/humanoid.js`) 역할(머리·팔·다리)을 이름표 없이 찾아요. 등뼈는 이름 대신 엉덩이 → 목 순서로 맞춰요(번호 뜻이 도구마다 달라서).');
L.push('  - 동작은 **다른 glb 에서 가져와** 같은 사람형 뼈에 옮겨 붙여요(`assets.json` 의 `anims`). 뼈마다 처음 자세에서 돌아간 만큼을 모델 기준으로 옮기고, 엉덩이 움직임은 엉덩이 높이 비로 줄여요. 동작 묶음을 한 번만 받아 두면 같은 뼈대의 모든 펫이 무료로 써요.');
L.push('  - `motions` 로 24동작 중 하나를 묶음의 동작 하나로 통째로 바꿀 수 있어요(보는 쪽·효과는 표 것). 힉스필드 동작 678개 중 고른 것을 여기 이어요. 묶음에 없는 동작(손 흔들기·엄지척)은 쉬기 + 절차(`alt`)로 채워요.');
L.push('- **네 발·차·발 없음 = 뼈대 없는 모양 + 절차.** 힉스필드 자동 뼈대는 사람형이 아니면 약해서, Tripo·Hunyuan·Rodin 처럼 모양만 만든 3D 를 `rigless: true` 로 구워요. 뼈·이름을 하나도 안 쓰고 몸 전체를 통통 튀기·찌그러졌다 펴지기·기울이기·흔들기로 움직여요. 바퀴 몸은 바퀴 표(바퀴 돌리기는 빠지고 몸 전체가 흔들림), 그 밖은 발 없음 표를 써요.');
L.push('- **실제 힉스필드 결과로 확인**: 판다(Meshy, 24뼈, A자세)는 22뼈가 1:1 로 맞고 24동작이 구워져요. 위팔·아래팔만 A자세 ↔ T자세를 맞추고(몸통·다리는 판다 자세 그대로), 2등신 팔 벌림 보정으로 배에 묻힌 칸이 163 → 1, 정면에서 얼굴을 덮은 칸이 9 → 0 이에요. 호랑이(Tripo, 삼각형 150만)는 굽기 전에 5만으로 줄여도 칸 그림 차이가 거의 없어요(윤곽 0.17%, ΔE 1.07). 받은 파일은 저장소에 넣지 않아요.');
L.push('- 시험 재료: 사람형은 Quaternius 동작 묶음 마네킹의 뼈 이름을 Mixamo 식으로 바꾼 `human.glb` + 원래 이름 그대로인 동작 파일 `ual-anims.glb`(이름이 달라도 옮겨 붙는지 봄). 뼈대 없는 모양은 강아지·자동차를 이름 없는 한 덩어리로 굳힌 `dog-shape.glb`·`car-shape.glb`(`SHAPE=1 node run.mjs convert`).');
L.push('', '루키·냥키·멍키 그림은 쓰지 않았어요. 시제품 재료는 모두 CC0(누구나 써도 되는 공개 재료)이고 출처는 `tools/bake/assets/LICENSES.md` 에 있어요.', '');

L.push('## 한눈에 (24동작 × 몸 기준 넷)', '');
L.push(`| 동작 | ${bodies.map(b => BODY_NAME[b]).join(' | ')} |`, `|---|${bodies.map(() => '---').join('|')}|`);
for (const id of ALL) L.push(`| ${KO[id]} \`${id}\` | ${bodies.map(b => (BODY[b][id] ? SRC[BODY[b][id].doc?.src] || '?' : '—')).join(' | ')} |`);
L.push('');
L.push('| 셈 | ' + bodies.map(b => BODY_NAME[b]).join(' | ') + ' |', `|---|${bodies.map(() => '---').join('|')}|`);
for (const s of Object.keys(SRC)) L.push(`| ${SRC[s]} | ${bodies.map(b => ORDER.filter(id => BODY[b][id]?.doc?.src === s).length).join(' | ')} |`);
L.push('');

for (const b of bodies) {
  L.push(`## ${BODY_NAME[b]} (\`${LEGS[b]}\`)`, '');
  L.push('| 동작 | 뼈대 동작 | 절차 동작 | 표정 | 효과 | 보는 쪽 | 되풀이 | 출처 |', '|---|---|---|---|---|---|---|---|');
  for (const id of ALL) {
    const m = BODY[b][id];
    if (!m) continue;
    const view = typeof m.view === 'function' ? '옆→정면→옆' : ({ side: '옆', q34: '가는 쪽 30°', q60: '가는 쪽 60°' })[m.view] || (typeof m.view === 'number' ? `${Math.round(m.view * 180 / Math.PI)}°` : '정면');
    L.push(`| ${KO[id]} \`${id}\` | ${cell(clipOf(b, m))} | ${cell(m.doc?.p)} | ${cell(faceOf(m))} | ${cell(fxOf(m))} | ${view} | ${m.loop ? '되풀이' : '한 번'} | ${SRC[m.doc?.src] || '?'} |`);
  }
  L.push('');
}

L.push('## 새로 만들어야 하는 것(✕)', '');
L.push('지금은 임시 절차로 구워서 묶음은 24동작이 다 차요. 더 자연스럽게 하려면 아래 동작을 뼈대 동작으로 새로 얻어야 해요. 같은 몸 기준의 CC0 동작 묶음(Quaternius·Kenney 등)에서 찾아 `assets.json` 의 `clips` 이름만 이어 주면 표는 그대로 써요. 없으면 직접 만들어요.', '');
for (const b of bodies) {
  const n = ORDER.filter(id => BODY[b][id]?.doc?.src === 'new');
  if (n.length) L.push(`- **${BODY_NAME[b]}**: ${n.map(id => `${KO[id]}(${BODY[b][id].doc.p})`).join(', ')}`);
}
L.push('');
L.push('## 굽기 약속(요약)', '');
L.push('- 칸 높이 256, 모든 동작이 같은 배율·같은 바닥선. 몸 전체가 늘 칸 안(발 잘림 없음). 그림은 오른쪽을 봐요.');
L.push('- 카메라 하나(정사영·수평), 빛은 카메라에 고정 — 동작마다 바뀌는 것은 몸 방향뿐이에요 — 제자리 동작은 정면(카메라 쪽), 걷기·벽·옆 점프는 오른쪽 옆, 날기·떨어짐은 가는 쪽으로 30°(네 발 날기 60°). 앱이 왼쪽으로 갈 때 좌우를 뒤집어요.');
L.push('- 벽 동작(벽 타기·매달리기·벽에서 놀기)은 몸 오른쪽 끝 = 칸 오른쪽 끝(벽). 몸을 세워 창보다 높으면 그 동작만 점 배율을 낮추고 `vscale` 로 알려 앱이 같은 화면 크기로 되돌려 그려요.');
L.push('- 자세한 것: `tools/bake/README.md`.', '');

const out = path.join(REPO, 'docs/공용동작표.md');
await writeFile(out, L.join('\n'));
console.log('저장:', out, L.length, '줄');
