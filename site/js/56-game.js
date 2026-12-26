'use strict';
// ---------------------------------------------------------------- 게임 모드 자세 · 동작 설명 칸 · 동작 가이드
// 게임 모드에 꼭 있어야 하는 자세 11개(쉬기·돌아서기·걷기·정면 점프·옆 점프·착지·날기·떨어지기·매달리기·벽 타기·공격)를 한눈에 보이고,
// 모션마다 설명을 사람이 고치고, 기준 고양이 펫의 크기·모습을 가이드로 보임.

// 게임 모드 자세 11개. 정면 점프 = 폴짝(jump) 칸, 옆 점프·공격 = 더한 동작의 '언제' jump·attack(앱이 스페이스·F 로 씀)
const GAME = [
  { k: 'idle', ko: '쉬기' }, { k: 'turn', ko: '돌아서기' }, { k: 'walk', ko: '걷기' },
  { k: 'jump', ko: '정면 점프' },
  { k: 'sidejump', ko: '옆 점프', when: 'jump', re: /점프|jump|뛰어/i, add: { name: '옆 점프', what: '옆모습으로 오른쪽을 보고 서서 몸을 낮췄다가 위로 뛰어올라 다리를 뻗고, 같은 자리에 내려앉아 처음 자세로 돌아온다' } },
  { k: 'land', ko: '착지' }, { k: 'fly', ko: '날기' }, { k: 'fall', ko: '떨어지기' }, { k: 'cling', ko: '매달리기' }, { k: 'climb', ko: '벽 타기' },
  { k: 'attack', ko: '공격', when: 'attack', re: /펀치|공격|때리|attack|punch/i, add: { name: '공격', what: '옆모습으로 오른쪽을 보고 서서 앞발(손)을 들어 앞으로 빠르게 두 번 휘두른 뒤 처음 자세로 돌아온다' } },
];
const realM = id => !!(st.motions[id] && !st.motions[id].ph);
// 자세 하나가 지금 어떤지 — { id: 쓰는 칸(없으면 null), has: 그림 있음, like: 게임 모드로 바꿔 쓸 만한 더한 동작 }
function gameSlot(s) {
  if (!s.when) return { id: s.k, has: realM(s.k) };
  const xs = extraList(), on = xs.filter(x => x.when === s.when), done = on.find(x => realM(x.id));
  if (done) return { id: done.id, has: true };
  const own = on.find(x => !EXTRA_STD_IDS.has(x.id)); // 사람이 만든 칸(그림 아직) — 늘 있는 빈 '공격'·'옆 점프' 줄보다 먼저
  if (own) return { id: own.id, has: false };
  const fit = xs.filter(x => x.when !== 'jump' && x.when !== 'attack' && s.re.test(`${x.ko} ${x.what}`))
    .sort((a, b) => realM(b.id) - realM(a.id) || (b.view === 'side') - (a.view === 'side'));
  return { id: on[0] ? on[0].id : null, has: false, like: fit[0] || null };
}
const gameOf = id => GAME.find(s => gameSlot(s).id === id) || null;
// 이미 더한 동작을 게임 모드에 쓰게(언제만 바꿈 — 고른 영상·크기·자리·수정사항은 extraMoveId 가 따라 옮김)
function extraSetWhen(x, when) {
  if (mfBusy(x.id)) { setStatus(tl("'{name}' 영상을 만드는 중이에요 — 끝난 뒤에 바꿀 수 있어요", { name: tl(x.ko) })); return; }
  const list = extraList(), id = extraNewId(x.id, when, list);
  extraMoveId(x.id, id);
  extraSave(list.map(y => (y.id === x.id ? { ...y, id } : y)));
  st.mine = true; st.rev++; refresh(); renderMf();
  setStatus(tl("'{name}'를 {when} 쓰게 바꿨어요 — 고른 영상·크기·자리는 그대로예요", { name: tl(x.ko), when: tl(EXTRA_WHEN[when][0]) }));
}
function gameGo(id) { pcClose(false); st.sel = id; refresh(); renderMf(); }
function gameAdd(s) {
  pcClose(false); extraOpen(null);
  $('ex-name').value = s.add.name; $('ex-what').value = s.add.what;
  exd.when = s.when; exd.loop = false; exd.view = 'side'; exd.viewSet = true; exd.asked = s.add.name; // 이름으로 저절로 AI 를 부르지 않음 — [AI 가 자세히 쓰기]는 사람이
  extraDraw();
}
// 머리 줄 칩 [게임 모드 n/11] 의 작은 창. 바뀐 게 있을 때만 다시 그림(pcSync 가 자주 부름)
function gameDraw(pop) {
  const rows = GAME.map(s => ({ s, g: gameSlot(s) })), n = rows.filter(r => r.g.has).length;
  const sig = JSON.stringify(rows.map(r => [r.g.id, r.g.has, r.g.like && r.g.like.id, r.g.like && r.g.like.ko, r.g.id && BY[r.g.id] ? BY[r.g.id].ko : '', mfBusy(r.g.id || '')]));
  if (pop && pop._sig !== sig) {
    pop._sig = sig; pop.replaceChildren();
    pop.append(el('p', 'gm-h', tl('게임 모드에 꼭 있어야 할 자세 — 하나라도 없으면 어색해요. 점프는 정면(폴짝)과 옆 점프를 따로 써요.')));
    const list = el('div', 'gm-list');
    for (const { s, g } of rows) {
      const row = el('div', 'gm-row' + (g.has ? ' ok' : '')), m = g.id && BY[g.id];
      row.append(el('i', 'dot ' + (g.has ? 'ok' : g.id || g.like ? 'need' : 'off')), el('b', null, tl(s.ko)));
      let say, btn;
      if (g.has) { say = m && m.ko !== s.ko ? tl("'{name}' 칸", { name: tl(m.ko) }) : tl('있어요'); btn = [tl('보기'), () => gameGo(g.id)]; }
      else if (g.like) { say = tl("'{name}'를 쓸 수 있어요", { name: tl(g.like.ko) }); btn = [tl('게임 모드에 쓰기'), () => { pcClose(false); extraSetWhen(g.like, s.when); }]; }
      else if (g.id) { say = tl("'{name}' 칸 — 아직 그림이 없어요", { name: tl(m ? m.ko : s.ko) }); btn = [tl('만들러 가기'), () => gameGo(g.id)]; }
      else if (s.add) { say = tl('없어요 — 새 동작으로 만들어요'); btn = [tl('더하기'), () => gameAdd(s)]; }
      else { say = tl('아직 그림이 없어요'); btn = [tl('만들러 가기'), () => gameGo(s.k)]; }
      const sm = el('small', null, say); sm.title = say;
      const b = el('button', 'btn sm' + (g.has ? ' ghost' : ''), btn[0]); b.type = 'button'; b.onclick = btn[1];
      row.append(sm, b); list.append(row);
    }
    const g = el('button', 'btn sm ghost gm-guide', tl('동작 가이드 보기 — 복댕이 기준')); g.type = 'button'; g.onclick = () => { pcClose(false); guideOpen('game'); };
    pop.append(list, g);
  }
  return `${n}/${GAME.length}`;
}

