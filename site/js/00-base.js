'use strict';
// 화면 글자 언어 — 앱이 내준 i18n.js 가 tl·tlDom 을 둠(index.html). 이 파일들만 따로 연 시험에선 원문 그대로.
// tl('한국어 원문', { 자리: 값 }) — 문구 모음은 저장소 ui/i18n.json 한 곳
if (typeof window.tl !== 'function') {
  window.tl = (s, v) => (s.indexOf('::') > 0 ? s.slice(s.indexOf('::') + 2) : s).replace(/\{[A-Za-z0-9_]+:s\}/g, '').replace(/\{([A-Za-z0-9_]+)\}/g, (m, k) => (v && k in v) ? String(v[k]) : (k.startsWith('j_') ? '' : m));
  window.tlDom = () => {};
}
tlDom(document.documentElement);
// ================================================================ 동작·감정 목록
// used: 앱이 이 동작 그림을 씀. 갈래 없음 — 꼭 있어야 하는 건 쉬기 하나, 없는 동작은 '없으면' 그림으로 대신.
// GROUPS 는 목록 차례만(이름은 화면에 안 보임)
const H = 256; // 모든 동작의 칸 높이
const GROUPS = [
  { id: 'base', name: '기본 움직임', motions: [
    { id: 'idle', ko: '쉬기', req: true, used: true, loop: true, fps: 16, when: '할 일 없을 때 늘', fallback: '— (꼭 있어야 함)', tip: '숨쉬기·눈 깜빡임 정도. 4~5초 되풀이' },
    { id: 'walk', ko: '걷기', used: true, loop: true, fps: 16, when: '바닥·창 위를 돌아다닐 때', fallback: '쉬기 그림으로 다님', tip: '오른쪽으로 걷는 한 걸음 주기. 제자리 걸음(앱이 옮김)' },
    { id: 'turn', ko: '돌아서기', used: true, loop: false, fps: 16, when: '걷다가 방향을 바꿀 때 1초쯤(도는 구간만 잘라 넣음)', fallback: '걷기', tip: '오른쪽→정면→왼쪽' },
  ] },
  { id: 'work', name: '일 상태', motions: [
    { id: 'think', ko: '생각', used: true, loop: true, fps: 16, when: 'AI 가 답을 생각하는 중', fallback: '쉬기', tip: '고개 갸웃·머리 위 생각' },
    { id: 'work', ko: '일하기', used: true, loop: true, fps: 16, when: 'AI 가 도구를 쓰며 일하는 중', fallback: '쉬기', tip: '타자·뚝딱뚝딱' },
    { id: 'sleep', ko: '잠', used: true, loop: true, fps: 16, when: '쉬는 시간·AI 연결이 없을 때', fallback: '쉬기', tip: '눈 감고 숨쉬기' },
  ] },
  { id: 'feel', name: '감정', motions: [
    { id: 'hello', ko: '반가움', used: true, loop: true, fps: 16, when: '처음 켰을 때·이름 불렀을 때·친구 만남', fallback: '쉬기', tip: '손 흔들기' },
    { id: 'cheer', ko: '기쁨', used: true, loop: true, fps: 16, when: '일을 다 했을 때·던져져 날 때', fallback: '쉬기', tip: '두 팔 들기. 넓어도 됨' },
    { id: 'sad', ko: '시무룩', used: true, loop: true, fps: 12, when: '일을 못 했을 때·찔렸을 때', fallback: '쉬기', tip: '고개 숙임. 한 장이어도 됨' },
    { id: 'look', ko: '쳐다보기', used: true, loop: true, fps: 12, when: '마우스를 올렸을 때·대화창을 열었을 때', fallback: '쉬기', tip: '화면 쪽을 봄. 한 장이어도 됨' },
  ] },
  { id: 'wall', name: '벽·놀이', motions: [
    { id: 'climb', ko: '벽 타기', used: true, loop: true, fps: 16, when: '화면 끝·창 옆을 기어오를 때', fallback: '벽을 안 탐', tip: '오른쪽 벽에 붙어 위로. 왼쪽은 앱이 뒤집음' },
    { id: 'cling', ko: '매달리기', used: true, loop: true, fps: 16, when: '벽 곁에서 집거나 놓을 때', fallback: '벽에 안 붙음', tip: '오른쪽 벽에 매달림' },
    // 벽에서 놀기: 새로 만들지 않고 벽 타기·매달리기로 만든 영상에서 골라 넣음(pick). 앱 0.9.9~
    { id: 'wallplay', ko: '벽에서 놀기', loop: true, fps: 16, when: '벽 곁에서 놀 때', fallback: '벽 타기', tip: '벽 타기·매달리기로 만든 영상에서 골라 넣어요', pick: ['climb', 'cling'] },
    { id: 'fly', ko: '날기', used: false, loop: true, fps: 16, when: '던져져 날 때', fallback: '기쁨', tip: '팔다리 벌리고 휙' },
  ] },
  { id: 'more', name: '감정', motions: [
    { id: 'surprised', ko: '놀람', loop: false, fps: 16, when: '갑자기 집혔을 때', fallback: '쳐다보기', tip: '눈 커지고 펄쩍' },
    { id: 'angry', ko: '화남', loop: true, fps: 16, when: '너무 많이 찔렸을 때', fallback: '시무룩', tip: '볼 부풀리기' },
    { id: 'love', ko: '좋아함', loop: true, fps: 16, when: '칭찬받았을 때', fallback: '기쁨', tip: '하트·볼 빨개짐' },
    { id: 'shy', ko: '부끄럼', loop: true, fps: 12, when: '쓰다듬었을 때', fallback: '반가움', tip: '얼굴 가리기' },
    { id: 'bored', ko: '심심', loop: true, fps: 12, when: '오래 말 안 걸 때', fallback: '쉬기', tip: '하품·발 구르기' },
    { id: 'ouch', ko: '아야', loop: false, fps: 16, when: '찌를 때마다', fallback: '시무룩', tip: '움찔' },
  ] },
  { id: 'play', name: '놀이', motions: [
    { id: 'jump', ko: '폴짝', loop: false, fps: 16, when: '마우스 쫓다 올려다볼 때 — 제자리 점프', fallback: '기쁨', tip: '제자리 점프(앱이 높이를 줌) — 옆으로 뛰기는 \'옆 점프\'' },
    { id: 'fall', ko: '떨어짐', loop: true, fps: 16, when: '벽·창에서 떨어질 때', fallback: '기쁨', tip: '허우적' },
    { id: 'land', ko: '착지', loop: false, fps: 16, when: '바닥에 내려앉을 때', fallback: '쉬기', tip: '쿵 하고 무릎 굽힘' },
    { id: 'dance', ko: '춤', loop: true, fps: 16, when: '음악이 들릴 때', fallback: '기쁨', tip: '좌우로 흔들기' },
  ] },
  { id: 'extra', name: '내가 만든 동작', motions: [] }, // 펫마다 사람이 만든 칸(extraSync 가 채움) — 목록에선 다른 동작과 한 줄로
];
const ALL = GROUPS.flatMap(g => g.motions.map(m => ({ ...m, group: g.id, plan: !!g.plan })));
for (const m of ALL) m.used = true; // 아이콘펫 0.9.0부터 23동작을 다 씀
const BY = Object.fromEntries(ALL.map(m => [m.id, m]));
// ── 감정·행동 더하기 ──
// 더한 칸 id = x-<언제>-<이름>: 앱(pack.rs EXTRA_WHEN · pet.html extraOf)이 그 상황에 절반쯤 틂. '언제'는 앱이 실제로 아는 상황만
// (대화 내용의 감정은 앱이 몰라 고를 수 없음 — 되는 척 금지). 값 = [언제 나오나, 아직 안 만들었을 때 그 상황에 나오는 원래 동작]. 개수 상한 없음
const EXTRA_KEY = 'petStudio.extras';
const EXTRA_WHEN = { solo: ['혼자 놀 때 가끔', '다른 감정 표현'], poke: ['눌렀을 때', '놀람'], pet: ['쓰다듬었을 때', '좋아함'], bored: ['오래 혼자 뒀을 때', '심심'], done: ['일을 끝냈을 때', '기쁨·춤'], fail: ['일을 못 했을 때', '시무룩'], hello: ['눌러서 반가워할 때', '반가움'],
  attack: ['때릴 때 — 펫끼리 반격·게임 모드 F', '화남'], jump: ['옆으로 뛸 때 — 걷다가 가끔·펫 뛰어넘기·게임 모드 스페이스', '폴짝'] }; // attack·jump: 앱 게임 모드가 F·스페이스에 씀(pack.rs·pet.html)
