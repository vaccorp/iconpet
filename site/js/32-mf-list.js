'use strict';
// 전에 만든 이 펫 동작 영상(일 이름 "펫 공방 <이름> <동작> — …")을 빈 동작 칸에 넣음. 동작마다 가장 최근에 다 된 것 하나 — 창을 닫아 칸에 못 들어간 영상도 여기서 들어감.
// 불러올 동작의 작은 그림을 먼저 받아 목록에 보임 — 영상을 칸으로 나누는 동안 빈 칸으로 두지 않음
const mfSoon = id => (mf.soon && mf.soon.seq === st.loadSeq ? mf.soon.pics.get(id) : null);
function mfSoonLoad(todo, seq) {
  mf.soon = { seq, pics: new Map() };
  for (const [id, { j }] of todo) {
    if (!j.thumb) continue;
    const i = new Image();
    i.onload = () => {
      if (!mf.soon || mf.soon.seq !== seq || st.motions[id]) return;
      try { const k = 160 / Math.max(i.naturalWidth, i.naturalHeight), c = canvas(Math.round(i.naturalWidth * k), Math.round(i.naturalHeight * k)); c.getContext('2d', { willReadFrequently: true }).drawImage(i, 0, 0, c.width, c.height); mf.soon.pics.set(id, keyBg(c)); drawThumb(id); if (mf.soon.pics.size === 1 || mf.soon.pics.size === todo.length) renderList(); } catch (e) { /* 작은 그림은 없어도 됨 */ }
    };
    i.src = MF + j.thumb;
  }
}
// 다 만든 영상 하나를 그 동작 칸에 넣음(force: 이미 찬 칸도 바꿈 — 영상 고르기)
// 그림 한 장(전에 만든 그림) → 바탕을 빼고 몸 둘레로 자른 한 칸
async function mfStillOf(url) {
  const i = await loadImg(await (await fetch(url, { credentials: 'same-origin' })).blob());
  const c = canvas(i.naturalWidth, i.naturalHeight); c.getContext('2d', { willReadFrequently: true }).drawImage(i, 0, 0);
  const k = keyBg(c), b = bboxOf(k);
  if (!b) throw new Error(tl('그림에서 캐릭터를 찾지 못했어요'));
  return Object.assign([toCell(k, b.w, b.h, b.x, b.y)], { odd: '', vs: 0, z: 0, bad: '' });
}
async function mfPut(id, { j, file }, seq, force) {
  const loop = (j.params && j.params.loop) || 'off';
  let cells = file.kind === 'image' ? await mfStillOf(MF + file.url) : await mfCellsOf(MF + file.url, loop, true, mfStartOf(id, j.prompt, j.id), MF_WALL.has(id), { id, clean: mfClean(), aspect: mfStartAspect(id, j.prompt), legs: mfBase().legs });
  const wf = file.kind === 'image' ? 1 : mfWorldFix(id, j.prompt); // 예전 영상: 옆모습을 따로 키워 넣은 만큼 배율을 되돌림(무료)
  const odd = cells.odd, more = { vs: cells.vs ? cells.vs * wf : cells.vs, wf, z: cells.z, bad: cells.bad, fixed: [cells.fixed, wf !== 1 ? tl('앞모습과 같은 배율(×{x})', { x: (1 / wf).toFixed(2) }) : ''].filter(Boolean).join('·'), job: j.id };
  { const r = mfAfter(cells, id, BY[id].loop, loop); cells = r.cells; more.fixed = [more.fixed, r.note].filter(Boolean).join('·'); }
  if (seq !== st.loadSeq || (!force && !mfOpen(id))) return false;
  mf.undo[id] = { seq, prev: st.motions[id] || null };
  st.mine = true;
  setMotion(id, cells, { fps: 16, loop: BY[id].loop, odd, ...more });
  mf.jobs[id] = { seq, done: tl('{n}칸 넣었어요 · 일 #{id}에서 불러옴', { n: cells.length, id: j.id }) + (more.fixed ? tl(' · 저절로 맞춤: {fixed}', { fixed: more.fixed }) : '') };
  adjApply(id); // 전에 맞춰 둔 크기·자리
  if (file.kind !== 'image' && j.refined) mfFit(id, j.id, j.refined); // 문장대로 움직였나(일마다 한 번, 기억)
  return true;
}
// 영상 고르기: 같은 동작으로 만든 영상이 여럿이면 골라 넣고, 펫·동작마다 고른 일 번호를 이 브라우저에 기억.
// 고른 것은 { job, t } 로 기억(예전에 번호만 적힌 것은 t = 0)
const PICK_KEY = 'petStudio.picks';
const picks = () => { try { return JSON.parse(localStorage.getItem(PICK_KEY) || '{}') || {}; } catch (e) { return {}; } };
const pickOf = (pet, id) => {
  let p = (picks()[pet] || {})[id]; if (typeof p === 'number') p = { job: p, t: 0 };
  return p && p.job ? p.job : 0;
};
async function mfPick(id, jobId) {
  const pet = ($('pet-name').value || '').trim(), v = mf.lists && mf.lists.pet === pet ? (mf.lists.map.get(id) || []).find(x => x.j.id === jobId) : null;
  if (!v || mfBusy(id) || mf.picking) return;
  { mf.picking = true; const g = await guardResult(jobId); mf.picking = false; if (g) return setStatus(guardSay(g, '넣지 않았어요'), 'bad'); } // ③ 쓰기 전에 첫 장면 판정
  const all = picks(); all[pet] = Object.assign(all[pet] || {}, { [id]: { job: jobId, t: Date.now() } });
  try { localStorage.setItem(PICK_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  memTouch(PICK_KEY, pet, id); memPush(PICK_KEY);
  mf.picking = id; mf.loadNote = tl('{name} — 일 #{id} 영상을 넣는 중…', { name: tl(BY[id].ko), id: jobId }); renderMf();
  try { await mfPut(id, v, st.loadSeq, true); mf.loadNote = tl('{name}를 일 #{id} 영상으로 바꿨어요', { name: tl(BY[id].ko), id: jobId }); }
  catch (e) { mf.loadNote = tl('못 넣었어요: {err}', { err: e.message || e }); }
  finally { mf.picking = ''; refresh(); renderMf(); }
}
// 전에 만든 영상 찾기: 다 만든 영상·그림을 말로 찾아 미리 보고, 지금 고른 동작으로 가져옴.
// 가져올 때는 만들기와 같은 다듬기(바탕 빼기·칸 뜨기·되풀이 맞춤·돌아서기 자르기)를 거치고, 고른 것으로 기억 — 다시 열어도 그대로
const find = { type: 'video', jobs: [], before: 0, more: false, busy: false, err: '', sel: 0, loaded: '' };
async function findLoad(reset) {
  if (find.busy) return;
  if (reset) { find.jobs = []; find.before = 0; find.more = false; find.sel = 0; }
  find.busy = true; find.err = ''; renderFind();
  try {
    const d = await mfApi(`${MF}api/jobs?type=${find.type}&project=all&limit=100${find.before ? `&before=${find.before}` : ''}`), list = d.jobs || [];
    for (const j of list) { const file = j.status === 'done' && (j.files || []).find(f => f.kind === find.type); if (file) find.jobs.push({ j, file }); }
    find.more = !!d.more && list.length > 0; if (list.length) find.before = list[list.length - 1].id;
    find.loaded = find.type;
  } catch (e) { find.err = e.message || String(e); }
  find.busy = false; renderFind();
}
const findDay = j => (j.created_at || '').slice(0, 10);
function renderFind() {
  const box = $('mf-find-box'); if (box.hidden) return;
  const words = ($('mf-find-q').value || '').trim().toLowerCase().split(/\s+/).filter(Boolean);
  const list = find.jobs.filter(({ j }) => { const t = `#${j.id} ${j.prompt || ''} ${j.model_name || j.model || ''} ${findDay(j)}`.toLowerCase(); return words.every(w => t.includes(w)); });
  $('mf-find-n').textContent = find.err ? tl('못 찾았어요: {err}', { err: find.err }) : find.busy ? tl('찾는 중…') : tl('{n}개', { n: list.length }) + (find.more ? tl(' · 더 있어요') : '');
  $('mf-find-more').hidden = !find.more || find.busy;
  const grid = $('mf-find-grid'); grid.textContent = '';
  for (const v of list.slice(0, 120)) {
    const { j, file } = v, b = el('button', 'find-card'); b.type = 'button'; b.setAttribute('aria-pressed', String(find.sel === j.id));
    const i = el('img'); i.alt = ''; i.loading = 'lazy'; i.src = MF + (j.thumb || (file.kind === 'image' ? file.url : '')); i.onerror = () => { i.removeAttribute('src'); };
    b.append(i, el('b', null, `#${j.id} · ${findDay(j).slice(5)}`), el('small', null, (j.prompt || '').replace(/^펫 공방 /, '')));
    b.title = j.prompt || ''; b.onclick = () => { find.sel = j.id; renderFind(); };
    grid.append(b);
  }
  if (!list.length && !find.busy && !find.err) grid.append(el('span', 'muted', words.length ? tl('그 말이 든 결과가 없어요 — [더 찾기]로 예전 것까지 볼 수 있어요') : tl('다 만든 결과가 없어요')));
  const view = $('mf-find-view'), cur = find.jobs.find(v => v.j.id === find.sel);
  view.hidden = !cur;
  if (cur && view.dataset.job !== String(cur.j.id)) {
    view.dataset.job = String(cur.j.id); view.textContent = '';
    let m; if (cur.file.kind === 'video') { m = el('video'); m.src = MF + cur.file.url; m.muted = true; m.loop = true; m.autoplay = true; m.playsInline = true; m.controls = true; } else { m = el('img'); m.alt = ''; m.src = MF + cur.file.url; }
    const side = el('div'), go = el('button', 'btn primary sm'); go.type = 'button'; go.id = 'mf-find-go';
    side.append(el('p', null, `#${cur.j.id} · ${cur.j.model_name || cur.j.model || ''} · ${findDay(cur.j)}`), el('p', 'muted', cur.j.prompt || ''), go);
    view.append(m, side);
  }
  if (cur) { const go = $('mf-find-go'), id = st.sel, pet = ($('pet-name').value || '').trim(); go.textContent = tl('{name} 동작으로 가져오기', { name: tl(BY[id].ko) }); go.disabled = !pet || !!mf.picking || mfBusy(id); go.onclick = () => findTake(cur); }
  else delete view.dataset.job;
}
async function findTake(v) {
  const id = st.sel, pet = ($('pet-name').value || '').trim();
  if (!pet || mfBusy(id) || mf.picking) return;
  if (!(mf.lists && mf.lists.pet === pet)) mf.lists = { pet, map: new Map() };
  const have = mf.lists.map.get(id) || []; if (!have.some(x => x.j.id === v.j.id)) mf.lists.map.set(id, [v, ...have]);
  const all = picks(); all[pet] = Object.assign(all[pet] || {}, { [id]: { job: v.j.id, t: Date.now() } });
  try { localStorage.setItem(PICK_KEY, JSON.stringify(all)); } catch (e) { /* 기억만 못 함 */ }
  memTouch(PICK_KEY, pet, id); memPush(PICK_KEY);
  mf.picking = id; mf.loadNote = tl('{name} — 일 #{id}을(를) 다듬어 넣는 중…', { name: tl(BY[id].ko), id: v.j.id }); renderMf(); renderFind();
  try { await mfPut(id, v, st.loadSeq, true); mf.loadNote = tl('{name}를 일 #{id}(으)로 바꿨어요', { name: tl(BY[id].ko), id: v.j.id }); }
  catch (e) { mf.loadNote = tl('못 넣었어요: {err}', { err: e.message || e }); }
  finally { mf.picking = ''; refresh(); renderMf(); renderFind(); }
}
function renderVids(id) {
  const box = $('mf-vids'), pet = ($('pet-name').value || '').trim(), list = mf.lists && mf.lists.pet === pet ? mf.lists.map.get(id) || [] : [];
  box.hidden = !list.length;
  if (!list.length) return;
  const now = (st.motions[id] || {}).job || 0, row = $('mf-vids-row');
  row.textContent = '';
  for (const { j } of list) {
    const b = el('button', 'vid-pick'); b.type = 'button'; b.setAttribute('aria-pressed', String(j.id === now)); b.disabled = !!mf.picking || mfBusy(id);
    if (j.thumb) { const i = el('img'); i.alt = ''; i.loading = 'lazy'; i.src = MF + j.thumb; b.append(i); }
    const day = (j.created_at || '').slice(5, 10).replace('-', '/');
    b.append(el('b', null, `#${j.id}`), el('small', null, [j.model_name || j.model || '', day].filter(Boolean).join(' · ')));
    b.title = j.prompt || ''; b.onclick = () => mfPick(id, j.id);
    row.append(b);
  }
}
async function mfLoad() {
  const pet = ($('pet-name').value || '').trim();
  if (!pet || mf.loading) return;
  const seq = st.loadSeq, head = `펫 공방 ${pet} `, found = new Map();
  const byKo = new Map(ALL.map(m => [m.ko, m.id]));
  mf.loading = true; mf.loadNote = tl('전에 만든 {pet} 동작을 찾는 중…', { pet }); renderMf();
  try {
    let before = 0;
    const lists = new Map();
    for (let page = 0; page < 40; page++) {
      const d = await mfApi(`${MF}api/jobs?type=video&project=all&limit=100${before ? `&before=${before}` : ''}`);
      const list = d.jobs || [];
      for (const j of list) {
        const p = j.prompt || '';
        if (j.status !== 'done' || !p.startsWith(head)) continue;
        const id = byKo.get(p.slice(head.length).split(' — ')[0]), file = (j.files || []).find(f => f.kind === 'video');
        if (id && file) lists.set(id, [...(lists.get(id) || []), { j, file }]); // 새것부터 옴
      }
      if (!d.more || !list.length) break;
      before = list[list.length - 1].id;
    }
    for (const m of ALL) if (pickOn(m)) { const v = m.pick.flatMap(k => lists.get(k) || []).sort((a, b) => b.j.id - a.j.id); if (v.length) lists.set(m.id, v); } // 골라 넣는 동작: 그 바탕 동작들의 영상
    for (const [id, p] of Object.entries(picks()[pet] || {})) { // 찾아서 넣은 영상(다른 이름으로 만든 것)도 고른 대로 다시 들어가게
      const job = typeof p === 'number' ? p : p && p.job, v = lists.get(id) || [];
      if (!job || !BY[id] || v.some(x => x.j.id === job)) continue;
      try { const j = (await mfApi(`${MF}api/jobs/${job}`)).job, file = j && j.status === 'done' && (j.files || []).find(f => f.kind === 'video' || f.kind === 'image'); if (file) lists.set(id, [{ j, file }, ...v]); } catch (e) { /* 지워진 일 — 가장 새것으로 */ }
    }
    mf.lists = { pet, map: lists };
    // 동작마다 쓸 영상: 사람이 고른 것(이 브라우저에 기억) → 없으면 가장 새것
    for (const [id, v] of lists) { const want = pickOf(pet, id); if (pickOn(BY[id]) && !(want && v.some(x => x.j.id === want))) continue; found.set(id, (want && v.find(x => x.j.id === want)) || v[0]); }
    // 기본 펫(루키·냥키·멍키)은 기본 그림이 먼저 차 있어서, 예전엔 사람이 골라 둔 영상이 다시 열 때 안 들어가고 기본 그림으로 돌아갔음
    // → 직접 고른 영상(picked)은 차 있는 칸도 바꿔 넣음
    const mine = picks()[pet] || {}, picked = id => { const p = mine[id], job = p && (typeof p === 'number' ? p : p.job); return !!job && found.get(id).j.id === job && (st.motions[id] || {}).job !== job; };
    const todo = [...found].filter(([id]) => (mfOpen(id) || picked(id)) && !mfBusy(id));
    const swap = new Set(todo.filter(([id]) => !mfOpen(id)).map(([id]) => id));
    if (!todo.length) {
      mf.loadNote = found.size ? tl('전에 만든 {pet} 동작은 이미 다 들어 있어요', { pet }) : tl('"{pet}" 이름으로 다 만든 동작이 없어요', { pet });
      return;
    }
    let n = 0;
    mfSoonLoad(todo, seq);
    todo.sort((a, b) => (a[0] === st.sel ? -1 : b[0] === st.sel ? 1 : 0) || (BY[b[0]].req ? 1 : 0) - (BY[a[0]].req ? 1 : 0) || (a[0] === 'idle' ? -1 : b[0] === 'idle' ? 1 : 0)); // 쉬기부터
    const one = async ([id, v]) => {
      if (seq !== st.loadSeq) throw new Error(tl('그사이 다른 펫을 열어서 멈췄어요 — {n}개 넣음', { n }));
      mf.loadNote = tl('동작 넣는 중… ({n}/{total})', { n, total: todo.length }); renderMf();
      if (!(await mfPut(id, v, seq, swap.has(id)))) return;
      n++; mf.loadNote = tl('동작 넣는 중… ({n}/{total})', { n, total: todo.length }); renderList(); renderChecks(); renderWiz(); // 쉬기가 차면 아이콘펫에 먼저 넣고, 나머지는 다 불러온 뒤 한 번에
    };
    const queue = todo.filter(([id]) => id !== 'turn'), lane = async () => { while (queue.length) await one(queue.shift()); };
    await Promise.all([lane(), lane(), lane()]); // 셋씩 한꺼번에(영상 받기·칸 뜨기)
    for (const t of todo) if (t[0] === 'turn') await one(t); // 돌아서기는 걷기 그림에 맞춰 자르므로 걷기 뒤에
    mf.loadNote = tl('전에 만든 {pet} 동작 {n}개를 넣었어요', { pet, n }) + (todo.length > n ? tl(' ({skip}개는 그사이 채워져 건너뜀)', { skip: todo.length - n }) : '');
  } catch (e) {
    mf.loadNote = tl('불러오지 못했어요: {err}', { err: e.message || e });
  } finally {
    mf.loading = false; refresh(); renderMf();
  }
}
// 확정한 캐릭터(일 jobId)에 붙인 이름 찾기 — 그 일 뒤에 만든 "펫 공방 <이름> <동작> — …" 영상 중 가장 많이 만든 이름(같으면 먼저 만든 것)
async function mfGuessName(jobId) {
  const kos = ALL.map(m => m.ko).sort((a, b) => b.length - a.length), head = '펫 공방 ', seen = new Map();
  const refs = new Set(REFS.map(r => r.ko)); // 루키·냥키·멍키(참고 펫)로 만든 동작은 이 캐릭터 것이 아님
  let before = 0;
  for (let page = 0; page < 5; page++) {
    const d = await mfApi(`${MF}api/jobs?type=video&project=all&limit=100${before ? `&before=${before}` : ''}`);
    const list = d.jobs || [];
    for (const j of list) {
      const p = j.prompt || '';
      if (!(j.id > jobId) || j.status === 'failed' || !p.startsWith(head)) continue;
      const t = p.slice(head.length).split(' — ')[0], ko = kos.find(k => t.endsWith(' ' + k));
      const nm = ko ? t.slice(0, -ko.length - 1).trim() : '';
      if (!nm || refs.has(nm)) continue;
      const v = seen.get(nm) || { n: 0, first: j.id };
      v.n++; v.first = Math.min(v.first, j.id); seen.set(nm, v);
    }
    if (!d.more || !list.length || !(list[list.length - 1].id > jobId)) break;
    before = list[list.length - 1].id;
  }
  let best = '', bv = null;
  for (const [nm, v] of seen) if (!bv || v.n > bv.n || (v.n === bv.n && v.first < bv.first)) { best = nm; bv = v; }
  return best;
}
function mfSelToggle(id) { if (mf.sel.has(id)) mf.sel.delete(id); else mf.sel.add(id); renderList(); renderMf(); }
// 고른 동작들만 만들기(이미 있는 동작은 다시 만듦)
function mfSelGo() {
  const kind = ch.char ? 'char' : st.motions.idle ? 'idle' : mf.photo ? 'photo' : null;
  const src = kind && kind !== 'char' && mfSource(kind);
  if (!kind || (kind !== 'char' && !src) || !mfReady()) return;
  const todo = ALL.filter(m => mf.sel.has(m.id) && !pickOn(m) && !mfBusy(m.id));
  if (!todo.length) return;
  const per = mf.costKey === mfCostKey() ? mf.cost : null, again = todo.filter(m => !mfOpen(m.id)).length;
  if (todo.length > 1 && !confirm(tl('{by} 고른 동작 {n}개({list})를 만들면 {cost}.', { by: tl('내 힉스필드로'), n: todo.length, list: todo.map(m => tl(m.ko)).join('·'), cost: per != null ? tl('약 {c}크레딧이 들어요(하나 약 {one})', { c: fmtCr(per * todo.length), one: fmtCr(per) }) : tl('영상 {n}개를 만들어요', { n: todo.length }) }) + (again ? tl(' 이미 있는 {again}개는 다시 만들어요.', { again }) : '') + tl(' 만들까요?'))) return;
  for (const m of todo) mfMake(m.id, kind === 'char' ? chView(m.id) : src, kind);
  mf.sel.clear(); renderList(); renderMf();
}
function mfAll() {
  const kind = ch.char ? 'char' : st.motions.idle ? 'idle' : mf.photo ? 'photo' : null;
  const src = kind && kind !== 'char' && mfSource(kind);
  if (!kind || (kind !== 'char' && !src) || !mfReady()) return;
  const todo = ALL.filter(m => !pickOn(m) && mfOpen(m.id) && !mfBusy(m.id));
  // 힉스필드는 동작 하나마다 크레딧 — 되돌릴 수 없으니 견적과 함께 한 번 묻기
  const per = mf.costKey === mfCostKey() ? mf.cost : null;
  if (todo.length > 1 && !confirm(per != null
    ? tl('힉스필드로 동작 {n}개를 만들면 약 {c}크레딧이 들어요(하나 약 {one}). 만들까요?', { n: todo.length, c: fmtCr(per * todo.length), one: fmtCr(per) })
    : tl('내 힉스필드로 동작 {n}개를 만들어요. 만들까요?', { n: todo.length }))) return;
  // 안전 기준: 여러 동작의 문장을 한 번에 판정(호출 하나) — 통과하면 동작마다 다시 묻지 않음
  (async () => {
    const texts = todo.map(m => mfGuardText(m.id)).filter(t => !guardOk.has(t));
    if (texts.length > 1) { setStatus(tl('안전 기준을 확인하는 중…')); const g = await guardAsk('prompt', { text: texts.join('\n---\n') }); if (!g.ok) return setStatus(guardSay(g), 'bad'); for (const t of texts) guardOk.add(t); setStatus(''); }
    for (const m of todo) mfMake(m.id, kind === 'char' ? chView(m.id) : src, kind);
  })();
}
function renderMf() {
  refPurge();
  queueMicrotask(renderWiz);
  if (document.activeElement !== $('mf-fix')) $('mf-fix').value = mf.fix[st.sel] || '';
  const box = $('mf');
  box.hidden = !mf.on;
  if (!mf.on) return;
  const id = st.sel, meta = BY[id], busy = mfBusy(id);
  const job = mf.jobs[id] && (busy || mf.jobs[id].seq === st.loadSeq) ? mf.jobs[id] : null;
  const ready = mfReady();
  $('mf-model').textContent = ready ? tl('내 Claude 의 힉스필드') : tl('영상 AI 없음');
  $('mf-model').className = 'chip' + (ready ? ' plan' : ' need');
  // 만들 곳: 내 힉스필드의 영상 모델
  const recV = recOf('video', mf.hfVideo), opts = mf.hfVideo.map(m => [m.id, (m.name || m.id) + (m.id === recV ? tl(' ★ 추천') : '')]);
  const sel = $('mf-eng');
  sel.hidden = opts.length < 2;
  if (sel.dataset.sig !== opts.map(o => o[0]).join('|')) {
    sel.textContent = '';
    for (const [v, t] of opts) { const o = el('option', null, t); o.value = v; sel.append(o); }
    sel.dataset.sig = opts.map(o => o[0]).join('|');
  }
  sel.value = mf.eng;
  $('mf-hf-warn').hidden = !ready;
  mfCostLine(empty0());
  { const m = st.motions[id], on = !!m && !m.ph, k = (m && m.scale) || 1; $('sz').hidden = !on; adjShow('sz-n', Math.round(k * 100)); $('sz-fit').hidden = id === 'idle' || !st.motions.idle; $('sz-reset').disabled = k === 1; renderVids(id); $('pos').hidden = !on; $('pos-x').hidden = MF_WALL.has(id); /* 벽 동작은 앱이 몸 오른쪽 끝을 벽에 붙여 좌우는 안 먹음 */ { const dx = (m && m.dx) || 0, up = (m && m.up) || 0; adjShow('pos-dx', dx); adjShow('pos-up', up); $('pos-reset').disabled = !dx && !up; } const zz = on && m.z ? m.z : 0, far = zz && (zz < 0.9 || zz > 1.1); $('sz-z').hidden = !far; if (far) $('sz-z').textContent = tl('영상이 캐릭터를 {x}배로 찍었어요 — 아이콘펫(0.9.3부터)이 크기를 맞춰 그려요', { x: zz.toFixed(1) }); }
  $('mf-act').textContent = tl('{name}: {act}. {by} 영상을 만들어 초당 16칸으로 나눠 넣어요.', { name: tl(meta.ko), act: tl(mfAct(id)[0]), by: tl('내 Claude 의 힉스필드로') });
  const can = { char: !!ch.char, self: !!st.motions[id], idle: !!st.motions.idle && id !== 'idle', photo: true };
  // 사람이 고른 자리가 있으면 그것, 없으면 확정한 캐릭터 → 이 동작 칸 → 쉬기 칸 → 사진 차례로
  mf.src = mf.pick && can[mf.pick] ? mf.pick : can.char ? 'char' : can.self ? 'self' : can.idle ? 'idle' : 'photo';
  for (const b of $('mf-src').children) {
    const k = b.dataset.src;
    b.setAttribute('aria-pressed', String(k === mf.src));
    b.disabled = !can[k];
    if (k === 'char') { b.hidden = !ch.char; b.textContent = !ch.char ? tl('캐릭터') : chView(id) === ch.char.front ? (CH_SIDE.has(id) || mfSideView(id) || (BY[id] && BY[id].extra && BY[id].x.view === 'side') ? tl('캐릭터 앞모습(옆 그림 없음)') : tl('캐릭터 앞모습')) : chView(id) === ch.char.side ? tl('캐릭터 옆모습') : tl('걷기 옆모습'); }
    if (k === 'photo') b.textContent = !mf.photo ? tl('사진 올리기') : mf.src === 'photo' ? tl('다른 사진') : tl('올린 사진');
  }
  const src = mfSource(), pv = $('mf-prev').getContext('2d');
  pv.clearRect(0, 0, 128, 128);
  if (src) { const t = canvas(128, 128); t.getContext('2d', { willReadFrequently: true }).drawImage(mfStart(src, id), 0, 0, 128, 128); try { pv.drawImage(keyBg(t), 0, 0); } catch (e) { pv.drawImage(t, 0, 0); } } // 보낼 땐 초록 바탕, 보여 줄 땐 바탕을 뺌
  $('mf-go').disabled = busy || (ready && !src);
  const at = vidBy(); // 어디서 도는지 단추에 늘 보임(영상 AI 가 없으면 아래에서 따로 말함)
  const made = (job && !busy) || !!(st.motions[id] && !st.motions[id].ph); // 묶음에서 연 펫도 그림이 있으면 '다시 만들기'
  $('mf-go').textContent = !ready ? tl('영상 AI 다시 확인') : (made ? tl('{at}로 다시 만들기', { at }) : tl('{at}로 만들기', { at })) + crTail(1);
  $('mf-go').classList.toggle('primary', !made); // 이미 있는 동작은 다시 만들기를 권하지 않음 — 단추는 그대로, 강조만 뺌
  if (pickOn(meta)) { $('mf-go').disabled = true; $('mf-go').textContent = tl('아래 영상에서 골라 넣어요'); } // 새로 만들지 않는 동작
  const empty = ALL.filter(m => !pickOn(m) && mfOpen(m.id) && !mfBusy(m.id)).length, allSrc = ch.char ? 'char' : st.motions.idle ? 'idle' : mf.photo ? 'photo' : null;
  $('mf-all').textContent = tl('빈 동작 {empty}개 {at}로 모두 만들기', { empty, at }) + crTail(empty);
  $('mf-all').disabled = !ready || !allSrc || !empty;
  $('mf-all').title = allSrc === 'char' ? tl('확정한 캐릭터(걷기·돌기·벽 타기·매달리기는 옆모습, 나머지는 앞모습)에서 시작해 비어 있는 동작을 모두 만들어요')
    : allSrc === 'idle' ? tl('쉬기 정지 칸에서 시작해 비어 있는 동작을 모두 만들어요') : allSrc ? tl('올린 사진에서 시작해 비어 있는 동작을 모두 만들어요') : tl('캐릭터·쉬기 그림·사진 중 하나가 있어야 해요');
  const u = mf.undo[id];
  $('mf-undo').hidden = busy || !(u && u.seq === st.loadSeq);
  let text = '', kind = '';
  if (!ready) { text = mf.why || tl('영상 AI 를 확인하는 중…'); kind = mf.why ? 'bad' : 'busy'; }
  else if (busy) { text = `${tl(job.stage)}${job.id ? ` · ${tl('일 #{id}', { id: job.id })}` : ''} · ${mfAgo(job.t0)}`; kind = 'busy'; }
  else if (job && job.err) { text = job.err; kind = 'bad'; }
  else if (job && job.done) text = job.done;
  else if (mf.src === 'photo' && mf.note) text = mf.note;
  else if (!src) text = tl('캐릭터 사진을 골라 주세요 — 바탕이 투명한 PNG 가 가장 좋아요');
  const s = $('mf-status');
  s.textContent = '';
  if (kind === 'busy') s.append(el('span', 'spin'));
  if (text) s.append(el('span', kind === 'bad' ? 'bad-t' : null, text));
  if (busy && job) s.append(stopBtn(tl('멈추기'), () => mfStop([id]))); // 여럿이 돌면 [모두 멈추기]도
  { const many = ALL.filter(m => mfStoppable(m.id)).map(m => m.id); if (many.length && !(many.length === 1 && many[0] === id)) s.append(stopBtn(tl('{what} 모두 멈추기({n})', { what: tl('만드는 일'), n: many.length }), () => mfStop(many))); }
  const pet = ($('pet-name').value || '').trim();
  $('mf-load').hidden = !pet || !ALL.some(m => mfOpen(m.id));
  $('mf-load').disabled = !!mf.loading;
  $('mf-load').textContent = pet ? tl('{pet} 전에 만든 동작 불러오기', { pet }) : tl('전에 만든 동작 불러오기');
  const ln = $('mf-load-note');
  ln.hidden = !mf.loadNote; ln.textContent = mf.loadNote || '';
  aiNow();
  actCard(); // 오른쪽 기둥의 동작 설명 칸(56-game) — 시작 그림(mf.src)을 정한 뒤에
}

