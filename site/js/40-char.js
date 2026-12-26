'use strict';
// ================================================================ 캐릭터 먼저(① 재료 → ② 앞·옆·뒤 → ③ 확정 → ④ 동작)
// 사진·스케치를 넣으면 먼저 캐릭터(정면·옆·뒤)를 만들어 확정하고, 그 그림으로 움직임을 만든다. 몸은 원래 서는 모양을 따름(무조건 두 발로 세우지 않음).
// 그 사람이 붙인 그림 AI 에 재료 한 장을 주고 한 장에 앞·옆(오른쪽을 봄)·뒤를 초록 바탕으로 나란히 그리게 한 뒤, 브라우저에서 초록을 빼고
// 빈 세로 줄로 세 모습을 나눈다. 확정한 모습이 동작 영상의 시작 그림(걷기·돌기·벽 타기·매달리기는 옆모습, 나머지는 앞모습).
// 만든 일 번호·확정한 것은 이 브라우저에 기억해 새로 고쳐도 이어진다.
const CH_STYLES = [
  ['3d', '3D 캐릭터', 'a cute 3D animated movie style with soft rounded shapes and smooth shading'],
  // 실사 — 사진 속 그 아이 그대로, 만화·3D 렌더가 아니게
  ['real', '실사', 'a photorealistic style that looks like a real photograph of that same real pet, with natural fur texture and soft even studio lighting, not a cartoon and not a 3D render'],
  ['anime', '2D 만화', 'a cute 2D cartoon style with clean outlines and flat colors'],
  ['book', '그림책', "a soft children's picture book illustration style"],
  ['toy', '피규어', 'a cute collectible vinyl toy figure style'],
  ['chibi', 'SD(꼬마)', 'a cute super-deformed chibi style with a big head and a small body'],
  ['pixel', '픽셀', 'a clean pixel art game sprite style'],
];
const CH_SIDE = new Set(['walk', 'turn', 'climb', 'cling', 'wallplay']); // wallplay: 바퀴 몸만 직접 만듦(경사로 — 옆모습에서 시작)
const CH_VIEWS = [['front', '앞'], ['side', '옆'], ['back', '뒤']];
const CH_JOBS = 'petStudio.chJobs', CH_CHAR = 'petStudio.char';
const CH_BAD = ['failed', 'cancelled', 'canceled', 'rejected', 'error', 'nsfw'];
const ch = {
  on: false, note: '', tab: 'photo', gtype: 'character', base: {}, body: 'keep', style: '3d', look: '', countSet: false, what: '', plan: null, scenes: null,
  hfReady: false, hfWhy: '', hfImage: [], hf: '', hfInfo: null,
  photo: null, photoKey: 0, sk: { dirty: false, ver: 0, undo: [], color: '#1A1A1A', size: 9, erase: false },
  gal: { items: [], more: false, before: null, busy: false, err: '', pick: null, seq: 0 }, ref: null,
  jobs: [], pick: null, char: null, fold: false, say: '', sayKind: '', going: false, polling: false, restore: null,
};
const chStyle = id => CH_STYLES.find(s => s[0] === id) || CH_STYLES[0];
const chBodyKo = b => b === 'two' ? '두 발' : '생긴 그대로';
// ---- 몸 기준 — 처음에 정해 두어야 캐릭터 그림과 모든 동작이 이어짐
// 첫 단계에서 정함: 몸(두 발·네 발·발 없음) + 기본 자세(서기·앉기) + 방향(정면·옆). 사람이 안 고른 칸은 적은 글 → 재료 그림 차례로 보고 채움
const BASE_LEGS = ['two', 'four', 'none', 'wheel', 'wing', 'other'], LEGGED = new Set(['two', 'four']), BASE_KO = { two: '두 발', four: '네 발', none: '발 없음', wheel: '바퀴', wing: '날개', other: '기타', stand: '서 있기', sit: '앉아 있기', front: '정면', side: '옆모습' };
const baseKoRaw = b => [BASE_KO[b.legs], LEGGED.has(b.legs) ? BASE_KO[b.pose] : '', BASE_KO[b.view]].filter(Boolean).join(' · '); // 저장하는 이름표용(원문)
const baseKo = b => [BASE_KO[b.legs], LEGGED.has(b.legs) ? BASE_KO[b.pose] : '', BASE_KO[b.view]].filter(Boolean).map(x => tl(x)).join(' · '); // 화면용
const baseClean = b => { b = b && typeof b === 'object' ? b : {}; const o = {}; if (BASE_LEGS.includes(b.legs)) o.legs = b.legs; if (b.pose === 'sit' || b.pose === 'stand') o.pose = b.pose; if (b.view === 'side' || b.view === 'front') o.view = b.view; return o; };
function baseGuessText(t) {
  t = String(t || '');
  if (/비행기|전투기|여객기|드론|헬리콥터|헬기|로켓|우주선|제트기|글라이더/.test(t)) return 'wing';
  if (/자동차|로드스터|테슬라|트럭|버스|기차|오토바이|자전거|바퀴|택시|탱크|스포츠카|경주차|킥보드|수레|\b차\b/.test(t)) return 'wheel';
  if (/발 ?없|화분|화초|꽃|나무|선인장|식물|새싹|버섯|돌멩이|조약돌|바위|물건|상자|컵|공\b|달걀|풍선|구름|물방울|젤리|슬라임/.test(t)) return 'none';
  if (/두 ?발|사람|아이|소년|소녀|로봇|요정|펭귄|인형/.test(t)) return 'two';
  if (/네 ?발|강아지|고양이|냥|멍|개\b|판다|곰|토끼|햄스터|여우|늑대|사자|호랑이|말\b|돼지|동물/.test(t)) return 'four';
  return '';
}
function chBase() {
  const own = baseClean(ch.base), src = typeof chSrc === 'function' ? chSrc() : null;
  let legs = own.legs || (ch.plan && BASE_LEGS.includes(ch.plan.body) ? ch.plan.body : '') || baseGuessText(`${ch.what || ''} ${ch.look || ''}`);
  if (!legs && src && src.kind === 'gallery' && src.c) { try { const b = bboxOf(src.c); if (b && b.w > 0 && b.h > 0 && (b.w < src.c.width * 0.95 || b.h < src.c.height * 0.95)) legs = b.w >= b.h * 0.85 ? 'four' : 'two'; } catch (e) { /* 못 재면 아래 기본 */ } }
  if (!legs) legs = ch.body === 'two' ? 'two' : 'four'; // 사진·스케치는 예전처럼 네 발 동물로 봄
  return { legs, pose: own.pose || 'stand', view: own.view || 'front', own };
}
// 옆모습 시작 그림: 확정한 캐릭터 없이 연 펫은
// side 가 앞모습과 같은 그림이라, 옆모습 문장에 앞모습 그림이 가서 비스듬히 나왔음 → 진짜 옆 그림이 없으면 이 펫의 걷기(옆모습) 칸, 그다음 돌아서기 첫 칸(오른쪽 옆)
function chSidePic() {
  if (!ch.char) return null;
  if (ch.char.side && ch.char.side !== ch.char.front) return ch.char.side;
  const w = st.motions.walk, t = st.motions.turn;
  if (w && !w.ph && w.frames && w.frames.length) return w.frames[w.still] || w.frames[0];
  if (t && !t.ph && t.frames && t.frames.length) return t.frames[0];
  return null;
}
// 옆모습으로 만드는 동작(늘 옆·돌아서기·옆으로 정한 더한 동작·옆모습 기준의 제자리 동작)은 옆 그림에서 시작 — 없으면 앞모습(그때 문장도 정면, mfSideView)
const chView = id => ch.char ? ((CH_SIDE.has(id) || mfSideView(id)) && chSidePic()) || ch.char.front : null;
function chSay(text, kind = '') { ch.say = text; ch.sayKind = kind; renderCh(); }