// ---------------------------------------------------------------- 동작 설명 칸(편집 오른쪽 기둥 맨 위, 늘 보임)
// 그 동작이 무엇을 하는지·어느 방향 그림에서 시작하는지·언제 나오는지 + [설명 고치기]. 옆 동작인데 옆 그림이 없으면 그 자리에서 까닭
function actSide(id) {
  const m = BY[id]; if (!m) return false;
  if (CH_SIDE.has(id) || MF_SIDE_IDS.has(id)) return true;
  if (m.extra) return m.x.view === 'side';
  return !BASE_FREE.has(id) && mfBase().view === 'side';
}
function actCard() {
  const box = $('act'), id = st.sel, m = BY[id]; if (!box) return;
  box.hidden = !m; if (!m) return;
  const p = mfPlan(), use = mfUse(id), mine = !m.extra && !!(p && p.acts[id] && p.acts[id].me), side = actSide(id), gs = gameOf(id);
  $('act-t').textContent = use ? tl('대신 {name} 그림을 써요 — 이 칸을 만들면 이 칸 것이 먼저', { name: tl(BY[use].ko) }) : m.extra ? m.x.what || m.ko : tl(mfAct(id)[0] || m.tip);
  const tags = $('act-tags'); tags.replaceChildren();
  const tag = (t, c, tip) => { const s = el('span', 'act-tag' + (c ? ' ' + c : ''), t); if (tip) s.title = tip; tags.append(s); };
  tag(side ? tl('옆모습에서 시작') : tl('앞모습에서 시작'), side ? 'is-side' : '', side ? tl('오른쪽을 보는 옆모습 그림에서 시작해요(왼쪽은 앱이 뒤집어요)') : tl('정면 그림에서 시작해요'));
  tag((m.extra ? m.x.loop : m.loop) ? tl('되풀이') : tl('한 번'));
  if (gs) tag(tl('게임: {name}', { name: tl(gs.ko) }), 'game', tl('앱 게임 모드에서 쓰는 자세'));
  if (mine) tag(tl('내가 고친 설명'), 'mine');
  $('act-w').textContent = tl('언제: {when}', { when: tl(m.extra ? EXTRA_WHEN[m.x.when][0] : m.when) });
  // 옆 동작인데 실제 시작 그림이 앞모습인 경우(옆모습을 안 보내 비스듬히 나온 것)
  let warn = '';
  if (side && !use && !pickOn(m)) {
    if (mf.src === 'char' && ch.char && !chSidePic()) warn = tl('옆모습 그림이 없어 앞모습 그림·정면 문장으로 만들어요 — 걷기를 먼저 만들면 걷기 옆 칸에서 시작해요');
    else if (mf.src === 'idle') warn = tl('시작 그림이 쉬기 칸(앞모습)이라 비스듬히 나올 수 있어요 — [시작 그림]에서 캐릭터나 이 동작 칸을 골라요');
    else if (mf.src === 'self' && m.extra && !ch.char) warn = tl('시작 그림이 이 동작의 첫 칸이에요 — 첫 칸이 비스듬하면 다시 만들어도 비스듬해요. 캐릭터 단계에서 옆모습 그림을 확정하면 옆모습에서 시작해요');
  }
  $('act-warn').hidden = !warn; $('act-warn').textContent = warn;
  const e = $('act-edit'); e.hidden = pickOn(m) || !!use;
  e.onclick = () => (m.extra ? extraOpen(m.x) : baseOpen(id));
}

