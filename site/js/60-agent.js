'use strict';
// ---------------------------------------------------------------- 에이전트 창
// 말 + 지금 상태 → api/petagent(그 사람이 붙인 AI) → 답과 할 일(actions) → 이 화면이 그대로 함.
// 영상을 새로 만드는 일(크레딧)은 수정사항만 적어 두고 [만들기] 단추를 보임 — 사람이 눌러야 시작.
const AG_KEY = 'petStudio.agent';
const ag = window.ag = { msgs: [], busy: false };
try { ag.msgs = JSON.parse(localStorage.getItem(AG_KEY) || '[]'); if (!Array.isArray(ag.msgs)) ag.msgs = []; for (const m of ag.msgs) for (const p of (m && m.pets) || []) delete p.busy; } catch (e) { ag.msgs = []; }
const agSave = () => { try { localStorage.setItem(AG_KEY, JSON.stringify(ag.msgs)); } catch (e) { /* 기억만 못 함 */ } };
function agCands(id) { const pet = ($('pet-name').value || '').trim(); return mf.lists && mf.lists.pet === pet ? (mf.lists.map.get(id) || []).map(x => x.j.id) : []; }
// 더한 칸 하나 넣기(창·에이전트 공용) — 칸만 생기고 만들기는 사람이 누름
function extraAdd(a) {
  const ko = String(a.name || a.ko || '').trim(); if (!ko) return tl('감정·행동 더하기: 이름이 없어 건너뜀');
  const when = EXTRA_WHEN[a.when] ? a.when : 'solo', list = extraList();
  if (list.some(x => x.ko === ko)) return tl("'{ko}'는 이미 있는 동작이에요", { ko });
  let id; do { id = `x-${when}-${Math.random().toString(36).slice(2, 8)}`; } while (list.some(x => x.id === id) || !EXTRA_ID.test(id));
  const what = String(a.what || '').trim(), en = /^[\x20-\x7E\s]+$/.test(String(a.en || '').trim()) ? String(a.en).trim() : '';
  extraSave([...list, { id, ko, what, en, loop: a.loop === true, view: a.view === 'side' || a.view === 'front' ? a.view : viewGuess(`${what} ${en}`) }]);
  st.sel = id; st.mine = true; st.rev++; refresh(); renderMf();
  return tl("'{ko}' 칸을 더했어요 — {when} 나와요 · 영상은 [만들기]를 눌러야 만들어요", { ko, when: tl(EXTRA_WHEN[when][0]) });
}
// 더하기·고치기 창. cur = 고칠 칸(없으면 새로)
const exd = { cur: null, base: null, when: 'solo', loop: false, en: '', enFor: '', view: 'front', busy: false, asked: '' }; // base = 설명을 고치는 기본 동작 id(56-game baseOpen)
function extraOpen(cur) {
  const d = $('ex-dlg'); exd.cur = cur || null; exd.when = cur ? cur.when : 'solo'; exd.loop = cur ? cur.loop : false; exd.en = cur ? cur.en : ''; exd.enFor = cur && cur.en ? cur.what : ''; exd.view = cur ? cur.view || 'front' : 'front'; exd.busy = false; exd.viewSet = !!cur; exd.asked = cur ? cur.ko : ''; exd.base = null; $('ex-name').readOnly = false;
  $('ex-name').value = cur ? cur.ko : ''; $('ex-what').value = cur ? cur.what : ''; $('ex-note').textContent = ''; $('ex-note').className = 'muted';
  extraDraw(); d.showModal(); $('ex-name').focus();
}
function extraDraw() {
  const cur = exd.cur, name = $('ex-name').value.trim();
  const base = exd.base; $('ex-name').readOnly = !!base;
  $('ex-title').textContent = base ? tl("'{ko}' 설명 고치기", { ko: tl(BY[base].ko) }) : cur ? tl("'{ko}' 고치기", { ko: cur.ko }) : tl('감정·행동 더하기');
  for (const k of ['ex-when', 'ex-loop', 'ex-view']) $(k).closest('.field').hidden = !!base; $('ex-feel').hidden = !!base; // 기본 동작은 이름·언제·되풀이·방향이 정해져 있음
  const w = $('ex-when'); w.replaceChildren();
  for (const [k, v] of Object.entries(EXTRA_WHEN)) { const b = el('button', '', tl(v[0])); b.type = 'button'; b.setAttribute('aria-pressed', String(exd.when === k)); b.disabled = !!cur && k !== cur.when && mfBusy(cur.id); b.title = b.disabled ? tl('이 동작 영상을 만드는 중이에요 — 끝난 뒤에 바꿀 수 있어요') : ''; b.onclick = () => { exd.when = k; extraDraw(); }; w.append(b); }
  for (const b of $('ex-loop').children) { b.setAttribute('aria-pressed', String((b.dataset.loop === '1') === exd.loop)); b.onclick = () => { exd.loop = b.dataset.loop === '1'; extraDraw(); }; }
  $('ex-like').textContent = base ? tl('앱이 정한 동작이라 이름·언제·방향은 그대로예요 — {view} 그림에서 시작, {loop} · 고친 설명은 이 펫에만 남고, [다시 만들기]를 눌러야 새 영상이 돼요', { view: exd.view === 'side' ? tl('옆모습') : tl('앞모습'), loop: exd.loop ? tl('되풀이') : tl('한 번') }) : tl('아직 안 만들었을 때: 그 상황엔 원래 동작({orig})이 그대로 나와요 · 만든 뒤엔 그 상황에서 절반쯤 이 동작이 나와요{move}', { orig: tl(EXTRA_WHEN[exd.when][1]), move: cur && exd.when !== cur.when ? tl(' · 언제를 바꿔도 고른 영상·크기·자리·수정사항은 그대로 따라가요') : '' });
  $('ex-ok').textContent = cur || base ? tl('고치기') : tl('더하기'); $('ex-ok').disabled = !name || !!exd.busy || (!!base && !$('ex-what').value.trim()); // 기본 동작 설명을 비우고 고치기 = 막음(되돌리기는 [기본 설명으로]) $('ex-ai').disabled = !name || !!exd.busy; $('ex-ai').textContent = exd.busy === 'en' ? 'AI 가 영어 문장을 맞추는 중…' : exd.busy ? 'AI 가 쓰는 중…' : 'AI 가 자세히 쓰기';
  const sideOk = !!(ch.char && chSidePic()); // 진짜 옆 그림이 없으면 걷기 옆 칸 → 돌아서기 첫 칸(06ee539)
  for (const b of $('ex-view').children) { const v = b.dataset.view; b.setAttribute('aria-pressed', String(exd.view === v)); b.disabled = v === 'side' && !sideOk; b.title = v === 'side' && !sideOk ? tl('옆모습 그림이 없어요 — 캐릭터 옆 그림이나 걷기 칸이 있으면 골라져요') : ''; b.onclick = () => { exd.view = v; exd.viewSet = true; extraDraw(); }; }
  { const p = base && mfPlan(), o = p && p.acts[base]; $('ex-del').hidden = base ? !(o && o.me) : !cur || EXTRA_STD_IDS.has(cur.id); $('ex-del').textContent = base ? tl('기본 설명으로') : tl('이 칸 빼기'); }
  extraFull();
}
// 창 안 미리 보기: 영상 모델에 실제로 가는 문장 전체(보여 주고 넘기기)
function extraFull() {
  const name = $('ex-name').value.trim(), what = $('ex-what').value.trim(), stale = !!what && what !== exd.enFor;
  if (exd.base) return baseFull(what, stale);
  const x = { id: exd.cur ? exd.cur.id : 'x-solo-new', ko: name || '새 동작', what, en: stale ? '' : exd.en, loop: exd.loop, view: exd.view };
  let t = '', mine = '';
  try { t = mfRefined(x.id, x, exd.loop ? 'on' : 'off', mfHas(), [mf.fixAll].map(v => (v || '').trim()).filter(Boolean).join('. ')).text; mine = `${extraAct(x)[1]}${mfBaseLine(x.id, x)}`; } catch (e) { t = ''; }
  const pre = $('ex-full'), i = mine ? t.indexOf(mine) : -1; pre.replaceChildren();
  if (!t) pre.textContent = tl('(펫을 연 뒤에 보여요)');
  else if (i < 0) pre.textContent = t;
  else { const b = el('b', null, mine); b.title = tl('이 동작 문장(나머지는 모든 동작에 늘 붙는 캐릭터·크기·화면 규칙)'); pre.append(t.slice(0, i), b, t.slice(i + mine.length)); }
  $('ex-full-n').textContent = stale ? tl('— 한국어 설명을 고쳤어요: [{btn}]를 누르면 AI 가 영어 문장을 맞춘 뒤 저장해요', { btn: exd.cur ? tl('고치기') : tl('더하기') }) : x.en ? tl('— AI 가 쓴 단계별 영어 문장이 들어가요') : tl('— 아직 한국어 설명뿐이에요');
}
// 이름만 보고 나머지를 AI 가 이 펫의 규칙에 맞춰 채움(글 AI 한 번 — 에이전트와 같은 길, 그림·영상 크레딧 없음)
// 자세히: 시작 자세 → 단계(몇 번·얼마나 빠르게·몸의 어느 부분) → 끝 자세, 영어도 같은 단계로
const EXTRA_ASK = 'what 은 한국어로 자세히 3~5문장: 시작 자세(이 펫의 기준 자세) → 움직임 단계마다 몸의 어느 부분이 어떻게·몇 번·얼마나 빠르게 → 끝 자세(시작 자세로 돌아옴). '
  + 'en 은 같은 내용을 영어 4~7문장으로, 4초 안에 일어나는 시간 순서대로("It starts …", "Then …", "Finally it returns to …"), 몸이 화면 안에서 같은 크기로 제자리에서 하는 움직임만, 카메라·배경·크기 이야기는 적지 않는다. '
  + 'view 는 시작 그림 방향 — 옆에서 봐야 보이는 동작(옆으로 서서 앞발 펀치, 옆으로 달리기 등)만 "side", 나머지는 "front". en 의 방향도 그 view 와 같게(side 면 "seen from the side, facing right").';