// 그림 하나를 칸 안에 맞춰(가운데, 아래 붙임) 그리기
function fitDraw(dst, src, pad = 4) {
  const g = dst.getContext('2d');
  g.clearRect(0, 0, dst.width, dst.height);
  if (!src) return dst;
  const k = Math.min((dst.width - pad * 2) / src.width, (dst.height - pad * 2) / src.height), w = src.width * k, h = src.height * k;
  g.imageSmoothingQuality = 'high';
  g.drawImage(src, (dst.width - w) / 2, dst.height - pad - h, w, h);
  return dst;
}
async function imgCanvas(blob, max = 1024) {
  const img = await loadImg(blob), k = Math.min(1, max / Math.max(img.naturalWidth, img.naturalHeight));
  const c = canvas(img.naturalWidth * k, img.naturalHeight * k);
  c.getContext('2d', { willReadFrequently: true }).drawImage(img, 0, 0, c.width, c.height);
  return c;
}

// ---- 만들 곳 확인: 지금 앱에 붙어 있는 그림·영상 AI
async function chCheck() {
  try {
    const m = await mfApi(`${MF}api/models`);
    if (m.draw) { drawInfo.hf = !!m.draw.hf; drawInfo.painters = m.draw.painters || []; drawInfo.ais = m.draw.ais || []; }
    drawInfo.known = true; drawInfo.err = '';
    ch.hfReady = m.state === 'ready';
    ch.hfWhy = ch.hfReady ? '' : (m.message || tl('그림을 그릴 AI 가 연결돼 있지 않아요 — 앱의 [AI 연결]에서 붙여 주세요'));
    ch.hfImage = m.image || [];
    mf.hfVideo = ch.hfReady ? (m.video || []) : [];
    const def = (m.default || {}).image, rec = recOf('image', ch.hfImage);
    if (!ch.hfImage.some(x => x.id === ch.hf)) ch.hf = rec || (ch.hfImage.some(x => x.id === def) ? def : (ch.hfImage[0] || {}).id || '');
  } catch (e) { ch.hfReady = false; ch.hfWhy = e.message; drawInfo.known = true; drawInfo.err = e.message; }
  chHfInfo();
  mfEngDefault();
  mf.why = mf.hfVideo.length ? '' : tl('영상은 내 Claude 에 힉스필드를 붙이면 만들 수 있어요 — 앱의 [AI 연결]에서 Claude 를 연결하고 claude.ai 에서 힉스필드 커넥터를 붙여 주세요');
  renderCh(); renderMf(); aiNow();
}
async function chHfInfo() {
  const id = ch.hf;
  ch.hfInfo = null;
  if (!id) return;
  try { const d = await mfApi(`${MF}api/models/${encodeURIComponent(id)}`); if (ch.hf === id) ch.hfInfo = d; }
  catch (e) { if (ch.hf === id) ch.hfInfo = { err: e.message }; }
  renderCh();
}