// ---------------------------------------------------------------- 기본 동작 설명 고치기(더하기 창을 같이 씀 — 이름·언제·방향은 그대로)
// 저장은 그 펫의 칸별 표현(mfPlan acts — 펫마다 서버 기억 charPut 'plan'). 영어 문장도 AI 가 맞춰 둠 → 다시 만들 때 그 문장으로
function baseOpen(id) {
  const m = BY[id]; if (!m || m.extra) return;
  const p = mfPlan(), o = p && p.acts[id];
  extraOpen(null);
  exd.base = id; exd.loop = !!m.loop; exd.view = actSide(id) ? 'side' : 'front'; exd.asked = m.ko;
  exd.en = o && o.me && o.en ? o.en : ''; exd.enFor = exd.en ? o.ko : '';
  $('ex-name').value = m.ko; $('ex-what').value = exd.orig = mfAct(id)[0] || '';
  extraDraw(); $('ex-what').focus();
}
// 창 안 미리 보기(기본 동작): 고친 설명을 넣었을 때 영상 모델에 실제로 가는 문장 전체. 굵은 글 = 이 동작 문장
function baseFull(what, stale) {
  const id = exd.base, pre = $('ex-full'); let t = '', mine = '';
  $('ex-ok').disabled = !!exd.busy || !what; // 비운 설명으로 고치기 막음 — 되돌리기는 [기본 설명으로]
  mfTry = what && what !== exd.orig ? { id, ko: what, en: stale ? '' : exd.en, me: 1 } : null;
  try { t = mfRefined(id, null, '', mfHas(), [mf.fixAll, mf.fix[id]].map(v => (v || '').trim()).filter(Boolean).join('. ')).text; mine = `${mfAct(id)[1]}${mfBaseLine(id)}`; } catch (e) { t = ''; } finally { mfTry = null; }
  const i = mine ? t.indexOf(mine) : -1; pre.replaceChildren();
  if (!t) pre.textContent = tl('(펫을 연 뒤에 보여요)');
  else if (i < 0) pre.textContent = t;
  else { const b = el('b', null, mine); b.title = tl('이 동작 문장(나머지는 모든 동작에 늘 붙는 캐릭터·크기·화면 규칙)'); pre.append(t.slice(0, i), b, t.slice(i + mine.length)); }
  $('ex-full-n').textContent = what === exd.orig ? tl('— 지금 쓰는 문장이에요') : stale ? tl('— 설명을 고쳤어요: [고치기]를 누르면 AI 가 영어 문장을 맞춘 뒤 저장해요') : exd.en ? tl('— AI 가 맞춘 영어 문장이 들어가요') : tl('— 한국어 설명이 그대로 들어가요');
}
function baseSaved(id, what, warn) {
  st.rev++; refresh(); renderMf();
  setStatus(what ? tl("'{name}' 설명을 바꿨어요 — 아래 [다시 만들기]를 누르면 새 설명으로 만들어요(이미 만든 영상은 그대로){warn}", { name: tl(BY[id].ko), warn: warn || '' }) : tl("'{name}' 설명을 기본으로 되돌렸어요", { name: tl(BY[id].ko) }));
  const go = $('mf-go'); if (go && what) { go.classList.remove('pulse'); void go.offsetWidth; go.classList.add('pulse'); }
}

