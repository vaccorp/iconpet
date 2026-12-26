# tools/bake — 3D 캐릭터 → 펫 묶음 굽기

3D 캐릭터(glb, 뼈대 동작 포함) 하나를 **같은 카메라·조명·크기·바닥선**으로 그려 펫 묶음 v1(`pet.json` + `motions/*.png` 칸 그림 + zip)으로 뽑아요.
영상 펫처럼 동작마다 크기·색·자리가 어긋나지 않아요(게임 캐릭터 방식).

- 굽는 코드(`src/`)는 **브라우저에서만** 돌아요(WebGL + 2D 캔버스). 서버가 없어요. 펫 공방 화면에서 같은 파일을 불러 쓰면 돼요.
- `run.mjs` 는 화면 없는 크롬(headless, playwright-core)으로 `bake.html` 을 열어 그 코드를 부르는 껍데기예요. 화면에 창을 띄우지 않고, 끝나면 브라우저를 닫아요.
- 동작 표는 `src/motions.js` 하나예요. 문서 `docs/공용동작표.md` 는 `node doc.mjs` 로 거기서 뽑아요.

## 쓰기

```bash
cd tools/bake && npm install          # three 0.182.0, playwright-core 1.64.0 (시스템 크롬을 씀), meshoptimizer 1.3.0 (MIT, 면 줄이기)
node run.mjs bake                     # assets/assets.json 의 재료 일곱 → target/bake/<id>/ (pet.json, motions/, <id>.zip, report.json)
node run.mjs measure                  # 동작끼리 몸 높이·바닥선·색 차이 → target/bake/measure.json (NOFX=1 bake 로 효과 없는 칸을 먼저 구우면 그것으로 잼)
node run.mjs check 판다 복댕이        # 칸마다 그림으로 재기(발 뜸·바닥 밑·벽 손발·넓이) → target/bake/check.json. 구운 id·묶음 폴더·묶음 .zip·앱에 깔린 펫 id/이름, 없으면 모두
node run.mjs shots                    # 사진 → target/shots/1212-bake/ (펫마다 1980×1186 한 장 + all.png)
node run.mjs live robot               # 실시간 그리기 자원 재기(LIVE_MODE=3d|sprite LIVE_FPS LIVE_DPR LIVE_SECS)
node doc.mjs                          # docs/공용동작표.md 다시 뽑기
```

`ONLY=idle,walk node run.mjs bake robot` 처럼 동작·재료를 골라 구울 수 있어요.

`check`(src/framecheck.js)는 뼈 없는 영상 펫도 구운 펫과 같은 셈으로 잼: 칸마다 불투명 점(알파 > 40)으로 (a) 바닥에 서는 동작(쉬기·걷기·돌아서기·생각·일하기·잠·반가움·시무룩·쳐다보기·좋아함·부끄럼·심심)의 가장 낮은 줄과 바닥선(묶음 `motions.<동작>.foot`, 앱 `char.json` `fit.<동작>[0]`) 사이 — 1.5점 넘게 뜨거나 밑이면 어긋남, (b) 실루엣 넓이가 앞 칸 대비 한 칸 만에 35% 넘게 바뀜(장면 끊김·배경 샘 — 붕붕이 날기 옆→정면, 생각 초록 배경) 또는 그 동작 가운데값의 0.7~1.4 밖(돌아서기·심심·화남처럼 자세가 일부러 바뀌는 동작은 한 칸 변화만 봄 — 칸마다 11% 안쪽으로 천천히 바뀜), (c) 벽 타기·매달리기는 칸 오른쪽 끝(벽)과 몸 위 절반·아래 절반의 가장 오른쪽 점이 3점 넘게 떨어짐, 벽에서 놀기는 한 번도 안 닿음. 점 = 칸 높이 256 기준을 쉬기와 같은 화면 배율로 고친 것(묶음 vscale·scale, 앱 fit 넷째 값). check.json 의 동작마다 `gaps` 는 칸마다 뜸(점)이라 칸마다 발 보정에 그대로 쓸 수 있음 — 다만 영상 펫은 부위를 모르니 가장 낮은 점이 꼬리일 수 있어 눈으로 확인. 앱에 깔린 펫은 앱이 다듬은(테두리·자르기) 그림이라 묶음과 조금 다름(복댕이 매달리기 뒷발: 묶음 9.1점 · 앱 3점).

## 공방에 붙일 때

```js
import { bake } from './src/bake.js';
import { zipStore } from './src/zip.js';
const { pet, files, stats } = await bake(glbBytes, { id, name, body: 'biped', yaw: 0, clips: {...}, roles: {...} });
const zip = zipStore(files);          // 펫 앱 가져오기(pack.rs import_into)가 받는 zip
```