async function extraAsk(text) {
  const n = typeof agOptNow === 'function' ? agOptNow() : null;
  const d = await mfApi(`${MF}api/petagent`, { json: { text, context: ['[지금 상태]', agState()].join('\n'), ...(n ? { ai: n.ai.id, model: n.model ? n.model.id : '', effort: n.effort } : {}) } });
  const a = (Array.isArray(d.actions) ? d.actions : []).find(a => a && a.do === 'addmotion');
  if (!a) throw new Error(d.reply || tl('AI 가 채우지 못했어요'));
  return a;
}
async function extraFill(force) {
  const name = $('ex-name').value.trim(), mine = $('ex-what').value.trim(); if (!name || exd.busy || (!force && (exd.asked === name || exd.cur))) return;
  exd.busy = true; exd.asked = name; $('ex-note').textContent = ''; extraDraw();
  try {
    const base = exd.base, ask = base ? `이 펫의 "${name}" 동작(${base} — ${BY[base].tip}, ${exd.view === 'side' ? '옆모습에서 시작' : '앞모습에서 시작'})을 이 펫답게 어떻게 하는지 써 주세요(addmotion 하나만, name 은 "${name}").` : `이 펫에 "${name}" 감정·행동을 더해 주세요(addmotion 하나만).`;
    const a = await extraAsk(`${ask}${mine && force ? ` 사람이 적은 설명이에요 — 뜻은 그대로 두고 자세히 풀어 써 주세요: ${mine}` : ''} ${EXTRA_ASK}`);
    if ($('ex-name').value.trim() === name) {
      $('ex-what').value = a.what || mine; exd.en = a.en || ''; exd.enFor = exd.en ? $('ex-what').value.trim() : '';
      if (!exd.base) { exd.view = a.view === 'side' || a.view === 'front' ? a.view : viewGuess(`${a.what || ''} ${a.en || ''}`); if (!exd.cur && EXTRA_WHEN[a.when]) exd.when = a.when; exd.loop = a.loop === true; }
      $('ex-note').textContent = tl('AI 가 이 펫에 맞춰 자세히 썼어요 — 고쳐도 돼요(고치면 더할 때 영어 문장도 맞춰요)'); $('ex-note').className = 'muted';
    }
  } catch (e) { $('ex-note').textContent = tl('{why} — 이대로 더해도 되고, 직접 적어도 돼요', { why: e.message || tl('AI 에 닿지 못했어요') }); $('ex-note').className = 'bad-t'; }
  exd.busy = false; extraDraw();
}
async function extraOk() {
  const name = $('ex-name').value.trim(), what = $('ex-what').value.trim(); if (!name || exd.busy) return;
  if (exd.base && !what) return;
  if (exd.base && what === exd.orig) { $('ex-dlg').close(); return; } // 기본 동작 설명을 안 고침 — 그대로(표 문장 유지)
  let warn = '';
  if (what && what !== exd.enFor) { // 영어 문장이 이 설명과 안 맞음 → 맞춤
    exd.busy = 'en'; extraDraw();
    try { const a = await extraAsk(`감정·행동 "${name}"의 설명을 뜻 그대로 영상 문장(en)으로 바꿔 주세요(addmotion 하나만, name 은 "${name}", what 은 이 글 그대로): ${what}. ${EXTRA_ASK}`); exd.en = a.en || ''; exd.enFor = exd.en ? what : ''; if (!exd.cur && !exd.base && a.view && !exd.viewSet) exd.view = a.view === 'side' ? 'side' : exd.view; }
    catch (e) { exd.en = ''; exd.enFor = ''; warn = tl(' · 영어 문장을 못 맞춰 한국어 설명을 그대로 넣었어요({why})', { why: e.message || tl('AI 에 닿지 못함') }); }
    exd.busy = false; extraDraw();
    if (!$('ex-dlg').open) return; // 맞추는 사이 [닫기] — 저장하지 않음
  }
  const en = what && what === exd.enFor ? exd.en : '';
  if (exd.base) { const id = exd.base; planEdit(id, what, en); $('ex-dlg').close(); baseSaved(id, what, warn); return; }
  if (exd.cur) { // 고치기: 이름·설명·되풀이·시작 그림·언제(이미 만든 영상은 그대로 — 다시 만들기는 사람이)
    const list = extraList(), id = exd.when !== exd.cur.when ? extraNewId(exd.cur.id, exd.when, list) : exd.cur.id;
    if (id !== exd.cur.id) extraMoveId(exd.cur.id, id);
    extraSave(list.map(x => x.id === exd.cur.id ? { ...x, id, ko: name, what, en, loop: exd.loop, view: exd.view } : x));
    if (st.motions[id]) st.motions[id].loop = exd.loop;
    st.mine = true; st.rev++; refresh(); renderMf(); setStatus(tl("'{name}' 고침 — 이미 만든 영상은 그대로예요(바꾸려면 [만들기]){warn}", { name, warn }));
  } else setStatus(extraAdd({ name, what, en, when: exd.when, loop: exd.loop, view: exd.view }) + warn);
  $('ex-dlg').close();
}
// 더한 동작의 '언제'를 바꾸면 id 가 x-<새 언제>-<같은 꼬리>(꼬리가 겹치면 새 꼬리). 영상은 이름(ko)으로 찾으니 그대로 찾아짐
function extraNewId(old, when, list) {
  let id = `x-${when}-${old.split('-').slice(2).join('-')}`;
  while (list.some(x => x.id === id) || !EXTRA_ID.test(id)) id = `x-${when}-${Math.random().toString(36).slice(2, 8)}`;
  return id;
}
// 옛 id 로 기억한 것을 새 id 로 옮김(더한 동작을 게임 모드에 씀): 고른 영상(picks)·크기·자리(adjust)·수정사항(fix)과 지금 화면의 칸·목록.
// 앱 기억에 남는 옛 id 항목은 동작 목록에 없는 id 라 쓰이지 않음
function extraMoveId(old, id) {
  const pet = extraPet(), now = Date.now(); if (!pet) return;
  const move = (lk, fix) => { const all = memRead(lk), mine = all[pet]; if (!mine || mine[old] === undefined) return; mine[id] = fix(mine[old]); delete mine[old]; try { localStorage.setItem(lk, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ } memTouch(lk, pet, id); memPush(lk); };
  move(PICK_KEY, v => (typeof v === 'number' ? { job: v, t: now } : { ...v, t: now }));
  move(ADJ_KEY, v => ({ ...v, t: now }));
  if (mf.fix[old] !== undefined) { mf.fix[id] = mf.fix[old]; delete mf.fix[old]; }
  const fx = jsGet(FIX_KEY); if (fx[pet] && fx[pet].by && fx[pet].by[old] !== undefined) { fx[pet].by[id] = fx[pet].by[old]; delete fx[pet].by[old]; jsSet(FIX_KEY, fx); }
  if (st.motions[old]) { st.motions[id] = st.motions[old]; delete st.motions[old]; }
  if (mf.jobs[old]) { mf.jobs[id] = mf.jobs[old]; delete mf.jobs[old]; }
  if (mf.lists && mf.lists.pet === pet && mf.lists.map.has(old)) { mf.lists.map.set(id, mf.lists.map.get(old)); mf.lists.map.delete(old); }
  if (st.sel === old) st.sel = id;
}
function extraDel() {
  if (exd.base) { const id = exd.base; planEdit(id, ''); $('ex-dlg').close(); baseSaved(id, ''); return; } // 기본 설명으로
  const cur = exd.cur; if (!cur) return;
  extraSave(extraList().filter(x => x.id !== cur.id)); delete st.motions[cur.id];
  if (st.sel === cur.id) st.sel = 'idle';
  st.mine = true; st.rev++; refresh(); renderMf(); $('ex-dlg').close(); setStatus(tl("'{ko}' 칸을 뺐어요", { ko: cur.ko }));
}
function agState() {
  const open = agOpenPet(), pet = open, home = !open, lines = home ? [`지금 화면: ${wiz.home ? '내 펫 목록' : '새 펫 만드는 중'} — 연 펫 없음(동작은 못 고침, 새 펫 초안은 만들 수 있음)`, ...agPetLines()] : [...agPetLines(), `펫 이름: ${pet || '(아직 없음)'}`, `몸 기준(모든 동작 문장이 따름): ${baseKoRaw(mfBase())}${Object.keys(MF_ALT[mfBase().legs] || {}).length ? ` — 이 몸엔 ${Object.entries(MF_ALT[mfBase().legs]).map(([k, v]) => `${BY[k] ? BY[k].ko : k}=${v}`).join(', ')}` : ''}`, `지금 고른 동작: ${st.sel} (${BY[st.sel].ko})`, `이어받을 동작 지시: ${inhOf(pet) ? `있음(${inhOf(pet).from} 것)` : '없음'}`, '동작 목록(id · 이름 · 상태):'];
  for (const m of home ? [] : ALL) {
    const x = st.motions[m.id], has = x && !x.ph, c = agCands(m.id);
    lines.push(`- ${m.id} · ${m.ko} · ${has ? `칸 ${x.frames.length}개, 빠르기 ${x.fps}, 크기 ${Math.round((x.scale || 1) * 100)}%, 자리 dx ${x.dx || 0} up ${x.up || 0}${x.job ? `, 고른 영상 #${x.job}` : ''}` : '비어 있음'}${c.length ? `, 후보 영상 ${c.map(n => '#' + n).join(' ')}` : ''}${mf.fix[m.id] ? `, 적어 둔 수정사항 "${mf.fix[m.id]}"` : ''}`);
  }
  { const p = mfPlan(); if (!home && p) lines.push(`이 펫의 규칙 — 움직임: ${p.movesKo || '안 적음'} · 앞·옆·뒤 모양: ${p.viewsKo || '안 적음'}`, `이 펫의 칸별 표현(몸 모양: ${p.shapeKo || p.shape || '안 적음'}): ${[...Object.entries(p.acts).map(([k, v]) => `${k}=${v.ko}`), ...Object.entries(p.use).map(([k, v]) => `${k}=대신 ${v}`)].join(', ') || '기본'}`); }
  lines.push(planSlotLines());
  const talk = ag.msgs.filter(m => m.role !== 'err').map(m => `${m.role === 'me' ? '사람' : '에이전트'}: ${m.text}`);
  return `[지금 상태]\n${lines.join('\n')}${talk.length ? `\n\n[앞 대화]\n${talk.join('\n')}` : ''}`;
}
// 할 일 하나 → 한 줄 결과(한 일 / 못 한 까닭)
async function agDo(a) {
  const meta = BY[a.motion]; if (!meta) return tl('{m}: 없는 동작이라 건너뜀', { m: a.motion });
  const m = st.motions[a.motion], has = m && !m.ph, need = () => tl('{m}: 아직 그림이 없어서 못 함', { m: tl(meta.ko) });
  if (a.do === 'select') { st.sel = a.motion; return tl('{m} 열기', { m: tl(meta.ko) }); }
  if (a.do === 'fps') { if (!has) return need(); m.fps = clampInt(a.fps, 1, 60); return tl('{m} 빠르기 초당 {n}장', { m: tl(meta.ko), n: m.fps }); }
  if (a.do === 'size') { if (!has) return need(); sizeSet(a.motion, a.percent / 100); return tl('{m} 크기 {n}%', { m: tl(meta.ko), n: Math.round((st.motions[a.motion].scale || 1) * 100) }); }
  if (a.do === 'move') { if (!has) return need(); sizeSet(a.motion, undefined, a.dx, a.up); const x = st.motions[a.motion]; return tl('{m} 자리 {x}, {y}', { m: tl(meta.ko), x: x.dx || 0, y: x.up || 0 }); }
  if (a.do === 'fit') { if (!has) return need(); if (a.motion === 'idle' || !st.motions.idle) return tl('{m}: 맞출 쉬기 그림이 없어 못 함', { m: tl(meta.ko) }); sizeFit(a.motion); return tl('{m} 쉬기 크기에 맞춤', { m: tl(meta.ko) }); }
  if (a.do === 'reset') { if (!has) return need(); sizeSet(a.motion, 1, 0, 0); return tl('{m} 크기·자리 원래대로', { m: tl(meta.ko) }); }
  if (a.do === 'pick') { if (!agCands(a.motion).includes(a.job)) return tl('{m}: #{job} 은 후보 영상에 없어 못 고름', { m: tl(meta.ko), job: a.job }); if (mfBusy(a.motion) || mf.picking) return tl('{m}: 다른 영상을 넣는 중이라 못 고름', { m: tl(meta.ko) }); await mfPick(a.motion, a.job); return tl('{m} 영상 #{job} 로 바꿈', { m: tl(meta.ko), job: a.job }); }
  if (a.do === 'remake') { if (a.fix) { mf.fix[a.motion] = a.fix; fixSave(); } st.sel = a.motion; return tl('{m} 수정사항 적어 둠 — [만들기]를 누르면 새로 만들어요', { m: tl(meta.ko) }); }
  return '';
}
const AG_EG = [tl('돌아서기 좀 느리게'), tl('걷기를 쉬기 크기에 맞춰'), tl('시무룩은 고개를 더 천천히 숙이게'), tl('이 펫 기준으로 다른 고양이 종류도 만들어 줘')];
const agEg = () => { const open = agOpenPet(), first = (agPetNames()[0] || '복댕이'); return open ? AG_EG : [tl('빨간 테슬라 로드스터 펫 만들어 줘'), tl('{first} 기준으로 아기 호랑이도 만들어 줘', { first }), tl('{first} 기준으로 다른 고양이 종류도 만들어 줘', { first })]; };
// ---- 에이전트로 새 펫 초안("이 고양이 기준으로 다른 고양이 종류도 만들어 줘")
// 답의 newpet 마다 초안 카드: 재료 = 지금 연 펫의 기준 캐릭터 그림, 그림체·몸 기준 = 그 펫 것, 생김새 = 종만 바꿈. 만들기(크레딧)는 카드의 단추를 눌러야 시작
// 지금 연 펫 이름(목록 화면·새 펫 첫 단계면 빈 글)
const agOpenPet = () => (wiz.home || !(ch.char || st.mine) ? '' : ($('pet-name').value || '').trim());
const agLegsOf = name => { const b = baseClean(baseAll()[name]); return b.legs ? b : null; };
// 기준 펫을 이름으로 — 연 펫이든 아니든. 읽기만 함(그 펫의 동작·설정·그림은 건드리지 않음)
//  ① 이 브라우저에 남은 확정 시안(앞·옆·뒤 한 장) ② 그 펫의 작은 그림 ③ 연 펫이면 화면의 앞모습
function agBaseOf(name) {
  const open = agOpenPet(), own = ch.jobs.find(j => j.pet === name && !j.mine && agPetReady(j)), p = (wiz.pets || []).find(x => x.name === name);
  const saved = agLegsOf(name);
  if (name === open && ch.char && ch.char.job && !chMineId(ch.char.job)) { const b = mfBase(); return { pet: name, job: ch.char.job, index: ch.char.index || 0, style: ch.char.style || '3d', body: b.legs === 'two' ? 'two' : 'keep', base: { legs: b.legs, pose: b.pose, view: b.view } }; }
  if (own) { const r = own.res.find(r => r.views), b = saved || baseClean(own.base); return { pet: name, job: own.id, index: r.index || 0, style: own.style || '3d', body: own.body, base: { legs: b.legs || (own.body === 'two' ? 'two' : 'four'), pose: b.pose || 'stand', view: b.view || 'front' } }; }
  if (p && p.thumb) { const legs = saved ? saved.legs : ''; return { pet: name, thumb: p.thumb, style: 'same', body: legs === 'two' ? 'two' : 'keep', base: legs ? { legs, pose: saved.pose || 'stand', view: saved.view || 'front' } : null }; }
  if (name === open && ch.char) { const b = mfBase(); return { pet: name, live: true, style: ch.char.style || 'same', body: b.legs === 'two' ? 'two' : 'keep', base: { legs: b.legs, pose: b.pose, view: b.view } }; }
  return null;
}
const agPetNames = () => [...new Set([agOpenPet(), ...(wiz.pets || []).map(p => p.name), ...ch.jobs.map(j => j.pet)].filter(Boolean))];
// 사람이 말한 이름 → 내 펫 가운데 가장 가까운 것(같음 > 빈칸·대소문자 무시 > 서로 들어 있음 > 글자가 절반 넘게 겹침)
function agFindPet(q) {
  const names = agPetNames(), n = t => String(t || '').replace(/\s+/g, '').toLowerCase(), k = n(q); if (!k) return '';
  const hit = names.find(x => x === q) || names.find(x => n(x) === k) || names.find(x => n(x).includes(k) || k.includes(n(x)));
  if (hit) return hit;
  let best = '', score = 0; for (const x of names) { const a = new Set(n(x)), c = [...new Set(k)].filter(ch1 => a.has(ch1)).length / Math.max(a.size, new Set(k).size); if (c > score) { score = c; best = x; } }
  return score > .5 ? best : '';
}
const agPetLines = () => { const names = agPetNames(); return [`내 펫 목록(이름 · 기준 그림 · 몸 기준) — 새 펫 초안의 기준으로 쓸 수 있음:`, ...(names.length ? names.map(x => { const b = agBaseOf(x); return `- ${x} · 기준 그림 ${b ? '있음' : '없음'} · ${b && b.base ? baseKoRaw(b.base) : '몸 기준 아직 모름(그림을 따름)'}`; }) : ['- (아직 없음)'])]; };
// 에이전트가 정한 칸별 표현: 연 펫이면 그 펫에(준 칸만 바꿈), 새 펫 1단계면 거기에
function agPlan(a, open) {
  const p = planClean({ ...a, by: 'ai', v: 2 }); if (!p) return tl('표현: 정한 것이 없어 건너뜀');
  const n = Object.keys(p.acts).length, u = Object.keys(p.use).length, tail = tl('표현 {n}칸', { n }) + (u ? tl(' · 대신 쓰는 칸 {n}', { n: u }) : '');
  if (!open) { if (wiz.home) return tl('표현: 연 펫이 없어서 못 함 — 펫을 열거나 새 펫 만들기에서 말해 주세요'); { const c0 = planClean(ch.plan); ch.plan = c0 ? planClean({ ...c0, ...p, shape: p.shape || c0.shape, shapeKo: p.shapeKo || c0.shapeKo, moves: p.movesKo ? p.moves : c0.moves, movesKo: p.movesKo || c0.movesKo, views: p.viewsKo ? p.views : c0.views, viewsKo: p.viewsKo || c0.viewsKo, acts: { ...c0.acts, ...p.acts }, use: { ...c0.use, ...p.use }, extra: p.extra.length ? p.extra : c0.extra, what: c0.what || p.what, key: c0.key }) : { ...p, what: p.what || (ch.what || '').trim() }; for (const k of Object.keys(p.acts)) delete ch.plan.use[k]; } if (p.body) ch.base = { ...ch.base, legs: p.body }; renderCh(); return tl('새 펫의 칸별 표현을 정함 — {tail}', { tail }); }
  const cur = mfPlan() || { acts: {}, use: {}, extra: [] }, use = { ...cur.use, ...p.use }, acts = { ...cur.acts, ...p.acts };
  for (const k of Object.keys(p.acts)) delete use[k]; for (const k of Object.keys(p.use)) delete acts[k];
  planSave({ ...cur, shape: p.shape || cur.shape, shapeKo: p.shapeKo || cur.shapeKo, moves: p.movesKo ? p.moves : cur.moves, movesKo: p.movesKo || cur.movesKo, views: p.viewsKo ? p.views : cur.views, viewsKo: p.viewsKo || cur.viewsKo, acts, use, extra: p.extra.length ? p.extra : cur.extra, by: 'ai', v: 2 });
  return tl('{open}의 칸별 표현을 바꿈 — {tail} · 이미 만든 영상은 그대로(다시 만들기는 [만들기]를 눌러야)', { open, tail });
}
function agNewPet(a, pets) {
  const open = agOpenPet(), sp = String(a.species || a.name || '').trim(), label = String(a.name || sp).trim();
  if (!sp) return tl('새 펫: 종 이름이 없어 건너뜀');
  const plan = planClean({ ...a, what: label, by: 'ai', v: 2 });
  if (a.fresh === true || (!String(a.from || '').trim() && !open)) { // 기준 펫 없이 새 대상(글만)
    const legs = (plan && plan.body) || baseGuessText(`${sp} ${a.look || ''}`) || 'four', used = new Set([...agPetNames(), ...pets.map(p => p.name)]);
    let name = label; for (let i = 2; used.has(name); i++) name = `${label} ${i}`;
    pets.push({ name, species: sp, en: String(a.en || '').trim(), look: String(a.look || '').trim() || sp, plan, base: { pet: '', fresh: true, style: ch.style || '3d', body: legs === 'two' ? 'two' : 'keep', base: { legs, pose: 'stand', view: 'front' } } });
    return tl('새 펫 초안 {name}{sp} — {how} 새로 만듦 · 몸 기준 {base}{plan}', { name, sp: name === sp ? '' : `(${sp})`, how: tl('글로'), base: tl(BASE_KO[legs]), plan: plan ? ' · ' + tl('표현 {n}칸', { n: Object.keys(plan.acts).length }) + (Object.keys(plan.use).length ? tl(' · 대신 쓰는 칸 {n}', { n: Object.keys(plan.use).length }) : '') : '' });
  }
  const want = String(a.from || '').trim() || open;
  if (!want) return tl('새 펫 {label}: 어느 펫을 기준으로 할지 이름을 말해 주세요 — 내 펫: {pets}', { label, pets: agPetNames().join(', ') || tl('아직 없음') });
  const from = agFindPet(want);
  if (!from) return tl('새 펫 {label}: "{want}" 이름의 펫을 못 찾았어요 — 내 펫: {pets}', { label, want, pets: agPetNames().join(', ') || tl('아직 없음') });
  const base = agBaseOf(from);
  if (!base) return tl('새 펫 {label}: {from}에는 기준으로 쓸 그림(확정 캐릭터·쉬기 영상)이 없어서 못 함', { label, from });
  const used = new Set([...agPetNames(), ...pets.map(p => p.name)]);
  let name = label; for (let i = 2; used.has(name); i++) name = `${label} ${i}`;
  pets.push({ name, species: sp, en: String(a.en || '').trim(), look: String(a.look || '').trim() || `${from}와 같은 그림체·비율·크기, 종은 ${sp}`, base: plan && plan.body ? { ...base, body: plan.body === 'two' ? 'two' : 'keep', base: { legs: plan.body, pose: (base.base && base.base.pose) || 'stand', view: (base.base && base.base.view) || 'front' } } : base, plan });
  // 동작 지시 이어받기 재료: 기준 펫에 적어 둔 수정사항(읽기만)
  const fx = from === open ? { all: mf.fixAll || '', by: fixBy() } : (jsGet(FIX_KEY)[from] || {});
  if ((fx.all || '').trim() || Object.keys(fx.by || {}).length) { const all = jsGet(INH_KEY); all[name] = { from, all: fx.all || '', by: { ...(fx.by || {}) } }; jsSet(INH_KEY, all); }
  return tl('새 펫 초안 {name}{sp} — 기준 {from}{near} · {from}는 그대로 둠', { name, sp: name === sp ? '' : `(${sp})`, from, near: from === want ? '' : tl('("{want}"에 가장 가까운 펫)', { want }) });
}
const agPetJob = p => (p.job ? ch.jobs.find(j => j.id === p.job) : null);
const agPetReady = j => !!j && !j.busy && (j.res || []).some(r => r.views);
async function agPetRef(b) { // 기준 그림 → 참고 그림 번호
  if (b.job) return (await mfApi(`${MF}api/refs/from-job`, { json: { job_id: b.job, index: b.index || 0 } })).id;
  let blob = null;
  if (b.thumb) { const r = await fetch(MF + b.thumb, { credentials: 'same-origin' }); if (!r.ok) throw new Error(tl('{pet} 기준 그림을 못 받았어요({status})', { pet: b.pet, status: r.status })); blob = await r.blob(); }
  else if (b.live && ch.char && agOpenPet() === b.pet) blob = await new Promise(ok => ch.char.front.toBlob(ok, 'image/png'));
  if (!blob) throw new Error(tl('{pet}의 기준 그림을 못 찾았어요', { pet: b.pet }));
  return (await mfApi(`${MF}api/refs?name=${encodeURIComponent(`펫 공방 ${b.pet} 기준 그림`)}`, { body: blob })).id;
}
async function agPetMake(m, p) {
  if (p.job || p.busy) return;
  const b = p.base || m.base, why = b ? chEngWhy(!b.fresh) : tl('기준 펫 기록이 없어요 — 다시 말해 주세요');
  if (why) { p.err = why; renderAg(); return; }
  p.busy = true; p.err = ''; renderAg();
  try {
    const rid = b.fresh ? 0 : await agPetRef(b), legs = b.base && b.base.legs, cb = legs ? { ...b.base, own: { legs } } : { legs: 'four', pose: 'stand', view: 'front', own: {} };
    const pc = planClean(p.plan), what = [p.en || (pc && pc.shape) || p.species, p.look].filter(Boolean).join(', '); // 이름(species)은 영어 생김새가 없을 때만
    const plan = { kind: 'image', refine: false, keep_model: true, refs: rid ? [rid] : [],
      refined: b.fresh ? chPrompt('text', cb, b.style, what, '', p.plan) : chPrompt('gallery', cb, b.style, p.look, p.en || p.species, p.plan),
      prompt: `펫 공방 캐릭터 앞·옆·뒤 — ${b.fresh ? '글로' : `${b.pet} 기준`} 새 펫 ${p.name}(${p.species}) · ${b.style === 'same' ? `${b.pet} 그림체` : chStyle(b.style)[1]}${legs ? ` · 기준 ${baseKoRaw(cb)}` : ''}`,
      model: ch.hf, params: chHfParams(), external_ok: true };
    { const g = await guardText(plan.refined); if (g) throw new Error(guardSay(g)); } // ② 보내기 전에
    const r = await mfApi(`${MF}api/jobs`, { json: plan });
    ch.jobs.unshift({ id: r.job.id, by: imgBy(), body: b.body, base: legs ? b.base : {}, style: b.style === 'same' ? '3d' : b.style, busy: true, stage: r.job.stage || '차례 기다리는 중', t0: Date.now(), res: [], miss: 0, pet: p.name, plan: planClean(p.plan) });
    p.job = r.job.id; chSave();
  } catch (e) { p.err = e.message || tl('만들기를 못 보냈어요'); }
  p.busy = false; agSave(); renderAg(); chPoll();
}
async function agPetAll(m) { for (const p of m.pets) if (!p.job && !p.busy) await agPetMake(m, p); }
// 초안 펫 열기: 그 이름의 시안만 보이는 고르기 단계(2)로 — 이름 칸은 채워 둠
async function agPetOpen(name) {
  appFlush();
  wiz.view = false; wiz.home = false; wiz.quiet = ''; chDrop(); ch.pick = null;
  await startFrom(null);
  wiz.draft = name; $('pet-name').value = name; fixLoad(name);
  wiz.reach = 2; wizSync(); wiz.step = 2; window.scrollTo(0, 0); refresh();
}
function agPetCost(n) { // 견적 한 줄 — 힉스필드로 그리고 견적을 실제로 읽었을 때만
  if (!imgHf() || !ch.hf || !ch.hfInfo || ch.hfInfo.err) return '';
  const params = chHfParams(), key = JSON.stringify([ch.hf, params]);
  if (ag.costKey !== key) { ag.costKey = key; ag.cost = undefined; hfCost('image', ch.hf, params).then(c => { if (ag.costKey === key) { ag.cost = c; renderAg(); } }); }
  return typeof ag.cost === 'number' ? tl('내 힉스필드 견적 약 {n}크레딧', { n: fmtCr(ag.cost * n) }) : '';
}
function agPetCards(m) {
  const box = el('div', 'ag-pets'), where = imgBy();
  { const from = [...new Set(m.pets.map(p => (p.base || m.base || {}).pet).filter(Boolean))].join('·'); if (from) box.append(el('p', 'ag-keep', tl('{from} 펫은 그대로예요 — 새 펫을 따로 만들어요: {list}', { from, list: m.pets.map(p => p.name).join(' · ') }))); }
  for (const p of m.pets) {
    const j = agPetJob(p), ready = agPetReady(j), card = el('div', 'ag-pet'), t = el('div', 'dt');
    if (ready) { const v = j.res.find(r => r.views).views.front, c = canvas(64, 64), k = Math.min(64 / v.width, 64 / v.height); c.getContext('2d').drawImage(v, (64 - v.width * k) / 2, (64 - v.height * k) / 2, v.width * k, v.height * k); card.append(c); }
    t.append(el('b', '', p.name + (p.name === p.species ? '' : ` · ${p.species}`)), el('small', '', p.look));
    { const pl = planClean(p.plan), bb = (p.base || m.base || {}).base; if (pl || (bb && !LEGGED.has(bb.legs))) t.append(el('small', 'pl-line', [bb && bb.legs ? tl('몸 기준 {base}', { base: tl(BASE_KO[bb.legs]) }) : '', pl && pl.shapeKo, pl ? tl('표현 {n}칸', { n: Object.keys(pl.acts).length }) : '', pl && Object.keys(pl.use).length ? tl('대신 쓰는 칸 {list}', { list: Object.keys(pl.use).map(k => `${tl(BY[k].ko)}→${tl(BY[pl.use[k]].ko)}`).join(', ') }) : ''].filter(Boolean).join(' · '))); }
    const state = p.busy ? tl('보내는 중…') : !p.job ? '' : j && j.busy ? tl('만드는 중… {stage}', { stage: tl(j.stage || '') }) : ready ? tl('시안이 나왔어요 — 열어서 한 벌을 골라 주세요') : tl('시안이 안 나왔어요');
    if (state) t.append(el('small', 'st', state));
    if (p.err) t.append(el('small', 'err', p.err));
    card.append(t);
    if (!p.busy && !(j && j.busy)) {
      const b = el('button', 'btn sm', ready ? tl('열어서 고르기') : p.job ? tl('{by}로 다시 만들기', { by: tl(where) }) : tl('{by}로 앞·옆·뒤 만들기', { by: tl(where) })); b.type = 'button';
      b.onclick = () => { if (ready) return agPetOpen(p.name); p.job = null; agPetMake(m, p); };
      card.append(b);
    }
    box.append(card);
  }
  const left = m.pets.filter(p => !p.job && !p.busy);
  if (left.length > 1) { const b = el('button', 'btn sm primary', tl('{by}로 모두 만들기 · {n}벌', { by: tl(where), n: left.length }) + (agPetCost(left.length) ? ` · ${agPetCost(left.length)}` : '')); b.type = 'button'; b.onclick = () => agPetAll(m); box.append(b); }
  else if (left.length === 1) box.append(el('small', 'muted', agPetCost(1)));
  return box;
}
// 시안이 되면 카드가 바뀌게 — 달라졌을 때만 다시 그림
function agPetWatch() {
  if ($('agent').hidden) return;
  const sig = ag.msgs.flatMap(m => (m.pets || []).map(p => { const j = agPetJob(p); return `${p.job || 0}:${j ? (j.busy ? 'b' + (j.stage || '') : agPetReady(j) ? 'r' : 'x') : '-'}`; })).join('|');
  if (sig !== ag.petSig) { ag.petSig = sig; if (sig) renderAg(); }
}
function agScope() { // 지금 무엇을 다루는지 한 줄(다른 펫이 바뀔까 걱정하지 않게)
  const open = agOpenPet(), t = open ? tl('연 펫: {open} — 이 펫의 동작을 고쳐요 · "○○ 기준으로 새 펫"은 {open}를 두고 따로 만들어요', { open }) : tl('{where} — 새 펫 만들기·찾기 · 있는 펫은 바꾸지 않아요', { where: wiz.home ? tl('내 펫 목록') : tl('새 펫 만드는 중') });
  const e = $('ag-scope'); if (e.textContent !== t) e.textContent = t;
}
function renderAg() {
  agScope();
  const log = $('ag-log'); log.textContent = '';
  if (!ag.msgs.length) log.append(el('div', 'ag-msg hint', tl('말로 적어 주세요. 연 펫의 빠르기·크기·자리·영상 고르기는 바로 바꿔요. 영상을 새로 만들거나 "복댕이 기준으로 아기 호랑이"처럼 새 펫을 만드는 일은 초안만 준비하고 [만들기] 단추를 보여 드려요(기준 펫은 바뀌지 않아요).')));
  if (!ag.msgs.length) { // 처음엔 "이렇게 말해 보세요" — 누르면 쓰는 칸에 들어감(보내지는 않음)
    const box = el('div', 'ag-eg'); box.append(el('span', 'mf-lab', tl('이렇게 말해 보세요')));
    for (const t of agEg()) { const b = el('button', 'mkchip', t); b.type = 'button'; b.onclick = () => { const x = $('ag-text'); x.value = t; agGrow(); x.focus(); }; box.append(b); }
    log.append(box);
  }
  for (const m of ag.msgs) {
    const d = el('div', `ag-msg ${m.role === 'me' ? 'me' : m.role === 'err' ? 'err' : ''}`, m.text);
    if (m.done && m.done.length) { const ul = el('ul'); for (const t of m.done) ul.append(el('li', null, t)); d.append(ul); }
    if (m.pets && m.pets.length) d.append(agPetCards(m));
    if (m.make && BY[m.make]) { const b = el('button', 'btn sm', tl('{name} 만들기', { name: tl(BY[m.make].ko) })); b.type = 'button'; b.onclick = () => { st.sel = m.make; t0 = performance.now(); refresh(); renderMf(); $('mf-go').click(); }; d.append(document.createElement('br'), b); }
    log.append(d);
  }
  if (ag.busy) log.append(el('div', 'ag-msg hint', tl('생각하는 중…')));
  log.scrollTop = log.scrollHeight;
  $('ag-send').disabled = ag.busy;
}
// 동작 단계(3)이고 화면이 넓으면 만들기 격자의 셋째 단으로, 아니면 화면 오른쪽에 떠 있게
function agPlace() {
  const a = $('agent'), dock = !a.hidden && document.body.dataset.step === '3' && innerWidth >= 1440, make = document.querySelector('.make');
  if (dock && a.parentNode !== make) make.append(a); else if (!dock && a.parentNode !== document.body) document.body.append(a);
  a.classList.toggle('dock', dock); document.body.classList.toggle('ag-dock', dock);
  document.body.classList.toggle('ag-side', !a.hidden && !dock && innerWidth >= 1440); // 다른 단계: 떠서 가리지 않고 본문이 그만큼 비켜 줌
}
addEventListener('resize', agPlace);
// 패널 사이 폭 끌기 — wl = 동작 목록, wa = 에이전트. 두 번 누르면 처음 폭
const RZ = { wl: [240, 640, 400, '동작 목록 폭'], wa: [320, 760, 420, '에이전트 폭'] }, RZ_KEY = 'petStudio.w', rzEl = {};
const rzSaved = () => { try { const v = JSON.parse(localStorage.getItem(RZ_KEY) || '{}'); return v && typeof v === 'object' ? v : {}; } catch (e) { return {}; } };
function rzSet(k, w, save) {
  const [a, b] = RZ[k]; w = Math.max(a, Math.min(b, Math.round(w)));
  document.documentElement.style.setProperty('--' + k, w + 'px');
  if (rzEl[k]) rzEl[k].setAttribute('aria-valuenow', String(w));
  if (save) { const v = rzSaved(); v[k] = w; try { localStorage.setItem(RZ_KEY, JSON.stringify(v)); } catch (e) { /* 기억만 못 함 */ } }
  return w;
}
function rzHandle(k) {
  if (rzEl[k]) return rzEl[k];
  const h = rzEl[k] = el('div', 'rz rz-' + k), [a, b, d, label] = RZ[k], dir = k === 'wl' ? 1 : -1, host = () => $(k === 'wl' ? 'mlist' : 'agent');
  h.setAttribute('role', 'separator'); h.setAttribute('aria-orientation', 'vertical'); h.tabIndex = 0; h.title = tl('{label} — 끌어서 조절(두 번 누르거나 Home 은 처음 폭, ←/→ 로 16씩)', { label: tl(label) }); h.setAttribute('aria-label', tl(label));
  h.setAttribute('aria-valuemin', String(a)); h.setAttribute('aria-valuemax', String(b)); h.setAttribute('aria-valuenow', String(rzSaved()[k] || d));
  h.onpointerdown = e => {
    e.preventDefault(); try { h.setPointerCapture(e.pointerId); } catch (err) { /* 잡지 못해도 끌기는 됨 */ }
    const x0 = e.clientX, w0 = host().getBoundingClientRect().width; let w = w0;
    h.classList.add('on'); document.body.classList.add('rz-on');
    h.onpointermove = ev => { w = rzSet(k, w0 + dir * (ev.clientX - x0), false); };
    h.onpointerup = h.onpointercancel = () => { h.onpointermove = h.onpointerup = h.onpointercancel = null; h.classList.remove('on'); document.body.classList.remove('rz-on'); rzSet(k, w, true); };
  };
  h.ondblclick = () => rzSet(k, d, true);
  h.onkeydown = e => { if (e.key === 'Home') { e.preventDefault(); rzSet(k, d, true); return; } if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return; e.preventDefault(); rzSet(k, host().getBoundingClientRect().width + dir * (e.key === 'ArrowRight' ? 16 : -16), true); };
  return h;
}
{ const v = rzSaved(); for (const k in RZ) if (Number(v[k]) > 0) rzSet(k, Number(v[k]), false); document.querySelector('.make').append(rzHandle('wl')); $('agent').append(rzHandle('wa')); } // 에이전트 폭 손잡이는 창 왼쪽 가장자리에 — 떠 있을 때도 끌 수 있게
function agOpen(on) {
  $('agent').hidden = !on; document.body.classList.toggle('ag-open', on); agPlace(); $('ag-btn').setAttribute('aria-expanded', String(on));
  try { localStorage.setItem(AG_KEY + '.open2', on ? '1' : '0'); } catch (e) { /* 기억만 못 함 */ }
  if (on) { renderAg(); agOptLoad(); }
}
async function agSend(text) {
  if (ag.busy || !text) return;
  const context = agState();
  ag.msgs.push({ role: 'me', text }); ag.busy = true; renderAg();
  try {
    const d = await mfApi(`${MF}api/petagent`, { json: (n => n ? { text, context, ai: n.ai.id, model: n.model ? n.model.id : '', effort: n.effort } : { text, context })(agOptNow()) });
    const done = [], pets = []; let make = '';
    let skip = 0; const acts = Array.isArray(d.actions) ? d.actions : [], making = acts.some(a => a && a.do === 'newpet'), open = agOpenPet(); if (making) for (let i = acts.length - 1; i >= 0; i--) if (acts[i] && acts[i].do === 'plan') acts.splice(i, 1); // 새 펫의 표현은 newpet 안에
    for (const a of acts) { try {
      if (a.do === 'plan') { done.push(agPlan(a, open)); continue; }
      if (a.do === 'addmotion') { done.push(making ? '' : open ? extraAdd(a) : tl('감정·행동 더하기: 연 펫이 없어서 못 함 — 펫을 연 뒤에 말해 주세요')); continue; }
      if (a.do !== 'newpet' && a.do !== 'inherit' && (making || !open)) { if (making) { skip++; continue; } done.push(tl('{m}: 연 펫이 없어서 못 함 — 펫을 연 뒤에 말해 주세요', { m: (BY[a.motion] || {}).ko ? tl(BY[a.motion].ko) : a.motion || a.do })); continue; }
      if (a.do === 'newpet') { done.push(agNewPet(a, pets)); continue; } if (a.do === 'inherit') { done.push(agInherit() || tl('이어받을 동작 지시가 없어요')); continue; } const r = await agDo(a); if (r) done.push(r); if (a.do === 'remake' && BY[a.motion]) make = a.motion; } catch (e) { done.push(`${a.motion || a.name || a.do}: ${e.message || tl('못 함')}`); } }
    if (done.length) { t0 = performance.now(); refresh(); renderMf(); }
    if (skip) done.push(tl('같이 온 동작 고치기 {n}건은 하지 않았어요 — 새 펫을 만드는 답이라 지금 펫은 건드리지 않아요', { n: skip }));
    ag.msgs.push({ role: 'ag', text: d.reply || (done.length ? tl('바꿨어요.') : tl('바꾼 것이 없어요.')), done, make, ...(pets.length ? { pets } : {}) });
  } catch (e) { ag.msgs.push({ role: 'err', text: tl('{why} — 아무것도 바꾸지 않았어요.', { why: e.message || tl('에이전트가 답하지 못했어요') }) }); }
  ag.busy = false; agSave(); renderAg();
}
for (const x of $('base').querySelectorAll('.seg button')) x.onclick = () => baseSet(x.parentNode.dataset.k, x.dataset.v);
$('base-edit').onclick = () => { $('base').classList.toggle('open'); renderBase(); };
$('ag-btn').onclick = () => agOpen($('agent').hidden);
$('ag-close').onclick = () => agOpen(false);
// 에이전트가 쓸 AI·모델·노력도. 목록은 앱이 줌(api/petagent/options):
// { ais: [{ id, label, default_model, models: [{ id, label, efforts: [..], default_effort }] }], default_ai }. 고른 값은 이 브라우저에 기억하고 물을 때 같이 보냄.
// 못 받으면 칸은 잠긴 채 까닭을 보임 — 되는 척 안 함
const AG_OPTS_URL = 'api/petagent/options', AG_OPT_KEY = AG_KEY + '.opt';
ag.opts = null; ag.pick = {}; try { const v = JSON.parse(localStorage.getItem(AG_OPT_KEY) || '{}'); if (v && typeof v === 'object') ag.pick = v; } catch (e) { /* 기억만 못 함 */ }
const EFFORT_KO = { minimal: tl('아주 가볍게'), low: tl('가볍게'), medium: tl('보통'), high: tl('깊게'), xhigh: tl('아주 깊게'), max: tl('최대') };
function agOptNow() {
  const o = ag.opts; if (!o || !Array.isArray(o.ais) || !o.ais.length) return null;
  const ai = o.ais.find(a => a.id === ag.pick.ai) || o.ais.find(a => a.id === o.default_ai) || o.ais[0], ms = Array.isArray(ai.models) ? ai.models : [];
  const model = ms.find(m => m.id === ag.pick.model) || ms.find(m => m.id === ai.default_model) || ms[0] || null, efs = model && Array.isArray(model.efforts) ? model.efforts : [];
  const effort = efs.includes(ag.pick.effort) ? ag.pick.effort : efs.includes(model && model.default_effort) ? model.default_effort : (efs.includes('medium') ? 'medium' : efs[0] || '');
  return { ai, ms, model, efs, effort };
}
function renderAgOpt() {
  const n = agOptNow(), A = $('ag-ai-sel'), M = $('ag-model-sel'), E = $('ag-effort-sel');
  const fill = (sel, list, cur) => { sel.textContent = ''; for (const [v, t] of list) { const o = el('option', null, t); o.value = v; sel.append(o); } sel.value = cur; };
  if (!n) {
    fill(A, [['', ag.opts ? tl('연결된 AI 없음') : tl('AI 확인 중…')]], ''); fill(M, [['', tl('기본 모델')]], ''); fill(E, [['', tl('기본 노력도')]], '');
    A.disabled = M.disabled = E.disabled = true;
    const note = $('ag-opt-note');
    if (ag.opts) { // 붙은 AI 가 없으면 [AI 연결]로 안내
      note.textContent = tl('연결된 AI 가 없어요 — 이 컴퓨터에 로그인만 된 AI 는 쓰지 않아요. 앱의 [AI 연결]에서 Claude·ChatGPT·안티그래비티·OpenCode 중 하나를 [연결]하면 그 AI 가 답해요. ');
      const b = el('button', 'link', tl('AI 연결 열기')); b.type = 'button'; b.onclick = appSetup; note.append(b);
    } else note.textContent = ag.optErr || tl('AI 목록을 받는 중이에요…');
    return;
  }
  fill(A, ag.opts.ais.map(a => [a.id, a.label || a.id]), n.ai.id);
  fill(M, n.ms.length ? n.ms.map(m => [m.id, m.label || m.id]) : [['', tl('기본 모델')]], n.model ? n.model.id : '');
  fill(E, n.efs.length ? n.efs.map(e => [e, EFFORT_KO[e] || e]) : [['', tl('노력도 없음')]], n.effort);
  A.disabled = false; M.disabled = !n.ms.length; E.disabled = !n.efs.length;
  E.title = n.efs.length ? tl('이 모델이 지원하는 노력도만 보여요') : tl('이 모델은 노력도를 고를 수 없어요');
  $('ag-opt-note').textContent = '';
}
function agOptPick(k, v) { ag.pick[k] = v; if (k === 'ai') { delete ag.pick.model; delete ag.pick.effort; } if (k === 'model') delete ag.pick.effort; try { localStorage.setItem(AG_OPT_KEY, JSON.stringify(ag.pick)); } catch (e) { /* 기억만 못 함 */ } renderAgOpt(); }
$('ag-ai-sel').onchange = e => agOptPick('ai', e.target.value);
$('ag-model-sel').onchange = e => agOptPick('model', e.target.value);
$('ag-effort-sel').onchange = e => agOptPick('effort', e.target.value);
async function agOptLoad() {
  if (ag.opts) return renderAgOpt();
  try { ag.opts = await mfApi(MF + AG_OPTS_URL); ag.optErr = ''; } catch (e) { ag.optErr = tl('AI 목록을 읽지 못했어요({why}) — 잠시 뒤 다시 열어 주세요.', { why: e.message || tl('앱이 답하지 않음') }); }
  renderAgOpt();
}
window.agOptTest = o => { ag.opts = o; renderAgOpt(); return agOptNow(); };
renderAgOpt();
$('ag-clear').onclick = () => { ag.msgs = []; agSave(); renderAg(); };
$('ag-form').onsubmit = e => { e.preventDefault(); const t = $('ag-text').value.trim(); if (t) { $('ag-text').value = ''; agGrow(); agSend(t); } };
const agGrow = () => { const t = $('ag-text'); t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight + 2, Math.round(innerHeight * .4)) + 'px'; }; // 쓰는 만큼 자람(화면 높이의 40%까지)
$('ag-text').oninput = agGrow;
$('ag-text').onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); $('ag-form').requestSubmit(); } };
{ let open = '0'; try { open = localStorage.getItem(AG_KEY + '.open2') ?? '0'; } catch (e) { /* 기본 닫힘 */ } agOpen(open === '1' && innerWidth >= 1280); } // 기본은 접어 둠 — 작업면을 넓게, 머리 줄 [에이전트]로 엶