// ---- ① 재료: 지금 탭의 것 하나
function chSrc() {
  if (ch.tab === 'photo') return ch.photo ? { kind: 'photo', c: ch.photo, key: `p${ch.photoKey}` } : null;
  if (ch.tab === 'sketch') return ch.sk.dirty ? { kind: 'sketch', c: $('ch-sketch'), key: `s${ch.sk.ver}` } : null;
  const p = ch.gal.pick;
  return p && p.c ? { kind: 'gallery', c: p.c, key: p.key, job: p.job, index: p.index } : null;
}
async function chPhoto(file) {
  try {
    ch.photo = await imgCanvas(file); ch.photoKey++; ch.tab = 'photo'; ch.scenes = null;
    fitDraw($('ch-photo'), ch.photo, 0);
    chSay(''); chRules();
  } catch (e) { chSay(tl('그림을 못 읽었어요 — JPG·PNG·WebP·GIF 나 영상(MP4·WebM)으로 넣어 주세요'), 'bad'); }
}
// 재료를 참고 그림으로(같은 재료는 한 번만 올림). 전에 만든 그림은 앱이 바로 복사
async function chRefOf(src) {
  if (ch.ref && ch.ref.key === src.key) return ch.ref.id;
  let id;
  if (src.job) id = (await mfApi(`${MF}api/refs/from-job`, { json: { job_id: src.job, index: src.index } })).id;
  else {
    const jpg = src.kind === 'photo';
    const blob = await new Promise(ok => src.c.toBlob(ok, jpg ? 'image/jpeg' : 'image/png', 0.92));
    id = (await mfApi(`${MF}api/refs?name=${encodeURIComponent(src.kind === 'sketch' ? '펫 공방 스케치' : '펫 공방 펫 사진')}`, { body: blob })).id;
  }
  ch.ref = { key: src.key, id };
  return id;
}

// ---- 스케치 판(흰 바탕 640×640, 펜 압력 받음)
function skInit() {
  const c = $('ch-sketch'), g = c.getContext('2d', { willReadFrequently: true });
  g.fillStyle = '#FFFFFF'; g.fillRect(0, 0, c.width, c.height);
  let drawing = false, last = null;
  const at = e => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) * c.width / r.width, (e.clientY - r.top) * c.height / r.height]; };
  const stroke = (a, b, e) => {
    const k = e.pointerType === 'pen' && e.pressure > 0 ? 0.4 + e.pressure * 1.2 : 1;
    g.strokeStyle = ch.sk.erase ? '#FFFFFF' : ch.sk.color;
    g.lineWidth = (ch.sk.erase ? ch.sk.size * 2.5 : ch.sk.size) * k;
    g.lineCap = 'round'; g.lineJoin = 'round';
    g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0] + 0.01, b[1]); g.stroke();
  };
  c.addEventListener('pointerdown', e => {
    e.preventDefault();
    drawing = true; c.setPointerCapture(e.pointerId);
    ch.sk.undo.push(g.getImageData(0, 0, c.width, c.height));
    if (ch.sk.undo.length > 30) ch.sk.undo.shift();
    last = at(e); stroke(last, last, e);
  });
  c.addEventListener('pointermove', e => { if (!drawing) return; const p = at(e); stroke(last, p, e); last = p; });
  const end = () => { if (!drawing) return; drawing = false; ch.sk.dirty = !skBlank(); ch.sk.ver++; renderCh(); };
  c.addEventListener('pointerup', end); c.addEventListener('pointercancel', end);
}
function skBlank() {
  const c = $('ch-sketch'), d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, c.width, c.height).data;
  for (let i = 0; i < d.length; i += 16) if (d[i] < 245 || d[i + 1] < 245 || d[i + 2] < 245) return false;
  return true;
}
function skUndo() {
  const c = $('ch-sketch'), img = ch.sk.undo.pop();
  if (!img) return;
  c.getContext('2d').putImageData(img, 0, 0);
  ch.sk.dirty = !skBlank(); ch.sk.ver++; renderCh();
}
function skClear() {
  const c = $('ch-sketch'), g = c.getContext('2d', { willReadFrequently: true });
  ch.sk.undo.push(g.getImageData(0, 0, c.width, c.height));
  g.fillStyle = '#FFFFFF'; g.fillRect(0, 0, c.width, c.height);
  ch.sk.dirty = false; ch.sk.ver++; renderCh();
}