`bake.html` 의 import map 에서 `three` 자리만 공방이 쓰는 곳으로 바꿔요. 재료 정보(`assets.json` 한 줄)는 몸 기준(`body`), 앞을 +Z 로 돌리는 각(`yaw`), 일반 동작 이름 → 재료의 동작 이름(`clips`), 뼈 역할(`roles`), 바퀴·차체 이름(`wheels`·`bodyNode`)이에요.

### 힉스필드 결과물

| 결과 | 재료 정보 | 굽는 길 |
|---|---|---|
| Meshy 자동 뼈대(사람형, Mixamo 식) + 동작 | `body: 'biped'`, `roles` 없이, `anims: [동작 glb…]`, `clips`·`motions` 에 동작 이름 | 뼈 이름을 맞춰(`src/humanoid.js`) 역할을 찾고, 다른 glb 의 동작을 옮겨 붙임(`rig.retarget`) |
| Tripo·Hunyuan·Rodin 모양만(네 발·차·물건) | `rigless: true`, `body: 'quad'·'wheel'·'none'` | 뼈·이름을 안 쓰고 몸 전체를 절차로(통통·찌그러짐·기울기·흔들기) |
| Tripo 모양만 **네 발** | `body: 'quad'`, `rigFrom: 'cat.glb'`, `clips: { idle: 'Idle', walk: 'Walking' }` (`rigless` 빼기) | 모양에서 네 발·배·등·머리·꼬리 자리를 찾아 뼈 20개를 세우고 점마다 무게를 줌(`src/quadrig.js`) → CC0 고양이(Quaternius) 쉬기·걷기를 옮겨 붙이고, 나머지 22동작은 다리 자세(앉기·엎드리기·뒷다리로 서기·앞발 들기) 절차. 뼈 이름 = 역할(`legFL`·`shinFL`·`pawFL`·`tail` …). 찾은 자리는 `report.json` 의 `quad` |
| 2등신이라 동작 파일의 화남·아야·뛰기가 안 보임(판다) | `procs: ["angry","ouch","jump"]` — 그 동작만 손 동작 절차(`HANDS`: 주먹 쥐고 발 구르기·머리 감싸기·만세 점프). 표 기본은 동작 파일 그대로 |
| 2등신이라 사람 동작이 묻힘(판다 걷기) | `tune: { walk: { amp: { legs: 2.8, arms: 1.4 } } }`(0.85 는 3/4 라 다리가 배에 묻힘 → 옆모습. 팔을 2.2 배로 키우면 뒤로 젖힌 팔이 등 뒤로 넘어가 등이 보이는 뒷모습처럼 보임 → 1.4, 몸 방향도 호랑이·돌아서기 끝처럼 옆 90°) — 그 캐릭터만 표 값 바꾸기. `amp` 는 쉬는 자세에서 돌아간 만큼을 키움(묶음 `legs`·`arms`·`quadLegs` 또는 뼈 역할 이름) |

```js
const { pet, files } = await bake(charGlb, { id, name, body: 'biped', clips: { idle: 'Idle', walk: 'Walking' } }, { anims: [actionGlb1, actionGlb2] });
const { pet: p2 } = await bake(shapeGlb, { id, name, body: 'quad', rigless: true });
```

실제 힉스필드 결과로 시험(판다 Meshy·호랑이 Tripo): 받은 glb 는 `target/hf/` 에만 두고 재료 목록도 거기(`target/hf/assets.json`, `file: '/target/hf/panda.glb'`)에 둬요. 저장소에 넣지 않아요.

```bash
ASSETS=../../target/hf/assets.json node run.mjs bake          # 그 목록만 굽기
node run.mjs compare tiger tiger-full                            # 같은 재료를 다르게 구운 두 묶음 견주기(면 줄이기 전·뒤)
ALL_IDS=panda,tiger,human ALL_NAME=hf node run.mjs shots         # 고른 재료만 모아 보기 한 장(hf.png)
```

