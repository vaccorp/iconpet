# 굽기 시제품 재료 — 출처·라이선스

모두 CC0 1.0(공개 도메인 — 출처 표기 없이 써도 되고, 바꿔도 되고, 팔아도 됨)이에요. 받은 날: 2026-12-12.
루키·냥키·멍키 그림은 쓰지 않았어요. 시제품(굽기 시험)용이고, 앱에 싣는 캐릭터는 아니에요.

| 파일 | 몸 기준 | 원본 | 만든 이 | 받은 곳 | 바꾼 것 |
|---|---|---|---|---|---|
| `robot.glb` | 두 발 | RobotExpressive | Tomás Laulhé(Quaternius), 고침 Don McCurdy | three.js 공식 예시 r182 — `https://raw.githubusercontent.com/mrdoob/three.js/r182/examples/models/gltf/RobotExpressive/RobotExpressive.glb` | 없음(그대로) |
| `dog.glb` | 네 발 | Animal Pack Vol.2 — Dog.fbx | Quaternius | OpenGameArt `https://opengameart.org/content/animated-animales-low-poly` (CC0) | FBX → glb(`convert.js`), 재질 색이 없어 묶음 미리 보기(Preview.png)의 회색 `#8b8a85` 로 칠함 |
| `car.glb` | 바퀴 | Car Kit 3.1 — sedan | Kenney (www.kenney.nl) | OpenGameArt `https://opengameart.org/sites/default/files/kenney_car-kit_3.1.zip` (묶음 안 License.txt = CC0) | 바깥 그림(colormap.png)을 glb 안에 넣어 다시 저장 |
| `plant.glb` | 발 없음 | Furniture Pack 1.0 — pottedPlant | Kenney (www.kenney.nl) | OpenGameArt `https://opengameart.org/sites/default/files/kenney_furniturePack.zip` (묶음 안 License.txt = CC0) | OBJ+MTL → glb(`convert.js`) |
| `human.glb` | 두 발(사람형) | Universal Animation Library [Standard] — 마네킹 | Quaternius | OpenGameArt `https://opengameart.org/content/universal-animation-library` → `universal_animation_librarystandard.zip` (묶음 안 License.txt = CC0 1.0) | Godot glb 에서 동작을 빼고 뼈 이름을 Mixamo 식(`mixamorig:Hips` …)으로 바꿈(`MIXAMO=1 convert`) — 힉스필드 Meshy 결과 흉내 |
| `ual-anims.glb` | 두 발(동작만) | 같은 묶음의 동작 16개 | Quaternius | 위와 같음 | 쓸 동작만 남김(뼈 이름은 원래 Rigify 식 `DEF-…` 그대로 — 이름이 달라도 옮겨 붙는지 봄) |
| `dog-shape.glb` | 네 발(뼈대 없음) | `dog.glb` | Quaternius | 위 `dog.glb` | 뼈를 빼고 처음 자세로 굳혀 이름 없는 한 덩어리로(`SHAPE=1 convert`) — 힉스필드 Tripo·Hunyuan·Rodin 결과 흉내 |
| `cat.glb` | 네 발(뼈대·동작 재료) | Animal Pack Vol.2 — Cat.fbx | Quaternius | OpenGameArt `https://opengameart.org/content/animated-animales-low-poly` → `Animal Pack Vol.2 by @Quaternius.zip` (CC0) | FBX → glb(`convert.js`), 색 바꾸지 않음. 모양은 쓰지 않고 뼈대·쉬기·걷기만 뼈대 없는 네 발 모양에 옮겨 붙임(`src/quadrig.js`, `rigFrom`) |
| `car-shape.glb` | 바퀴(뼈대 없음) | `car.glb` | Kenney | 위 `car.glb` | 바퀴·차체 이름 없이 한 덩어리로(`SHAPE=1 convert`) |

다시 만들기(받은 zip 을 푼 뒤):

```bash
node run.mjs convert "Animal Pack Vol.2 by @Quaternius/FBX/Dog.fbx" assets/dog.glb - - '#8b8a85'
node run.mjs convert "Models/GLTF format/sedan.glb" assets/car.glb
node run.mjs convert "Models/OBJ format/pottedPlant.obj" assets/plant.glb
U="Animation Library[Standard]/Godot/AnimationLibrary_Godot_Standard.glb"
MIXAMO=1 node run.mjs convert "$U" assets/human.glb - none
node run.mjs convert "$U" assets/ual-anims.glb - Idle_Loop,Walk_Loop,Jump_Start,Jump_Land,Dance_Loop,Sitting_Idle_Loop,Punch_Jab,Fixing_Kneeling,Hit_Head,Swim_Fwd_Loop,Push_Loop,Jog_Fwd_Loop,Jump_Loop,Interact,Crouch_Fwd_Loop,Walk_Formal_Loop
node run.mjs convert "Animal Pack Vol.2 by @Quaternius/FBX/Cat.fbx" assets/cat.glb - -
SHAPE=1 node run.mjs convert assets/dog.glb assets/dog-shape.glb
SHAPE=1 node run.mjs convert assets/car.glb assets/car-shape.glb
```
