'use strict';
// ================================================================ 내 AI 로 동작 영상 만들기
// 앱(src/media.rs)이 /media/… 를 받아 이 컴퓨터에 연결된 AI 로 그림·영상을 만든다. /media/api/me 가 안 되면(앱 밖에서 열었을 때) 이 칸은 숨김.
// 차례: 시작 그림을 640×640 초록 바탕에(키 300점, 발 y=500) → 참고 그림으로 올림
//   → 그림→영상(되풀이 동작은 끝 장면 = 시작 그림) → 영상을 초당 16장으로 나눠 초록을 빼고 → 모든 칸을 같은 틀로 잘라 높이 256 칸.
const MF = '/media/';
const MF_HEAD = 'A cute character on a solid flat pure green background. Static locked-off camera, the whole body always stays fully inside the frame, the background stays solid pure green. The character keeps exactly the same size and the same distance from the camera for the whole clip: no zoom in, no close-up, never bigger or smaller, the feet and legs are never cropped. There is always empty green space between the character and every edge of the frame, in every pose.';
const MF_TAIL = 'The character keeps exactly the same design, colors, face, outfit and proportions as in the picture. The motion is lively, clear and smooth.';
const MF_LOOP = ' At the very end the character returns exactly to its starting pose so the clip loops seamlessly.';
const MF_NEG = 'background change, gradient background, shadow, vignette, camera movement, zoom, pan, dolly, new objects, extra characters, text, watermark, morphing, deformed face, different design, color change, blurry, scene cut, flicker, zoom in, close-up, character getting bigger, character getting smaller, cropped legs, cut off feet, body out of frame, wall, pole, floor line, human hand, finger poking';
const MF_EYES = ', closed eyes, sleepy eyes';
// 옆모습 = 꼭 90도 옆(그냥 "옆모습"이라 하면 45도로 비스듬히 나옴) — 문장과 부정 둘 다
const MF_SIDE90 = 'in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible)';
const MF_NEG_SIDE = ', three-quarter view, 45-degree angle, turned toward the camera';
const MF_SIDE_IDS = new Set(['walk', 'climb', 'cling', 'wallplay']); // 늘 옆모습인 동작(돌아서기는 정면을 지나므로 부정은 안 붙임)
// 동작마다 [화면에 보일 설명, 영상 모델에 보낼 움직임, (부정 문장 끝 — 없으면 눈 감기 막기)]
const MF_ACT = {
  idle: ['숨쉬며 좌우로 살랑, 고개 갸웃·두리번', 'It stands in place and idles cutely: it breathes, sways its body gently left and right, tilts its head to one side and then the other, looks around with curiosity and blinks once.'],
  walk: ['오른쪽을 보고 제자리에서 통통 걷기', 'It turns its body to face right and walks to the right with a cute bouncy waddle, shown in an exact 90-degree side profile view (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible): its legs step one after the other and its arms swing, while it stays in the center of the frame as if walking on a treadmill. It keeps walking until the end.'],
  turn: ['오른쪽에서 정면을 지나 왼쪽으로 돌아서기', 'It stands in an exact 90-degree side profile facing right (only one eye visible), then turns around in place through the front view until it is in an exact 90-degree side profile facing left (only one eye visible).'],
  think: ['턱을 톡톡, 고개를 천천히 좌우로 갸웃', 'It thinks hard: it taps its chin with its hand, slowly tilts its head from side to side and looks up thoughtfully.'],
  work: ['작은 노트북을 빠르게 치며 고개 까딱', 'It works busily on a small laptop in front of it: both hands type quickly on the keyboard, its head bobs to the rhythm, it leans toward the screen, nods once and keeps typing.'],
  sleep: ['곧바로 누워 끝까지 쌔근쌔근', 'It lies down right away and sleeps peacefully: its eyes stay closed and its body slowly rises and falls with each deep breath. It stays lying asleep until the very end and never gets up again.', ', open eyes, waking up, standing up, getting up, sitting up'],
  hello: ['든 손을 크게 흔들며 몸도 통통', 'It greets the viewer: it waves its raised hand widely from side to side several times with a friendly bounce of its whole body, then brings the hand back to the starting pose.'],
  cheer: ['두 팔 들고 깡총 뛰었다가 같은 자리에 착지', 'It celebrates: it does two small, low hops with both arms raised, lands softly back on the same spot and wiggles with joy.'],
  sad: ['고개 숙이고 어깨가 축 처짐', 'It feels sad: it slowly lowers its head, its shoulders droop, it lets out a small sigh and looks down at the floor.'],
  look: ['화면 쪽을 바라보며 고개 살짝 갸웃', 'It looks straight at the viewer with curiosity, tilts its head slightly and blinks.'],
  climb: ['오른쪽 벽을 두 손 두 발로 기어오르기', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), its body is upright against an invisible vertical wall on the right. Both hands and both feet grip the wall, no foot is on the floor, and it climbs upward hand over hand and foot after foot, staying in the center of the frame as if climbing on a treadmill. Its whole body, from the tips of its ears to the end of its tail, stays inside the frame with clear empty space on every side; nothing is cropped. The wall is invisible and must not be drawn: no wall, pole, surface, edge line or shadow anywhere, only the character on the plain background, the same size as when it stands.'],
  cling: ['오른쪽 벽에 두 손 두 발로 붙어 흔들흔들', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it holds on to an invisible vertical wall on the right with both hands and both feet, its body upright and close to the wall, no foot on the floor. It stays in place and sways gently. Its whole body, from the tips of its ears to the end of its tail, stays inside the frame with clear empty space on every side; nothing is cropped. The wall is invisible and must not be drawn: no wall, pole, surface, edge line or shadow anywhere, only the character on the plain background, the same size as when it stands.'],
  fly: ['팔다리 벌리고 휙 나는 모습', 'It flies through the air with its arms and legs spread wide, its body floating and bobbing as if gliding, staying in the center of the frame.'],
  surprised: ['눈이 커지며 펄쩍', 'It gets suddenly surprised: its eyes open wide, it jumps back a little with both hands raised, then settles down.'],
  angry: ['볼 부풀리고 팔짱, 발 구르기', 'It gets angry in a cute way: it puffs up its cheeks, frowns, crosses its arms and stamps one foot.'],
  love: ['볼이 빨개지며 두 손을 가슴에, 하트', 'It feels love: its cheeks blush, it holds both hands to its chest, sways happily and little hearts pop up around its head.'],
  shy: ['두 손으로 얼굴을 가리고 꼼지락', 'It feels shy: it covers its face with both hands, peeks through its fingers and wiggles bashfully.'],
  bored: ['하품하고 발끝으로 바닥 톡톡', 'It is bored: it yawns widely, rests its head on one hand, then taps the floor with the tip of its foot.'],
  ouch: ['움찔하며 아픈 곳 문지르기', 'It flinches suddenly as if something unseen poked it, squeezes its eyes shut and rubs the sore spot with one hand, then recovers. Nothing touches it: no hands, fingers, sticks or other objects ever come into the frame, the character is alone.', ''],
  jump: ['웅크렸다가 제자리에서 폴짝', 'It crouches down a little and does a small, low hop straight up in place, then lands softly on the same spot.'],
  fall: ['허우적거리며 떨어지는 모습', 'It is falling: its arms and legs flail wildly in the air and its face looks startled, while it stays in the center of the frame.'],
  land: ['바닥에 선 채 무릎을 굽혔다 펴기', 'It already stands on the floor from the very first frame. It bends its knees deeply to lower its body as if absorbing a landing, then straightens back up to the starting pose. It never leaves the floor.', ', closed eyes, sleepy eyes, jumping, floating, flying, in the air'],
  dance: ['좌우로 흔들며 춤', 'It dances happily: it sways its hips and body left and right to a beat, swings its arms and bobs its head.'],
};
// 네 발 동물(캐릭터를 "생긴 그대로"로 확정했을 때) — 사람처럼 손·두 발로 서기 대신 앞발·꼬리·네 발로
const MF_HEAD4 = 'A cute animal character on a solid flat pure green background. Static locked-off camera, the whole body always stays fully inside the frame, the background stays solid pure green. The character keeps exactly the same size and the same distance from the camera for the whole clip: no zoom in, no close-up, never bigger or smaller, the feet and legs are never cropped. There is always empty green space between the character and every edge of the frame, in every pose.';
const MF_TAIL4 = 'The animal keeps exactly the same design, fur colors, markings, face and proportions as in the picture and stays a real four-legged animal the whole time. The motion is lively, clear and smooth.';
const MF_NEG4 = ', standing upright on two legs, human hands, human arms, human body, clothes';
const MF_ACT4 = {
  idle: ['네 발로 서서 숨쉬며 꼬리 살랑, 두리번', 'It stands in place on all four legs and idles cutely: it breathes, wags its tail gently, tilts its head, looks around with curiosity and blinks once.'],
  walk: ['옆모습으로 네 발 걸음, 제자리에서', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it walks to the right on all four legs with a natural animal gait, its legs stepping one after another and its tail swaying, while it stays in the center of the frame as if walking on a treadmill. It keeps walking until the end.'],
  turn: ['오른쪽에서 정면을 지나 왼쪽으로 돌아서기', 'It stands on all four legs in an exact 90-degree side profile facing right (only one eye visible), then turns around in place through the front view until it is in an exact 90-degree side profile facing left (only one eye visible).'],
  think: ['앉아서 귀를 쫑긋, 고개를 갸웃갸웃', 'It sits down on its haunches and thinks: it slowly tilts its head from side to side, its ears twitch and it looks up thoughtfully.'],
  work: ['앞발로 작은 노트북을 톡톡', 'It sits in front of a small laptop and busily taps the keyboard with its front paws like a real animal would, its head bobbing and its tail swishing.'],
  sleep: ['몸을 웅크리고 쌔근쌔근', 'It curls up on the floor right away and sleeps like a real cat or dog: its eyes stay closed, its body slowly rises and falls with each deep breath and one ear twitches once. It stays lying asleep until the very end and never gets up again.', ', open eyes, waking up, standing up, getting up, sitting up'],
  hello: ['앉아서 앞발 하나를 흔들며 꼬리 살랑', 'It greets the viewer: it sits up, lifts one front paw and waves it a few times while wagging its tail, then puts the paw back down.'],
  cheer: ['신나서 폴짝폴짝, 꼬리 붕붕', 'It celebrates: it does two small, low hops in place on all four legs, wags its tail fast and lands softly on the same spot.'],
  sad: ['귀가 처지고 고개 푹', 'It feels sad: its ears droop, it lowers its head, its tail hangs down and it lets out a small sigh.'],
  look: ['화면을 보며 귀 쫑긋, 고개 갸웃', 'It looks straight at the viewer with curiosity, tilts its head slightly, its ears perk up and it blinks.'],
  climb: ['오른쪽 벽을 네 발로 기어오르기', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), its body is upright against an invisible vertical wall on the right, like a cat climbing a tree trunk. All four paws grip the wall: both front paws and both hind paws are on the wall and none is on the floor. It climbs upward, moving its front paws and its hind paws one after another, staying in the center of the frame as if climbing on a treadmill. Its whole body, from the tips of its ears to the end of its tail, stays inside the frame with clear empty space on every side; nothing is cropped. The wall is invisible and must not be drawn: no wall, pole, surface, edge line or shadow anywhere, only the character on the plain background, the same size as when it stands.'],
  cling: ['오른쪽 벽에 네 발로 붙어 꼬리 살랑', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it holds on to an invisible vertical wall on the right with all four paws, like a cat clinging to a tree trunk: both front paws and both hind paws grip the wall, none is on the floor, its body upright and close to the wall. It stays in place, its tail swaying gently. Its whole body, from the tips of its ears to the end of its tail, stays inside the frame with clear empty space on every side; nothing is cropped. The wall is invisible and must not be drawn: no wall, pole, surface, edge line or shadow anywhere, only the character on the plain background, the same size as when it stands.'],
  fly: ['네 발 쭉 펴고 날아가기', 'It flies through the air like a flying squirrel with all four legs stretched out wide, its body floating and bobbing, its ears and tail fluttering, staying in the center of the frame.'],
  surprised: ['털이 쭈뼛, 펄쩍', 'It gets suddenly surprised: its eyes open wide, its fur puffs up, it jumps back a little on all four legs, then settles down.'],
  angry: ['등을 세우고 털을 부풀림', 'It gets angry in a cute way: it arches its back, its fur puffs up, its ears flatten and it hisses, then calms down.'],
  love: ['눈을 지그시, 하트가 퐁퐁', 'It feels love: it squints its eyes happily, wags its tail, wiggles its body and little hearts pop up around its head.'],
  shy: ['엎드려 앞발로 얼굴 가리기', 'It feels shy: it lies down, covers its face with its front paws, peeks out and wiggles bashfully.'],
  bored: ['엎드려 하품, 꼬리로 바닥 톡톡', 'It is bored: it lies down with its chin on its front paws, yawns widely and taps the floor with the tip of its tail.'],
  ouch: ['움찔하며 몸을 움츠림', 'It flinches suddenly as if something unseen poked it, squeezes its eyes shut and shakes its body, then recovers. Nothing touches it: no hands, fingers, sticks or other objects ever come into the frame, the character is alone.', ''],
  jump: ['웅크렸다가 제자리에서 폴짝', 'It crouches down a little on all four legs and does a small, low hop straight up in place, then lands softly on the same spot on its paws.'],
  fall: ['네 발 허우적거리며 떨어지기', 'It is falling: its four legs flail in the air, its tail spins and its face looks startled, while it stays in the center of the frame.'],
  land: ['네 발로 선 채 다리를 굽혔다 펴기', 'It already stands on the floor on all four paws from the very first frame. It bends its legs to lower its body as if absorbing a landing, then stands back up to the starting pose. It never leaves the floor.', ', closed eyes, sleepy eyes, jumping, floating, flying, in the air'],
  dance: ['엉덩이 씰룩, 꼬리 흔들며 춤', 'It dances happily on all four legs: it wiggles its hips, wags its tail to the beat, bounces and bobs its head.'],
};
// 발 없는 몸(화분·화초·돌·물건) — 다리·팔 없이 통통 튀기·미끄러지기·기울기·부풀기로
const MF_HEAD0 = MF_HEAD.replace('A cute character', 'A cute legless character (a living object such as a potted plant, a stone or a small thing: it has no legs, no feet, no arms and no hands and rests on its own base)').replace('the feet and legs are never cropped', 'its base is never cropped');
const MF_TAIL0 = 'It keeps exactly the same shape, design, colors, face and proportions as in the picture and never grows legs, feet, arms or hands. The motion is lively, clear and smooth.';
const MF_NEG0 = ', legs, feet, arms, hands, walking on legs, human body, animal body';
const mfFrameTail = a => a[1].slice(Math.max(0, a[1].indexOf('Its whole body')));
const MF_ACT0 = {
  idle: ['제자리에서 숨쉬듯 부풀었다 줄고 좌우로 기우뚱', 'It rests in place on its base and idles cutely: it squashes and stretches very slightly as if breathing, leans gently left and right, looks around and blinks once.'],
  walk: ['옆모습으로 통통 튀며 가기, 제자리에서', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it moves to the right with small soft hops on its base, because it has no legs: it squashes down, hops a little, lands softly and repeats, while it stays in the center of the frame as if hopping on a treadmill. It keeps hopping until the end.'],
  turn: ['제자리에서 빙글 — 오른쪽에서 정면을 지나 왼쪽으로', 'It rests on its base in an exact 90-degree side profile facing right (only one eye visible), then rotates in place like on a turntable through the front view until it is in an exact 90-degree side profile facing left (only one eye visible).'],
  think: ['천천히 기우뚱기우뚱, 위를 올려다봄', 'It thinks hard: it leans slowly to one side and then the other, looks up thoughtfully and wobbles a little.'],
  work: ['작은 노트북 화면을 보며 끄덕끄덕', 'A small laptop stands in front of it. It leans toward the screen, nods quickly to a rhythm and wobbles busily as if working, without any hands.'],
  sleep: ['납작 내려앉아 쌔근쌔근', 'It settles down low right away and sleeps peacefully: its eyes stay closed and its body slowly swells and shrinks with each deep breath. It stays asleep until the very end and never wakes up.', MF_ACT.sleep[2]],
  hello: ['몸을 기울여 인사하고 통', 'It greets the viewer: it leans to the side and back twice like a friendly bow, does one small happy hop on its base, then returns to the starting pose.'],
  cheer: ['신나서 통통 두 번, 몸을 흔듦', 'It celebrates: it does two small, low hops on its base, lands softly back on the same spot and wiggles with joy.'],
  sad: ['축 처져 낮아지고 앞으로 수그림', 'It feels sad: it droops and sinks a little lower, leans forward, lets out a small sigh and looks down at the floor.'],
  look: MF_ACT.look,
  climb: ['오른쪽 벽에 붙어 미끄러져 오르기', `Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it sticks flat against an invisible vertical wall on the right like a snail or a magnet, not touching the floor, and slides upward in small inching moves, staying in the center of the frame as if climbing on a treadmill. ${mfFrameTail(MF_ACT.climb)}`, MF_ACT.climb[2]],
  cling: ['오른쪽 벽에 붙어 흔들흔들', `Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it sticks to an invisible vertical wall on the right like a snail or a magnet, not touching the floor. It stays in place and sways gently. ${mfFrameTail(MF_ACT.cling)}`, MF_ACT.cling[2]],
  fly: ['풍선처럼 둥실 떠가기', 'It floats through the air like a balloon, bobbing and tilting gently, staying in the center of the frame.'],
  surprised: ['눈이 커지며 쭉 늘어났다 돌아옴', 'It gets suddenly surprised: its eyes open wide, it hops back a little and stretches tall for a moment, then settles down.'],
  angry: ['부풀어 올라 부르르, 쿵', 'It gets angry in a cute way: it puffs up bigger, frowns, shakes quickly from side to side and thumps down once on its base.'],
  love: ['볼이 빨개지며 좌우로 살랑, 하트', 'It feels love: its cheeks blush, it sways happily from side to side and little hearts pop up above it.'],
  shy: ['살짝 돌아서 움츠리고 힐끔', 'It feels shy: it turns partly away, shrinks a little, peeks back at the viewer and wiggles bashfully.'],
  bored: ['하품하고 한쪽으로 기울어 흔들', 'It is bored: it yawns widely, slumps to one side and rocks slowly back and forth.'],
  ouch: ['움찔하며 부르르', 'It flinches suddenly as if something unseen poked it, squeezes its eyes shut and shivers, then recovers. Nothing touches it: no hands, fingers, sticks or other objects ever come into the frame, the character is alone.', ''],
  jump: ['납작 눌렸다가 제자리에서 통', 'It squashes down a little and does a small, low hop straight up in place, then lands softly on the same spot on its base.'],
  fall: ['공중에서 빙글 기우뚱 떨어지기', 'It is falling: it tumbles and wobbles in the air with a startled face, while it stays in the center of the frame.'],
  land: ['바닥에서 납작 눌렸다가 펴지기', 'It already rests on the floor from the very first frame. It squashes down flat as if absorbing a landing, then springs back up to the starting shape. It never leaves the floor.', MF_ACT.land[2]],
  dance: ['좌우로 흔들며 통통 춤', 'It dances happily: it sways left and right to a beat, bounces lightly on its base and tilts its top.'],
};
// ---- 바퀴(자동차)·날개(비행기)·기타 몸 — 동물이 아닌 펫
// 표는 AI 가 정하기 전의 기본 표현. AI·사람이 칸마다 정한 것(mfPlan)이 있으면 그것이 먼저.
const NOLIMB = ' (it has no legs, no feet, no arms and no hands)';
const MF_HEADW = MF_HEAD.replace('A cute character', 'A cute vehicle character that rolls on its wheels' + NOLIMB).replace('the feet and legs are never cropped', 'its wheels are never cropped');
const MF_HEADA = MF_HEAD.replace('A cute character', 'A cute flying-machine character with wings' + NOLIMB).replace('the feet and legs are never cropped', 'its wings are never cropped');
const MF_HEADO = MF_HEAD.replace('the feet and legs are never cropped', 'no part of it is ever cropped');
const MF_TAILW = 'It keeps exactly the same shape, design, colors, details and proportions as in the picture and never grows legs, feet, arms or hands. The motion is lively, clear and smooth.';
const MF_TAILO = 'It keeps exactly the same shape, design, colors, details and proportions as in the picture. The motion is lively, clear and smooth.';
const MF_ACTW = {
  idle: ['시동 걸린 채 살짝 부르르, 라이트 깜빡', 'It rests in place with all its wheels on the floor the whole time and idles cutely: its body trembles very slightly as if its engine is running, it rocks gently on its suspension and its headlights blink once. It never lifts off the floor.'],
  walk: ['옆모습으로 바퀴 굴러가기, 제자리에서', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it drives to the right: its wheels spin steadily and its body bounces a little on its suspension, while it stays in the center of the frame as if driving on a treadmill. It keeps driving until the end.'],
  turn: ['제자리에서 빙글 — 오른쪽에서 정면을 지나 왼쪽으로', 'It rests on its wheels in an exact 90-degree side profile facing right (only one eye visible), then rotates in place like on a turntable through the front view until it is in an exact 90-degree side profile facing left (only one eye visible).'],
  think: ['앞바퀴를 좌우로 꺾으며 기우뚱', 'It thinks hard: it steers its front wheels slowly to one side and then the other, tilts its body a little each way, and its headlights dim and brighten thoughtfully.'],
  work: ['작은 노트북 화면을 보며 앞을 끄덕끄덕', 'A small laptop stands in front of it. It leans toward the screen, bobs its front up and down quickly to a rhythm and rocks busily as if working, without any hands.'],
  sleep: ['시동 끄고 낮게 내려앉아 라이트 꺼짐', 'It switches off right away and sleeps peacefully: its headlights go dark, its body sinks low on its suspension and slowly rises and falls a tiny bit with each deep breath. It stays asleep until the very end and never wakes up.', MF_ACT.sleep[2]],
  hello: ['문을 열었다 닫으며 라이트 깜빡', 'It greets the viewer: it flashes its headlights twice and opens one of its doors the way its doors really open, holds it open for a moment like a raised hand, then closes it again. It stays in place with its wheels on the floor and ends in the starting pose.'],
  cheer: ['문을 활짝 열었다 닫고 제자리 드리프트', 'It celebrates: it flings its doors open the way they really open and closes them again, flashes its headlights, and does a tiny drift on the spot, swinging its rear out to one side and back while its front wheels steer. It stays in the center of the frame and ends in the starting pose.'],
  sad: ['차체가 축 내려앉고 라이트가 흐려짐', 'It feels sad: its body sinks low on its suspension, its front droops toward the floor, its headlights dim and it lets out a small sigh.'],
  look: ['화면 쪽으로 앞을 돌려 라이트 깜빡', 'It turns its front toward the viewer with curiosity, tilts a little and blinks its headlights once.'],
  // 벽 타기·매달리기(앞모습으로 시작하면 바퀴가 왼쪽 벽에 붙는 엉뚱한 그림이 나옴): 시작 그림부터 옆모습을 90° 세워 넣고(mfRot) 방향을 못 박음
  climb: ['90° 세워 바퀴를 오른쪽 벽에 대고 달려 오르기', `Its body is turned 90 degrees on an invisible vertical wall at the right side of the frame, exactly as in the first picture: its front (nose) points straight up, the wheels on its underside press flat against the wall on the right, and its roof faces left. Keeping exactly this orientation for the whole clip, it drives straight up the wall: its wheels spin against the wall and its body vibrates slightly with the engine, while it stays in the center of the frame as if driving on a treadmill. It never drops back to the floor and never turns its front or back toward the viewer. ${mfFrameTail(MF_ACT.climb).replace(', from the tips of its ears to the end of its tail,', '')}`, MF_ACT.climb[2]],
  cling: ['90° 세워 바퀴로 오른쪽 벽에 붙어 멈춤', `Its body is turned 90 degrees on an invisible vertical wall at the right side of the frame, exactly as in the first picture: its front (nose) points straight up, the wheels on its underside press flat against the wall on the right, and its roof faces left. It stays stuck to the wall in this orientation without moving up or down: its wheels stay pressed against the wall and its body rocks very gently on its suspension. It never drops to the floor and never turns its front or back toward the viewer. ${mfFrameTail(MF_ACT.cling).replace(', from the tips of its ears to the end of its tail,', '')}`, MF_ACT.cling[2]],
  fly: ['가스를 칙칙 뿜으며 공중에서 돌아 자리 잡기', 'It flies in the air with its wheels off the ground, in the center of the frame. Short bursts of white gas puff out of small thrusters around its body, and with each puff it turns a little in the air, left and then right, and settles its position like a spacecraft steering itself. The gas is only small white puffs close to its body, never fire. It ends facing the same way as at the start.'],
  // 벽에서 놀기(경사로를 내어 올라탐): 바퀴 몸만 따로 만듦(다른 몸은 벽 타기·매달리기 영상에서 골라 넣음)
  wallplay: ['경사로를 내어 타고 오른쪽 벽으로 올라탔다 내려오기', `Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it starts on the floor exactly as in the first picture. A small ramp slides out in front of it, it drives up the ramp and onto an invisible vertical wall on the right, turning 90 degrees so its front points up and its wheels press against the wall, drives a little way up the wall, then comes back down the wall and the ramp to its starting spot and the ramp slides back in. It stays inside the frame the whole time.${mfFrameTail(MF_ACT.climb).replace(', from the tips of its ears to the end of its tail,', '').replace(/^Its whole body/, ' Its whole body')}`, MF_ACT.climb[2]],
  surprised: ['급정거 — 앞이 푹 숙여지고 문이 번쩍', 'It gets suddenly surprised like a hard brake: its front dips down sharply, its back lifts for a moment, its doors pop open a little and its headlights flash wide, then the doors close and it settles back to the starting pose.'],
  angry: ['부릉부릉 엔진을 울리며 앞뒤로 들썩', 'It gets angry in a cute way: it revs its engine so its whole body shakes quickly, rocks forward and back, and stamps its front down once.'],
  love: ['문을 천천히 열었다 닫고 살랑, 하트', 'It feels love: it slowly opens its doors a little and closes them like a shy flutter, sways happily from side to side on its suspension, and little hearts pop up just above it. Its headlights glow softly on its body only.'],
  shy: ['문을 꼭 닫고 살짝 돌아서 힐끔', 'It feels shy: it keeps its doors tightly shut, turns partly away on the spot, sinks a little on its suspension, peeks back at the viewer with its headlights and wiggles bashfully.'],
  bored: ['앞뒤로 조금씩 굴렁, 한쪽으로 기울어 흔들', 'It is bored: it rolls a tiny bit forward and back on the spot, slumps to one side and rocks slowly.'],
  ouch: ['움찔하며 부르르', 'It flinches suddenly as if something unseen poked it, squeezes its headlights shut and shivers, then recovers. Nothing touches it: no hands, fingers, sticks or other objects ever come into the frame, the character is alone.', ''],
  jump: ['납작 눌렸다가 제자리에서 통', 'It squashes down on its suspension and does a small, low hop straight up in place, then lands softly on its wheels on the same spot.'],
  fall: ['공중에서 바퀴를 헛돌리며 떨어지기', 'It is falling: it tumbles and wobbles in the air with a startled face, its wheels spinning freely, while it stays in the center of the frame.'],
  land: ['가스를 뿜으며 내려앉아 서스펜션이 눌렸다 펴짐', 'It starts hovering just slightly above the floor, its wheels a short gap above it, in the center of the frame. Short puffs of white gas burst from small thrusters under it as it settles straight down onto its wheels; its suspension squashes and springs back, and it ends resting on the floor in the starting pose.', MF_ACT.land[2]],
  dance: ['제자리 드리프트 춤', 'It dances on the spot: to a beat it swings its rear out left and right in little drifts while its front wheels steer, bounces on its suspension and flashes its headlights in rhythm, staying in the center of the frame.'],
};
const MF_ACTA = {
  idle: ['제자리에서 날개를 살랑', 'It rests in place and idles cutely: its wings rock gently up and down, its body trembles very slightly as if its engine is running, and it blinks once.'],
  walk: ['옆모습으로 낮게 활주, 제자리에서', 'Shown in an exact 90-degree side profile view facing right (the camera is perpendicular to its body, a pure profile silhouette with only one eye visible), it taxis low along the ground to the right: its body bobs a little, while it stays in the center of the frame as if rolling on a treadmill. It keeps rolling until the end.'],
  turn: ['제자리에서 빙글 — 오른쪽에서 정면을 지나 왼쪽으로', 'It rests on its wheels in an exact 90-degree side profile facing right (only one eye visible), then rotates in place like on a turntable through the front view until it is in an exact 90-degree side profile facing left (only one eye visible).'],
  think: ['날개를 한쪽씩 기우뚱, 위를 올려다봄', 'It thinks hard: it tips one wing down and then the other, slowly, and lifts its nose to look up thoughtfully.'],
  work: ['작은 노트북 화면을 보며 코를 끄덕끄덕', 'A small laptop stands in front of it. It leans its nose toward the screen, nods quickly to a rhythm and rocks its wings busily as if working, without any hands.'],
  sleep: ['엔진 끄고 내려앉아 쌔근쌔근', 'It switches off right away and sleeps peacefully: its nose lowers, its wings droop a little and its body slowly rises and falls a tiny bit with each deep breath. It stays asleep until the very end and never wakes up.', MF_ACT.sleep[2]],
  hello: ['날개를 좌우로 흔들어 인사', 'It greets the viewer: it rocks its wings left and right twice like a wave, lifts its nose in a friendly nod, then returns to the starting pose.'],
  cheer: ['날개를 흔들며 통통 두 번', 'It celebrates: it does two small, low hops on its wheels, rocks its wings with joy, and lands softly back on the same spot.'],
  sad: ['코를 숙이고 날개가 축 처짐', 'It feels sad: its nose slowly lowers, its wings droop, it lets out a small sigh and looks down at the floor.'],
  look: ['화면 쪽으로 코를 돌려 갸웃', 'It turns its nose toward the viewer with curiosity, tips its wings slightly and blinks.'],
  climb: ['90° 세워 오른쪽 벽을 따라 수직으로 날아오르기', `Its body is turned 90 degrees right next to an invisible vertical wall at the right side of the frame, exactly as in the first picture: its nose points straight up, its underside faces the wall on the right and its top faces left. Keeping exactly this orientation, it flies straight up along the wall, wings steady, not touching the floor, staying in the center of the frame as if climbing on a treadmill. ${mfFrameTail(MF_ACT.climb).replace(', from the tips of its ears to the end of its tail,', '')}`, MF_ACT.climb[2]],
  cling: ['90° 세워 오른쪽 벽 곁에 떠 있기', `Its body is turned 90 degrees right next to an invisible vertical wall at the right side of the frame, exactly as in the first picture: its nose points straight up, its underside faces the wall on the right and its top faces left. It stays in this orientation without moving up or down and sways very gently, not touching the floor. ${mfFrameTail(MF_ACT.cling).replace(', from the tips of its ears to the end of its tail,', '')}`, MF_ACT.cling[2]],
  fly: ['날개를 펴고 날아가기', 'It flies through the air with its wheels off the ground, banking its wings gently left and right and bobbing softly, staying in the center of the frame.'],
  surprised: ['깜짝 놀라 코가 번쩍 들렸다 돌아옴', 'It gets suddenly surprised: its eyes open wide, its nose jerks up and its wings stiffen for a moment, then it settles down.'],
  angry: ['엔진을 부르르 울리며 날개를 파닥', 'It gets angry in a cute way: it revs its engine so its body shakes quickly, flaps its wings in short sharp moves and stamps its nose wheel down once.'],
  love: ['볼이 빨개지며 날개를 살랑, 하트', 'It feels love: its cheeks blush, it rocks its wings happily from side to side and little hearts pop up above it.'],
  shy: ['살짝 돌아서 날개를 움츠리고 힐끔', 'It feels shy: it turns partly away, lowers its wings a little, peeks back at the viewer and wiggles bashfully.'],
  bored: ['하품하고 한쪽 날개를 바닥에 기울여 흔들', 'It is bored: it yawns widely, tips over until one wing tip nearly touches the floor and rocks slowly back and forth.'],
  ouch: ['움찔하며 부르르', 'It flinches suddenly as if something unseen poked it, squeezes its eyes shut and shivers, then recovers. Nothing touches it: no hands, fingers, sticks or other objects ever come into the frame, the character is alone.', ''],
  jump: ['제자리에서 살짝 떠올랐다 내려앉기', 'It lifts off straight up a little in place like a tiny hop, then lands softly on its wheels on the same spot.'],
  fall: ['공중에서 빙글 돌며 떨어지기', 'It is falling: it spins and wobbles in the air with a startled face, wings flailing, while it stays in the center of the frame.'],
  land: ['바퀴로 내려앉아 쿵 눌렸다 펴지기', 'It already rests on the floor on its wheels from the very first frame. It squashes down as if absorbing a landing, then springs back up to the starting shape. It never leaves the floor.', MF_ACT.land[2]],
  dance: ['날개를 좌우로 기울이며 통통 춤', 'It dances happily: it tips its wings left and right to a beat and bounces lightly on its wheels.'],
};
// 몸 기준별 표: 문장·머리·꼬리·부정. 크기·화면 조건(MF_HEAD·MF_NEG)은 어느 몸이든 먼저 들어감
const MF_BODY = {
  two: { act: MF_ACT, head: MF_HEAD, tail: MF_TAIL, neg: '' },
  four: { act: MF_ACT4, head: MF_HEAD4, tail: MF_TAIL4, neg: MF_NEG4 },
  none: { act: MF_ACT0, head: MF_HEAD0, tail: MF_TAIL0, neg: MF_NEG0 },
  wheel: { act: MF_ACTW, head: MF_HEADW, tail: MF_TAILW, neg: MF_NEG0 },
  wing: { act: MF_ACTA, head: MF_HEADA, tail: MF_TAILW, neg: MF_NEG0 },
  other: { act: MF_ACT0, head: MF_HEADO, tail: MF_TAILO, neg: '' }, // 기타: 몸 모양은 AI·사람이 글로 정함(mfPlan().shape) — 표는 물건 기본, 칸별 표현이 먼저
};
// 그 몸에 어색한 동작은 이렇게 바꿔서 함 — 목록에 "이 몸엔 ○○로 해요"로 보임
const MF_ALT = {
  two: {},
  four: { think: '앉아 갸웃', work: '앞발로 톡톡', hello: '앞발 흔들기', shy: '앞발로 얼굴 가리기', angry: '등 세우기', bored: '엎드려 하품' },
  none: { walk: '통통 튀기', turn: '제자리 빙글', think: '기우뚱 생각', work: '화면 보며 끄덕', hello: '기울여 인사', climb: '붙어 미끄러지기', cling: '벽에 붙기', fly: '둥실 뜨기', angry: '부풀어 쿵', shy: '돌아서 힐끔', bored: '기울어 흔들', jump: '통 튀기', land: '납작 눌렸다 펴기', dance: '흔들·통통' },
  wheel: { walk: '바퀴 굴러가기', turn: '제자리 빙글', think: '앞바퀴 기우뚱', work: '화면 보며 끄덕', sleep: '시동 끄기', hello: '문 열었다 닫기 인사', cheer: '문 열고 제자리 드리프트', sad: '축 내려앉기', climb: '90° 세워 벽 달리기', cling: '90° 세워 벽에 붙기', wallplay: '경사로로 벽 올라타기', fly: '가스 뿜어 자리 잡기', surprised: '급정거·문 번쩍', angry: '부릉부릉', love: '문 살짝 열고 닫기·하트', shy: '문 닫고 힐끔', bored: '앞뒤로 굴렁', jump: '통 튀기', land: '가스 뿜으며 내려앉기', dance: '제자리 드리프트 춤' }, // MF_ACTW 문장과 맞춤
  wing: { walk: '낮게 활주', turn: '제자리 빙글', think: '날개 기우뚱', work: '화면 보며 끄덕', sleep: '엔진 끄고 내려앉기', hello: '날개 흔들기', cheer: '날개 흔들며 통통', sad: '코 숙이기', climb: '벽 따라 수직 상승', cling: '벽 곁에 떠 있기', fly: '날개 펴고 날기', surprised: '코가 번쩍', angry: '엔진 부르르', shy: '돌아서 힐끔', bored: '한쪽 날개 기울여 흔들', jump: '살짝 떠오르기', fall: '빙글 돌며 떨어지기', land: '바퀴로 내려앉기', dance: '날개 흔들 춤' },
  other: { walk: '통통 튀기', turn: '제자리 빙글', think: '기우뚱 생각', work: '화면 보며 끄덕', hello: '기울여 인사', climb: '붙어 미끄러지기', cling: '벽에 붙기', fly: '둥실 뜨기', angry: '부풀어 쿵', shy: '돌아서 힐끔', bored: '기울어 흔들', jump: '통 튀기', land: '납작 눌렸다 펴기', dance: '흔들·통통' },
};
const mfAlt = id => { const p = mfPlan(); return p && p.use[id] ? tl('대신 {name}', { name: tl(BY[p.use[id]].ko) }) : p && p.acts[id] ? p.acts[id].ko : tl((MF_ALT[mfBase().legs] || {})[id] || ''); }; // 화면에 보이는 말 — 표 값은 그대로 두고 여기서 번역
const mfUse = id => { const p = mfPlan(); return (p && p.use[id]) || ''; }; // 이 대상에 없는 칸 → 비슷한 칸으로 대신(묶음에 그 칸 그림을 실음)
// jobs[동작] = { busy, seq, id, stage, t0, done, err } · undo[동작] = { seq, prev } (넣기 전 그림, 없었으면 null)
// eng: 고른 힉스필드 영상 모델 id(없으면 빈 글) · hfVideo: 힉스필드 영상 모델 목록 · hfFields: 고른 모델의 설정 칸
const mf = { sel: new Set(), on: false, why: '', pick: null, src: 'self', photo: null, note: '', jobs: {}, undo: {}, queue: Promise.resolve(),
  fix: {}, fixAll: '', eng: '', hfVideo: [], hfFields: null, hfFieldList: [], cost: undefined, costKey: '' };
const mfReady = () => !!mf.eng;

// ---- 추천 모델 · 가장 좋은 품질 · 견적
// 힉스필드 그림은 Seedream 5.5(힉스필드 목록이 "캐릭터 시트"용으로 적은 모델), 영상은 Seedance 2.5(힉스필드 기본)
const REC = { image: ['seedream_5_5', 'gpt_image_2_6', 'nano_banana_3'], video: ['seedance_2_5'] }; // 영상 추천은 Seedance — 다른 모델은 사람이 고를 때만
const recOf = (kind, list) => REC[kind].find(id => (list || []).some(m => m.id === id)) || '';
// 가장 좋은 품질 = 공방이 실제로 쓰는 크기 안에서 가장 높은 값. 그림은 2K(브라우저가 긴 변 2048 로 줄여 세 모습을 나눔),
// 영상은 720p(펫 칸 높이 256 — 그보다 크게 만들어도 펫에선 안 보이고 크레딧·시간만 더 듦)
const BEST_IMG = { resolution: ['2k', '2K', '1.5k', '1k'], quality: ['max', 'xhigh', 'high', 'medium'], thinking_level: ['high', 'medium'] };
// 영상은 가장 낮은 해상도·소리 끔·가장 짧게 — 펫은 화면에서 160점 안팎, 칸 높이 256 이라 480p 면 남음
const resNum = v => { const t = String(v).toLowerCase().trim(), k = /^(\d+(?:\.\d+)?)\s*k$/.exec(t); return k ? Math.round(+k[1] * 1000) : parseInt(t.replace(/[^0-9]/g, ''), 10) || 1e9; }; // 4k → 4000(720p 보다 큼)
function mfHfParams(fields = mf.hfFieldList, id) {
  const out = fieldParams(fields, { aspect_ratio: ['1:1'], duration: [3, 4, 5], mode: ['image-to-video'] }); // 그 모델에 있는 칸만 넣음
  for (const f of fields || []) {
    if (f.name === 'resolution' && Array.isArray(f.values) && f.values.length) out.resolution = f.values.slice().sort((a, b) => resNum(a) - resNum(b))[0];
    if (f.name === 'generate_audio' && (f.kind === 'bool' || f.kind === 'boolean')) out.generate_audio = false;
  }
  return out;
}
// 힉스필드 견적(/api/cost — 만들지 않고 값만 셈). 같은 설정은 한 번만 물음
const costCache = new Map();
// ---- 어떤 AI 로 그리는지 · 크레딧은 힉스필드일 때만
// 그림·영상은 그 사람이 붙인 AI(Claude+힉스필드 → ChatGPT → OpenCode → Gemini)로 만듦.
// 크레딧 칩·견적은 힉스필드를 쓰고 남은 크레딧을 실제로 읽었을 때만 보이고, 없거나 다른 AI 면 아예 숨김(못 읽었다는 빨간 칩도 없음).
const MY_IMG = 'my_ai_image';
const drawInfo = { hf: false, painters: [], ais: [], known: false, err: '' }; // /media/api/models 의 draw — 지금 앱에 붙어 있는 그림 AI
const painterName = () => (drawInfo.painters && drawInfo.painters[0]) || 'AI';
const imgHf = () => drawInfo.hf && ch.hf !== MY_IMG;   // 그림이 힉스필드(크레딧)로 가나
const vidHf = () => drawInfo.hf;                       // 영상이 힉스필드로 가나(영상은 힉스필드뿐)
const imgBy = () => (imgHf() ? tl('힉스필드') : painterName()); // 그림을 맡는 곳(단추 글자)
const vidBy = () => (vidHf() ? tl('힉스필드') : tl('영상 AI'));
// 머리 줄 "그림: Claude + 힉스필드" — 지금 어떤 AI 로 그리는지 한 줄
function aiNow() {
  const c = $('ai-now'); if (!c) return;
  if (!mf.on) { c.hidden = true; return; }
  c.hidden = false; c.style.cursor = ''; c.onclick = null;
  if (!drawInfo.known) { c.className = 'chip ai-now'; c.textContent = tl('AI 확인 중…'); c.title = tl('내 Claude 의 힉스필드와 그림 AI 를 읽는 중이에요(처음엔 몇 초 걸려요)'); return; } // 읽기 끝나기 전엔 "없음"으로 말하지 않음
  const img = ch.hfReady ? (imgHf() ? tl('Claude + 힉스필드') : painterName()) : '', vid = vidHf() ? tl('Claude + 힉스필드') : '';
  if (img || vid) {
    c.className = 'chip ai-now';
    c.textContent = img === vid ? tl('그림·영상: {by}', { by: img }) : [img && tl('그림: {by}', { by: img }), vid && tl('영상: {by}', { by: vid })].filter(Boolean).join(' · ');
    c.title = tl('내가 앱에 붙인 AI 로 그려요 — 앱의 [AI 연결]에서 바꿀 수 있어요');
    return;
  }
  c.className = 'chip ai-now need'; c.style.cursor = 'pointer'; c.onclick = appSetup;
  const ais = drawInfo.ais || [];
  if (ais.length) { // AI 는 붙어 있음(에이전트는 그 AI 로 답함) — 그림·영상만 아직
    c.textContent = tl('{ai} 연결됨 · 그림·영상 AI 는 아직', { ai: ais.includes('Claude') ? 'Claude' : ais[0] });
    c.title = tl('{why} — Claude 에 힉스필드 커넥터를 붙이거나 ChatGPT·안티그래비티를 [AI 연결]에서 [연결]하면 그려요', { why: ch.hfWhy || tl('힉스필드를 읽지 못했어요') });
  } else {
    c.textContent = tl('연결된 AI 없음 — AI 연결 열기');
    c.title = tl('이 컴퓨터에 로그인만 돼 있는 AI 는 쓰지 않아요 — 앱의 [AI 연결]에서 Claude(힉스필드)·ChatGPT·안티그래비티·OpenCode 중 쓸 것을 [연결]해 주세요');
  }
}
// 앱 본창의 [AI 연결] 화면 열기(앱 껍데기 ipc — 브라우저로 열었으면 안 보냄)
function appTell(cmd) { try { if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd })); } catch (e) { /* 앱 밖 */ } }
function appSetup() { appTell('open_setup'); }
// 내 힉스필드(내 Claude 에 붙은 것)의 남은 크레딧 — /api/status 의 hf.credits. 만들기가 끝날 때·몇 분마다·누를 때 다시 읽음. 실제로 읽었을 때만 칩을 보임
async function hfLeft(fresh) {
  const chip = $('hf-left'); if (!mf.on) return;
  clearTimeout(hfLeft.t); hfLeft.t = setTimeout(hfLeft, 300000); // 읽을 때마다 내 Claude 를 한 번 부르니 5분마다
  let hf = {};
  try { hf = (await mfApi(`${MF}api/status${fresh ? '?fresh=1' : ''}`)).hf || {}; } catch (e) { /* 못 읽음 — 칩을 숨김 */ }
  const read = hf.state === 'ready' && typeof hf.credits === 'number';
  aiNow();
  chip.hidden = !read;
  if (read) { chip.textContent = tl('내 힉스필드 크레딧 {n}', { n: Math.floor(hf.credits).toLocaleString('ko-KR') }); chip.className = 'chip hf-left' + (hf.credits < 50 ? ' need' : ' ok'); chip.title = tl('내 Claude 에 붙은, 내 힉스필드 계정의 남은 크레딧 — 누르면 다시 읽어요'); }
}
function hfCost(kind, model, params) {
  const key = JSON.stringify([kind, model, params]);
  if (!costCache.has(key)) costCache.set(key, mfApi(`${MF}api/cost`, { json: { kind, model, prompt: '', params, refs: [] } })
    .then(d => (typeof d.credits === 'number' ? d.credits : null)).catch(() => null)
    .then(c => { if (c == null) costCache.delete(key); return c; }));
  return costCache.get(key);
}
const fmtCr = n => String(Math.round(n * 10) / 10);
// 힉스필드 단추 끝 견적: /api/cost(힉스필드의 견적)를 읽었을 때만 붙임
const crTail = n => (n > 0 && mf.costKey === mfCostKey() && typeof mf.cost === 'number' ? tl(' · 약 {n}크레딧', { n: fmtCr(mf.cost * n) }) : '');
const empty0 = () => ALL.filter(m => !pickOn(m) && mfOpen(m.id) && !mfBusy(m.id)).length;
const mfCostKey = () => (mf.eng && mf.hfFields ? JSON.stringify([mf.eng, mfHfParams()]) : '');
// 영상 만들 곳 아래 한 줄: 내 힉스필드 견적(실제로 읽었을 때만 보임)
function mfCostLine(empty) {
  const line = $('mf-cost'), key = mfCostKey();
  if (key && mf.costKey !== key) {
    mf.costKey = key; mf.cost = undefined;
    const [model, params] = JSON.parse(key);
    hfCost('video', model, params).then(c => { if (mf.costKey === key) { mf.cost = c; renderMf(); } });
  }
  const hp = mfHfParams(), res = [hp.resolution, hp.duration ? tl('{n}초', { n: hp.duration }) : '', hp.generate_audio === false ? tl('소리 끔') : ''].filter(Boolean).join('·'), c = mf.cost;
  line.hidden = !key || typeof c !== 'number';
  if (line.hidden) return;
  line.textContent = `${tl('내 힉스필드 견적')}: ${tl('동작 하나 약 {n}크레딧', { n: fmtCr(c) })}${res ? `(${res})` : ''}${empty > 1 ? tl(' · 빈 동작 {empty}개 모두 약 {n}크레딧', { empty, n: fmtCr(c * empty) }) : ''}`;
}
// 네 발 문장을 쓸까: "두 발로 서기"로 만든 캐릭터는 아님. "생긴 그대로"라도 확정한 캐릭터가 이미 서 있는 모양(옆모습이 세로로 긴 그림 — 판다·곰·사람 꼴)이면 두 발 문장.
// 서 있는 판다(생긴 그대로)에 네 발 걷기 문장이 들어가면, 서 있던 몸이 네 발로 엎드리며 1:1 화면보다 길어져 잘림
// ---------------------------------------------------------------- 움직임 기준(두 발/네 발과 기본 자세를 먼저 정해야 모든 동작이 이어짐)
// 펫마다 { legs: two·four, pose: stand·sit, view: front·side }. 사람이 고르지 않은 칸은 캐릭터 그림을 보고 정함(네 발 = 옆모습이 가로로 긴 그림, 서 있기·정면).
// 모든 동작 문장이 이 기준을 따름: 두 발/네 발 문장 묶음을 고르고, 제자리 동작(쉬기·감정)엔 "이 자세로 시작해 이 자세로 끝난다"를 붙임.
const BASE_KEY = 'petStudio.base';
const baseAll = () => { try { const v = JSON.parse(localStorage.getItem(BASE_KEY) || '{}'); return v && typeof v === 'object' ? v : {}; } catch (e) { return {}; } };
const basePet = () => ($('pet-name').value || '').trim() || (ch.char && ch.char.job ? `#${ch.char.job}` : '');
function mfBase() {
  const saved = baseClean(baseAll()[basePet()]), cb = baseClean(ch.char && ch.char.base), own = { ...cb, ...saved };
  return { legs: own.legs || (ch.char && ch.char.body === 'two' ? 'two' : mfLooksFour() ? 'four' : 'two'), pose: own.pose || 'stand', view: own.view || 'front', own };
}
// 기준이 없던 펫(복댕이·바오바오·냥키 등): 그림을 보고 한 번 정해 저장(묶음에도 실림). 걷기 그림이나 캐릭터 그림이 올라온 뒤에만 — 아직 못 본 채로 못 박지 않음
function baseFix() {
  const key = basePet(); if (!key) return;
  const b = mfBase(); if (b.own.legs) return;
  const wk = st.motions.walk; if (!(wk && !wk.ph) && !ch.char) return;
  const all = baseAll(); all[key] = { ...all[key], legs: b.legs, pose: b.pose, view: b.view, auto: 1 };
  try { localStorage.setItem(BASE_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  charPut(key, 'base', all[key]);
}
function baseSet(k, v) {
  const all = baseAll(), key = basePet(); if (!key) return;
  all[key] = Object.assign({}, all[key], { [k]: v }); delete all[key].auto;
  try { localStorage.setItem(BASE_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  charPut(key, 'base', all[key]);
  st.rev++; refresh(); renderMf();
}
function renderBase() {
  baseFix(); planFix();
  const b = mfBase(), sv = baseAll()[basePet()] || {};
  for (const seg of $('base').querySelectorAll('.seg')) for (const x of seg.children) { x.setAttribute('aria-pressed', String(b[seg.dataset.k] === x.dataset.v)); x.disabled = seg.dataset.k === 'pose' && !LEGGED.has(b.legs); }
  $('base-now').textContent = baseKo(b);
  $('base-edit').setAttribute('aria-expanded', String($('base').classList.contains('open')));
  $('base-note').textContent = `${sv.auto || !b.own.legs ? tl('캐릭터 그림을 보고 정했어요.') : tl('캐릭터를 만들 때 정한 기준이에요.')} ${tl("모든 동작이 이 기준으로 만들어져요 — 바꾸면 그 뒤에 만드는 동작부터 따르고, 이미 만든 동작엔 '기준 다름' 표시만 붙어요(다시 만들기는 직접).")}${b.view === 'side' ? ' ' + tl('옆모습 기준은 쉬기·감정 동작도 옆을 본 채로 만들어요.') : ''}`;
  $('base').title = $('base-note').textContent.trim();
}
// 제자리 동작(쉬기·감정)에 붙는 기준 자세 문장. 걷기·돌아서기·벽·날기·떨어짐·폴짝·착지·잠은 그 동작의 자세가 따로 있어 안 붙음
const BASE_FREE = new Set(['walk', 'turn', 'climb', 'cling', 'wallplay', 'fly', 'fall', 'jump', 'land', 'sleep']);
function mfBaseLine(id, x) {
  if (BASE_FREE.has(id)) return '';
  const b = mfBase(), four = b.legs === 'four';
  x = x || (BY[id] && BY[id].extra ? BY[id].x : null);
  if (x) { // 더한 동작: 시작 그림 방향 그대로, 기준 자세로 시작해 끝나고 그 사이엔 적은 동작대로
    const side = x.view === 'side' && !!chSidePic(), view = side ? MF_SIDE90 : 'facing the viewer';
    const pose = !LEGGED.has(b.legs) ? `rests on the floor ${b.legs === 'wheel' || b.legs === 'wing' ? 'on its wheels' : b.legs === 'other' ? 'in its normal resting shape' : 'on its own base, with no legs or feet'}`
      : b.pose === 'sit' ? (four ? 'sits on the floor on its haunches like a sitting cat or dog, front paws on the floor' : 'sits on the floor') : (four ? 'stands on all four legs' : 'stands upright on its two legs');
    return ` Base pose: the character ${pose}, ${view}, exactly like the first frame. The clip starts in this base pose and ends in exactly this base pose; in between it does the action described above, moving its body only as that action needs${LEGGED.has(b.legs) ? '' : (b.legs === 'other' ? ' and keeping its body shape' : ' and never growing legs, feet, arms or hands')}.`;
  }
  if (!LEGGED.has(b.legs)) return ` Base pose: the character rests on the floor ${b.legs === 'wheel' || b.legs === 'wing' ? 'on its wheels' : b.legs === 'other' ? 'in its normal resting shape' : 'on its own base, with no legs or feet'}, ${b.view === 'side' && chSidePic() ? MF_SIDE90 : 'facing the viewer'}. The clip starts in exactly this base pose, the character ${b.legs === 'other' ? 'keeps its body shape' : 'never grows legs, feet, arms or hands'} and never turns away, and the clip ends in exactly this base pose.`;
  const pose = b.pose === 'sit' ? (four ? 'sits on the floor on its haunches like a sitting cat or dog, front paws on the floor' : 'sits on the floor') : (four ? 'stands on all four legs' : 'stands upright on its two legs');
  const view = b.view === 'side' && chSidePic() ? MF_SIDE90 : 'facing the viewer'; // 옆 그림이 없으면 앞모습 그림이 가니 문장도 정면(그림과 문장이 싸우면 비스듬히 나옴)
  return ` Base pose: the character ${pose}, ${view}. The clip starts in exactly this base pose, the character stays in this base pose while it acts (${b.pose === 'sit' ? 'it never stands up' : 'it never sits or lies down'} and never turns away), and the clip ends in exactly this base pose.`;
}
// 앉아 있기 기준이면 동작 문장의 "서서"를 "앉아서"로
const mfPoseText = t => mfBase().pose === 'sit' && LEGGED.has(mfBase().legs) ? t.replace(/It stands in place on all four legs/g, 'It sits in place').replace(/It stands in place/g, 'It sits in place') : t;
// 이미 만든 동작이 움직임 기준(두 발/네 발)과 달라 보이는지 — 표시만 함(다시 만들기는 크레딧이 드니 사람이. 예: 기준은 네 발인데 돌아서기는 두 발로 선 판다)
// 몸이 뚜렷이 세로로 길면 두 발로 선 모습, 뚜렷이 가로로 길면 네 발. 눕거나 매달리거나 나는 동작은 재지 않음
const BASE_FREE_SHAPE = new Set(['sleep', 'climb', 'cling', 'wallplay', 'fly', 'fall', 'land', 'jump']);
const baseOffMem = new WeakMap();
function baseOff(id) {
  const m = st.motions[id]; if (!m || m.ph || !m.frames || !m.frames.length || BASE_FREE_SHAPE.has(id)) return '';
  const f = m.frames[m.still || 0] || m.frames[0]; let r = baseOffMem.get(f);
  if (r === undefined) { r = 0; try { const b = bboxOf(f); if (b && b.w > 0 && b.h > 0) r = b.w / b.h; } catch (e) { /* 못 재면 표시 안 함 */ } baseOffMem.set(f, r); }
  const base = mfBase(), L = mf.lists && mf.lists.map && mf.lists.map.get(id), x = m.job && L ? L.find(x => x.j && x.j.id === m.job) : null;
  const tag = x && /기준 (두 발|네 발|발 없음|바퀴|날개|기타)/.exec(x.j.prompt || ''), made = tag ? { '두 발': 'two', '네 발': 'four', '발 없음': 'none', '바퀴': 'wheel', '날개': 'wing', '기타': 'other' }[tag[1]] : '';
  if (made) return made === base.legs ? '' : tl("이 동작은 '{made}' 기준으로 만든 영상이에요. 지금 기준은 '{now}' — 맞추려면 다시 만들어야 해요(크레딧이 들어요).", { made: tl(BASE_KO[made]), now: tl(BASE_KO[base.legs]) });
  if (!LEGGED.has(base.legs)) return tl("지금 기준은 '{now}'인데 이 동작은 그 전에 발 있는 몸으로 만든 영상이에요. 맞추려면 다시 만들어야 해요(크레딧이 들어요).", { now: tl(BASE_KO[base.legs]) }); // 이름표 없는 예전 영상은 모두 발 있는 몸
  if (!r) return '';
  if (base.legs === 'four' && r < 0.72) return tl('움직임 기준은 네 발인데 이 동작은 두 발로 선 모습으로 보여요. 기준에 맞추려면 다시 만들어야 해요(크레딧이 들어요).');
  if (base.legs === 'two' && r > 1.4) return tl('움직임 기준은 두 발인데 이 동작은 네 발(엎드린) 모습으로 보여요. 기준에 맞추려면 다시 만들어야 해요(크레딧이 들어요).');
  return '';
}
const mfLooksFour = () => {
  // 이미 만든 걷기가 있으면 그 그림이 가장 확실함(옆으로 걷는 몸이 가로로 길면 네 발)
  const wk = st.motions.walk;
  if (wk && !wk.ph && wk.frames && wk.frames[0]) { try { const b = bboxOf(wk.frames[wk.still || 0] || wk.frames[0]); if (b && b.w > 0 && b.h > 0) return b.w >= b.h * 0.85; } catch (e) { /* 캐릭터 그림으로 */ } }
  const c = ch.char;
  if (!c || c.body === 'two') return false;
  if (c.quadOf !== c.side) { // 옆모습을 뒤집거나 바꾸면 다시 잼
    let q = true;
    try { const b = bboxOf(c.side || c.front); if (b && b.w > 0 && b.h > 0) q = b.w >= b.h * 0.85; } catch (e) { /* 못 재면 예전처럼 네 발 */ }
    c.quad = q; c.quadOf = c.side;
  }
  return c.quad;
};
// 몸마다 직접 만드는 '골라 넣기' 칸(바퀴: 벽에서 놀기 = 경사로) — 나머지 몸은 예전처럼 골라 넣음
const MF_OWN = { wheel: new Set(['wallplay']) };
const pickOn = m => !!(m && m.pick) && !(MF_OWN[mfBase().legs] && MF_OWN[mfBase().legs].has(m.id));
// 효과(자동차 펫: 쉬기에 부스터 불꽃, 날기에 청록 불꽃 덩어리, 걷기에 라이트 빛줄기 — 초록 바탕과 섞여 누끼가 지저분했고 실제 차엔 없는 것):
// 그 칸 동작만, 실제 대상에 없는 효과는 지어내지 않고, 빛은 몸에 붙은 작은 불빛만. 캐릭터에 초록이 없으면 초록·청록빛도 금지(바탕과 같이 빠짐)
const mfFx = () => ' It does only this one action. Apart from what this action describes, it never adds effects the real character does not have: no fire, flames, rocket flames, light beams, glowing aura, glow halo, lens flare, smoke clouds, dust clouds, speed lines, motion trails, ground shadow or pool of light on the floor. Lights that are part of its body may switch on and off, but their light stays on the body and never spills onto the background.' + (mfClean() ? ' Nothing in the clip is green, teal or cyan except the background.' : '');
const MF_NEGFX = ', fire, flames, rocket flame, exhaust flame, light beam, glowing aura, glow halo, lens flare, light spilling onto the background, smoke cloud, dust cloud, ground shadow, pool of light on the floor';
const mfNegFx = () => MF_NEGFX + (mfClean() ? ', green light, teal glow, cyan glow' : '');
// 부정 문장 = MF_NEG(크기·화면 — 늘) + 몸 + 눈 + 효과. 그 칸 문장이 일부러 부르는 것(가스 puff → smoke, 경사로 ramp → new objects, 하트 …)은 부정에서 빼 서로 싸우지 않게
// 옆모습으로 만드는 동작인지 — 늘 옆인 동작, 옆으로 정한 더한 동작, 옆모습 기준의 제자리 동작(mfBaseLine 과 같은 판단)
function mfSideView(id, x) {
  if (MF_SIDE_IDS.has(id)) return true;
  x = x || (BY[id] && BY[id].extra ? BY[id].x : null);
  if (x) return x.view === 'side' && !!chSidePic();
  return !BASE_FREE.has(id) && mfBase().view === 'side' && !!chSidePic();
}
function mfNeg(act, body, side) {
  const t = act[1] || '', drop = [];
  if (/\b(gas|smoke|steam|puffs?)\b/i.test(t)) drop.push('smoke cloud');
  if (/\bdust\b/i.test(t)) drop.push('dust cloud');
  if (/\b(ramp|laptop|hearts?)\b/i.test(t)) drop.push('new objects');
  if (/\b(fire|flames?)\b/i.test(t) && !/never fire/i.test(t)) drop.push('fire', 'flames', 'rocket flame', 'exhaust flame');
  const all = (MF_NEG + body.neg + (act[2] != null ? act[2] : MF_EYES) + mfNegFx() + (side ? MF_NEG_SIDE : '')).split(', ');
  return all.filter(w => !drop.includes(w)).join(', ');
}
// 더한 감정·행동 문장: AI 가 단계별로 쓴 영어(en)를 그대로, 끝에 화면 자리 한 줄.
// en 이 없으면(한국어만) 그 설명을 그대로 넣음. act[0] = 일 이름에 붙는 한국어(줄바꿈은 " / ")
function extraAct(x) {
  const ko = String(x.what || x.ko || '').replace(/\s*\n+\s*/g, ' / ').trim(), en = String(x.en || '').trim();
  return [ko, en ? `${en.replace(/[.\s]+$/, '')}. It does all of this in place in the center of the frame.` : `The owner added this action for this character: "${ko}". It performs it in place, staying in the center of the frame, in a way that fits what this character is.`, null];
}
// 몸이 어디로 어떻게 놓이는지가 중요한 칸 — 표 문장(방향·자리·크기)을 먼저 두고 AI 가 정한 "이 대상다운 방식"을 뒤에 붙임(AI 한 줄이 표 문장을 갈아 끼워 방향이 사라졌음)
const MF_GEO = new Set(['walk', 'turn', 'climb', 'cling', 'wallplay', 'fly', 'fall', 'jump', 'land']);
let mfTry = null; // 설명 고치기 창의 미리 보기(56-game baseFull): 저장 전 { id, ko, en } 를 잠깐 이 칸 표현으로
const mfAct = id => {
  if (BY[id] && BY[id].extra) return extraAct(BY[id].x); // 사람이 더한 감정·행동
  const a = (MF_BODY[mfBase().legs] || MF_BODY.two).act[id] || ['만든 영상에서 골라 넣는 동작', '', ''], p = mfPlan(), o = mfTry && mfTry.id === id ? mfTry : p && p.acts[id];
  if (!o) return [a[0], mfPoseText(a[1]), a[2]];
  if (o.en && MF_GEO.has(id) && a[1]) return [o.ko, `${mfPoseText(a[1])} This character's own way of doing it: ${o.en.replace(/[.\s]+$/, '')}.`, a[2]];
  // AI 가 정한 영어 문장이 있으면 그것, 사람이 한국어로만 고쳤으면 기본 문장 + 그 설명. 벽 동작은 화면 안 자리 문장을 늘 붙임
  const wall = (id === 'climb' || id === 'cling') && !/Its whole body/.test(o.en) ? ' ' + (LEGGED.has(mfBase().legs) ? mfFrameTail(MF_ACT[id]) : mfFrameTail(MF_ACT[id]).replace(', from the tips of its ears to the end of its tail,', '')) : '';
  return [o.ko, o.en ? `${o.en.replace(/[.\s]+$/, '')}.${wall || ' It stays in place in the center of the frame.'}` : `${mfPoseText(a[1])} The owner describes how this character does this action: "${o.ko}". Perform it that way, in a way that fits what this character is.`, a[2]];
};
// 실사 캐릭터면 동작 영상도 "cute … character" 대신 실사로(만화로 바뀌지 않게)
const mfHead = legs => {
  const s = (MF_BODY[legs] || MF_BODY.two).head;
  // 몸 모양 글(AI·사람) — 기타 몸은 이것이 곧 몸 기준. 링크·그림에서 읽은 실제 특징(traits)도 늘.
  // "어떻게 움직이나(moves)"는 넣지 않음 — 칸마다 그 칸 문장만(쉬기에도 "부스터로 난다"가 붙어 쉬는 차가 떠서 불꽃을 뿜음)
  const p = mfPlan(), shape = (p && p.shape ? ` The character is ${p.shape.replace(/[.\s]+$/, '')}.` : '') + planLine(p, 'traits', 'Its real details (keep them, and use its real parts when it acts)');
  return (ch.char && ch.char.style === 'real' ? s.replace(/^A cute (animal |legless )?character/, (m, a) => a === 'animal ' ? 'A photorealistic real animal' : a ? 'A photorealistic legless object' : 'A photorealistic character') : s) + shape + mfFx();
};
// 모델이 받는 칸만, 그 칸이 고를 수 있는 값 중 원하는 것 — want = { 칸 이름: [원하는 값 차례로] }
function fieldParams(fields, want) {
  const out = {};
  for (const f of fields || []) {
    const w = want[f.name];
    if (!w) continue;
    const vals = Array.isArray(f.values) ? f.values : [];
    for (const x of w) {
      if (vals.length) { const i = vals.map(String).indexOf(String(x)); if (i >= 0) { out[f.name] = vals[i]; break; } }
      else if (typeof f.min === 'number' && typeof f.max === 'number' && Number(x) >= f.min && Number(x) <= f.max) { out[f.name] = Number(x); break; }
    }
  }
  return out;
}
const mfWait = ms => new Promise(ok => setTimeout(ok, ms));
// 만드는 중 표시는 그 펫에서만 — 일은 동작 이름으로만 기억해 다른 펫의 같은 동작에도 떴음
const mfBusy = id => { const j = mf.jobs[id]; return !!(j && j.busy && (j.pet === undefined || j.pet === ($('pet-name').value || '').trim())); };
const mfAgo = t0 => { const s = Math.round((Date.now() - t0) / 1000); return s < 60 ? tl('{s}초', { s }) : tl('{m}분 {s}초', { m: Math.floor(s / 60), s: s % 60 }); };

// 답을 기다리는 요청 수(mfApi.n) — 앱이 창을 내려놓아도 되는지 볼 때 씀(90-main appFree)
async function mfApi(path, opts) { mfApi.n = (mfApi.n || 0) + 1; try { return await mfCall(path, opts); } finally { mfApi.n--; } }
async function mfCall(path, opts = {}) {
  const init = { credentials: 'same-origin', cache: 'no-store', method: opts.json !== undefined || opts.body !== undefined ? 'POST' : 'GET', headers: {} };
  if (opts.json !== undefined) { init.headers['Content-Type'] = 'application/json'; init.body = JSON.stringify(opts.json); }
  else if (opts.body !== undefined) { init.headers['Content-Type'] = 'application/octet-stream'; init.body = opts.body instanceof Blob ? await opts.body.arrayBuffer() : opts.body; } // 맥 웹킷은 앱 전용 주소로 보내는 Blob 몸통을 비워서 넘김
  let r;
  try { r = await fetch(path, init); } catch (e) { throw new Error(tl('인터넷 연결을 확인해 주세요')); }
  let d = null;
  try { d = await r.json(); } catch (e) { /* JSON 아님 */ }
  if (!r.ok || !d) throw Object.assign(new Error((d && d.error) || tl('앱이 답하지 않았어요({status})', { status: r.status })), { status: r.status });
  return d;
}
// 앱 안이면 만들기 칸을 보이고 쓸 수 있는 AI 를 확인
async function mfInit() {
  try { await mfApi(`${MF}api/me`); } catch (e) {
    localStorage.removeItem(BOOT_KEY);
    wiz.boot = false; refresh();
    ch.note = tl('사진·스케치로 캐릭터 만들기는 여기서 쓰지 않아요.');
    renderCh();
    return;
  }
  ch.note = '';
  await appPetsLoad(); // 이 PC 에 깔린 펫 목록을 먼저
  await memLoad(); // 크기·자리·고른 영상 기억을 먼저 읽음 — 펫을 열거나 아이콘펫에 다시 넣기 전에
  mf.on = true; ch.on = true;
  renderMf(); renderCh(); hfLeft();
  localStorage.setItem(BOOT_KEY, '1'); wiz.boot = false;
  petsLoad(); // 확인 요청(모델·견적)을 기다리지 않고 바로
  agOptLoad(); // 에이전트 창에서 고를 AI
  await chCheck();
  chRestore();
}
// 만들 모델: 사람이 고른 것을 이 브라우저에 기억하고, 고른 적이 없으면 추천 모델
const ENG_KEY = 'petStudio.eng';
function engMemo() { try { return JSON.parse(localStorage.getItem(ENG_KEY) || '{}') || {}; } catch (e) { return {}; } }
function engSave(k, v) { try { localStorage.setItem(ENG_KEY, JSON.stringify({ ...engMemo(), [k]: v })); } catch (e) { /* 기억만 못 함 */ } }
async function mfSetEng(id) {
  mf.eng = id; mf.hfFields = null; mf.hfFieldList = [];
  renderMf();
  try { // 이 힉스필드 모델이 가진 설정 칸(비율·길이·화질·부정 문장)만 보냄
    const d = await mfApi(`${MF}api/models/${encodeURIComponent(id)}`);
    if (mf.eng === id) { mf.hfFieldList = d.fields || []; mf.hfFields = new Set(mf.hfFieldList.map(f => f.name)); }
  } catch (err) { if (mf.eng === id) mf.note = err.message; }
  renderMf();
}
function mfEngDefault() {
  const has = v => mf.hfVideo.some(m => m.id === v), want = engMemo().mf;
  if (mf.eng && !has(mf.eng)) mf.eng = ''; // 연결이 끊겨 목록에서 빠진 모델
  if (has(want)) { if (want !== mf.eng) mfSetEng(want); return; }
  const rec = recOf('video', mf.hfVideo) || (mf.hfVideo[0] || {}).id;
  if (rec && !mf.eng) mfSetEng(rec);
}
// [영상 AI 다시 확인]
async function mfCheck() { mf.why = ''; renderMf(); await chCheck(); }
// 시작 그림 자리: 이 동작 정지 칸 · 쉬기 정지 칸 · 올린 사진
function mfSource(kind = mf.src) {
  if (kind === 'char') return ch.char ? chView(st.sel) : null;
  if (kind === 'photo') return mf.photo;
  const m = st.motions[kind === 'idle' ? 'idle' : st.sel];
  return m ? m.frames[m.still] || m.frames[0] : null;
}
function bboxOf(c, thr = 40) {
  if (c.box !== undefined && thr === 40) return c.box; // 일꾼이 이미 잰 칸(빠른 길)
  const w = c.width, h = c.height, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, w, h).data;
  let x0 = w, y0 = h, x1 = -1, y1 = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > thr) {
    if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
  }
  return x1 < 0 ? null : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}
// 640×640 초록 바탕, 캐릭터 키 300점(너비는 400점 안), 발 y=500, 가로 가운데. 이름에 "키NNN"이 없는 예전 영상은 키 400·발 592
const MF_WALL = new Set(['climb', 'cling', 'wallplay']), WALL_MARK = ' · 세로 맞춤'; // 벽 동작: 몸을 세우면 길어져 화면 밖으로 나감 → 시작 그림을 가장 긴 쪽 400 으로
const mfViews = () => (ch.char ? [ch.char.front, ch.char.side].filter(Boolean) : []);
// 바퀴·날개 몸의 벽 동작: 옆모습을 앞이 위로 가게 돌려 시작(차가 벽을 타면 옆모습이 그대로 90° 선 꼴 — 영상 모델에 돌리라고만 하면
// 앞모습으로 시작하거나 바퀴가 왼쪽 벽에 붙음). 앞(오른쪽)이 위, 바퀴(아래)가 오른쪽 벽, 지붕이 왼쪽. 움직임은 그 동작 영상으로 따로 만듦
const mfRot = (id, src) => (id === 'climb' || id === 'cling') && (mfBase().legs === 'wheel' || mfBase().legs === 'wing') && !!ch.char && src === ch.char.side;
function mfStart(src, id) {
  const b0 = bboxOf(src) || { x: 0, y: 0, w: src.width, h: src.height }, rot = mfRot(id, src);
  let pic = src, b = b0;
  if (rot) { // 반시계 90°
    const r = canvas(b0.h, b0.w), rg = r.getContext('2d');
    rg.translate(0, b0.w); rg.rotate(-Math.PI / 2); rg.drawImage(src, b0.x, b0.y, b0.w, b0.h, 0, 0, b0.w, b0.h);
    pic = r; b = { x: 0, y: 0, w: b0.h, h: b0.w };
  }
  const c = canvas(640, 640), g = c.getContext('2d');
  g.fillStyle = '#00FF00'; g.fillRect(0, 0, 640, 640);
  // 여백(움직임이 커도 잘리지 않게): 판(영상 크기)은 모델이 정해 못 키우니 캐릭터를 작게 넣음 —
  // 키 300(너비 400 안)·발 y 500 → 위로 200점(몸의 2/3), 아래 140점, 옆 120점씩 빔. 벽 동작은 세우면 길어지니 가장 긴 쪽 300·발 y 480.
  // 크기는 앱이 vscale 로 맞추고, 초록은 어차피 빼니 작게 넣어도 손해가 없음(칸은 높이 256)
  const wall = MF_WALL.has(id), kn = Math.min(300 / b.h, 400 / b.w);
  // 우리가 세워 넣은 벽 그림(rot)은 이미 선 꼴이라 더 길어지지 않음 → 긴 쪽 360·위아래 가운데(300 이면 차가 80점 남짓으로 가늘어 앱에서 2.4배 키우면 흐림)
  const k = rot ? Math.min(360 / b.h, 300 / b.w) : wall ? Math.min(kn, 300 / Math.max(b.w, b.h)) : kn, w = b.w * k, h = b.h * k;
  g.imageSmoothingQuality = 'high';
  g.drawImage(pic, b.x, b.y, b.w, b.h, 320 - w / 2, rot ? 320 - h / 2 : (wall ? 480 : 500) - h, w, h);
  // 이름에 적을 키: 벽 동작은 작게 넣은 키가 아니라 "보통 꼴로 넣었으면 됐을 키" — 그래야 작게 넣은 만큼 앱이 도로 키워 서 있는 펫과 같은 배율로 그림
  c.bodyH = Math.round(b.h * kn); c.rot = rot; c.aspect = b.w / b.h;
  return c;
}
// 같은 배율 — 앞모습 기준(자동차 펫: 앞모습은 문이 열려 키에 맞춰 키 300, 옆모습은 차가 길어 너비 400 에 맞춰 키 107 로 넣어, 앱에서 옆 동작이
// 앞 동작보다 작게 그려졌음 — 이 셈으로 나오는 값은 약 1.5). 시작 그림은 디테일을 위해 그림마다 크게 넣고,
// 그 영상의 배율 값(vs)만 "이 그림을 앞모습과 같은 배율로 넣었으면 됐을 키 ÷ 실제로 넣은 키"만큼 고침(무료, 다시 만들지 않음). 앞모습에서 시작한 동작은 1.
// 이름의 "키NNN"이 그 동작 캐릭터 그림(옆·돌림)을 넣은 키와 맞을 때만 — 사진·다른 그림에서 시작한 영상은 그대로
function mfWorldFix(id, prompt) {
  if (!prompt || !ch.char || !ch.char.front) return 1;
  const key = /· 키(\d+)/.exec(prompt), v = chView(id); if (!key || !v || v === ch.char.front) return 1;
  const rot = / · 돌림/.test(prompt), b = bboxOf(v) || { w: v.width, h: v.height }, vert = rot ? b.w : b.h, horiz = rot ? b.h : b.w;
  if (Math.abs(vert * Math.min(300 / vert, 400 / horiz) - +key[1]) > 2) return 1;
  const f = bboxOf(ch.char.front) || { w: ch.char.front.width, h: ch.char.front.height }, kf = Math.min(300 / f.h, 400 / f.w);
  const wf = +key[1] / (vert * kf);
  return Math.abs(wf - 1) < 0.02 ? 1 : wf;
}
// 첫 장면이 시작 그림과 같은 모양인지 견줄 값(가로÷세로) — 새 영상은 만들 때 시작 그림에서, 불러온 영상은 그 동작의 캐릭터 그림에서
function mfStartAspect(id, prompt) {
  const v = chView(id); if (!v || (prompt && !/· 키\d+/.test(prompt))) return 0;
  const b = bboxOf(v) || { w: v.width, h: v.height };
  return / · 돌림/.test(prompt || '') ? b.h / b.w : b.w / b.h;
}
// 캐릭터 그림에 초록이 거의 없는지(몸의 2% 아래) — 그러면 영상에서 초록 기운이 있는 곳(그늘·빛 섞임)은 모두 바탕으로 봄(keyBg clean). 초록 캐릭터(개구리·화초)는 예전 그대로
const cleanMem = new WeakMap();
function keyClean(src) {
  if (!src) return false;
  let v = cleanMem.get(src); if (v !== undefined) return v;
  const k = Math.min(1, 200 / Math.max(src.width, src.height)), c = canvas(Math.max(1, Math.round(src.width * k)), Math.max(1, Math.round(src.height * k))), g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(src, 0, 0, c.width, c.height);
  const d = g.getImageData(0, 0, c.width, c.height).data; let body = 0, green = 0;
  for (let i = 0; i < d.length; i += 4) { if (d[i + 3] < 128) continue; body++; const gn = d[i + 1] - Math.max(d[i], d[i + 2]); if (gn > 24 && gn > d[i + 1] * 0.2) green++; }
  v = body > 50 && green <= body * 0.02; cleanMem.set(src, v); return v;
}
const mfClean = () => mfViews().length > 0 && mfViews().every(keyClean);
// 바탕이 있는 사진: 가장자리에서 이어진, 네 모서리 색과 비슷한 곳만 지움(캐릭터 안쪽 같은 색은 그대로)
function cutBg(c) {
  const w = c.width, h = c.height, g = c.getContext('2d', { willReadFrequently: true }), img = g.getImageData(0, 0, w, h), p = img.data;
  const corners = [0, w - 1, (h - 1) * w, h * w - 1].map(i => [p[i * 4], p[i * 4 + 1], p[i * 4 + 2]]);
  const near = i => corners.some(([r, gg, b]) => Math.max(Math.abs(p[i * 4] - r), Math.abs(p[i * 4 + 1] - gg), Math.abs(p[i * 4 + 2] - b)) <= 40);
  const seen = new Uint8Array(w * h), stack = [];
  for (let x = 0; x < w; x++) stack.push(x, (h - 1) * w + x);
  for (let y = 0; y < h; y++) stack.push(y * w, y * w + w - 1);
  let n = 0;
  while (stack.length) {
    const i = stack.pop();
    if (seen[i]) continue;
    seen[i] = 1;
    if (!near(i)) continue;
    p[i * 4 + 3] = 0; n++;
    const x = i % w;
    if (x > 0) stack.push(i - 1);
    if (x < w - 1) stack.push(i + 1);
    if (i >= w) stack.push(i - w);
    if (i < w * (h - 1)) stack.push(i + w);
  }
  g.putImageData(img, 0, 0);
  return n;
}
async function mfPhoto(file) {
  try {
    const img = await loadImg(file);
    const k = Math.min(1, 1024 / Math.max(img.naturalWidth, img.naturalHeight));
    const c = canvas(img.naturalWidth * k, img.naturalHeight * k);
    c.getContext('2d', { willReadFrequently: true }).drawImage(img, 0, 0, c.width, c.height);
    const cut = transparent(c) ? 0 : cutBg(c);
    if (!bboxOf(c)) throw new Error(tl('사진에서 캐릭터를 찾지 못했어요'));
    mf.photo = c; mf.pick = 'photo';
    mf.note = cut ? tl('사진 바탕을 지웠어요 — 왼쪽 작은 그림에 캐릭터만 남았는지 봐 주세요') : '';
  } catch (e) { mf.note = e.message || tl('사진을 못 읽었어요'); }
  renderMf();
}
// 초록 빼기(ffmpeg chromakey 와 같은 셈: 색 차이 0.2 부터 0.1 폭으로 흐려짐) + 가장자리 초록 번짐 빼기
function keyGreen(c) {
  const g = c.getContext('2d', { willReadFrequently: true }), img = g.getImageData(0, 0, c.width, c.height), p = img.data;
  for (let i = 0; i < p.length; i += 4) {
    const r = p[i], gg = p[i + 1], b = p[i + 2];
    const du = -0.169 * r - 0.331 * gg + 0.5 * b + 84.4, dv = 0.5 * r - 0.419 * gg - 0.081 * b + 106.8;
    let a = (Math.sqrt((du * du + dv * dv) / 130050) - 0.2) / 0.1;
    a = a < 0 ? 0 : a > 1 ? 1 : a;
    if (a < 1) { const m = Math.max(r, b); if (gg > m) p[i + 1] = m; }
    p[i + 3] = a < 0.16 ? 0 : Math.round(a * 255);
  }
  g.putImageData(img, 0, 0);
  return c;
}
// 영상 → 초당 16장(되풀이 영상은 끝 장면이 첫 장면과 같아 뺌)
// 바탕 진하기: 테두리 점들의 (G − max(R,B)) ÷ max(G,60) 가운데 값 — 순수 초록 1, 0.9 아래면 탁해서 털 끝이 지저분해짐
function bgPure(c) {
  const w = c.width, h = c.height, p = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, w, h).data, v = [];
  const at = (x, y) => { const i = (y * w + x) * 4; v.push((p[i + 1] - Math.max(p[i], p[i + 2])) / Math.max(p[i + 1], 60)); };
  for (let x = 0; x < w; x += 4) { at(x, 0); at(x, 1); } // 위 끝(아래·옆은 몸이 닿을 수 있어 위와 양옆 위쪽만)
  for (let y = 0; y < h * 0.5; y += 4) { at(0, y); at(w - 1, y); }
  v.sort((a, b) => a - b);
  return v.length ? v[v.length >> 1] : 1;
}