| 맞춘 것 | 어떻게 |
|---|---|
| 쉬는 자세 차이(Meshy A자세 ↔ 동작 T자세) | 위팔·아래팔만 뼈 방향을 원본 방향에 맞추는 회전을 둠(손·손가락은 이어 씀). 몸통·다리는 맞추지 않음 — 통통한 몸의 허리 굽음·벌린 다리가 몸 모양이라 맞추면 몸이 23° 숙고 다리가 36° 오므라듦 |
| Meshy 등뼈 번호가 거꾸로(`Spine02` 아래 → `Spine` 위) | 등뼈는 이름 대신 엉덩이 → 목 순서로 맞춤 |
| 2등신 팔이 배에 묻힘·머리를 덮음 | 팔 벌림 보정(`armOut: [내린 팔°, 든 팔°]`): 위팔을 제 쪽 바깥으로 돌림. 안 적으면 다른 파일 동작을 옮겨 붙이는 사람형만 머리 크기로 정함(머리가 키의 35% 이상 → 15°·35°). 칸마다 팔이 배에 묻혔나·머리를 덮나 세어 `report.json` 의 `arm` 에 적음 |
| 삼각형 150만(Tripo 기본) | 굽기 전에 면 줄이기(`maxTris`, 기본 5만, `src/simplify.js` — meshoptimizer). 0 이면 안 줄임 |
| 몸이 오르내리거나 기울여 발이 뜸·꼬리를 바닥으로 잡아 발이 뜸 | 부위 나누기(`src/parts.js`): 정점마다 뼈 무게로 몸·꼬리(늘어지는 것)·손·발을 정하고 그릴 때 부위만 골라 그림. 바닥은 꼬리 뺀 몸으로 잡고, 바닥에 서는 모든 동작(벽에서 놀기·점프·착지 포함, 일부러 뛴 높이는 그대로)을 칸마다 바닥선에 붙임(`footLock`, 기본 = 모든 바닥 동작, `[동작…]` = 그것만, `[]` = 끔). 벽 타기·매달리기는 칸마다 몸(꼬리 빼고)의 오른쪽 끝을 벽에 붙임(`report.json` `motions.<동작>.wallLock`) |
| 칸마다 재기(눈으로 하나씩 찾지 않게) | 굽기가 모든 칸을 잼 → `report.json` `check`, 굽기 끝 줄 "재기 어긋난 칸 N/M" 과 동작별 까닭. ① 바닥 동작: 꼬리 뺀 몸의 가장 낮은 점 − 바닥선 − 일부러 뛴 높이가 ±1.5점 안 ② 꼬리가 바닥 밑 1.5점 넘게 안 내려감 ③ 벽 타기·매달리기: 손·발 가장 오른쪽이 벽에서 3점 안, 벽에서 놀기는 동작 안에서 한 번은 3점 안 ④ 찌그러짐: 부위마다 그려지는 면 넓이 합이 쉬는 자세의 0.6~1.6 배, 손발 쪽(정강이·발·아래팔·손·앞뒤 발)은 반 넘게 줄거나 두 배 넘게 는 면이 30% 아래. 문턱은 눈으로 맞춤(옛 판다 걷기 정강이 0.50·접힘 0.57 = 찌그러짐) |
| 흔들림 키우기에 무릎이 접힘(판다 걷기에서 발이 찌그러짐) | `amp` 는 부모 뼈 대비 돌아간 각(관절 각)만 키움 — 모델 기준으로 키우면 허벅지 흔들림이 정강이에 또 곱해짐. 키운 각은 관절 한계까지(허벅지 60°·무릎 55°·발목 30°·위팔 85°·아래팔 90°, 네 발 같음, 원래 동작 각이 더 크면 그대로) |
| Tripo 앞이 +X | `yaw: -90` |
| 자동 뼈대가 머리·가슴 점을 팔에, 배 점을 다리에 묶음(판다: 머리 점 2,800개 중 55% 가 팔 무게 0.2 넘음 → 팔을 들면 머리가 좁아짐) | 굽기 전 뼈 무게 고치기(`rig.fixWeights`, 모든 사람형 뼈대): 팔·다리 뿌리에서 몸 가운데 쪽·위쪽에 있는 점의 팔·다리 무게를 몸통 뼈(엉덩이~머리 중 그 점 높이 아래 가장 가까운 뼈)로 옮김. 판다 5,169점·옮긴 몫 평균 0.27. `keepWeights: true` 면 안 고침. pet.json `character.bake.weightFix` |
| 재료 동작이 몸을 옆으로 틀고 있음(판다 쉬기: 엉덩이 -13°·머리 -2° → 옆 90° 가 한쪽은 3/4 앞, 한쪽은 3/4 뒷모습) | 몸 방향 바로잡기(`rig.clipYaw`, 사람형): 재료 동작마다 8칸에서 엉덩이 선과 머리가 보는 쪽의 평균 각을 재 몸 방향(view)에서 뺌 — 몸통만 맞추면 주먹 지르기처럼 몸통만 크게 트는 동작에서 머리가 반대로 돌아감. 빙글 도는 동작(칸끼리 35° 넘게 다름)·2° 안쪽은 그대로. pet.json `character.bake.bodyYaw`(재료 동작별 °) |
| 눈 모양 키가 없어 눈을 못 감음 | 눈 찾기·눈꺼풀 그리기(`src/eyes.js`): 정면 평평한 그림에서 흰자·검은 눈을 찾아 위치·크기를 잡고, 텍스처 위 그 자리에 눈꺼풀(눈 둘레 털 색 + 속눈썹 줄)을 그린 반 감은·감은 텍스처를 만들어 칸마다 바꿈. 되풀이 동작은 3.2초마다 한 번(반→감음→반, 멈춤 칸은 피함), 잠은 늘 감음(표 `eyes: () => 1`). 못 찾으면 그대로(pet.json `character.bake.eyes.found: false`). `eyes: false` 면 끔, `eyes: [[x,y,r],[x,y,r]]`(키 1 기준)로 직접 줄 수 있음 |

