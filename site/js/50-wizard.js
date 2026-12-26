'use strict';
// ================================================================ 만들던 것(임시 저장)
// 새 펫을 만들다 떠나면([← 내 펫]·다른 펫 열기·창 닫기·새로 고침) 그 새 펫의 시안 일·고른 시안·재료·적은 글·
// 몸 기준·그림체·규칙을 묶어 임시 저장 하나로 둠(묻지 않음, 이름은 적은 글·재료에서 한 마디 + 날짜). 내 펫 목록 '만들던 것' 줄에서 [이어 하기]·[✕ 지우기].
// 이름을 붙여 펫으로 확정하면 임시 저장에서 빠지고 진짜 펫이 됨. [새 펫 만들기]는 늘 빈 화면.
// 자리: 앱 기억 pet.drafts(MEM — 크기·자리 기억과 같은 길). 지운 것은 { gone } 표시로 남겨 옛 사본이 되살리지 않게
const DRAFT_KEY = 'petStudio.drafts';
const draftNewId = () => `d${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const draftAll = () => Object.entries(memRead(DRAFT_KEY)).map(([id, v]) => (v && v.d && !v.d.gone && Array.isArray(v.d.jobs) ? { ...v.d, id } : null)).filter(Boolean).sort((a, b) => (b.t || 0) - (a.t || 0));
const draftGet = id => draftAll().find(d => d.id === id) || null;
function draftWrite(id, d) {
  const all = memRead(DRAFT_KEY);
  all[id] = { d: { ...d, t: Date.now() } };
  try { localStorage.setItem(DRAFT_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  memTouch(DRAFT_KEY, id, 'd'); memPush(DRAFT_KEY);
}
const draftDel = id => draftWrite(id, { gone: 1 });
const draftWhen = t => { const d = new Date(t || Date.now()), z = n => String(n).padStart(2, '0'); return `${z(d.getMonth() + 1)}-${z(d.getDate())} ${z(d.getHours())}:${z(d.getMinutes())}`; };
// 지금 화면의 주인: 이름 붙인 펫(확정했거나 연 펫) · 에이전트가 만든 새 펫 초안 이름 · '' = 아직 주인 없는 새 펫
const chOwner = () => (ch.char || st.mine ? ($('pet-name').value || '').trim() : (wiz.draft || ''));
const chDraftHas = () => ch.jobs.some(j => !j.pet) || !!((ch.what || '').trim() || (ch.look || '').trim() || ch.photo || ch.sk.dirty || ch.gal.pick);
function chDraftWord() {
  const src = chSrc(), p = planClean(ch.plan);
  const w = ($('pet-name').value || '').trim() || (ch.what || '').trim() || (p && p.what) || ({ photo: '사진', sketch: '스케치', gallery: '전에 만든 그림' }[src && src.kind]) || '새 펫';
  return w.split('\n')[0].trim();
}
// 재료: 지금 탭의 것. 그림은 참고 그림 번호로(재료를 넣을 때 규칙 정하기가 이미 올려 둠)
function chDraftMat() {
  const src = chSrc(), ref = src && ch.ref && ch.ref.key === src.key ? ch.ref.id : 0;
  return { tab: ch.tab, what: ch.what || '', look: ch.look || '', ref: ref || 0, kind: src ? src.kind : '' };
}
function chDraftPut() {
  const own = ch.jobs.filter(j => !j.pet && !j.mine), id = ch.draft || draftNewId(), old = draftGet(id);
  const pk = ch.char && own.some(j => j.id === ch.char.job) ? { job: ch.char.job, index: ch.char.index || 0 } : ch.pick && ch.pick.j && own.includes(ch.pick.j) ? { job: ch.pick.j.id, index: ch.pick.r.index } : null;
  draftWrite(id, { made: (old && old.made) || Math.min(Date.now(), ...own.map(j => j.t0 || Date.now())), word: chDraftWord(), jobs: own.map(chJobMem), pick: pk, mat: chDraftMat(),
    base: baseClean(ch.base), style: ch.style, plan: planClean(ch.plan), thumb: own.map(j => j.thumb).find(Boolean) || (old && old.thumb) || '' });
  return id;
}
// 새 펫 화면 비우기 — 주인 없는 시안·이름 없는 캐릭터·재료·글·규칙(이름 붙인 펫의 것은 그대로)
function chMatReset() {
  ch.what = ''; $('ch-what').value = ''; ch.look = ''; $('ch-look').value = '';
  ch.plan = null; ch.scenes = null;
  ch.photo = null; ch.photoKey++; ch.ref = null; ch.guard = null; ch.base = {}; ch.gal.pick = null; ch.tab = 'photo'; ch.say = '';
  if (ch.sk.dirty) { const c = $('ch-sketch'), g = c.getContext('2d', { willReadFrequently: true }); g.fillStyle = '#FFFFFF'; g.fillRect(0, 0, c.width, c.height); ch.sk.dirty = false; ch.sk.ver++; ch.sk.undo = []; }
}
function chBlank() {
  if (ch.char && !chOwner()) chDrop();
  ch.jobs = ch.jobs.filter(j => j.pet);
  if (ch.pick && ch.pick.j && !ch.pick.j.pet) ch.pick = null;
  chMatReset(); ch.draft = null; ch.pend = null;
  chSave(); renderCh();
}
// 새 펫 화면을 떠날 때: 넣은 것이 있으면 임시 저장(있던 임시 저장이면 그것을 고쳐 씀), 다 비웠으면 그 임시 저장을 지움. 그다음 화면을 비움.
// 기다리지 않고 바로(두 번 눌러도 빈 임시 저장이 하나 더 생기지 않게). 아직 안 올린 재료 그림은 뒤에서 올려 그 임시 저장에 붙임(wait — 창을 닫을 땐 못 함)
async function chLeave(wait) {
  if (!ch.on || chOwner()) return;
  if (chDraftHas()) {
    const src = chSrc(), id = chDraftPut();
    if (wait && src && !(ch.ref && ch.ref.key === src.key)) {
      chRefOf(src).then(rid => {
        const d = draftGet(id); if (!d || !rid) return;
        const { id: _i, t: _t, ...rest } = d; draftWrite(id, { ...rest, mat: { ...(rest.mat || {}), ref: rid, kind: src.kind } }); renderPets();
      }).catch(() => { /* 글·시안만 남김 */ });
    }
  } else if (ch.draft) draftDel(ch.draft);
  chBlank();
}
addEventListener('pagehide', () => { if (!wizOn() || wiz.home) return; chLeave(false); memFlush(); });
// [이어 하기]: 그 임시 저장의 것만 그대로 — 빈 새 펫 화면에 재료·글·규칙을 되놓고 시안 일을 다시 불러옴
async function draftOpen(id) {
  const d = draftGet(id); if (!d) return;
  await petNew();
  ch.draft = id;
  const m = d.mat || {};
  ch.what = m.what || ''; $('ch-what').value = ch.what; ch.look = m.look || ''; $('ch-look').value = ch.look;
  ch.base = baseClean(d.base); if (CH_STYLES.some(x => x[0] === d.style)) ch.style = d.style;
  ch.tab = m.tab === 'sketch' ? 'sketch' : 'photo';
  for (const s of d.jobs) if (!ch.jobs.some(j => j.id === s.id)) ch.jobs.push(chJobFrom({ ...s, pet: '' }));
  ch.pend = d.pick || null;
  renderCh(); chPoll();
  if (m.ref) {
    try {
      const c = await imgCanvas(await (await fetch(`${MF}api/refs/${m.ref}`, { credentials: 'same-origin' })).blob(), 2048);
      if (ch.draft !== id) return;
      if (m.kind === 'sketch') {
        const k = $('ch-sketch'), g = k.getContext('2d', { willReadFrequently: true });
        g.fillStyle = '#FFFFFF'; g.fillRect(0, 0, k.width, k.height); g.drawImage(c, 0, 0, k.width, k.height);
        ch.sk.dirty = true; ch.sk.ver++; ch.sk.undo = []; ch.tab = 'sketch'; ch.ref = { key: `s${ch.sk.ver}`, id: m.ref };
      } else { ch.photo = c; ch.photoKey++; ch.tab = 'photo'; fitDraw($('ch-photo'), c, 0); ch.ref = { key: `p${ch.photoKey}`, id: m.ref }; }
    } catch (e) { chSay(tl('재료 그림을 다시 받지 못했어요 — 적은 글과 시안은 그대로예요'), 'bad'); }
  }
  if (ch.draft !== id) return;
  ch.plan = planClean(d.plan);
  if (ch.plan) { const src = chSrc(); ch.plan.key = `${src ? src.key : ''}|${ch.what.trim()}`; } // 같은 재료로 보고 사람이 고친 규칙을 다시 정하지 않음
  renderCh(); refresh();
}
// 카드 그림: 첫 시안 그림(예전 기억엔 없어서 한 번 받아 둠)
const draftPics = new Set();
async function draftThumb(d) {
  if (d.thumb || !d.jobs.length || draftPics.has(d.id)) return;
  draftPics.add(d.id);
  try {
    const v = (await mfApi(`${MF}api/jobs/${d.jobs[0].id}`)).job, f = (v.files || []).find(x => x.kind === 'image');
    const now = draftGet(d.id);
    if (f && now && !now.thumb) { const { id, t, ...rest } = now; draftWrite(id, { ...rest, thumb: f.url }); renderPets(); }
  } catch (e) { /* 그림 없이 글자로 */ }
}

// ---- ③ 확정 → ④ 동작: 보고 있던 펫이 루키·냥키·멍키면 빈 펫으로 바꿔 동작을 처음부터
async function chConfirm(j, r, again) {
  ch.char = { front: r.views.front, side: r.views.side, back: r.views.back, body: j.body, base: baseClean(j.base), style: j.style, job: j.id, index: r.index, res: r, plan: planClean(j.plan) };
  ch.pick = { j, r }; ch.fold = true;
  chRemember();
  if (st.from) { appFlush(); await startFrom(null); }
  st.mine = true; appRecall(); // 이 캐릭터를 전에 앱에 넣었으면 그 번호로(이름을 바꿔도 같은 캐릭터)
  const put = chFillPet();
  if (!again) {
    mf.pick = 'char';
    const named = !!($('pet-name').value || '').trim();
    if (named) { // 이 새 펫의 다른 시안도 이 펫 것으로, 만들던 것(임시 저장)에서는 뺌
      const nm = ($('pet-name').value || '').trim();
      for (const x of ch.jobs) if (!x.pet) x.pet = nm;
      chSave(); if (ch.draft) { draftDel(ch.draft); ch.draft = null; }
    }
    setStatus(tl('캐릭터를 펫에 넣었어요{put} — [빈 동작 모두 만들기]로 움직임을 만들면 바뀌어요{app}', { put: put ? tl('({n}동작은 아직 서 있는 그림)', { n: put }) : '', app: app.port ? (named ? tl(' · 아이콘펫에도 넣어요') : tl(' · 이름을 적으면 아이콘펫에도 넣어요')) : '' }));
  }
  renderCh(); refresh();
  if (!again && mf.on && !j.mine) chLoadMade(j.id);
}
// 확정한 캐릭터로 이미 만든 동작이 있으면 이름을 채우고 바로 불러옴 — 다시 만들지 않게
async function chLoadMade(jobId) {
  let g = '';
  try { g = await mfGuessName(jobId); } catch (e) { g = ''; }
  if (!ch.char || ch.char.job !== jobId) return;
  const known = chName(jobId) || g;
  if (!($('pet-name').value || '').trim() && known) { $('pet-name').value = known; chNameSave(); refresh(); }
  const nm = ($('pet-name').value || '').trim();
  if (!nm || !known) return;
  setStatus(tl('{nm} 캐릭터를 펫에 넣었어요 — 전에 만든 {nm} 동작을 불러와요', { nm }), 'busy');
  await mfLoad();
  if (ch.char && ch.char.job === jobId) setStatus(mf.loadNote || tl('{nm} 동작을 불러왔어요', { nm }));
}
// 확정한 캐릭터를 바로 펫으로:
// 앱이 쓰는 빈 동작마다 캐릭터 그림 한 장(걷기·돌아서기는 옆모습, 나머지는 앞모습)을 임시로. 움직임을 만들거나 불러오면 그 칸은 영상 그림으로 바뀜.
// 벽 타기·매달리기는 한 장으로는 못 해 비워 둠(앱은 그 동작이 없으면 벽을 안 탐)
function chFillPet() {
  if (!ch.char) return 0;
  refPurge(); // 참고 펫 그림이 남아 있으면 먼저 비움(그 칸도 이 캐릭터 그림으로)
  let n = 0;
  for (const m of ALL) {
    if (!m.used || m.id === 'climb' || m.id === 'cling' || !mfOpen(m.id)) continue; // 진짜 움직임은 그대로, 전 캐릭터의 임시 그림은 바꿈
    const v = chView(m.id), b = v && bboxOf(v);
    if (!b) continue;
    setMotion(m.id, [toCell(v, b.w, b.h, b.x, b.y)], { ph: true, loop: m.loop });
    n++;
  }
  return n;
}
// 루키·냥키·멍키에서 다시 시작하거나 다른 묶음을 열면 확정한 캐릭터는 내려놓음
// 연 펫의 기준 캐릭터:
// 확정한 캐릭터 없이 연 펫(기본 펫·다른 곳에서 만든 펫)도 1·2단계에 그 펫 그림이 보이고, 동작을 만들 때 그 그림이 시작 그림(기준)이 됨.
// 이 브라우저에 그 펫의 시안(앞·옆·뒤)이 남아 있으면 그것, 기본 펫은 정식 그림(still-idle.png), 그 밖은 쉬기 정지 그림
async function chFromPet(name, ref) {
  if (ch.char) return;
  const seq = st.loadSeq;
  const own = ch.jobs.find(j => j.pet === name && (j.res || []).some(r => r.views && r.views.front));
  if (own) { const r = own.res.find(r => r.views && r.views.front); ch.char = { front: r.views.front, side: r.views.side || r.views.front, back: r.views.back || r.views.front, body: own.body, base: baseClean(own.base), style: own.style, job: own.id, index: r.index, res: r, from: 'pet', plan: planClean(own.plan) }; }
  else {
    let front = null;
    const m = BY.idle;
    if (ref) try { const r = await fetch(`${ref.base || REF_BASE}${ref.id}/still-${m.id}.png`); if (r.ok) { const i = await loadImg(await r.blob()); front = canvas(i.naturalWidth, i.naturalHeight); front.getContext('2d', { willReadFrequently: true }).drawImage(i, 0, 0); } } catch (e) { front = null; }
    const idle = st.motions.idle;
    if (!front && idle && !idle.ph) front = (idle.base || idle.frames)[idle.still] || idle.frames[0];
    if (!front || seq !== st.loadSeq || ch.char) return;
    // 몸 모양: 기본 펫은 두 발로 서는 캐릭터. 모르는 펫은 예전처럼(두 발 문장) 둠
    ch.char = { front, side: front, back: front, body: 'two', style: '3d', job: null, index: 0, res: null, from: 'pet' };
  }
  ch.restore = null; ch.fold = true; renderCh(); refresh(); renderMf();
}
function chDrop() {
  if (!ch.char && !ch.restore) return;
  chAutoMark((ch.char || ch.restore).job); // 일부러 내려놓았으니 다음에 저절로 다시 확정하지 않음
  ch.char = null; ch.restore = null; ch.fold = false;
  if (mf.pick === 'char') mf.pick = null;
  chRemember(); renderCh();
}

// [✕ 치우기]: 이 화면에서만 치움 — 만든 그림은 [전에 만든 그림]에 그대로. 확인 창 없음
function chToss(j, r) {
  if (r) { j.hide = [...new Set([...(j.hide || []), r.index])]; j.res = j.res.filter(x => x !== r); }
  if (!r || (!j.busy && !j.res.length)) ch.jobs = ch.jobs.filter(y => y !== j);
  if (ch.pick && (ch.pick.j === j && (!r || ch.pick.r === r))) ch.pick = null;
  chSave(); renderCh();
}
const tossBtn = (j, r) => { const x = el('button', 'btn sm ghost cand-x', tl('✕ 치우기')); x.type = 'button'; x.title = tl('이 화면에서만 치워요 — [전에 만든 그림]의 결과는 그대로'); x.onclick = e => { e.stopPropagation(); chToss(j, r); }; return x; };
// [멈추기]: 기다리거나 도는 동안 — 앱이 그 AI 실행을 끝냄
async function jobStop(id) {
  try { await mfApi(`${MF}api/jobs/${id}/stop`, { json: {} }); return ''; }
  catch (e) { return /이미 끝난/.test(e.message || '') ? '' : (e.message || tl('멈추지 못했어요')); }
}
const stopBtn = (label, go) => { const b = el('button', 'btn sm', label); b.type = 'button'; b.onclick = async e => { e.stopPropagation(); b.disabled = true; b.textContent = tl('멈추는 중…'); await go(); }; return b; };
const jobBy = j => tl(j.by || '내 AI'); // 그 일을 맡은 그림 AI 이름
function chCandRows(j) {
  const rows = [];
  if (j.busy || (j.err && !j.res.length)) {
    const row = el('div', 'cand wait');
    if (j.busy) {
      row.append(el('span', 'spin'), el('span', null, tl('일 #{id} · {by} · {stage} · {ago}', { id: j.id, by: jobBy(j), stage: tl(j.stage), ago: mfAgo(j.t0) })));
      const acts = el('span', 'cand-acts');
      if (!j.restored || j.stage !== '불러오는 중') acts.append(stopBtn(tl('멈추기'), async () => { const why = await jobStop(j.id); if (why) { chSay(why, 'bad'); renderCh(); return; } j.busy = false; chToss(j); chSay(tl('일 #{id} 을 멈췄어요', { id: j.id })); }));
      row.append(acts);
    } else row.append(el('span', 'bad-t', tl('일 #{id} · {err}', { id: j.id, err: j.err })), tossBtn(j));
    rows.push(row);
    return rows;
  }
  for (const r of j.res) {
    const row = el('div', 'cand'), on = !!(ch.pick && ch.pick.r === r), mine = !!(ch.char && ch.char.res === r);
    if (r.views) {
      const swap = j.mine && r.pool && r.pool.length > 1; // 내 그림: 칸을 누르면 다른 조각과 바꿔 끼움
      for (const [k, ko] of CH_VIEWS) {
        const v = el(swap ? 'button' : 'div', swap ? 'v swap' : 'v'); v.append(r.thumbs[k], el('small', null, tl(ko)));
        if (swap) { v.type = 'button'; v.title = tl('눌러서 {v} 칸을 다른 조각으로 바꿔 끼우기', { v: tl(ko) }); v.setAttribute('aria-label', tl('{v} 칸 바꿔 끼우기', { v: tl(ko) })); v.onclick = e => { e.stopPropagation(); mineSwap(r, k); }; }
        row.append(v);
      }
      row.tabIndex = 0; row.setAttribute('role', 'button'); row.setAttribute('aria-pressed', String(on));
      row.setAttribute('aria-label', j.mine ? tl('내 그림 고르기') : tl('일 #{id} 고르기', { id: `${j.id}${j.res.length > 1 ? `-${r.index + 1}` : ''}` }));
      row.onclick = () => { ch.pick = { j, r }; renderCh(); };
      row.onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); row.click(); } };
    } else if (r.sheet) { const v = el('div', 'v sheet'); v.append(r.sheet); row.append(v); }
    const meta = el('div', 'meta');
    if (j.mine) meta.append(el('b', null, (mine ? tl('확정 · ') : '') + tl('내 그림')), el('span', null, r.pool.length > 1 ? tl('{n}조각으로 나눔 · 칸을 누르면 바꿔 끼워요', { n: r.pool.length }) : tl('정면 한 장 — 옆·뒤도 이 그림')), ...(r.asking ? [el('span', null, tl('내 AI 가 그림을 보는 중…'))] : []));
    else meta.append(el('b', null, (mine ? tl('확정 · ') : '') + tl('일 #{id}', { id: `${j.id}${j.res.length > 1 ? `-${r.index + 1}` : ''}` })),
      el('span', null, `${jobBy(j)} · ${tl(chStyle(j.style)[1])} · ${tl(chBodyKo(j.body))}`));
    if (r.err) meta.append(el('span', 'bad-t', r.err));
    if (r.views && !(j.mine && r.pool.length === 1)) { // 정면 한 장이면 옆 그림이 없어 뒤집을 것도 없음
      const f = el('button', 'btn sm ghost', tl('옆모습 좌우 바꾸기'));
      f.title = tl('옆모습은 오른쪽을 봐야 걷기·벽 타기가 맞아요');
      f.onclick = e => { e.stopPropagation(); chFlip(r); renderCh(); };
      meta.append(f);
    }
    if (!mine) meta.append(tossBtn(j, r));
    row.append(meta);
    rows.push(row);
  }
  return rows;
}
function renderCh() {
  if (window.ag) { agScope(); agPetWatch(); } // 에이전트 새 펫 초안 카드: 시안이 되면 바뀜(이 단계가 안 보일 때도)
  const box = $('char');
  box.hidden = !ch.on && !ch.note;
  if (box.hidden) return;
  $('ch-off').hidden = ch.on; $('ch-off').textContent = ch.on ? '' : ch.note;
  $('ch-steps').hidden = !ch.on;
  wizSync();
  $('ch-body').hidden = !ch.on || (wizOn() ? wiz.step > 2 : (ch.fold && !!ch.char));
  $('ch-fold').hidden = !ch.on || !ch.char;
  $('ch-fold').textContent = ch.fold ? tl('캐릭터 바꾸기') : tl('접기');
  const done = $('ch-done');
  done.hidden = !ch.char; done.textContent = '';
  if (ch.char) {
    for (const [k, ko] of CH_VIEWS) { const t = fitDraw(canvas(80, 80), ch.char[k], 4); t.setAttribute('aria-label', tl('확정한 {v}모습', { v: tl(ko) })); done.append(t); }
    done.append(el('span', 'muted', `${tl(chStyle(ch.char.style)[1])} · ${tl(chBodyKo(ch.char.body))}`));
  }
  if (!ch.on) return;

  // 차례 표시
  const src = chSrc(), anyViews = ch.jobs.some(j => j.res.some(r => r.views));
  const step = ch.char ? 3 : !src && !anyViews ? 0 : !anyViews ? 1 : 2;
  [...$('ch-steps').children].forEach((li, i) => { li.className = i < step ? 'ok' : i === step ? 'on' : ''; });
  if ($('ch-body').hidden) return;

  // ① 재료
  for (const b of $('ch-tabs').children) b.setAttribute('aria-selected', String(b.dataset.tab === ch.tab));
  document.querySelectorAll('#ch-body .ch-pane').forEach(p => { p.hidden = p.dataset.pane !== ch.tab; });
  $('ch-photo').hidden = !ch.photo; $('ch-photo-empty').hidden = !!ch.photo;
  $('ch-photo-pick').textContent = ch.photo ? tl('다른 파일') : tl('파일 고르기');
  renderScenes(); renderPlan();
  for (const b of $('ch-tools').children) {
    if (b.dataset.color) b.setAttribute('aria-pressed', String(!ch.sk.erase && b.dataset.color === ch.sk.color));
    if (b.dataset.size) b.setAttribute('aria-pressed', String(Number(b.dataset.size) === ch.sk.size));
    if (b.dataset.erase) b.setAttribute('aria-pressed', String(ch.sk.erase));
  }
  $('ch-sk-undo').disabled = !ch.sk.undo.length;
  for (const b of $('ch-gtype').children) b.setAttribute('aria-pressed', String(b.dataset.type === ch.gtype));
  const grid = $('ch-grid');
  if (grid.dataset.sig !== ch.gal.items.map(x => x.key).join('|') + (ch.gal.pick ? `#${ch.gal.pick.key}` : '')) {
    grid.textContent = '';
    for (const it of ch.gal.items) {
      const b = el('button'), i = el('img');
      b.type = 'button'; b.setAttribute('aria-pressed', String(!!(ch.gal.pick && ch.gal.pick.key === it.key)));
      b.setAttribute('aria-label', tl('일 #{id}{name}', { id: it.job, name: it.name ? ` ${it.name}` : '' }));
      i.alt = ''; i.loading = 'lazy'; i.src = it.url;
      b.append(i); b.onclick = () => chGalPick(it);
      grid.append(b);
    }
    grid.dataset.sig = ch.gal.items.map(x => x.key).join('|') + (ch.gal.pick ? `#${ch.gal.pick.key}` : '');
  }
  $('ch-gmore').hidden = !ch.gal.more || ch.gal.busy;
  $('ch-gnote').textContent = ch.gal.busy ? tl('불러오는 중…') : ch.gal.err ? ch.gal.err
    : !ch.gal.items.length ? tl('아직 다 만든 것이 없어요')
    : ch.gal.pick && !ch.gal.pick.c ? tl('고른 그림을 받는 중…') : ch.gal.pick ? tl('이 그림으로 만들어요') : tl('재료로 쓸 그림을 하나 골라요');
  $('ch-gnote').className = ch.gal.err ? 'bad-t' : 'muted';

  // 설정
  { const b = chBase();
    for (const seg of $('ch-legs').querySelectorAll('.seg')) for (const x of seg.children) { x.setAttribute('aria-pressed', String(b[seg.dataset.k] === x.dataset.v)); x.disabled = seg.dataset.k === 'pose' && !LEGGED.has(b.legs); }
    const auto = ['legs', 'pose', 'view'].filter(k => !ch.base[k]).length;
    $('ch-base-note').textContent = `${auto ? tl('그림과 적은 글을 보고 먼저 골랐어요 — 다르면 눌러 바꾸세요. ') : ''}${tl('캐릭터 그림과 모든 동작이 이 기준으로 만들어져요.')}${b.legs === 'none' ? tl(' 발 없는 몸은 놓인 그대로 서 있고, 걷기는 통통 튀기로 해요.') : b.legs === 'wheel' ? tl(' 바퀴 몸은 걷기를 바퀴 굴러가기로, 벽 타기를 벽에 붙어 달리기로 해요.') : b.legs === 'wing' ? tl(' 날개 몸은 걷기를 활주로, 벽 타기를 수직 상승으로 해요.') : b.legs === 'other' ? tl(' 기타는 아래 칸별 표현과 몸 모양 글대로 움직여요.') : ''}`; }
    $('ch-legs').title = $('ch-base-note').textContent; // 넓은 화면에선 설명 글을 늘어놓지 않고 풍선 글로
  const ss = $('ch-style');
  if (!ss.options.length) for (const [id, ko] of CH_STYLES) { const o = el('option', null, ko); o.value = id; ss.append(o); }
  ss.value = ch.style;
  $('ch-hf-warn').textContent = imgHf() ? tl('재료 그림이 내 힉스필드(바깥 회사)로 올라가고 내 크레딧이 들어요.') : tl('재료 그림이 {name}(바깥 회사)로 올라가요 — 내 구독 안에서 써요.', { name: painterName() });
  const hs = $('ch-hf');
  if (hs.dataset.sig !== ch.hfImage.map(m => m.id).join('|')) {
    hs.textContent = '';
    const rec = recOf('image', ch.hfImage);
    for (const m of ch.hfImage) { const o = el('option', null, `${m.name || m.id}${m.id === rec ? tl(' ★ 추천(가장 좋은 품질)') : ''}`); o.value = m.id; hs.append(o); }
    hs.dataset.sig = ch.hfImage.map(m => m.id).join('|');
  }
  hs.value = ch.hf;
  if (!ch.countSet) $('ch-count').value = 2;
  chCostLine();
  const why = chCanGo();
  $('ch-go').disabled = !!why || ch.going;
  $('ch-go').textContent = anyViews ? tl('{by}로 더 만들기', { by: tl(imgBy()) }) : tl('{by}로 앞·옆·뒤 만들기', { by: tl(imgBy()) });
  const s = $('ch-status');
  s.textContent = '';
  const text = ch.say || why, kind = ch.say ? ch.sayKind : why && /확인하는 중|읽는 중|^Checking|^Reading/.test(why) ? 'busy' : '';
  if (kind === 'busy') s.append(el('span', 'spin'));
  if (text) s.append(el('span', kind === 'bad' ? 'bad-t' : null, text));

  // ②·③ 시안 고르기
  const list = $('ch-cands');
  list.textContent = '';
  const cur = chOwner(); // 에이전트가 만든 새 펫 초안은 그 이름의 시안만
  const mineJob = j => !wizOn() || (ch.char && ch.char.job === j.id) || (cur ? j.pet === cur : !j.pet); // 연 펫의 시안만, 새 펫이면 아직 주인 없는 시안만
  for (const j of ch.jobs.filter(mineJob)) for (const row of chCandRows(j)) list.append(row);
  if (ch.pick && ch.pick.j && !mineJob(ch.pick.j)) ch.pick = null; // 안 보이는 시안이 골라진 채로 남지 않게
  $('ch-body').classList.toggle('nores', !list.children.length); // 시안이 없으면 결과 칸을 크게 비워 두지 않음
  { const n = list.querySelectorAll('.cand[role="button"]').length; list.classList.toggle('few', n > 0 && n <= 2); list.style.setProperty('--n', String(n || 1)); } // 고를 수 있는 벌이 한두 벌이면 크게
  { // 2단계(고르기): 재료·설정 칸은 접어 두고 시안이 폭을 다 씀 — [재료 바꾸기 · 더 만들기]로 엶
    const b = $('ch-srcbtn'), s2 = wizOn() && wiz.step === 2, open = !s2 || !!wiz.srcOpen;
    b.hidden = !s2; b.textContent = wiz.srcOpen ? tl('재료 칸 접기') : tl('재료 바꾸기 · 더 만들기'); b.setAttribute('aria-expanded', String(!!wiz.srcOpen));
    $('ch-body').classList.toggle('srcopen', open);
  }
  { // 내 그림 넣기 칸 알림 한 줄
    const say = ch.mineSay && (ch.mineBusy || ch.minePet === ($('pet-name').value || '').trim()) ? ch.mineSay : '', n = $('ch-mine-note'), k = say ? ch.mineKind : '';
    n.replaceChildren(...(k === 'busy' ? [el('span', 'spin')] : []), document.createTextNode(say || tl('앞·옆·뒤가 한 장에 든 그림도, 따로 된 여러 장도 돼요 — AI 로 그리지 않고 그대로 기준 그림이 돼요')));
    n.className = k === 'bad' ? 'bad-t' : 'muted'; $('ch-mine-pick').disabled = !!ch.mineBusy;
  }
  if (!list.children.length) list.append(el('div', 'ch-empty', cur ? tl('{cur}의 시안은 이 브라우저에 없어요 — 위 기준 그림으로 동작을 만들어요. 캐릭터를 바꾸려면 왼쪽에서 새로 만들면 돼요', { cur }) : tl('재료를 넣고 [앞·옆·뒤 만들기]를 누르면 여기에 시안이 나와요')));
  const n = ch.jobs.reduce((a, j) => a + j.res.filter(r => r.views).length, 0), wait = ch.jobs.filter(j => j.busy).length;
  $('ch-res-note').textContent = [n ? tl('{n}벌', { n }) : '', wait ? tl('{n}개 만드는 중', { n: wait }) : ''].filter(Boolean).join(' · ');
  const picked = ch.pick && ch.pick.r.views ? ch.pick : null, isMine = picked && ch.char && ch.char.res === picked.r;
  const named = !!($('pet-name').value || '').trim();
  $('ch-ok').disabled = wizOn() ? !picked || (!isMine && !named) : !picked || isMine;
  $('ch-ok').textContent = wizOn() ? (isMine ? (typeof d3 !== 'undefined' && d3.way === '3d' ? tl('3D·굽기로 →') : tl('모션 만들기로 →')) : !picked ? tl('한 벌을 골라 주세요') : named ? tl('이 이름으로 펫 만들기') : tl('이름을 적어 주세요')) : isMine ? tl('확정했어요') : tl('이걸로 확정');
  renderWiz();
}
// ---- 네 단계: 1 캐릭터 만들기 → 2 이름 정하고 생성 → 3 모션 만들기 → 4 완성·앱 적용. 앱 안에서만(아니면 한 화면)
var wiz = { step: 1, reach: 0, view: false, pets: null, petsAt: 0, home: true, boot: false };
const BOOT_KEY = 'petStudio.mfOk', HOME_STAY = 'petStudio.homeStay'; // homeStay: 목록에서 닫은 창을 앱이 내려놓음(90-main appHidden)
const petsLoad = () => (mf.on ? appPetsLoad() : undefined); // 펫 목록은 이 PC 의 펫 폴더에서
const PET_HUES = ['#2f55c8', '#6a3fd0', '#b4552a', '#1c7a55', '#c23b78', '#3b4a8f', '#0f7c8c', '#8a4bb8'];
const petHue = name => { let h = 0; for (const c of name) h = (h * 31 + c.codePointAt(0)) >>> 0; return PET_HUES[h % PET_HUES.length]; };
const HOME_ALL = 'petStudio.homeAll', HOME_FIRST = 11; // 새 펫 칸 + 11마리 = 12칸(처음 12개 + 모두 보기)
const petPics = new Map();
function renderPets() {
  const on = wizOn(), home = on && wiz.home;
  $('home').hidden = !home; $('petbar').hidden = !on || wiz.home;
  if (!on) return;
  if (!home) { $('petbar-name').textContent = ($('pet-name').value || '').trim() || (ch.char || st.mine ? tl('이름 없는 펫') : tl('새 펫')); return; }
  const q = ($('home-q').value || '').trim().toLowerCase(), all = wiz.pets || [];
  const list = all.filter(p => !q || p.name.toLowerCase().includes(q));
  if ($('home-sort').value === 'name') list.sort((a, b) => a.name.localeCompare(b.name, 'ko')); else list.sort((a, b) => b.last - a.last);
  $('home-n').textContent = wiz.pets == null ? tl('불러오는 중…') : (all.length ? tl('{n}마리', { n: all.length }) : '') + (wiz.quiet ? tl(' · {name}을(를) 아이콘펫에 새로 넣는 중…', { name: wiz.quiet }) : wiz.quietDone ? tl(' · {name}을(를) 아이콘펫에 새로 넣었어요', { name: wiz.quietDone }) : '');
  // 영상 작은 그림은 초록 바탕 그대로라 바탕을 빼서 보임 — 한 번 뺀 것은 기억
  const img = (src, alt, key) => {
    if (key && petPics.has(src)) return petPics.get(src);
    const i = el('img'); i.alt = ''; i.src = src; i.onerror = () => i.replaceWith(el('span', 'ph', alt));
    if (key) { i.hidden = true; i.onload = () => { try { const c = canvas(i.naturalWidth, i.naturalHeight); c.getContext('2d', { willReadFrequently: true }).drawImage(i, 0, 0); const k = keyBg(c); petPics.set(src, k); i.replaceWith(k); } catch (e) { i.replaceWith(el('span', 'ph', alt)); } }; }
    else i.loading = 'lazy';
    return i;
  };
  const card = (pic, name, sub, foot, go, del) => {
    const b = el('div', 'pet'); b.title = name;
    const top = el('button', 'pet-top'); top.type = 'button'; top.style.setProperty('--c', petHue(name)); top.append(pic, el('b', null, name), el('small', null, sub));
    const f = el('span', 'pet-foot'); f.append(...foot);
    if (del) { const d = el('button', 'pet-del', tl('지우기')); d.type = 'button'; d.title = tl('{name} 지우기', { name }); d.onclick = e => { e.stopPropagation(); del(); }; f.append(d); }
    else f.append(el('em', null, tl('열기 →')));
    b.append(top, f); b.onclick = go; return b;
  };
  const grid = $('home-grid'); grid.textContent = '';
  if (!q) {
    const n = el('button', 'pet new'); n.type = 'button'; n.append(el('i', null, '+'), el('span', null, tl('새 펫 만들기')), el('small', null, tl('사진이나 그림으로'))); n.onclick = () => petNew(); grid.append(n);
  }
  const showAll = !!q || localStorage.getItem(HOME_ALL) === '1';
  for (const p of showAll ? list : list.slice(0, HOME_FIRST)) {
    // 갈래 없이 동작 수 하나 — 내가 만든 동작(x-)도 같이 셈, 쉬기만 꼭
    const lp = p.local, moves = (lp.moves || []).filter(id => BY[id] || id.startsWith('x-')), idle = moves.includes('idle');
    const dot = el('i', 'dot ' + (idle ? 'ok' : 'need')), t = el('span', null, tl('동작 ')); t.append(el('b', null, String(moves.length)));
    const sub = `${lp.base ? tl('기본 펫 · ') : ''}${idle ? tl('쉬기 있음') : tl('쉬기가 아직 없어요')}`;
    grid.append(card(p.thumb ? img(MF + p.thumb, p.name[0]) : el('span', 'ph', p.name[0]), p.name, sub, [dot, t], () => petOpenLocal(lp), lp.builtin ? null : () => petDeleteLocal(lp)));
  }
  if (!list.length && (q || wiz.pets == null)) grid.append(el('div', 'home-empty', wiz.pets == null ? tl('만든 펫을 찾는 중…') : tl('"{q}" 이름의 펫이 없어요', { q })));
  const more = $('home-more'); more.hidden = !!q || list.length <= HOME_FIRST; more.textContent = showAll ? tl('접기') : tl('모두 보기 ({n})', { n: list.length });
  { // 만들던 것(임시 저장): [이어 하기]·[✕ 지우기](확인 창 없음)
    const ds = draftAll().filter(d => !q || d.word.toLowerCase().includes(q)), box = $('home-drafts');
    $('home-draft-h').hidden = box.hidden = !ds.length; box.textContent = '';
    for (const d of ds) {
      draftThumb(d);
      const b = el('div', 'pet draft'); b.title = tl('{word} — 이어 하기', { word: tl(d.word) });
      const top = el('button', 'pet-top'); top.type = 'button';
      const n = d.jobs.length, pic = d.thumb ? img(MF + d.thumb, d.word[0] || '?', true) : d.mat && d.mat.ref ? img(`${MF}api/refs/${d.mat.ref}`, d.word[0] || '?') : el('span', 'ph', d.word[0] || '?');
      top.append(pic, el('b', null, tl(d.word)), el('small', null, `${draftWhen(d.made)} · ${n ? tl('시안 일 {n}개', { n }) : tl('재료만')}`));
      const f = el('span', 'pet-foot'), x = el('button', 'pet-del', tl('✕ 지우기'));
      x.type = 'button'; x.title = tl('{word} 임시 저장 지우기 — [전에 만든 그림]의 결과는 그대로', { word: tl(d.word) });
      x.onclick = e => { e.stopPropagation(); draftDel(d.id); renderPets(); };
      f.append(el('em', 'draft-go', tl('이어 하기 →')), x);
      b.append(top, f); b.onclick = () => draftOpen(d.id);
      box.append(b);
    }
  }
}
$('home-q').oninput = renderPets;
$('home-sort').onchange = renderPets;
$('home-more').onclick = () => { localStorage.setItem(HOME_ALL, localStorage.getItem(HOME_ALL) === '1' ? '0' : '1'); renderPets(); };
$('home-open').onclick = () => $('pack-file').click();
$('home-new').onclick = () => petNew();
$('wiz-home').onclick = async () => { await chLeave(true); wiz.home = true; window.scrollTo(0, 0); petsLoad(); refresh(); }; // 만들던 새 펫은 임시 저장으로
// ---- 앱 안: 이 PC 에 깔린 펫을 그대로 열고 고치고 저장
// 목록 = 앱의 펫 폴더(/media/api/localpets). 열기 = 그 폴더의 동작 그림(move-·still-)을 바로 칸으로. 저장 = 앱에 넣기(같은 펫을 새 그림으로 바꿈). 서버·영상 목록 없음
const LOCAL_BASE = '/media/api/localpets/';
// 목록은 앱 펫이 지금 쓰는 그대로(api/localpets): 루키·냥키·멍키 자리 = 동작을 더한 묶음(base) 또는 실행 파일 안 그림(builtin) → 그다음 넣은 펫
let appPetsWait = null;
async function appPetsLoad() {
  const run = (async () => {
    try {
      const d = await mfApi(`${MF}api/localpets`);
      wiz.localPets = d.pets || [];
      wiz.pets = wiz.localPets.map((p, i) => ({ name: p.name, kos: new Set((p.moves || []).map(id => (BY[id] || {}).ko).filter(Boolean)), thumb: p.face ? `api/localpets/${p.id}/face.png?v=${p.ver}` : '', last: p.base ? Number.MAX_SAFE_INTEGER - i : p.ver, vids: null, ids: [], local: p })); // 기본 펫은 늘 앞(최근 순에서도)
      wiz.petsAt = Date.now();
    } catch (e) { wiz.pets = wiz.pets || []; }
    renderPets();
  })();
  appPetsWait = run; await run;
}
// 앱 안: 루키·냥키·멍키를 열 때 쓸 것 — 앱 펫이 지금 쓰는 그 묶음(못 읽으면 저장소 그림 그대로)
async function appRefOf(ref) {
  if (!wiz.localPets) await (appPetsWait || appPetsLoad());
  const lp = (wiz.localPets || []).find(p => p.base === ref.id);
  return lp ? { id: lp.id, ko: lp.name, base: LOCAL_BASE, local: true, anim: lp.anim, tone: ref.id } : ref;
}
// 공방 동작 목록에 없는 더한 동작(x-<언제>-<이름>)은 이름이 없어도 칸을 만들어 보임 — 앱 펫이 쓰는 동작이 공방에서 빠지지 않게
const extraKo = id => { const k = id.split('-')[1], w = EXTRA_WHEN[k]; return w ? `내가 만든 동작(${w[0]})` : id; }; // 이름표가 없는 내가 만든 동작 — 번호(70u078) 대신 언제 나오는지로
async function petOpenLocal(lp) {
  appFlush(); // 앞 펫에서 고치고 아직 안 보낸 것은 이름 칸을 바꾸기 전에 그 펫 것으로 붙잡아 보냄(늦게 잡으면 앞 펫 그림이 새 이름으로 앞 펫 번호에 들어갔음)
  await chLeave(true); // 만들던 새 펫은 임시 저장으로
  wiz.draft = ''; fixLoad(lp.name);
  wiz.view = false; wiz.home = false; wiz.quiet = '';
  chDrop(); ch.pick = null;
  $('pet-name').value = lp.name; // 더한 동작 칸은 펫 이름으로 기억 — 이름을 먼저
  const have = new Set(extraList().map(x => x.id)), once = new Set(lp.once || []), labels = lp.labels || {};
  const ids = [...new Set([...Object.keys(labels), ...(lp.moves || []).filter(id => id.startsWith('x-'))])];
  const add = ids.filter(id => EXTRA_ID.test(id) && !have.has(id)).map(id => [id, typeof labels[id] === 'string' && labels[id].trim() ? labels[id].trim() : extraKo(id)]);
  if (add.length) extraSave([...extraList(), ...add.map(([id, ko]) => ({ id, ko, what: '', en: '', loop: !once.has(id), view: 'front' }))]);
  await startFrom({ id: lp.id, ko: lp.name, base: LOCAL_BASE, local: true, mine: true, anim: lp.anim, tone: lp.base || '', packed: !lp.builtin, adjust: lp.adjust || null, ver: lp.ver || 0, once: lp.once || [] });
  // 내 펫 — 고쳐서 앱에 넣으면 같은 펫이 바뀜. 기본 펫(루키·냥키·멍키 — 실행 파일 안 그림이든 동작 더한 묶음이든)은 st.from 에 그 기본 펫을 두어
  // 보낼 때 ?base= 로(그 기본 펫 자리를 대신함). 전엔 null 이라 ?prev= 로 가서 묶음의 over 가 지워지고 '루키'가 하나 더 생길 뻔함
  const seq = st.loadSeq;
  st.from = lp.base || null; st.mine = true; $('pet-name').value = lp.name;
  app.id = lp.base ? '' : lp.id;
  // 연 것만으로는 앱에 다시 넣지 않음 — 고치면 그때. 캐릭터 그림(chFromPet)을 받은 뒤 한 번 더 '보낸 것'으로 적되,
  // 그 사이 사람이 고쳤으면(st.rev 가 오름) 적지 않음 — 전엔 열자마자 크기를 고치면 그 값이 '보낸 것'이 되어 앱에 안 가고 저절로 넣기도 취소됐음
  // (윈도우 앱은 그 사이가 7~18초라 "고친 값이 다시 열면 초기화"로 보임)
  let rev0 = -1;
  const opened = first => { if (seq === st.loadSeq && (first || st.rev === rev0)) { clearTimeout(app.t); app.sent = appSig(); } if (first) rev0 = st.rev; };
  opened(true);
  wizSync(); wiz.step = 3; window.scrollTo(0, 0); refresh(); renderMf();
  await chFromPet(lp.name, { id: lp.id, base: LOCAL_BASE });
  refresh(); opened(false);
}
async function petDeleteLocal(lp) {
  if (wiz.deleting) return;
  if (!(app.port && appVerOk('0.9.2'))) { alert(tl('이 PC 의 아이콘펫 앱과 이어지지 않아 지울 수 없어요.')); return; }
  if (lp.builtin) return; // 실행 파일 안 기본 펫은 지울 것이 없음
  // 지우면 지움 — 기본 펫에 동작을 더한 펫도 처음 그림으로 되돌리지 않음
  if (!confirm(tl("\"{name}\" 펫을 지울까요?\n\n이 컴퓨터의 아이콘펫에서 지워요.", { name: lp.name }))) return;
  wiz.deleting = lp.name;
  try {
    const d = await (await appFetch(app.port, `/pet/${encodeURIComponent(lp.id)}`, { method: 'DELETE' }, 15000)).json();
    if (!d || !d.ok) alert(tl('못 지웠어요: {why}', { why: (d && d.error) || tl('앱이 답하지 않았어요') }));
    else { app.pets = (app.pets || []).filter(x => x.id !== lp.id); if (($('pet-name').value || '').trim() === lp.name && !ch.char) await startFrom(null); }
  } catch (e) { alert(tl('못 지웠어요: {why}', { why: e.message || e })); }
  finally { wiz.deleting = ''; await appPetsLoad(); }
}
// 동작 수정사항은 펫마다 기억(전엔 연 펫이 바뀌어도 앞 펫 것이 남았음) — 새 펫이 다른 펫의 지시를 이어받을 때도 여기서 읽음
const FIX_KEY = 'petStudio.fix', INH_KEY = 'petStudio.inherit';
const jsGet = k => { try { const v = JSON.parse(localStorage.getItem(k) || '{}'); return v && typeof v === 'object' ? v : {}; } catch (e) { return {}; } };
const jsSet = (k, v) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) { /* 기억만 못 함 */ } };
const fixBy = () => Object.fromEntries(Object.entries(mf.fix).filter(([k, v]) => BY[k] && (v || '').trim()));
function fixSave() { const name = ($('pet-name').value || '').trim(); if (!name) return; const all = jsGet(FIX_KEY); all[name] = { all: mf.fixAll || '', by: fixBy() }; jsSet(FIX_KEY, all); }
function fixLoad(name) { const v = (name && jsGet(FIX_KEY)[name]) || {}; mf.fix = { ...(v.by || {}) }; mf.fixAll = v.all || ''; $('wiz-fix').value = mf.fixAll; }
// 새 펫이 기준 펫의 동작 지시(동작마다 수정사항·모든 동작 수정사항)를 한 번에 이어받음. 이미 적은 칸은 그대로. 영상은 만들지 않음
const inhKey = name => { const all = jsGet(INH_KEY); return all[name] ? name : wiz.draft && all[wiz.draft] ? wiz.draft : name; }; // 초안 이름을 바꿔 확정해도 찾게
const inhOf = name => { const v = jsGet(INH_KEY)[inhKey(name)]; return v && !v.done && ((v.all || '').trim() || Object.keys(v.by || {}).length) ? v : null; };
function agInherit() {
  const name = ($('pet-name').value || '').trim(), v = inhOf(name); if (!v) return '';
  let n = 0; for (const [k, t] of Object.entries(v.by || {})) if (BY[k] && !(mf.fix[k] || '').trim()) { mf.fix[k] = t; n++; }
  if ((v.all || '').trim() && !(mf.fixAll || '').trim()) { mf.fixAll = v.all; $('wiz-fix').value = v.all; }
  const all = jsGet(INH_KEY); all[inhKey(name)].done = true; jsSet(INH_KEY, all); fixSave();
  setStatus(tl('{from}의 동작 지시를 이어받았어요 — 동작 {n}개{all}. 영상은 [만들기]를 눌러야 만들어요', { from: v.from, n, all: (v.all || '').trim() ? tl(' · 모든 동작 수정사항') : '' }));
  refresh(); renderMf();
  return tl('{from}의 동작 지시 이어받음(동작 {n}개)', { from: v.from, n });
}
async function petNew() {
  appFlush();
  await chLeave(true); // 만들던 새 펫은 임시 저장으로 — 새 펫은 늘 빈 화면
  chBlank();
  wiz.draft = ''; fixLoad('');
  ch.what = ''; $('ch-what').value = ''; ch.plan = null; ch.scenes = null;
  wiz.view = false; wiz.home = false; wiz.quiet = ''; chDrop(); ch.pick = null;
  await startFrom(null);
  wiz.reach = 0; wizSync(); wiz.step = 1; refresh();
}
// 전에 만든 펫 열기: 이 브라우저가 그 펫의 캐릭터를 기억하면 그 캐릭터로, 아니면 캐릭터 없이 동작만 불러옴(새 동작은 쉬기 그림에서 시작)
async function petOpen(name, quiet) {
  if (!quiet) appFlush();
  if (!quiet) await chLeave(true); // 만들던 새 펫은 임시 저장으로
  // 이미 열어 둔 그 펫이면 다시 불러오지 않고 그대로 보여 줌
  if (!quiet && st.mine && !wiz.quiet && ($('pet-name').value || '').trim() === name && Object.values(st.motions).some(m => m && !m.ph)) {
    wiz.view = false; wiz.home = false; wizSync(); wiz.step = 3; window.scrollTo(0, 0); refresh(); renderMf(); return;
  }
  wiz.draft = ''; fixLoad(name);
  wiz.view = false; if (!quiet) { wiz.home = false; wiz.quiet = ''; }
  const mine = ch.char && chName(ch.char.job) === name;
  if (!mine) chDrop();
  await startFrom(null);
  if (mine) chFillPet();
  $('pet-name').value = name; st.mine = true; if (mine) appRecall();
  wizSync(); wiz.step = 3; if (!quiet) window.scrollTo(0, 0); refresh(); renderMf();
  await mfLoad();
  if (($('pet-name').value || '').trim() === name) await chFromPet(name, null);
  refresh();
}
function wizOn() { return !!wiz && (ch.on || wiz.boot); }
const wizCan = () => (ch.char || st.mine || wiz.view) ? 4 : ch.jobs.length ? 2 : 1; // 갈 수 있는 마지막 단계
const wizDone = () => { const r = check(); return !r.problems.length && !ALL.some(m => st.motions[m.id] && st.motions[m.id].ph) && !mf.loading; };
function wizSync() {
  if (!wizOn()) return;
  const can = wizCan(), reach = (ch.char || st.mine || wiz.view) ? 3 : ch.jobs.length ? 2 : 1;
  if (reach !== wiz.reach) { wiz.step = reach; wiz.reach = reach; if ((ch.char || st.mine) && !wiz.quiet) { if (wiz.stay) wiz.stay = false; else wiz.home = false; } } // 하던 펫(확정한 캐릭터)이 있으면 그 펫으로 이어 감 // 시안을 만들기 시작하면 2로, 펫을 만들면 3으로(캐릭터를 내려놓으면 되돌아감)
  if (wiz.step > can) wiz.step = can;
}
function wizGo(n) { if (n <= wizCan()) { wiz.step = n; window.scrollTo(0, 0); refresh(); renderMf(); } }
function renderWiz() {
  if (!wiz) return;
  const on = wizOn();
  renderPets();
  $('wiz').hidden = !on; $('wiz3').hidden = !on || wiz.step !== 3; $('wiz4').hidden = !on || wiz.step !== 4;
  if (!on) { delete document.body.dataset.step; if (typeof d3Render === 'function') d3Render(); return; }
  document.body.dataset.step = wiz.home ? '0' : String(wiz.step); if (typeof agPlace === 'function' && window.ag) agPlace();
  $('wiz3').hidden = wiz.home || wiz.step !== 3; $('wiz4').hidden = wiz.home || wiz.step !== 4;
  const lead = { 1: [tl('무엇이든 펫으로 — 사진·영상·글'), tl('재료를 넣으면 앞·옆·뒤 모습을 그려 드려요. 마음에 들 때까지 다시 만들 수 있어요.')], 2: [tl('마음에 드는 한 벌을 고르고 이름을 지어 주세요'), tl('고른 모습 그대로 모든 움직임을 만들어요.')] }[wiz.step];
  $('wiz-lead').hidden = wiz.home || !lead; if (lead) { $('wiz-h1').textContent = lead[0]; $('wiz-p').textContent = lead[1]; $('wiz-h1').title = lead[1]; }
  if (!wiz.advSet) { wiz.advSet = true; $('adv').open = false; } // 네 단계 화면에서는 AI 로 만드는 게 먼저 — 직접 넣기는 접어 둠
  const can = wizCan(), done = wizDone();
  [...$('wiz').children].forEach((li, i) => {
    const n = i + 1;
    li.className = n === wiz.step ? 'on' : (n < 3 ? n < wiz.reach || !!ch.char : n === 3 ? done : false) ? 'ok' : '';
    li.firstElementChild.disabled = n > can;
    if (n === wiz.step) li.firstElementChild.setAttribute('aria-current', 'step'); else li.firstElementChild.removeAttribute('aria-current');
  });
  { // 1·2단계: 연 펫의 기준 캐릭터 그림을 먼저 보임
    const base = $('ch-base'), show = !wiz.home && wiz.step <= 2 && !!ch.char;
    base.hidden = !show;
    if (show) {
      const nm = ($('pet-name').value || '').trim() || tl('이 펫');
      if (base._pic !== ch.char.front) { base._pic = ch.char.front; const c = $('ch-base-pic'); c.getContext('2d').clearRect(0, 0, 320, 320); fitDraw(c, ch.char.front, 8); }
      $('ch-base-h').textContent = tl('{nm}의 기준 그림', { nm });
      $('ch-base-p').textContent = ch.char.from === 'pet' && !ch.char.job
        ? tl('동작을 만들 때 이 그림에서 시작해요(얼굴·눈·색의 기준). 캐릭터를 바꾸려면 아래에서 새로 만들어 확정하면 돼요.')
        : tl('확정한 캐릭터예요 — 동작을 만들 때 이 그림에서 시작해요. 바꾸려면 아래에서 다른 한 벌을 확정하면 돼요.');
    }
  }
  const slot = $('ch-name-slot'), lab = $('pet-name').closest('label');
  if (lab.parentNode !== slot) slot.append(lab);
  $('wiz-back').hidden = false;
  // 처음 열린 참고 펫(루키) 이름이 새 펫 이름 칸에 남지 않게
  if (wiz.step <= 2 && !ch.char && st.from && !st.mine && REFS.some(r => r.ko === $('pet-name').value)) $('pet-name').value = '';
  const name = ($('pet-name').value || '').trim() || tl('펫');
  if (wiz.step === 3) {
    const real = m => st.motions[m.id] && !st.motions[m.id].ph;
    const odd = ALL.filter(m => st.motions[m.id] && st.motions[m.id].odd), awk = awkIds();
    $('wiz3-h').textContent = tl('{name} 모션 만들기', { name }); renderBase();
    const n2 = ALL.filter(real).length;
    $('wiz3-n2').textContent = `${n2}/${ALL.length}`; $('wiz3-m2').style.width = `${Math.round(n2 / ALL.length * 100)}%`;
    $('wiz3-t').textContent = mf.loading ? (mf.loadNote || tl('불러오는 중…')) : awk.length ? tl('어색한 동작 {n}개 — {list}{more}', { n: awk.length, list: awk.slice(0, 3).map(id => `${tl(BY[id].ko)}: ${awkWhy(id).split(' · ')[0]}`).join(' / '), more: awk.length > 3 ? ' …' : '' }) : '';
    $('wiz3-t').title = awk.map(id => tl('{name} — 어색함: {why}', { name: tl(BY[id].ko), why: awkWhy(id) })).join('\n');
    $('wiz3-t').hidden = !$('wiz3-t').textContent;
    { const v = inhOf(($('pet-name').value || '').trim()), b = $('wiz3-inh'); b.hidden = !v; if (v) { const n = Object.keys(v.by || {}).length; b.textContent = tl('{from} 동작 지시 이어받기', { from: v.from }); b.title = tl('{from}에 적어 둔 수정사항을 이 펫에 넣어요 — 동작 {n}개{all}. 영상은 만들지 않아요', { from: v.from, n, all: (v.all || '').trim() ? tl(' · 모든 동작 수정사항') : '' }); } }
    $('wiz-all').textContent = $('mf-all').textContent; $('wiz-all').disabled = $('mf-all').disabled;
    { const n = ALL.filter(m => mf.sel.has(m.id) && !pickOn(m)).length;
      $('wiz-sel').hidden = !n; $('wiz-sel').disabled = !mfReady(); $('wiz-sel').textContent = tl('고른 동작 {n}개 만들기', { n }) + crTail(n); }
    $('wiz-all').className = 'btn' + (done ? '' : ' primary'); // 머리 줄 주 단추는 하나 — 덜 됐으면 [빈 동작 모두 만들기], 다 됐으면 [완성 보기]
    $('wiz-load').hidden = $('mf-load').hidden; $('wiz-load').disabled = $('mf-load').disabled; $('wiz-load').textContent = $('mf-load').textContent;
    $('wiz-redo').hidden = !awk.length || !ch.char; $('wiz-redo').textContent = tl('어색한 동작 {n}개 {by}로 다시 만들기', { n: awk.length, by: tl(vidBy()) }) + crTail(awk.length);
    $('wiz-fit').hidden = !odd.length || !st.motions.idle; $('wiz-fit').textContent = tl('어색한 동작 {n}개 쉬기 크기에 맞추기', { n: odd.length });
    $('wiz-next').className = 'btn' + (done ? ' primary' : '');
  }
  if (wiz.step === 4) {
    const r = check(), a = appLine(r);
    $('wiz4-h').textContent = r.problems.length ? tl('{name} — 아직 빠진 것이 있어요', { name }) : done ? tl('{name} 완성', { name }) : tl('{name} — 움직임이 아직 덜 됐어요', { name });
    { // 머리 글은 한 줄: "8개 남음" — 낱낱의 이름은 아래 카드와 오른쪽 검사에(갈래 없음, 없는 동작은 대신 그림)
      const left = ALL.filter(m => mfOpen(m.id)), idleLeft = left.some(m => m.req);
      const full = r.problems[0] || (!done && r.warns[0]) || (a ? a.text : tl('펫 묶음을 내려받아 아이콘펫에 넣을 수 있어요'));
      $('wiz4-t').textContent = left.length ? tl('동작 {n}개 남음', { n: left.length }) + (idleLeft ? tl(' · 쉬기는 꼭 있어야 해요') : tl(' · 없는 동작은 비슷한 그림으로 대신해요')) : full;
      $('wiz4-t').title = left.length ? full : '';
      const all = $('wiz4-all'); all.hidden = !mf.on || !left.some(m => !pickOn(m) && !mfBusy(m.id)); all.textContent = $('mf-all').textContent; all.disabled = $('mf-all').disabled;
    }
    renderDone();
    $('wiz-app').hidden = !app.port || appRefStuck(); $('wiz-app').disabled = $('to-app').disabled;
    $('wiz-save').disabled = $('save-pack').disabled; $('wiz-save').className = 'btn' + (app.port ? '' : ' primary');
  }
  if (typeof d3Render === 'function') d3Render(); // 3D 캐릭터 길(55-d3.js) — 3단계를 '3D·굽기'로
}
for (const b of document.querySelectorAll('#wiz button')) b.onclick = () => wizGo(Number(b.dataset.go));
$('wiz-back').onclick = () => wizGo(1);
$('wiz-next').onclick = () => wizGo(4);
$('wiz-prev').onclick = () => wizGo(3);
$('wiz-all').onclick = () => mfAll();
$('wiz4-all').onclick = () => mfAll();
$('wiz3-inh').onclick = () => agInherit();
$('ch-srcbtn').onclick = () => { wiz.srcOpen = !wiz.srcOpen; renderCh(); };
// 4 완성: 동작 카드 격자 — 무엇이 됐고 무엇이 남았는지 한눈에, 남은 것은 그 자리에서 [만들기]
function doneGo(id) { st.sel = id; t0 = performance.now(); wizGo(3); }
function renderDone() {
  const box = $('done-grid');
  // 달라졌을 때만 다시 그림 — 그릴 때마다 통째로 갈면 초점과 누름이 빠짐
  const sig = [($('pet-name').value || ''), mf.on, mfReady(), mfBase().legs, typeof d3 !== 'undefined' ? d3.way : ''].concat(ALL.map(m => { const h = st.motions[m.id]; return [h ? (h.ph ? 'p' : h.frames.length) : 0, h ? h.still || 0 : 0, h ? h.scale || 1 : 1, mfBusy(m.id) ? 1 : 0, !h && mfSoon(m.id) ? 1 : 0].join(':'); })).join('|');
  if (box.dataset.sig === sig && box.children.length) return;
  box.dataset.sig = sig; box.textContent = '';
  for (const m of ALL) {
    const have = st.motions[m.id], real = !!have && !have.ph, making = mfBusy(m.id) || (!have && !!mfSoon(m.id));
    const card = el('div', 'dcard' + (real ? ' ok' : m.req ? ' need' : ''));
    const pic = el('button', 'dpic'); pic.type = 'button'; pic.disabled = !have;
    const c = canvas(160, 160); drawThumb(m.id, c); pic.append(c);
    pic.title = have ? tl('오른쪽 바탕에서 이 동작 보기') : ''; pic.setAttribute('aria-label', have ? tl('{name} — 바탕에서 보기', { name: tl(m.ko) }) : tl('{name} — 아직 그림 없음', { name: tl(m.ko) }));
    pic.onclick = () => { pet.after = null; setAct(m.id, 2600); };
    const alt = mfAlt(m.id), t = el('div', 'dt');
    t.append(el('b', '', tl(m.ko) + (alt ? ` → ${tl(alt)}` : '')), el('small', '', making ? tl('만드는 중…') : real ? tl('됨 · {n}칸', { n: have.frames.length }) : have ? tl('그림 한 장 · 움직임 아직') : m.req ? tl('안 됨 · 꼭 있어야 해요') : tl('안 됨 · 없으면 {x}', { x: tl(m.fallback || '비슷한 그림') })));
    card.append(pic, t);
    const d3w = typeof d3On === 'function' && d3On();
    if (!making && !(d3w && real)) { // 3D 캐릭터: 다 구운 칸엔 단추 없음 — 다시 굽기는 머리 줄 [← 3D·굽기로] 하나
      const b = el('button', 'btn sm' + (real ? ' ghost' : ''), d3w ? tl('굽기') : real ? tl('고치기') : pickOn(m) ? tl('골라 넣기') : mf.on ? tl('만들기') : tl('그림 넣기')); b.type = 'button';
      b.onclick = () => {
        if (d3w) return wizGo(3); // 3D 캐릭터는 동작을 하나씩 만들지 않고 24동작을 한꺼번에 굽기
        if (real || pickOn(m) || !mf.on || !mfReady()) return doneGo(m.id); // 고치기·골라 넣기·직접 넣기는 3단계 그 동작으로
        st.sel = m.id; const src = mfSource(); if (!src) return doneGo(m.id);
        mfMake(m.id, src, mf.src); refresh(); renderMf();
      };
      card.append(b);
    }
    box.append(card);
  }
}
$('wiz-sel').onclick = () => mfSelGo();