// ---------------------------------------------------------------- 동작 가이드(복댕이 기준 — 다른 사람이 자기 펫을 만들 때)
// 그림·수치는 기준 고양이 펫 묶음(동작 26개)에서 잼(scripts/guide → 57-guide-data.js). 칸 그림은 site/guide/bok-*.webp(칸 24장, 높이 128)
const gd = { tab: 'game', timer: 0, cards: [] };
const GUIDE_RULES = [
  ['크기는 처음부터 끝까지 같게', '몸이 커지거나 작아지지 않고, 화면이 당겨지지 않게 — 파란 점선 = 쉬기 몸 키'],
  ['몸 전체가 칸 안에', '귀 끝부터 꼬리·발끝까지. 발이 잘리면 안 돼요'],
  ['발은 칸 바닥에', '날기·떨어지기·매달리기·점프 공중 칸만 떠 있어요'],
  ['방향은 시작 그림이 정해요', '앞 동작은 앞모습, 옆 동작(걷기·돌아서기·벽·옆 점프·공격)은 오른쪽을 보는 옆모습 그림에서. 왼쪽은 앱이 뒤집어요'],
  ['제자리에서', '걷기도 제자리 걸음 — 옮기는 건 앱이 해요'],
  ['초당 16칸', '되풀이 동작은 끝 칸이 첫 칸으로 이어지게'],
];
function guideOpen(tab) {
  const d = $('gd-dlg'); if (!d) return;
  gd.tab = tab || gd.tab; guideDraw(); if (!d.open) d.showModal();
  clearInterval(gd.timer); gd.t0 = performance.now(); gd.timer = setInterval(guideTick, 50);
}
function guideClose() { clearInterval(gd.timer); gd.timer = 0; if ($('gd-dlg').open) $('gd-dlg').close(); }
function guideDraw() {
  for (const b of $('gd-tab').children) { b.setAttribute('aria-pressed', String(b.dataset.t === gd.tab)); b.onclick = () => { gd.tab = b.dataset.t; guideDraw(); }; }
  const r = $('gd-rules'); if (!r.childElementCount) for (const [h, t] of GUIDE_RULES) { const li = el('li'); li.append(el('b', null, tl(h)), el('span', null, tl(t))); r.append(li); }
  const gkeys = GAME.map(s => s.k), keys = gd.tab === 'game' ? gkeys : [...gkeys, ...Object.keys(GUIDE_BOK).filter(k => !gkeys.includes(k))];
  const grid = $('gd-grid'); grid.replaceChildren(); gd.cards = [];
  const idle = GUIDE_BOK.idle;
  for (const k of keys) {
    const g = GUIDE_BOK[k]; if (!g) continue;
    const s = GAME.find(x => x.k === k), meta = BY[k], name = s ? s.ko : meta ? meta.ko : g.ko || k;
    const card = el('article', 'gd-card'), cv = el('canvas'); cv.width = 240; cv.height = 210; cv.setAttribute('role', 'img'); cv.setAttribute('aria-label', tl('복댕이 {name} 움직임', { name: tl(name) }));
    const head = el('div', 'gd-t'); head.append(el('b', null, tl(name)));
    if (s) head.append(el('span', 'act-tag game', tl('게임')));
    head.append(el('span', 'act-tag' + (g.side ? ' is-side' : ''), g.side ? tl('옆모습') : tl('앞모습')));
    const rel = Math.round(100 * idle.vs / g.vs);
    const num = el('p', 'gd-n', `${g.loop ? tl('되풀이') : tl('한 번')} · ${tl('{secs}초({frames}칸) · 칸 키 쉬기의 {rel}%', { secs: g.secs, frames: g.frames, rel })}`);
    num.title = tl('칸 키 = 앱이 그리는 칸 높이. 점프·벽 동작은 움직일 자리만큼 칸이 커지고, 몸 크기는 쉬기와 같아요');
    card.append(cv, head, num);
    for (const [c, h, t] of [['gd-look', '', g.look], ['gd-make', tl('만들 때'), g.make], ['gd-watch', tl('조심'), g.watch]]) if (t) { const p = el('p', c); if (h) p.append(el('b', null, h + ' ')); p.append(tl(t)); card.append(p); }
    const mineId = s && s.when ? (gameSlot(s).has ? gameSlot(s).id : null) : realM(k) ? k : null;
    if (mineId) {
      const b = el('button', 'btn sm ghost', tl('내 펫의 이 칸 보기')); b.type = 'button';
      b.onclick = () => { guideClose(); st.sel = mineId; refresh(); renderMf(); }; card.append(b);
    }
    grid.append(card);
    const img = new Image(); img.src = new URL(`guide/${g.img}`, document.baseURI).href;
    gd.cards.push({ cv, img, g, rel: idle.vs / g.vs, base: 128 * (idle.h / 256) });
  }
  // 가장 큰 칸이 바닥 위에 들어가게 모든 카드를 같은 배율로(한 칸만 줄이면 그 동작 몸이 작아 보임)
  gd.k = Math.min(1, (210 - 18) / Math.max(...gd.cards.map(c => 128 * c.rel), 1)); for (const c of gd.cards) c.base *= gd.k;
  guideTick();
}
// 모든 칸 그림을 같은 바닥·같은 배율로(앱이 그리는 대로) — 파란 점선은 쉬기 몸 키. 몸이 늘 그 높이 근처면 크기가 맞는 것
function guideTick() {
  if (!$('gd-dlg').open && gd.timer) { clearInterval(gd.timer); gd.timer = 0; return; }
  if (viewOff) return; // 앱이 창을 숨김
  const now = performance.now() - (gd.t0 || 0), still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  for (const c of gd.cards) {
    const { cv, img, g } = c, x = cv.getContext('2d'), W = cv.width, H = cv.height, floor = H - 14;
    x.clearRect(0, 0, W, H);
    x.lineWidth = 1; x.setLineDash([4, 4]);
    x.strokeStyle = 'rgba(255,255,255,.28)'; x.beginPath(); x.moveTo(8, floor + .5); x.lineTo(W - 8, floor + .5); x.stroke();
    const top = Math.round(floor - c.base) + .5; x.strokeStyle = 'rgba(122,162,255,.45)'; x.beginPath(); x.moveTo(8, top); x.lineTo(W - 8, top); x.stroke(); x.setLineDash([]);
    if (!img.complete || !img.naturalWidth) continue;
    const i = still ? 0 : Math.floor(now / (g.secs * 1000 / g.imgN)) % g.imgN;
    const h = 128 * c.rel * gd.k, w = g.imgW * h / 128;
    x.drawImage(img, i * g.imgW, 0, g.imgW, 128, Math.round((W - w) / 2), Math.round(floor - h), Math.round(w), Math.round(h));
  }
}