// ---- 전에 만든 그림: 캐릭터·그림 결과
async function chGallery(more) {
  const seq = ++ch.gal.seq, t = ch.gtype;
  if (!more) { ch.gal.items = []; ch.gal.before = null; ch.gal.more = false; }
  ch.gal.busy = true; ch.gal.err = ''; renderCh();
  try {
    const d = await mfApi(`${MF}api/jobs?type=${t}&project=all&limit=24${ch.gal.before ? `&before=${ch.gal.before}` : ''}`);
    if (seq !== ch.gal.seq) return;
    const jobs = d.jobs || [];
    for (const j of jobs) {
      if (j.status !== 'done') continue;
      (j.files || []).filter(f => f.kind === 'image').forEach((f, i) => ch.gal.items.push({ key: `j${j.id}-${i}`, url: MF + f.url, job: j.id, index: i, name: f.view || '' }));
    }
    ch.gal.before = jobs.length ? jobs[jobs.length - 1].id : null;
    ch.gal.more = !!d.more;
  } catch (e) { if (seq === ch.gal.seq) ch.gal.err = e.message; }
  if (seq === ch.gal.seq) { ch.gal.busy = false; renderCh(); }
}
async function chGalPick(it) {
  ch.gal.pick = { ...it, c: null }; renderCh();
  try {
    const r = await fetch(it.url, { credentials: 'same-origin', cache: 'no-store' });
    if (!r.ok) throw new Error(tl('그림을 못 받았어요({status})', { status: r.status }));
    const c = await imgCanvas(await r.blob());
    if (ch.gal.pick && ch.gal.pick.key === it.key) { ch.gal.pick.c = c; chRules(); }
  } catch (e) { ch.gal.err = e.message; if (ch.gal.pick && ch.gal.pick.key === it.key) ch.gal.pick = null; }
  renderCh();
}