시험 재료 만들기: `MIXAMO=1 node run.mjs convert <사람형.glb> assets/human.glb - none`(뼈 이름을 Mixamo 식으로, 동작 빼기), `SHAPE=1 node run.mjs convert <glb> assets/x-shape.glb`(뼈·이름 없는 한 덩어리로).

## 같은 크기 약속

| 약속 | 어떻게 |
|---|---|
| 칸 높이 256, 같은 배율 | 정사영 카메라 하나. 캐릭터를 키 1 로 맞추고(쉬기 첫 칸), 모든 동작에 같은 점 배율 S 를 써요 |
| 몸 전체가 칸 안 | 먼저 모든 동작·모든 칸을 640×480 으로 작게 그려(재기) 가장 높이 뛰는 칸·효과까지 재고, 그 창이 256 에 들어가게 S 를 정해요 |
| 같은 바닥선 | 바닥(y = 0)이 칸 아래에서 같은 몫(`foot`). 바닥에 서는 동작은 그 동작의 가장 낮은 점을 바닥에 딱 맞춰요(뼈대 동작마다 뿌리 높이가 조금씩 달라서) |
| 보는 방향 | 제자리 동작은 정면(카메라 쪽), 걷기·벽·옆 점프·공격은 오른쪽 옆, 날기·떨어짐은 가는 쪽 30°(네 발 날기는 60° — 30° 에선 뻗은 다리가 줄어 엎드려 보임). 앱이 왼쪽으로 갈 때 좌우를 뒤집어요(날기·떨어짐도 — 앱 `pet.html` 뒤집기 규칙에 `fly`·`fall`) |
| 벽 동작 | 몸 오른쪽 끝 = 칸 오른쪽 끝. 몸을 세워 창보다 높으면 그 동작만 점 배율을 낮추고 `vscale`(<1)로 알려요 → 앱이 fit 넷째 값으로 같은 화면 크기로 되돌려 그려요 |
| 효과 | 하트·땀·Zzz·불꽃을 같은 장면에 2D 그림(스프라이트)으로 두고 칸에 함께 구워요 |
| 이음매 | 되풀이 동작은 끝 칸 다음 = 첫 칸(뼈대 동작은 정수 번 돌고, 절차·효과는 진행 u 의 주기 함수) |

모든 동작에 `vscale` 을 적어(벽 동작 말고는 1) 펫 앱이 넓이로 크기를 다시 맞추는 길(옛 영상 펫용)을 타지 않게 해요.

## 파일

| 파일 | 하는 일 |
|---|---|
| `src/bake.js` | 무대(렌더러·카메라·빛), 재기 → 배율 → 칸 그리기 → 칸 그림 PNG·pet.json·zip |
| `src/rig.js` | glb 읽기, 키 1·발 바닥·가운데·앞 +Z 로 맞추기, 손잡이(뼈 돌리기·모양 키·바퀴·차체·통통·찌그러짐·기울이기), 다른 glb 동작 옮겨 붙이기 |
| `src/humanoid.js` | 사람형 뼈 이름 맞추기(Mixamo·Meshy·Rigify·Unreal → 표준 이름), 뼈 방향 자식 |
| `src/simplify.js` | 무거운 모양 면 줄이기(meshoptimizer) |
| `src/parts.js` | 부위 나누기(몸·꼬리·손·발)·부위만 그리기·면 넓이로 찌그러짐 재기 — 바닥·벽 붙이기와 칸마다 재기가 씀 |
| `src/armcheck.js` | 칸마다 팔이 배에 묻혔나·머리를 덮나 세기(2등신 보정 확인) |
| `src/motions.js` | 공용 동작 표(몸 기준 넷 × 24동작) |
| `src/fx.js` | 효과 그림·움직임 |
| `src/zip.js` | 저장만 하는 zip(브라우저) |
| `src/convert.js` | FBX·OBJ → glb, 재료 살펴보기 |
| `src/measure.js` · `src/shots.js` · `src/live.js` | 재기·사진·실시간 그리기 재기 |
| `testdata/plant.zip` | 구운 화분 묶음 — 펫 앱 가져오기 시험(cargo·안드로이드)이 씀 |
| `assets/` | 시제품 재료(CC0, `assets/LICENSES.md`) |
