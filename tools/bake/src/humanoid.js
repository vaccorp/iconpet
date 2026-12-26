// 사람형 뼈 이름 맞추기 — 뼈 이름이 달라도(Mixamo·Meshy·Rigify(Quaternius)·Unreal·RobotExpressive) 같은 자리의 뼈를 찾는다.
// 힉스필드 Meshy 자동 뼈대는 Mixamo 식 사람형이라 이 이름표의 기준(표준 이름)을 Mixamo 이름으로 둔다.
//   canon('mixamorig:LeftArm') = canon('mixamorigLeftArm') = canon('DEF-upper_armL') = canon('upperarm_l') = 'LeftArm'

/** 표준 이름(Mixamo, 앞붙이 없음) → 다른 이름들(소문자·_ . - 공백 뺌) */
const ALIAS = {
  Hips: ['hips', 'pelvis'],
  Neck: ['neck', 'neck01'],
  Head: ['head'],
  LeftShoulder: ['leftshoulder', 'shoulderl', 'claviclel'],
  LeftArm: ['leftarm', 'upperarml', 'leftupperarm'],
  LeftForeArm: ['leftforearm', 'forearml', 'lowerarml', 'leftlowerarm'],
  LeftHand: ['lefthand', 'handl'],
  RightShoulder: ['rightshoulder', 'shoulderr', 'clavicler'],
  RightArm: ['rightarm', 'upperarmr', 'rightupperarm'],
  RightForeArm: ['rightforearm', 'forearmr', 'lowerarmr', 'rightlowerarm'],
  RightHand: ['righthand', 'handr'],
  LeftUpLeg: ['leftupleg', 'thighl', 'upperlegl', 'leftupperleg'],
  LeftLeg: ['leftleg', 'shinl', 'calfl', 'lowerlegl', 'leftlowerleg'],
  LeftFoot: ['leftfoot', 'footl'],
  LeftToeBase: ['lefttoebase', 'toel', 'balll', 'lefttoes'],
  RightUpLeg: ['rightupleg', 'thighr', 'upperlegr', 'rightupperleg'],
  RightLeg: ['rightleg', 'shinr', 'calfr', 'lowerlegr', 'rightlowerleg'],
  RightFoot: ['rightfoot', 'footr'],
  RightToeBase: ['righttoebase', 'toer', 'ballr', 'righttoes'],
};
// 손가락: Mixamo LeftHandIndex1~3 ↔ Rigify f_index01L~03L
for (const [side, s] of [['Left', 'l'], ['Right', 'r']]) {
  for (const [mx, rg] of [['Thumb', 'thumb'], ['Index', 'findex'], ['Middle', 'fmiddle'], ['Ring', 'fring'], ['Pinky', 'fpinky']]) {
    for (let i = 1; i <= 3; i++) ALIAS[`${side}Hand${mx}${i}`] = [`${rg}0${i}${s}`];
  }
}
const LOOKUP = new Map();
for (const [c, list] of Object.entries(ALIAS)) {
  LOOKUP.set(c.toLowerCase(), c);
  for (const a of list) LOOKUP.set(a, c);
}

/** 뼈 이름에서 앞붙이(mixamorig:·mixamorig1_·DEF-·Armature|)를 떼고 소문자·기호 뺌 */
export function plain(name) {
  return String(name)
    .replace(/^.*[|:]/, '')
    .replace(/^mixamorig\d*_?/i, '')
    .replace(/^(def|org|mch)[-_.]/i, '')
    .replace(/[\s_.\-]/g, '')
    .toLowerCase();
}

/** 뼈 이름 → 표준 이름(Mixamo) 또는 null */
export function canon(name) {
  return LOOKUP.get(plain(name)) || null;
}

/** 등뼈 무리(spine·spine01·spine_02·chest·upperchest): 번호 뜻이 도구마다 달라서(Unreal spine_01 = 첫째, Meshy Spine01 = 둘째) 이름 대신 엉덩이 → 목 순서로 정함 */
const SPINE = /^(spine\d*|chest|upperchest)$/;

/** 모델 안 뼈들 → Map(표준 이름 → 뼈). 같은 표준 이름이 둘이면 먼저 찾은 것(위쪽 뼈) */
export function boneMap(root) {
  const m = new Map();
  root.traverse(o => {
    if (!o.isBone) return;
    const c = canon(o.name);
    if (c && !m.has(c)) m.set(c, o);
  });
  // 등뼈: 목(없으면 머리)에서 엉덩이까지 올라가며 모아 아래부터 Spine·Spine1·Spine2(둘이면 Spine·Spine2 — 위쪽 등이 팔·목을 받치므로)
  const top = m.get('Neck') || m.get('Head'), hips = m.get('Hips');
  if (top && hips) {
    const chain = [];
    for (let b = top.parent; b && b !== hips; b = b.parent) if (b.isBone && SPINE.test(plain(b.name))) chain.unshift(b);
    if (chain.length) m.set('Spine', chain[0]);
    if (chain.length >= 3) m.set('Spine1', chain[Math.floor(chain.length / 2)]);
    if (chain.length >= 2) m.set('Spine2', chain[chain.length - 1]);
  }
  return m;
}

/** 뼈 방향을 재는 자식(앞에 있는 것부터, 없는 것은 건너뜀) — 쉬는 자세가 다른 두 뼈대(A자세 ↔ T자세)를 맞출 때 씀 */
export const CHILD = { Hips: ['Spine', 'Spine1', 'Spine2', 'Neck'], Spine: ['Spine1', 'Spine2', 'Neck'], Spine1: ['Spine2', 'Neck'], Spine2: ['Neck'], Neck: ['Head'] };
for (const s of ['Left', 'Right']) Object.assign(CHILD, {
  [s + 'Shoulder']: [s + 'Arm'], [s + 'Arm']: [s + 'ForeArm'], [s + 'ForeArm']: [s + 'Hand'],
  [s + 'UpLeg']: [s + 'Leg'], [s + 'Leg']: [s + 'Foot'], [s + 'Foot']: [s + 'ToeBase'],
});

/** 굽기 손잡이 역할(motions.js 가 쓰는 head·armL·armR·forearmR·legL·legR) → 표준 이름 */
export const ROLES = { head: 'Head', neck: 'Neck', armL: 'LeftArm', armR: 'RightArm', forearmL: 'LeftForeArm', forearmR: 'RightForeArm', legL: 'LeftUpLeg', legR: 'RightUpLeg', shinL: 'LeftLeg', shinR: 'RightLeg', hips: 'Hips' };