// ---- ② 앞·옆·뒤 만들기
// 네 발 스케치라도 "character turnaround sheet"·"character" 낱말에 끌려 두 발로 서기 쉬움
// 앞모습은 앞발을 팔처럼 들기도 함 → 앞모습을 "배가 아니라 가슴, 앞발 둘이 땅에"로 더 못 박음
// → 네 발일 땐 "character" 를 빼고 세 모습마다 네 발로 선 모양을 하나하나 적음. 사진·스케치는 네 발로 못 박고, 만들어 둔 그림은 원래 서는 모양을 따름
// ================================================================ 무엇이든 펫 — 칸별 표현(그 대상다운 행동·모양을 AI 가 정함)
// 펫마다 { what, body, shape(영어), shapeKo, acts: { 칸: { ko, en } }, use: { 칸: 대신 쓸 칸 }, extra: [{ ko, en }] }.
// AI(에이전트 plan·newpet)나 사람(칸을 두 번 눌러)이 정함. 없는 칸은 몸 기준 표(MF_BODY)의 기본 표현.
const PLAN_KEY = 'petStudio.plan';
function planClean(p) {
  if (!p || typeof p !== 'object') return null;
  const s = v => (typeof v === 'string' ? v.trim() : ''), o = { what: s(p.what), shape: s(p.shape), shapeKo: s(p.shapeKo || p.shape_ko), moves: s(p.moves), movesKo: s(p.movesKo || p.moves_ko), traits: s(p.traits), traitsKo: s(p.traitsKo || p.traits_ko), views: s(p.views), viewsKo: s(p.viewsKo || p.views_ko), acts: {}, use: {}, extra: [] };
  if (s(p.key)) o.key = s(p.key);
  if (BASE_LEGS.includes(p.body)) o.body = p.body;
  for (const [k, v] of Object.entries(p.acts && typeof p.acts === 'object' ? p.acts : {})) if (BY[k] && (!BY[k].pick || k === 'wallplay') && v && s(v.ko)) o.acts[k] = { ko: s(v.ko), en: s(v.en), ...(v.me ? { me: 1 } : {}) };
  for (const [k, v] of Object.entries(p.use && typeof p.use === 'object' ? p.use : {})) if (BY[k] && BY[v] && k !== v && k !== 'idle' && !BY[k].pick && !BY[v].pick) o.use[k] = v;
  for (const k of Object.keys(o.use)) { if (o.use[o.use[k]]) delete o.use[k]; else delete o.acts[k]; } // 대신 쓰는 칸은 한 번만 건너감
  for (const x of Array.isArray(p.extra) ? p.extra : []) if (x && s(x.ko)) o.extra.push({ ko: s(x.ko), en: s(x.en) });
  if (p.by) o.by = s(p.by);
  if (+p.v > 0) o.v = +p.v;
  // 예전 판(v 없음)에서 AI 가 정한 바퀴·날개 몸의 칸 표현("부스터 불꽃을 뿜으며 솟구침" 같은 한 줄)은 버림 — 다시 쓴 표 문장
  // (경사로로 벽 오르기·가스로 자세 잡기·문 열고 닫기·제자리 드리프트)이 그 자리를 씀. 사람이 고친 칸(me)과 대신 쓰는 칸은 그대로. 새로 정한 규칙(v 2)은 그대로
  if (o.by === 'ai' && !o.v && (o.body === 'wheel' || o.body === 'wing')) for (const [k, v] of Object.entries(o.acts)) if (!v.me) { delete o.acts[k]; o.old = (o.old || 0) + 1; }
  return o.what || o.body || o.shape || o.shapeKo || o.traits || o.traitsKo || o.movesKo || o.viewsKo || Object.keys(o.acts).length || Object.keys(o.use).length || o.extra.length ? o : null;
}
// 지금 펫의 표현: 이름으로 저장한 것 → 확정한 캐릭터에 실린 것 → (아직 캐릭터 전이면) 1단계에서 정한 것
function mfPlan() { const k = basePet(); return (k && planClean(jsGet(PLAN_KEY)[k])) || planClean(ch.char ? ch.char.plan : k ? null : ch.plan); }
function planSave(p) {
  p = planClean(p);
  const k = basePet();
  // 이름이 있으면 늘 이름으로 저장(mfPlan 이 이름으로 먼저 읽음). 확정한 캐릭터 없이 묶음으로 연 펫은 ch.plan 에만 들어가
  // mfPlan 이 못 읽어 — 칸 설명을 고쳐도 사라졌음
  if (k) { const all = jsGet(PLAN_KEY); if (p) all[k] = p; else delete all[k]; jsSet(PLAN_KEY, all); if (ch.char) ch.char.plan = p; charPut(k, 'plan', p); }
  if (!ch.char || !k) ch.plan = p;
  st.rev++; refresh();
}
function planFix() { const k = basePet(); if (!k || !ch.char || !ch.char.plan) return; const all = jsGet(PLAN_KEY); if (!all[k]) { all[k] = ch.char.plan; jsSet(PLAN_KEY, all); charPut(k, 'plan', all[k]); } }
// 사람이 칸 표현을 고침(빈 글 = 기본으로 되돌림). 영어 문장(en)은 설명 고치기 창이 AI 로 맞춘 것 — 없으면 만들 때 한국어 설명을 그대로 붙임
function planEdit(id, ko, en) {
  const p = mfPlan() || { acts: {}, use: {}, extra: [] }; ko = String(ko || '').trim(); en = String(en || '').trim(); if (/[가-힣]/.test(en)) en = ''; // 영어 문장 칸에 한국어가 섞이면 버림(문장부호 — · ’ 는 그대로)
  delete p.use[id];
  if (ko) p.acts[id] = { ko, en, me: 1 }; else delete p.acts[id];
  planSave(p);
}
// 한 칸이 지금 어떻게 보이나 — { text, kind: 'use'|'ai'|'me'|'' }
function planCell(plan, legs, id) {
  if (plan && plan.use[id]) return { text: tl('대신 {name}', { name: tl(BY[plan.use[id]].ko) }), kind: 'use' };
  if (plan && plan.acts[id]) return { text: plan.acts[id].ko, kind: plan.acts[id].me ? 'me' : 'ai' };
  const a = (MF_BODY[legs] || MF_BODY.two).act[id];
  return { text: tl((MF_ALT[legs] || {})[id] || (a ? a[0] : '')), kind: '' };
}
const planSlotLines = () => ['동작 칸(id · 이름 · 앱이 언제 쓰나) — 칸은 이대로 두고 칸마다 표현만 정함:', ...ALL.filter(m => (!m.pick || m.id === 'wallplay') && !m.extra).map(m => `- ${m.id} · ${m.ko} · ${m.when}${m.id === 'wallplay' ? ' (바퀴 몸만 — 경사로 같은 것을 내어 타고 벽으로 올라탔다 내려오기. 다른 몸이면 비워 둠)' : ''}`)].join('\n');
// 글자를 두 번 눌러 고치기(동작 설명 칸과 같은 방식): Enter 저장 · Esc 취소
function dblEdit(span, get, save) {
  span.title = (span.title ? span.title + ' · ' : '') + tl('두 번 눌러 고치기');
  span.tabIndex = 0; span.setAttribute('role', 'button'); span.onkeydown = e => { if (e.key === 'Enter' || e.key === 'F2') span.ondblclick(e); }; // 자판으로도: Tab 으로 가서 Enter
  span.ondblclick = e => {
    e.preventDefault(); e.stopPropagation();
    const i = el('input', 'dbl-in'); i.value = get(); i.setAttribute('aria-label', tl('표현 고치기'));
    let done = false; const end = ok => { if (done) return; done = true; const v = i.value; i.remove(); if (ok) save(v); else refresh(); };
    i.onkeydown = ev => { ev.stopPropagation(); if (ev.key === 'Enter') { ev.preventDefault(); end(true); } if (ev.key === 'Escape') end(false); };
    i.onblur = () => end(true); i.onclick = ev => ev.stopPropagation();
    span.replaceWith(i); i.focus(); i.select();
  };
}
// 1단계 칸별 표현 판
const NARROW = matchMedia('(max-width: 799px)');
NARROW.addEventListener('change', () => renderPlan());
function renderPlan() {
  const box = $('ch-plan-grid'); if (!box) return;
  $('ch-drop').classList.toggle('slim', NARROW.matches && !ch.photo && !!((ch.what || '').trim() || ch.plan)); // 좁은 화면에서 글만으로 만들 땐 빈 재료 칸을 낮춤. 넓은 화면은 재료 칸 320px 그대로
  if (box.querySelector('.dbl-in')) return; // 고치는 중엔 다시 그리지 않음
  const b = chBase(), plan = planClean(ch.plan), sig = JSON.stringify([b.legs, plan, ch.planBusy, ch.what]);
  { // 안전 기준에 걸렸거나 검사를 못 했으면 그 자리에 한 줄
    const g = ch.guard && ch.guard.key === chMatKey() && !ch.guard.ok ? ch.guard : null, gb = $('ch-guard');
    gb.hidden = !g; gb.textContent = g ? guardSay(g, '쓰지 않았어요') : ''; gb.className = 'ch-guard' + (g && g.failed ? ' fail' : '');
  }
  if (box._sig !== sig && !$('ch-rule').querySelector('.dbl-in')) {
    // 규칙 줄: 무엇 · 몸 기준 · 움직임 · 앞·옆·뒤 모양 — 두 번 눌러 고침(몸 기준은 아래 칩에서)
    const rows = $('ch-rule'); rows.replaceChildren();
    const row = (lab, text, edit) => { const r = el('div', 'rl'), t = el('span', text ? '' : 'muted', text || (edit ? tl('아직 안 정함 — 두 번 눌러 적기') : '—')); if (edit) { dblEdit(t, () => text || '', edit); r.ondblclick = e => t.ondblclick(e); } r.append(el('b', '', lab), t); rows.append(r); };
    const setKo = k => v => { const p = planClean(ch.plan) || { acts: {}, use: {}, extra: [] }; p[k + 'Ko'] = String(v || '').trim(); p[k] = ''; ch.plan = planClean(p); st.rev++; renderCh(); };
    row(tl('무엇'), (plan && plan.what) || (ch.what || '').trim(), v => { v = String(v || '').trim(); const p = planClean(ch.plan) || { acts: {}, use: {}, extra: [] }; p.what = v; ch.plan = planClean(p); renderCh(); });
    row(tl('몸 기준'), `${tl(BASE_KO[b.legs])}${plan && plan.shapeKo ? ` — ${plan.shapeKo}` : ''}`, plan || LEGGED.has(b.legs) ? setKo('shape') : null);
    row(tl('움직임'), plan && plan.movesKo, setKo('moves'));
    row(tl('앞·옆·뒤 모양'), plan && plan.viewsKo, setKo('views'));
  }
  if (box._sig !== sig) {
    box._sig = sig; box.replaceChildren();
    for (const m of ALL) {
      if (m.extra) continue;
      if (pickOn(m)) { const cell = el('div', 'pl'); cell.title = `${tl(m.ko)} — ${tl(m.when)}`; cell.append(el('b', '', tl(m.ko)), el('span', '', tl('{list} 영상에서 골라 넣어요', { list: m.pick.map(k => tl(BY[k].ko)).join('·') }))); box.append(cell); continue; }
      const c = planCell(plan, b.legs, m.id), cell = el('div', 'pl' + (c.kind ? ' ' + c.kind : '')), t = el('span', '', c.text);
      cell.title = `${tl(m.ko)} — ${tl(m.when)}`;
      dblEdit(t, () => (plan && plan.acts[m.id] ? plan.acts[m.id].ko : c.kind === 'use' ? '' : c.text), v => planEdit(m.id, v)); cell.ondblclick = e => t.ondblclick(e); // 칸 어디를 두 번 눌러도
      cell.append(el('b', '', tl(m.ko)), t); box.append(cell);
    }
  }
  const ai = plan && plan.by === 'ai', shape = plan && (plan.shapeKo || '');
  $('ch-plan-note').textContent = ch.planBusy ? tl('안전 기준을 확인하고 이 펫의 규칙을 정하는 중…')
    : ai ? tl('AI 가 재료를 보고 정했어요 — 시안과 동작이 이 규칙을 따라요 · 칸을 두 번 누르면 고쳐요')
    : tl("재료를 넣으면 AI 가 먼저 정해요 — 지금은 몸 기준 '{base}'의 기본 표현이에요 · 칸을 두 번 누르면 고쳐요", { base: tl(BASE_KO[b.legs]) });
  { // 동작 표현 칸은 접어 둠(22칸이 재료 칸을 밀어내 왼쪽이 잘려 보임). 한 줄을 누르면 지금 격자 그대로
    const t = $('ch-acts-t'), open = !!ch.actsOpen;
    t.textContent = tl('동작 표현 {n}개 {mark}', { n: box.children.length, mark: open ? '▾' : '▸' }); t.setAttribute('aria-expanded', String(open)); box.hidden = !open;
  }
  const ex = $('ch-plan-extra'), list = plan ? plan.extra : [];
  ex.hidden = !list.length || !ch.actsOpen;
  if (list.length) ex.textContent = tl('이 펫만의 동작 제안: {list} — 적어만 둬요. 아이콘펫 앱이 아직 이 동작을 쓰지 못해 만들지 않아요.', { list: list.map(x => x.ko).join(' · ') });
  $('ch-plan-ai').disabled = !!ch.planBusy; $('ch-plan-ai').textContent = ch.planBusy ? tl('정하는 중…') : ai ? tl('AI 가 다시 정하기') : tl('AI 가 규칙 정하기');
}
// ── 안전 기준(노출·폭력·마약 같은 것) ──
// 판정은 앱의 api/petguard(그 사람이 붙인 AI)가 함. 답: { ok } | { ok:false, rule, why } | { ok:false, failed:true, why }.
// 검사를 못 하면 통과시키지 않음. 걸리면 그 자리에서 멈추고 기준 이름·까닭을 한 줄로.
async function guardAsk(place, o) {
  try { const g = await mfApi(`${MF}api/petguard`, { json: { place, ...o } }); return g && typeof g.ok === 'boolean' ? g : { ok: false, failed: true, why: tl('검사 답을 알아볼 수 없었어요') }; }
  catch (e) { return { ok: false, failed: true, why: e.message || tl('검사에 닿지 못했어요') }; }
}
const guardSay = (g, did = '만들지 않았어요') => g.failed ? tl('검사를 못 해서 멈췄어요, 다시 해 주세요 — {why}', { why: g.why || tl('까닭 모름') }) : tl('{rule} 기준에 걸려 {did} — {why}', { rule: g.rule, did: tl(did), why: g.why || tl('안전 기준') });
// 만들기 문장: 같은 글은 이 화면에서 한 번만 물음(통과한 것만 기억)
const guardOk = new Set();
async function guardText(text) {
  if (guardOk.has(text)) return null;
  const g = await guardAsk('prompt', { text });
  if (g.ok) { guardOk.add(text); return null; }
  return g;
}
// 다 만든 그림·영상(첫 장면): 통과·걸림을 이 브라우저에 기억(검사 실패는 기억하지 않아 다음에 다시 검사)
const GATE_KEY = 'petStudio.gate';
async function guardResult(job, index = 0) {
  const k = `${job}:${index}`, all = jsGet(GATE_KEY);
  if (all[k] === 1) return null;
  if (all[k] && all[k].rule) return all[k];
  const g = await guardAsk('result', { job, index });
  if (g.failed) return g;
  const now = jsGet(GATE_KEY); now[k] = g.ok ? 1 : { ok: false, rule: g.rule, why: g.why }; jsSet(GATE_KEY, now);
  return g.ok ? null : g;
}
// 지금 재료(그림 열쇠 + 글)가 판정을 통과했나
const chMatKey = () => { const src = chSrc(); return `${src ? src.key : ''}|${(ch.what || '').trim()}|${(ch.look || '').trim()}`; };
const chJudged = () => !!(ch.guard && ch.guard.key === chMatKey() && ch.guard.ok);
// 재료를 넣는 순간: 안전 기준 판정과 "이 펫의 규칙"을 한 번에(글 AI 한 번 — 그림·영상 크레딧 없음). force = [AI 가 다시 정하기]
async function chRules(force) {
  const src = chSrc(), what = (ch.what || '').trim();
  if (!src && !what) { if (force) { chSay(tl('무엇인지 위 칸에 한 줄 적거나 재료를 넣어 주세요'), 'bad'); $('ch-what').focus(); } return false; }
  if (ch.planBusy) return false;
  const key = chMatKey();
  if (!force && ch.guard && ch.guard.key === key && !ch.guard.failed) return ch.guard.ok;
  const mkey = `${src ? src.key : ''}|${what}`, keep = !force && ch.plan && ch.plan.key === mkey; // 같은 재료의 규칙은 다시 정하지 않음(사람이 고친 칸을 지키려고)
  ch.planBusy = true; chSay(''); renderCh();
  let g;
  try {
    const refs = src ? [await chRefOf(src)] : [];
    const text = [what, ch.look].filter(Boolean).join('\n');
    g = await guardAsk('material', { text, refs, plan: !keep, context: keep ? '' : planSlotLines() });
  } catch (e) { g = { ok: false, failed: true, why: e.message || tl('재료를 올리지 못했어요') }; }
  ch.planBusy = false;
  if (key !== chMatKey()) { renderCh(); return false; } // 그사이 재료가 바뀜 — 새 재료로 다시
  ch.guard = { key, ...g };
  if (!g.ok) { chSay(''); renderCh(); return false; } // 까닭은 규칙 자리의 알림 한 줄(#ch-guard)에
  if (!keep) {
    const p = planClean({ ...(g.plan || {}), key: mkey, by: 'ai', v: 2 });
    if (p && (p.body || Object.keys(p.acts).length)) {
      if (!p.what) p.what = what;
      ch.plan = p; if (p.body) ch.base = { ...ch.base, legs: p.body };
      if (!what && p.what) { ch.what = p.what; $('ch-what').value = p.what; ch.plan.key = `${src ? src.key : ''}|${p.what}`; ch.guard.key = chMatKey(); }
      chSay(tl('AI 가 이 펫의 규칙을 정했어요 — 몸 기준 {base} · 표현 {n}칸', { base: tl(BASE_KO[p.body || chBase().legs]), n: Object.keys(p.acts).length }) + (Object.keys(p.use).length ? tl(' · 대신 쓰는 칸 {n}', { n: Object.keys(p.use).length }) : ''));
    } else chSay(tl('안전 기준은 통과했지만 AI 가 규칙을 정하지 못했어요 — 몸 기준의 기본 표현을 써요. [AI 가 다시 정하기]로 다시 해 볼 수 있어요'));
  }
  renderCh(); return true;
}
// AI 가 몸 기준과 칸별 표현을 정함 — 에이전트와 같은 길(api/petagent). 글만 보고 정함(그림은 못 봄)
async function chPlanAsk() {
  const what = (ch.what || '').trim();
  if (!what) { chSay(tl('무엇인지 위 칸에 한 줄 적어 주세요 — AI 는 글을 보고 정해요(그림은 못 봐요)'), 'bad'); $('ch-what').focus(); return; }
  if (ch.planBusy) return;
  ch.planBusy = true; chSay(''); renderCh();
  try {
    const n = typeof agOptNow === 'function' ? agOptNow() : null;
    const context = ['[지금 상태]', '지금 화면: 새 펫 만드는 중(1단계 재료) — 연 펫 없음', `만들 대상: ${what}`, ch.look ? `더 적은 것: ${ch.look}` : '',
      planSlotLines()].filter(Boolean).join('\n');
    const d = await mfApi(`${MF}api/petagent`, { json: { text: `"${what}"을(를) 펫으로 만들 거예요. 이 대상의 몸 기준과 칸별 표현을 정해 주세요(plan 하나만, newpet 은 쓰지 않음).`, context, ...(n ? { ai: n.ai.id, model: n.model ? n.model.id : '', effort: n.effort } : {}) } });
    const a = (Array.isArray(d.actions) ? d.actions : []).find(a => a && (a.do === 'plan' || a.do === 'newpet'));
    const p = a && planClean({ ...a, what, by: 'ai', v: 2 });
    if (!p || !(p.body || Object.keys(p.acts).length)) throw new Error(d.reply || tl('AI 가 칸별 표현을 정하지 못했어요 — 다시 눌러 주세요'));
    ch.plan = p; if (p.body) ch.base = { ...ch.base, legs: p.body };
    chSay(tl('AI 가 정했어요 — 몸 기준 {base} · 표현 {n}칸', { base: tl(BASE_KO[p.body || chBase().legs]), n: Object.keys(p.acts).length }) + (Object.keys(p.use).length ? tl(' · 대신 쓰는 칸 {n}', { n: Object.keys(p.use).length }) : ''));
  } catch (e) { chSay(e.message || tl('AI 에 닿지 못했어요'), 'bad'); }
  ch.planBusy = false; renderCh();
}