// 동작의 '언제'·'없으면'·'설명'은 AI 문장·저장과 같이 쓰는 자료라 정의는 그대로 — 화면에 보일 때만 번역(motWhen·motFb·motTip)
const motWhen = m => (m.extra ? tl('{w}(그 상황에서 절반쯤)', { w: tl(EXTRA_WHEN[m.x.when][0]) }) : tl(m.when));
const motFb = m => tl(m.fallback);
const motTip = m => tl(m.tip);
const EXTRA_ID = /^x-(solo|poke|pet|bored|done|fail|hello|attack|jump)-[a-z0-9]{1,40}$/;
const extraClean = list => (Array.isArray(list) ? list : []).filter(x => x && typeof x === 'object' && EXTRA_ID.test(x.id) && typeof x.ko === 'string' && x.ko.trim())
  .map(x => ({ id: x.id, ko: x.ko.trim(), what: typeof x.what === 'string' ? x.what.trim() : '', en: typeof x.en === 'string' ? x.en.trim() : '', when: x.id.split('-')[1], loop: x.loop === true,
    view: x.view === 'side' || x.view === 'front' ? x.view : viewGuess(`${x.what || ''} ${x.en || ''}`) }));
// 더한 동작의 시작 그림 방향(옆모습 동작을 앞모습 그림에서 시작하면 엉망이 됨) — 글에 옆모습이 있으면 옆
const viewGuess = t => (/옆모습|옆으로 서|옆을 보|측면|\bfrom the side\b|\bside view\b|\bin profile\b|\bside profile\b|\bseen from the side\b/i.test(String(t || '')) ? 'side' : 'front');
const extraPet = () => (document.getElementById('pet-name').value || '').trim();
// 공격·옆 점프는 다른 동작과 같은 한 줄 — 이 펫에 그 상황(attack·jump)으로
// 만든 칸이 없으면 앱이 읽는 이름(x-attack-hit·x-jump-side, 굽기 tools/bake 와 같음) 그대로 늘 둠. 사람이 같은 상황 칸을 만들면 그것이 대신함
const EXTRA_STD = [
  { id: 'x-attack-hit', ko: '공격', what: '옆모습으로 오른쪽을 보고 서서 몸을 낮추고 앞발(손)을 앞으로 빠르게 내질러 친 뒤 처음 자세로 돌아온다', en: 'Seen from the side facing right, it lowers its body and strikes quickly forward (paw, fist or body), then returns to its starting pose.', loop: false, view: 'side' },
  { id: 'x-jump-side', ko: '옆 점프', what: '옆모습으로 걸으며 뛰기 — 오른쪽을 본 옆모습에서 웅크렸다가 앞으로 높이 뛰어올라 공중에서 몸을 쭉 펴고, 내려와 닿으며 웅크렸다 처음 자세로 돌아온다', en: 'Seen from the side facing right, it crouches, leaps high and forward as if jumping while walking, stretches out in the air, lands, crouches to absorb it and returns to its starting pose.', loop: false, view: 'side' },
];
const EXTRA_STD_IDS = new Set(EXTRA_STD.map(x => x.id));
const extraList = () => {
  let l = [];
  try { l = extraClean(JSON.parse(localStorage.getItem(EXTRA_KEY) || '{}')[extraPet()]); } catch (e) { /* 비어 있음 */ }
  for (const s of extraClean(EXTRA_STD)) if (!l.some(x => x.when === s.when)) l.push(s);
  // 늘 있는 빈 줄은 같은 상황의 내 칸이 생기면 빠짐(묶음을 열어 그 칸이 들어온 뒤에도 '공격'이 두 줄로 남지 않게) — 그림이 있는 것은 그대로
  const pic = id => { try { return !!st.motions[id]; } catch (e) { return false; } }; // st 는 아래에서 만듦
  return l.filter(x => !EXTRA_STD_IDS.has(x.id) || pic(x.id) || !l.some(y => y.when === x.when && !EXTRA_STD_IDS.has(y.id)));
};
function extraSave(list) { let all = {}; try { all = JSON.parse(localStorage.getItem(EXTRA_KEY) || '{}') || {}; } catch (e) { /* 새로 */ } const k = extraPet(); if (!k) return; list = extraClean(list); if (list.length) all[k] = list; else delete all[k]; try { localStorage.setItem(EXTRA_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ } extraSync(); }
// 지금 펫의 더한 칸을 동작 목록(GROUPS·ALL·BY)에 맞춤 — 그 뒤로는 다른 동작과 똑같이 만들고·고르고·묶음에 실림
let extraSig = null;
function extraSync() {
  const list = extraList(), sig = extraPet() + '\n' + JSON.stringify(list);
  if (sig === extraSig) return;
  extraSig = sig;
  for (let i = ALL.length - 1; i >= 0; i--) if (ALL[i].extra) { delete BY[ALL[i].id]; ALL.splice(i, 1); }
  const g = GROUPS.find(g => g.id === 'extra');
  g.motions = list.map(x => ({ id: x.id, ko: x.ko, loop: x.loop, fps: 16, used: true, extra: true, group: 'extra', plan: false, when: `${EXTRA_WHEN[x.when][0]}(그 상황에서 절반쯤)`, fallback: EXTRA_WHEN[x.when][1], tip: x.what || x.ko, x }));
  for (const m of g.motions) { ALL.push(m); BY[m.id] = m; }
}
const REFS = [{ id: 'rooki', ko: '루키' }, { id: 'nyangky', ko: '냥키' }, { id: 'mungky', ko: '멍키' }];
const REF_BASE = '../assets/characters/';

// ================================================================ 상태
// motions[id] = { frames: [Canvas(높이 H, 같은 너비)], w, fps, loop, still, src?: { img, cols, rows, count } }
const st = { name: '', from: null, motions: {}, sel: 'idle', playing: true, busy: false, loadSeq: 0, rev: 0, mine: false };
const $ = id => document.getElementById(id);
const el = (tag, cls, txt) => { const n = document.createElement(tag); if (cls) n.className = cls; if (txt != null) n.textContent = txt; return n; };
const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const clampInt = (v, a, b) => Math.max(a, Math.min(b, Math.round(Number(v) || a)));

function setStatus(text, kind) {
  const s = $('load-status');
  s.textContent = '';
  if (kind === 'busy') s.append(el('span', 'spin'));
  const t = el('span', null, text);
  if (kind === 'bad') t.style.color = 'var(--bad)';
  s.append(t);
}

// ================================================================ 그림 다루기
const canvas = (w, h) => { const c = document.createElement('canvas'); c.width = Math.max(1, Math.round(w)); c.height = Math.max(1, Math.round(h)); return c; };
// 그림 한 조각 → 높이 H 칸, 너비는 비율대로
function toCell(src, sw, sh, sx = 0, sy = 0) {
  const c = canvas(sw * (H / sh), H), g = c.getContext('2d');
  g.imageSmoothingQuality = 'high';
  g.drawImage(src, sx, sy, sw, sh, 0, 0, c.width, c.height);
  return c;
}
// 칸들의 너비를 가장 넓은 칸에 맞춤(가운데·아래 맞춤)
function evenWidth(frames) {
  const w = Math.max(...frames.map(f => f.width));
  return { w, frames: frames.map(f => { if (f.width === w) return f; const c = canvas(w, H); c.getContext('2d').drawImage(f, Math.round((w - f.width) / 2), 0); return c; }) };
}
// 움직이는 그림(APNG·GIF·WebP) → 칸들. 한 장짜리거나 브라우저가 못 나누면 null
async function decodeAnimated(blob, pick = 0) { // pick: 그만큼만 고르게(지문용 — 칸 수가 맞지 않아도 됨)
  if (!('ImageDecoder' in window)) return splitApng(blob, pick).catch(() => null);
  const type = blob.type && blob.type !== 'image/apng' ? blob.type : 'image/png';
  try {
    if (!(await ImageDecoder.isTypeSupported(type))) return null;
    const dec = new ImageDecoder({ data: await blob.arrayBuffer(), type });
    await dec.tracks.ready;
    const n = dec.tracks.selectedTrack ? dec.tracks.selectedTrack.frameCount : 1;
    if (n <= 1) { dec.close(); return null; }
    const out = []; let dur = 0;
    for (let i = 0; i < n; i += pick && n > pick ? n / pick : 1) {
      const { image } = await dec.decode({ frameIndex: Math.floor(i) });
      dur += image.duration || 0;
      out.push(toCell(image, image.displayWidth, image.displayHeight));
      image.close();
    }
    dec.close();
    const fps = dur > 0 ? Math.round(n / (dur / 1e6)) : 0;
    return { frames: out, fps: fps >= 1 && fps <= 60 ? fps : 0 };
  } catch (e) { return null; }
}
// ImageDecoder 가 없는 웹뷰(맥 앱)에서: 움직이는 PNG 를 칸마다 한 장짜리 PNG 로 떼어, 파일에 적힌 자리·덮기 방식대로 겹침. PNG 가 아니면 null
async function splitApng(blob, pick) {
  const buf = new Uint8Array(await blob.arrayBuffer()), dv = new DataView(buf.buffer), sig = buf.subarray(0, 8);
  if (buf.length < 45 || dv.getUint32(0) !== 0x89504e47) return null;
  const chunk = (type, data) => { const o = new Uint8Array(12 + data.length), v = new DataView(o.buffer); v.setUint32(0, data.length); for (let i = 0; i < 4; i++) o[4 + i] = type.charCodeAt(i); o.set(data, 8); v.setUint32(8 + data.length, crc32(o.subarray(4, 8 + data.length))); return o; };
  const pre = [], list = []; let head = null;
  for (let i = 8; i + 12 <= buf.length;) {
    const len = dv.getUint32(i), type = String.fromCharCode(...buf.subarray(i + 4, i + 8)), data = buf.subarray(i + 8, i + 8 + len), cur = list[list.length - 1], n = k => dv.getUint32(i + 12 + k * 4);
    if (type === 'IHDR') head = data;
    else if (type === 'fcTL') list.push({ w: n(0), h: n(1), x: n(2), y: n(3), sec: dv.getUint16(i + 28) / (dv.getUint16(i + 30) || 100), after: buf[i + 32], over: buf[i + 33], data: [] });
    else if (type === 'IDAT') { if (cur) cur.data.push(data); } // fcTL 앞의 IDAT 는 움직임에 안 들어가는 그림
    else if (type === 'fdAT') { if (cur) cur.data.push(data.subarray(4)); }
    else if (type === 'IEND') break;
    else if (!list.length && type !== 'acTL') pre.push(chunk(type, data)); // 색표·투명·색 정보 — 칸마다 붙임
    i += 12 + len;
  }
  const n = list.length; if (!head || n < 2) return null;
  const want = new Set(); for (let i = 0; i < n; i += pick && n > pick ? n / pick : 1) want.add(Math.floor(i));
  const all = canvas(dv.getUint32(16), dv.getUint32(20)), g = all.getContext('2d', { willReadFrequently: true }), out = []; let sec = 0;
  for (const [i, f] of list.entries()) {
    const h = new Uint8Array(head), v = new DataView(h.buffer); v.setUint32(0, f.w); v.setUint32(4, f.h);
    const one = await createImageBitmap(new Blob([sig, chunk('IHDR', h), ...pre, ...f.data.map(d => chunk('IDAT', d)), chunk('IEND', new Uint8Array(0))], { type: 'image/png' }));
    const back = f.after === 2 && i ? g.getImageData(f.x, f.y, f.w, f.h) : null;
    if (!f.over) g.clearRect(f.x, f.y, f.w, f.h);
    g.drawImage(one, f.x, f.y); one.close(); sec += f.sec;
    if (want.has(i)) out.push(toCell(all, all.width, all.height));
    if (back) g.putImageData(back, f.x, f.y); else if (f.after) g.clearRect(f.x, f.y, f.w, f.h);
  }
  const fps = sec > 0 ? Math.round(n / sec) : 0;
  return { frames: out, fps: fps >= 1 && fps <= 60 ? fps : 0 };
}
const loadImg = blob => new Promise((ok, no) => {
  const i = new Image(), u = URL.createObjectURL(blob);
  i.onload = () => { URL.revokeObjectURL(u); ok(i); };
  i.onerror = () => { URL.revokeObjectURL(u); no(new Error(tl('그림을 못 읽었어요'))); };
  i.src = u;
});
// 칸 그림 한 장의 칸 수 짐작: 너비가 높이로 나눠떨어지면 가로 한 줄
function guessCut(w, h) {
  const r = w / h;
  if (r >= 1.5 && Math.abs(r - Math.round(r)) < 0.02) return { cols: Math.round(r), rows: 1 };
  return { cols: 1, rows: 1 };
}
function cutSheet(img, cols, rows, count) {
  const iw = img.naturalWidth || img.width, ih = img.naturalHeight || img.height;
  const cw = Math.floor(iw / cols), ch = Math.floor(ih / rows), out = [];
  for (let r = 0; r < rows && out.length < count; r++)
    for (let c = 0; c < cols && out.length < count; c++) out.push(toCell(img, cw, ch, c * cw, r * ch));
  return out;
}
function setMotion(id, frames, extra = {}) {
  const m = BY[id], ev = evenWidth(frames), old = st.motions[id];
  if (m.used || app.tidy >= 2) st.rev++; // 앱이 쓰는 동작 그림이 바뀜(앱으로 다시 보낼지 가늠 — 안 쓰는 동작만 바뀌면 다시 안 보냄)
  st.motions[id] = {
    frames: ev.frames, w: ev.w,
    fps: extra.fps || (old && old.fps) || m.fps,
    loop: extra.loop ?? (old ? old.loop : m.loop),
    still: 0, src: extra.src || null, ph: !!extra.ph, odd: extra.odd || '',
    vs: extra.vs || 0, z: extra.z || 0, bad: extra.bad || '', fixed: extra.fixed || '', fit: extra.fit || null, wf: extra.wf || 1, job: extra.job || 0, ref: extra.ref || '', // ref: 참고 펫(루키·냥키·멍키)에서 가져온 그림이면 그 펫 id(다른 펫에 섞이지 않게) · vs: 같은 배율 값(영상에서 불러온 동작만 — 사람이 넣은 칸 그림은 0)
  };
}
// 크기만 조절: 다시 만들지 않고 이 동작 그림을 발 자리(가장 낮은 점)·가운데 기준으로 줄이거나 키움.
// 원래 그림(base)은 두고 배율만 바꾸므로 몇 번을 눌러도 흐려지지 않고 [원래대로]가 됨
function sizeArea(frames) {
  const a = frames.map(c => bboxOf(c)).filter(Boolean).map(b => b.w * b.h).sort((x, y) => x - y);
  return a.length ? a[a.length >> 1] : 0;
}
// 크기·자리 조절값 기억(새로 고치면 조절이 사라진 채 앱에 다시 들어가던 것).
// 펫 이름·동작마다, 그 영상(일 번호)에 맞춘 값으로 이 브라우저에 둠 — 다른 영상으로 바꾸면 안 씀
const ADJ_KEY = 'petStudio.adjust';
const adjAll = () => { try { return JSON.parse(localStorage.getItem(ADJ_KEY) || '{}') || {}; } catch (e) { return {}; } };
function adjSave(id) {
  const pet = ($('pet-name').value || '').trim(), m = st.motions[id]; if (!pet || !m) return;
  const all = adjAll(), mine = all[pet] || {}, was = mine[id];
  const v = { k: m.scale || 1, dx: m.dx || 0, up: m.up || 0, job: m.job || 0, wf: m.wf || 1 }; // wf: 저절로 맞춘 배율(있으면 이 값은 그 뒤에 맞춘 것)
  if (was ? was.k === v.k && was.dx === v.dx && was.up === v.up && (was.job || 0) === v.job && (was.wf || 1) === v.wf : v.k === 1 && !v.dx && !v.up) return; // 그대로(불러와 다시 넣은 것) — 서버에 또 안 보냄
  mine[id] = { ...v, t: Date.now() }; all[pet] = mine; memTouch(ADJ_KEY, pet, id); // 원래대로 돌린 것도 지우지 않고 적어 둠 — 다른 PC 의 예전 값이 되살아나지 않게
  try { localStorage.setItem(ADJ_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  memPush(ADJ_KEY);
}
// 앱 기억: 크기·자리(pet.adjust)와 동작마다 고른 영상(pet.picks)을 앱 데이터 폴더(studio/, media.rs prefs)에 둠 — 창의 브라우저 기억이 지워져도 남음.
// 이 브라우저 기억은 사본. 항목(펫·동작)마다 늦게 고친 쪽(t)이 이기고, 때가 없는 예전 값은 서버 쪽이 이김. 서버에 없던 이 브라우저 값은 올림
const MEM = new Map([['petStudio.adjust', 'pet.adjust'], ['petStudio.picks', 'pet.picks'], ['petStudio.drafts', 'pet.drafts'], ['petStudio.charmem', 'pet.char']]); // charmem: 펫마다 몸 기준(base)·칸 표현(plan) — 예전엔 이 브라우저에만 있어 다시 만들 때 기준이 사라졌음 // drafts: 만들던 것(임시 저장)
const mem = { on: false, fresh: new Set(), t: {}, dirty: {}, wait: {}, retry: 0 }; // dirty: 이 브라우저에서 방금 고친 항목(올릴 때 늘 이김) · wait: 올리기를 기다리는 것 // fresh: 서버에서 바뀐 값을 받은 펫 — 이 PC 의 아이콘펫에도 다시 넣음(appRetidy)
function memMerge(srv, loc) {
  const out = JSON.parse(JSON.stringify(srv || {})), got = new Set(); let up = false;
  for (const [pet, mine] of Object.entries(loc || {})) for (const [id, v] of Object.entries(mine || {})) {
    const s = (out[pet] || {})[id], tv = (v && v.t) || 0, ts = (s && s.t) || 0;
    if (s === undefined || tv > ts) { (out[pet] = out[pet] || {})[id] = v; up = true; }
  }
  for (const [pet, mine] of Object.entries(out)) for (const [id, v] of Object.entries(mine || {})) if (JSON.stringify(((loc || {})[pet] || {})[id]) !== JSON.stringify(v)) got.add(pet);
  return { out, up, got }; // got: 이 브라우저와 달라진(서버에서 받은) 펫
}
const memRead = lk => { try { return JSON.parse(localStorage.getItem(lk) || '{}') || {}; } catch (e) { return {}; } };
// 이 브라우저에서 방금 고친 항목은 서버 값보다 늘 앞섬 —
// PC 시계가 서버에 값을 올린 다른 PC 보다 느리면 때(t)만 견줘서는 방금 고친 값이 지고 되돌아갔음. 그런 항목은 때를 서버 값 뒤로 밀어 올림
function memMine(lk, srv) {
  const loc = memRead(lk);
  for (const key of mem.dirty[lk] || []) {
    const [pet, id] = key.split('\t'), v = (loc[pet] || {})[id], sv = ((srv || {})[pet] || {})[id];
    if (v && typeof v === 'object' && sv && (sv.t || 0) >= (v.t || 0)) v.t = (sv.t || 0) + 1;
  }
  return loc;
}
const memTouch = (lk, pet, id) => (mem.dirty[lk] = mem.dirty[lk] || new Set()).add(`${pet}\t${id}`);
// 몸 기준·칸 표현의 서버 사본: charmem[펫] = { base: {legs,pose,view,auto?,t}, plan: {plan,t} }. 읽기는 예전처럼 BASE_KEY·PLAN_KEY(이 브라우저) — 고칠 때 둘 다 씀
const CHM_KEY = 'petStudio.charmem';
function charPut(pet, kind, v) {
  if (!pet) return;
  const all = memRead(CHM_KEY), mine = all[pet] || {};
  mine[kind] = kind === 'plan' ? { plan: v || null, t: Date.now() } : { ...(v || {}), t: Date.now() };
  all[pet] = mine; memTouch(CHM_KEY, pet, kind);
  try { localStorage.setItem(CHM_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  memPush(CHM_KEY);
}
// 처음 한 번: 이 브라우저에만 있던 기준·표현을 올릴 거리로(때 1 — 서버에 이미 있으면 서버 것이 이김)
function charSeed() {
  const all = memRead(CHM_KEY); let ch2 = false;
  for (const [pet, b] of Object.entries(baseAll())) if (b && !(all[pet] && all[pet].base)) { (all[pet] = all[pet] || {}).base = { ...b, t: 1 }; ch2 = true; }
  for (const [pet, p] of Object.entries(jsGet(PLAN_KEY))) if (p && !(all[pet] && all[pet].plan)) { (all[pet] = all[pet] || {}).plan = { plan: p, t: 1 }; ch2 = true; }
  if (ch2) try { localStorage.setItem(CHM_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
}
// 서버에서 받은(이 브라우저와 다른) 펫의 기준·표현을 이 브라우저 기억에 넣음
function charApply(out, pets) {
  const ba = baseAll(), pa = jsGet(PLAN_KEY);
  for (const pet of pets) {
    const x = out[pet] || {};
    if (x.base) { const { t, ...b } = x.base; if (Object.keys(b).length) ba[pet] = b; }
    if (x.plan) { if (x.plan.plan) pa[pet] = x.plan.plan; else delete pa[pet]; }
  }
  try { localStorage.setItem(BASE_KEY, JSON.stringify(ba)); } catch (e) { /* 기억만 못 함 */ }
  jsSet(PLAN_KEY, pa);
  if (typeof refresh === 'function') { st.rev++; refresh(); }
}
async function memLoad() {
  let d;
  try { d = (await mfApi(`${MF}api/prefs`)).prefs || {}; }
  catch (e) { clearTimeout(mem.retry); mem.retry = setTimeout(memLoad, 15000); return; }
  charSeed(); // 못 읽으면 이 브라우저 값으로 — 15초마다 다시 해 봄(예전엔 한 번 못 읽으면 그 뒤로 고친 것이 하나도 안 올라갔음)
  for (const [lk, sk] of MEM) {
    let srv = {}; try { srv = JSON.parse(d[sk] || '{}') || {}; } catch (e) { /* 깨진 값은 새로 */ }
    const { out, up, got } = memMerge(srv, memMine(lk, srv));
    try { localStorage.setItem(lk, JSON.stringify(out)); } catch (e) { /* 기억만 못 함 */ }
    for (const p of got) mem.fresh.add(p);
    if (lk === CHM_KEY && got.size) charApply(out, got);
    if (up || mem.wait[lk]) memPush(lk, 0);
  }
  mem.on = true;
  memReapply();
}
// 고칠 때마다 서버 값을 새로 읽어 합친 뒤 올림(두 PC 에서 고쳐도 서로 덮지 않게) — 끌기처럼 잇따르면 마지막 것만
function memPush(lk, ms = 300) {
  clearTimeout(mem.t[lk]);
  mem.wait[lk] = true;
  mem.t[lk] = setTimeout(async () => {
    mem.t[lk] = 0;
    if (!mem.on) { clearTimeout(mem.retry); mem.retry = setTimeout(memLoad, 1000); return; } // 서버 값을 아직 못 받음 → 받는 대로 합쳐 올림(wait)
    const sk = MEM.get(lk), sent = new Set(mem.dirty[lk] || []);
    try {
      const d = (await mfApi(`${MF}api/prefs`)).prefs || {};
      let srv = {}; try { srv = JSON.parse(d[sk] || '{}') || {}; } catch (e) { /* 새로 */ }
      const { out } = memMerge(srv, memMine(lk, srv));
      try { localStorage.setItem(lk, JSON.stringify(out)); } catch (e) { /* 기억만 못 함 */ }
      await mfApi(`${MF}api/prefs`, { json: { key: sk, value: JSON.stringify(out) } });
      for (const k of sent) mem.dirty[lk].delete(k);
      if (!mem.t[lk]) mem.wait[lk] = false; // 올리는 사이 또 고쳤으면 그 올리기가 이어서 감
      if (mem.failed) { mem.failed = false; setStatus(tl('크기·자리·고른 영상·몸 기준을 {where} 저장했어요', { where: tl('이 PC 에') })); }
    } catch (e) {
      mem.failed = true; setStatus(tl('{where} 저장하지 못했어요({err}) — 이 화면에 두고 5초마다 다시 저장해요', { where: tl('이 PC 에'), err: e.message || e }), 'bad');
      if (!mem.t[lk]) mem.t[lk] = setTimeout(() => memPush(lk, 0), 5000);
    }
  }, ms);
}
// 창을 닫거나 다른 데로 갈 때 아직 안 올린 것이 있으면 그 자리에서 올림(닫혀도 끝까지 가게 keepalive) — 서버 값을 새로 읽을 틈이 없어 지금 가진 값으로
function memFlush() {
  if (!mem.on) return;
  for (const [lk, sk] of MEM) {
    if (!mem.wait[lk]) continue;
    clearTimeout(mem.t[lk]); mem.t[lk] = 0;
    try {
      fetch(`${MF}api/prefs`, { method: 'POST', credentials: 'same-origin', keepalive: true, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key: sk, value: JSON.stringify(memRead(lk)) }) })
        .then(r => { if (r.ok) mem.wait[lk] = false; else memPush(lk, 2000); }).catch(() => memPush(lk, 2000));
    } catch (e) { memPush(lk, 2000); }
  }
}
addEventListener('pagehide', memFlush);
document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') memFlush(); });
// 서버 값이 늦게 왔을 때: 지금 연 펫의 동작에 맞춰 둔 값이 다르면 다시 넣음
function memReapply() {
  const pet = ($('pet-name').value || '').trim(), mine = adjAll()[pet] || {};
  for (const id of Object.keys(st.motions)) {
    const a = mine[id], m = st.motions[id];
    if (a && m && !m.ph && (a.job || 0) === (m.job || 0) && ((m.scale || 1) !== a.k || (m.dx || 0) !== a.dx || (m.up || 0) !== a.up)) sizeSet(id, a.k, a.dx, a.up);
  }
}
// 다시 열 때 쓸 이 동작의 맞춘 값: 펫 자료(앱이 가진 묶음 값 — ref.adjust, 받은 펫도 같이 옴)와 이 PC 기억(pet.adjust) 가운데 늦게 고친 것.
// 전엔 이 PC 기억(펫 이름별)만 봐서 다른 PC·받은 펫·이름을 바꾼 펫은 크기·자리가 처음 값으로 열렸음
function adjPick(id, ref) {
  const pet = ($('pet-name').value || '').trim(), a = (adjAll()[pet] || {})[id], m = st.motions[id];
  if (!m || m.ph) return null;
  const p = ref && ref.adjust && ref.adjust[id];
  const pack = p ? { k: p.k || 1, dx: p.dx || 0, up: Math.round((p.dy || 0) * H), job: m.job || 0, t: (ref.ver || 0) * 1000 } : null;
  const mine = a && (a.job || 0) === (m.job || 0) ? a : null;
  return pack && !(mine && mine.t > pack.t) ? pack : mine;
}
// 앱에서 읽은 칸 그림에 이미 들어간 좌우 이동(공방이 보낼 때 칸을 넓혀 옮겨 그림)을 빼서 원래 칸으로 — 다시 열 때 좌우 값이 한 번 더 들어가 두 배로 밀리던 것(+20 → +39)
function adjUnpad(frames, dx) {
  const p = Math.abs(Math.round(dx || 0));
  if (!p || !frames.length || frames[0].width <= p * 2) return frames;
  return frames.map(c => { const o = canvas(c.width - p * 2, c.height); o.getContext('2d', { willReadFrequently: true }).drawImage(c, -(p + Math.round(dx)), 0); return o; });
}
function adjApply(id, ref) {
  const a = adjPick(id, ref), m = st.motions[id];
  if (!a || !m) return;
  // 사람이 공방에서 정한 크기·자리는 그대로 씀 — 앱·공방이 저절로 1 로 돌리거나 다시 맞추지 않음
  // (자동 맞춤은 처음 만들 때 돕는 것일 뿐, 그 뒤엔 사람이 정한 값이 끝)
  sizeSet(id, a.k, a.dx, a.up);
}
// 같은 배율 값: 영상에서 잰 값(m.vs)이 없는 동작(직접 넣은 그림·기본 펫 그림)은 쉬기의 값(없으면 잰 값들의 가운데, 그것도 없으면 1)을 빌려 씀 — 그래야 그런 동작도 크기 조절이 됨
function vsFill() {
  const idle = st.motions.idle; if (idle && idle.vs > 0) return idle.vs;
  const v = Object.values(st.motions).map(m => m.vs).filter(x => x > 0).sort((a, b) => a - b);
  return v.length ? v[v.length >> 1] : 1;
}
// 크기·자리 숫자 칸에 지금 값을 씀 — 사람이 적는 중(칸에 커서가 있고 값이 다름)이면 덮지 않음
function adjShow(id, v) { const x = $(id); if (document.activeElement === x && x.dataset.edit) return; x.value = String(v); }
const posText = m => { const dx = (m && m.dx) || 0, up = (m && m.up) || 0, sg = v => (v > 0 ? '+' : '') + v; return tl('좌우 {dx}, 높이 {up}', { dx: sg(dx), up: sg(up) }); };
const vsEff = m => (m.vs > 0 ? m.vs : vsFill()) / (m.scale || 1); // 사람이 맞춘 크기(m.scale)까지 넣은 값 — 앱·미리 보기가 쉬기 ÷ 이 값 배로 그림
function sizeSet(id, k, dx, up) {
  const m = st.motions[id]; if (!m || m.ph) return;
  const base = m.base || m.frames;
  k = Math.min(2, Math.max(0.4, Math.round((k ?? m.scale ?? 1) * 100) / 100));
  dx = Math.max(-160, Math.min(160, Math.round(dx ?? m.dx ?? 0)));   // 오른쪽 +, 칸 점
  up = Math.max(-120, Math.min(120, Math.round(up ?? m.up ?? 0)));   // 위 +, 칸 점 — 그림은 그대로 두고 발 높이 값(foot)만 바꿈
  // 크기는 그림을 다시 그리지 않고 같은 배율 값(vs)으로만 바꿈 — 칸 안에서 키우면 위·옆이 잘림.
  // 앱·미리 보기·목록 모두 쉬기 vs ÷ 이 동작 vs 배로 그림. vs 가 없는 동작(직접 넣은 그림)만 칸 안에서 다시 그리되 안 잘리는 만큼만 키움
  let fy = 0; for (const c of base) { const b = bboxOf(c); if (b) fy = Math.max(fy, b.y + b.h); }
  const kp = 1; // 그림 점은 안 키움 — 크기는 vsEff(배율 값)로만
  if (kp === 1 && !dx) { m.frames = base; delete m.base; }
  else {
    m.base = base;
    const pad = Math.abs(dx); // 칸을 양옆으로 넓혀 그 안에서 옮김(앱은 칸 가운데를 펫 자리에 맞춤)
    m.frames = base.map(c => {
      const cw = Math.max(c.width, Math.ceil(c.width * kp)), o = canvas(cw + pad * 2, c.height), g = o.getContext('2d', { willReadFrequently: true });
      g.imageSmoothingQuality = 'high';
      g.drawImage(c, pad + dx + (cw - c.width * kp) / 2, fy * (1 - kp), c.width * kp, c.height * kp);
      return o;
    });
  }
  m.w = m.frames[0].width; m.scale = k; m.dx = dx; m.up = up; if (k !== 1) m.odd = ''; st.rev++; st.mine = true;
  adjSave(id);
  refresh(); renderMf();
}
const sizeFit = id => { // 쉬기와 몸 넓이가 같아지게
  const m = st.motions[id], idle = st.motions.idle; if (!m || !idle || id === 'idle') return false;
  let a = sizeArea(m.base || m.frames), b = sizeArea(idle.frames); if (!a || !b) return false;
  { const v = m.vs > 0 ? m.vs : vsFill(), w = vsEff(idle); a /= v * v; b /= w * w; } // 칸마다 배율이 달라 시작 그림 점으로 바꿔 견줌
  sizeSet(id, Math.sqrt(b / a)); return true;
};
// ph: 확정한 캐릭터 그림 한 장을 임시로 넣은 칸 — 움직임을 만들거나 불러오면 바뀜(만들기·불러오기는 빈 칸처럼 다룸)
const mfOpen = id => !st.motions[id] || !!st.motions[id].ph;
const walkRef = () => { const w = st.motions.walk; return w && !w.ph && w.frames.length > 1 ? w.frames : null; }; // 돌아서기를 자를 때 견줄 걷기 그림
// 사용자가 넣은 파일들 → 지금 고른 동작
async function takeFiles(files) {
  files = [...files].filter(f => /^image\//.test(f.type) || /\.(png|gif|webp|apng)$/i.test(f.name));
  if (!files.length) return setStatus(tl('그림 파일이 아니에요 (PNG·GIF·WebP)'), 'bad');
  const id = st.sel;
  st.mine = true;
  setStatus(tl('{name} 그림 읽는 중…', { name: tl(BY[id].ko) }), 'busy');
  try {
    files.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
    if (files.length > 1) { // 낱장 여러 장 = 파일 이름 순서대로 칸
      const frames = [];
      for (const f of files) { const i = await loadImg(f); frames.push(toCell(i, i.naturalWidth, i.naturalHeight)); }
      setMotion(id, frames);
    } else {
      const anim = await decodeAnimated(files[0]);
      if (anim) setMotion(id, anim.frames, { fps: anim.fps });
      else {
        const img = await loadImg(files[0]);
        const g = guessCut(img.naturalWidth, img.naturalHeight);
        const src = { img, cols: g.cols, rows: g.rows, count: g.cols * g.rows };
        setMotion(id, cutSheet(img, src.cols, src.rows, src.count), { src });
      }
    }
    const m = st.motions[id];
    setStatus(m.src ? tl('{name}: {n}칸 넣었어요 — 칸 그림이면 아래에서 가로 칸·세로 줄을 맞춰 주세요', { name: tl(BY[id].ko), n: m.frames.length }) : tl('{name}: {n}칸 넣었어요', { name: tl(BY[id].ko), n: m.frames.length }));
  } catch (e) { setStatus(e.message || tl('그림을 못 읽었어요'), 'bad'); }
  refresh();
}
function recut() {
  const m = st.motions[st.sel];
  if (!m || !m.src) return;
  const cols = clampInt($('cut-cols').value, 1, 200), rows = clampInt($('cut-rows').value, 1, 200);
  const count = clampInt($('cut-count').value || cols * rows, 1, cols * rows);
  const src = { ...m.src, cols, rows, count };
  st.mine = true;
  setMotion(st.sel, cutSheet(src.img, cols, rows, count), { src, fps: m.fps, loop: m.loop });
  refresh();
}

// 윈도우 앱 안 기본 펫(실행 파일 안 그림)의 움직이는 그림은 webm(VP9 알파, 초당 16칸) — 칸마다 멈춰 그대로 그림(바탕은 이미 투명)
async function decodeWebm(blob, fps = 16) {
  const u = URL.createObjectURL(blob), v = document.createElement('video');
  v.muted = true; v.playsInline = true; v.preload = 'auto';
  // 웹뷰가 seeked·loadeddata 를 끝내 안 주면 펫 열기가 '나누는 중'에 멈추지 않게 — 몇 초 넘으면 포기하고 정지 그림으로
  const wait = (ms, start) => new Promise((ok, no) => { const t = setTimeout(() => no(new Error(tl('영상이 답하지 않아요'))), ms); start(() => { clearTimeout(t); ok(); }, e => { clearTimeout(t); no(e); }); });
  const seek = t => wait(5000, ok => { v.addEventListener('seeked', ok, { once: true }); v.currentTime = t; });
  try {
    await wait(15000, (ok, no) => { v.onloadeddata = ok; v.onerror = () => no(new Error(tl('영상을 못 열었어요'))); v.src = u; });
    if (!isFinite(v.duration)) { await seek(1e6); await seek(0); } // 길이가 안 적힌 webm — 끝까지 가 보면 앎
    const dur = v.duration, n = Math.max(1, Math.round(dur * fps)), out = [];
    for (let i = 0; i < n; i++) { await seek(Math.min(dur - 0.001, (i + 0.5) / fps)); out.push(toCell(v, v.videoWidth, v.videoHeight)); }
    return out.length ? { frames: out, fps } : null;
  } catch (e) { return null; } finally { URL.revokeObjectURL(u); v.removeAttribute('src'); v.load(); }
}
// 참고 펫(루키·냥키·멍키)에서 시작 — 움직이는 그림은 칸으로 나누고, 정지 그림만 있는 동작은 한 칸.
// 앱 안에서는 저장소 그림이 아니라 앱 펫이 지금 쓰는 그 그림(동작을 더한 묶음 또는 실행 파일 안 그림)으로
async function startFrom(ref) {
  if (ref || (ch.char && ch.char.from === 'pet')) chDrop(); // 연 펫에서 빌린 기준 캐릭터는 그 펫을 떠나면 내려놓음 // 루키·냥키·멍키에서 시작하면 확정한 캐릭터는 내려놓음
  const seq = ++st.loadSeq; if (typeof mf !== 'undefined') mf.sel.clear();
  if (ref && !ref.local && typeof appRefOf === 'function') { ref = await appRefOf(ref); if (seq !== st.loadSeq) return; }
  mf.loadNote = '';
  st.motions = {}; st.from = ref ? ref.id : null;
  st.mine = !!(ref && ref.mine); appForget(); // 새로 시작 — 고치기 전엔 앱에 보내지 않음(참고 펫을 그대로 넣지 않게) // 내 펫(ref.mine)은 처음부터 내 펫 — 아니면 불러오는 동안 이름 '루키'가 참고 펫 이름으로 지워져 더한 동작 칸이 빠졌음
  $('pet-name').value = ref ? ref.ko : '';
  document.body.dataset.c = ref && !ref.local ? ref.id : (ref && ref.tone) || '';
  const rbase = (ref && ref.base) || REF_BASE; // 앱 안 이 PC 의 펫(ref.local)은 앱이 펫 폴더 그림을 내줌
  if (!ref) { st.busy = false; setStatus(tl('빈 펫이에요. 동작마다 그림을 넣어 주세요.')); refresh(); return; }
  st.busy = true; refresh();
  let got = 0;
  for (const m of ALL) {
    if (seq !== st.loadSeq) return; // 다른 펫을 골랐음
    setStatus(tl('{pet} {name} 나누는 중… ({got}개 됨)', { pet: ref.ko, name: tl(m.ko), got }), 'busy');
    try {
      let frames = null, fps = 0;
      const webm = ref.anim === 'webm';
      const r = await fetch(`${rbase}${ref.id}/move-${m.id}.${webm ? 'webm' : 'png'}`);
      if (r.ok && webm) { const a = await decodeWebm(await r.blob()); if (a) { frames = a.frames; fps = a.fps; } }
      else if (r.ok) {
        const blob = await r.blob();
        const anim = await decodeAnimated(blob);
        if (anim) { frames = anim.frames; fps = anim.fps || 16; }
        else { const i = await loadImg(blob); frames = [toCell(i, i.naturalWidth, i.naturalHeight)]; }
      }
      if (!frames) { // 움직이는 그림이 없거나 못 나눴으면 정지 그림
        const s = await fetch(`${rbase}${ref.id}/still-${m.id}.png`);
        if (s.ok) { const i = await loadImg(await s.blob()); frames = [toCell(i, i.naturalWidth, i.naturalHeight)]; }
      }
      if (seq !== st.loadSeq) return;
      if (frames && ref.packed) { // 앱이 가진 묶음: 칸에 들어간 좌우 이동을 빼고, 빠르기·되풀이는 묶음에 적힌 값으로
        const pa = ref.adjust && ref.adjust[m.id], mem = (adjAll()[ref.ko] || {})[m.id];
        frames = adjUnpad(frames, pa ? pa.dx : ref.adjust ? 0 : mem && mem.dx); // 예전 판으로 넣은 묶음(값 없음)은 이 PC 기억의 좌우 값이 들어가 있음
        if (pa && pa.fps) fps = pa.fps;
      }
      if (frames) { setMotion(m.id, frames, { fps, ref: ref.local ? '' : ref.id, loop: ref.packed && frames.length > 1 && Array.isArray(ref.once) ? !ref.once.includes(m.id) : undefined }); adjApply(m.id, ref); got++; } // 기본 펫 그림에 맞춰 둔 크기·자리도 다시 넣음
    } catch (e) { /* 그 동작만 빔 */ }
    renderList(); renderChecks();
    if (m.id === st.sel) renderEditor();
  }
  st.busy = false;
  if (!got) setStatus(ref.local ? tl('{pet} 그림을 이 PC 에서 못 읽었어요', { pet: ref.ko }) : tl('{pet} 그림을 못 읽었어요 — 저장소 안에서 열었을 때만 참고 펫이 보여요', { pet: ref.ko }), 'bad');
  else {
    setStatus(ref.local ? tl('{pet} 펫에서 {got}개 동작을 가져왔어요', { pet: ref.ko, got }) : tl('{pet}에서 {got}개 동작을 가져왔어요', { pet: ref.ko, got }));
  }
  refresh();
}

