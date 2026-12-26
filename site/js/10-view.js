'use strict';
// ================================================================ 화면 그리기
let thumbs = {};
function renderStarts() {
  const box = $('starts');
  box.textContent = '';
  for (const ref of [null, ...REFS]) {
    const b = el('button', 'start'); b.type = 'button';
    b.setAttribute('aria-pressed', String((ref ? ref.id : null) === st.from));
    if (ref) {
      const i = el('img'); i.alt = ''; i.src = `${REF_BASE}${ref.id}/face.png`;
      i.onerror = () => i.replaceWith(el('span', 'blank', '?'));
      b.append(i, el('span', null, ref.ko));
    } else b.append(el('span', 'blank', '+'), el('span', null, tl('빈 펫')));
    b.onclick = () => { appFlush(); startFrom(ref); };
    box.append(b);
  }
}
function renderList() {
  const box = $('mlist');
  box.textContent = ''; thumbs = {}; box.classList.toggle('picking', mf.sel.size > 0);
  extraSync();
  { // 갈래 없이 한 목록 — 내가 만든 동작(x-…)도 같은 줄에, 아래 작은 글이 언제 나오는지
    const sec = el('div');
    const grid = el('div', 'mgrid');
    for (const m of GROUPS.flatMap(g => g.motions)) {
      const b = el('button', 'mrow'); b.type = 'button';
      b.setAttribute('aria-current', String(m.id === st.sel));
      const c = canvas(60, 60); thumbs[m.id] = c;
      const t = el('span', 't'); t.append(el('b', 'ell', tl(m.ko)), el('small', 'ell' + (m.extra ? ' alt' : ''), m.extra ? tl(EXTRA_WHEN[m.x.when][0]) : m.id));
      if (m.extra) { b.title = tl('{name} — {tip} · {when} · 두 번 누르면 고치거나 빼요', { name: tl(m.ko), tip: motTip(m), when: motWhen(m) }); b.dataset.extra = m.id; }
      const have = st.motions[m.id];
      const making = mfBusy(m.id) || (!have && !!mfSoon(m.id));
      const d = el('span', 'dot' + (making ? ' busy' : have && have.ph ? ' ph' : have ? ' ok' : m.req ? ' need' : ''));
      const label = !have && mfSoon(m.id) ? tl('만들어 둔 동작을 불러오는 중') : making ? tl('만드는 중') : have && have.ph ? tl('캐릭터 그림 한 장(움직임은 아직)') : have ? tl('넣었음 {n}칸', { n: have.frames.length }) : m.req ? tl('꼭 있어야 함') : tl('비어 있음');
      d.title = label;
      b.setAttribute('aria-label', `${tl(m.ko)} — ${label}`);
      b.append(c, t, d);
      if (!have && !mfSoon(m.id)) b.classList.add('none');
      const off = have && !have.ph ? baseOff(m.id) : ''; { const alt = mfAlt(m.id); if (alt && !off) { t.lastChild.textContent = `→ ${alt}`; t.lastChild.classList.add('alt'); b.title = tl("이 몸({body})엔 {name}를 '{alt}'(으)로 해요", { body: tl(BASE_KO[mfBase().legs]), name: tl(m.ko), alt }); } }
      if (off) { const o = t.lastChild; o.textContent = tl('기준 다름'); o.className = 'ell off'; o.title = off; b.setAttribute('aria-label', `${tl(m.ko)} — ${label} · ${tl('기준과 다름')}`); }
      else { const why = awkWhy(m.id); if (why) { const o = t.lastChild; o.textContent = tl('어색함'); o.className = 'ell off'; o.title = tl('어색함: {why}', { why }); b.setAttribute('aria-label', `${tl(m.ko)} — ${label} · ${tl('어색함: {why}', { why })}`); } }
      // 골라 만들기(하나씩과 모두 사이) — 칸 왼쪽 위 네모(또는 Ctrl·Shift+누르기)로 여러 개 고름
      if (mf.on && !pickOn(m)) {
        const k = el('span', 'mpick'); k.setAttribute('role', 'checkbox'); k.setAttribute('aria-checked', String(mf.sel.has(m.id))); k.setAttribute('aria-label', tl('{name} 골라 만들기', { name: tl(m.ko) })); k.title = tl('골라서 한꺼번에 만들기');
        k.onclick = e => { e.stopPropagation(); mfSelToggle(m.id); };
        b.append(k); if (mf.sel.has(m.id)) b.classList.add('picked');
      }
      b.onclick = e => { if ((e.ctrlKey || e.metaKey || e.shiftKey) && mf.on && !pickOn(m)) return mfSelToggle(m.id); st.sel = m.id; t0 = performance.now(); renderList(); renderEditor(); };
      grid.append(b);
      drawThumb(m.id);
    }
    sec.append(grid); box.append(sec);
  }
  if (!wiz.home) { const add = el('button', 'mrow madd', tl('＋ 감정·행동 더하기')); add.type = 'button'; add.id = 'ex-add'; add.title = tl('이름만 적으면 AI 가 이 펫에 맞춰 채워요 — 하품, 드리프트, 부끄러움 …'); add.onclick = () => extraOpen(); box.append(add); }
  const lg = el('div', 'mlegend');
  for (const [cls, text] of [['ok', '만든 동작'], ['need', '쉬기는 꼭 있어야 함'], ['', '없으면 대신 그림'], ['busy', '만드는 중']]) { const x = el('span'); x.append(el('span', 'dot ' + cls), tl(text)); lg.append(x); }
  box.append(lg);
}
function drawThumb(id, c = thumbs[id]) {
  const m = st.motions[id];
  if (!c) return;
  const g = c.getContext('2d'); g.clearRect(0, 0, c.width, c.height);
  if (!m) { // 아직 칸으로 못 나눈 동작: 영상의 작은 그림을 먼저 보임
    const t = mfSoon(id); if (!t) return;
    const b = bboxOf(t) || { x: 0, y: 0, w: t.width, h: t.height }, k = Math.min(c.width / b.w, c.height / b.h);
    g.globalAlpha = 0.75; g.drawImage(t, b.x, b.y, b.w, b.h, (c.width - b.w * k) / 2, c.height - b.h * k, b.w * k, b.h * k); g.globalAlpha = 1;
    return;
  }
  const f = m.frames[m.still] || m.frames[0], idle = st.motions.idle;
  let k = Math.min(c.width / f.width, c.height / f.height);
  // 같은 배율 값(vscale)이 있으면 앱이 그리는 크기대로: 쉬기가 칸 높이의 8할, 다른 동작은 그에 견준 크기(칸을 넘으면 칸에 맞춤)
  if (idle) k = Math.min(k, c.height * 0.8 * (vsEff(idle) / vsEff(m)) / f.height);
  g.drawImage(f, (c.width - f.width * k) / 2, c.height - f.height * k, f.width * k, f.height * k);
}
function renderEditor() {
  const meta = BY[st.sel], m = st.motions[st.sel];
  $('ed-name').textContent = tl(meta.ko);
  $('ed-code').textContent = `motions/${meta.id}.png`;
  const chips = $('ed-chips'); chips.textContent = '';
  if (meta.req) chips.append(el('span', 'chip need', tl('꼭 있어야 함')));
  chips.append(el('span', 'chip' + (meta.used ? ' ok' : ''), meta.used ? tl('앱이 지금 씀') : tl('앱이 아직 안 씀')));
  { const off = m && !m.ph ? baseOff(st.sel) : ''; if (off) { const c = el('span', 'chip need', tl('기준과 다름')); c.title = off; chips.append(c); } }
  { const why = m && !m.ph ? awkWhy(st.sel) : '', a = $('ed-awk'); a.hidden = !why; a.textContent = why ? tl('어색함: {why}', { why }) : ''; a.title = why ? tl('아래 [{by}로 다시 만들기]로 새 문장으로 다시 만들 수 있어요', { by: vidBy() }) + (vidHf() ? tl('(내 힉스필드 크레딧)') : '') : ''; } // 까닭을 글로 한 줄(폴드는 마우스를 못 올림)
  $('ed-when').textContent = motWhen(meta);
  $('ed-fallback').textContent = motFb(meta);
  $('ed-tip').textContent = motTip(meta);
  { const old = $('mf-how') || document.querySelector('.mf-how .dbl-in'), n = el('span'); n.id = 'mf-how'; const id = st.sel, u = mfUse(id); n.textContent = u ? tl('대신 {name} 그림을 써요 — 만들면 이 칸 것이 먼저', { name: tl(BY[u].ko) }) : tl(mfAct(id)[0]); n.title = tl('이 대상이 이 칸을 어떻게 하는지');
    dblEdit(n, () => (u ? '' : mfAct(id)[0]), v => planEdit(id, v)); if (old) old.replaceWith(n); }
  $('view-empty').hidden = !!m;
  $('foot-line').hidden = !m;
  $('ed-clear').disabled = !m;
  $('ed-play').disabled = !m || m.frames.length < 2;
  $('ed-play').textContent = st.playing ? tl('멈춤') : tl('틀기');
  $('fps').value = m ? m.fps : meta.fps;
  $('fps').disabled = $('loop').disabled = !m;
  $('cut').hidden = !(m && m.src);
  if (m && m.src) { $('cut-cols').value = m.src.cols; $('cut-rows').value = m.src.rows; $('cut-count').value = m.src.count; }
  $('view-info').textContent = m && m.ph ? tl('캐릭터 그림 한 장 · 칸 {w}×{h} — 아래 [{by}]로 움직임을 넣으면 바뀌어요', { w: m.w, h: H, by: tl('만들기') }) : m ? tl(m.loop ? '{n}칸 · 칸 {w}×{h} · 초당 {fps}장 · {sec}초 되풀이' : '{n}칸 · 칸 {w}×{h} · 초당 {fps}장 · {sec}초', { n: m.frames.length, w: m.w, h: H, fps: m.fps, sec: (m.frames.length / m.fps).toFixed(1) }) : '';
  const film = $('film'); film.textContent = '';
  if (m) {
    const n = m.frames.length, step = n > 60 ? Math.ceil(n / 60) : 1; // 칸이 아주 많으면 건너뛰어 보여 줌(묶음엔 다 들어감)
    $('film-h').textContent = step > 1 ? tl('칸 {n}개 ({step}칸마다 하나씩 보임) — 누르면 그 칸이 정지 그림', { n, step }) : tl('칸 {n}개 — 누르면 그 칸이 정지 그림', { n });
    for (let i = 0; i < n; i += step) {
      // 칸 전체를 비율 그대로, 둘레에 조금 여백(작은 그림이 칸 테두리에 붙어 잘린 것처럼 보이지 않게)
      const f = m.frames[i], fw = Math.round(f.width / 4), fh = Math.round(H / 4), c = canvas(fw + 12, fh + 8);
      c.getContext('2d').drawImage(f, 6, 4, fw, fh);
      c.title = tl('{n}번 칸', { n: i + 1 });
      if (i === m.still) c.className = 'on';
      c.onclick = () => { m.still = i; renderEditor(); drawThumb(st.sel); };
      film.append(c);
    }
  } else $('film-h').textContent = '';
  film.parentElement.hidden = !m; // 아직 영상이 없으면 칸 줄(제목 '칸')째 숨김(그림 칸 아래 '칸' 한 글자만 떠 있었음)
  renderMf();
}
// 스스로 검사: 동작마다 어색한 까닭을 한 줄로 — 크기(odd)·첫 장면·장면 바뀜·남은 초록·잘림(bad)·
// AI 가 본 '문장과 다른 움직임'(fit). 크기·바닥·초록은 나눌 때 저절로 고치고(fixed), 남은 것만 여기 나옴 → [어색한 동작 다시 만들기](크레딧은 사람이 누름)
function awkWhy(id) {
  const m = st.motions[id]; if (!m || m.ph) return '';
  return [m.odd, m.bad, m.fit && m.fit.ok === false ? tl('문장과 다른 움직임 — {why}', { why: m.fit.why || '' }) : ''].filter(Boolean).join(' · ');
}
// 문장과 다른 움직임(스스로 검사): 다 만든 동작의 칸 4장을 회색 판에 나란히 붙여 그 사람의 AI 가
// 그 동작 문장과 견줌(그림·영상 크레딧 없음, 글 AI 한 번). 일(영상)마다 한 번만 묻고 이 브라우저에 기억. 판정을 못 하면 아무 표시도 안 함
const FIT_KEY = 'petStudio.fit';
let fitQ = Promise.resolve();
function mfFitStrip(frames) {
  const n = frames.length, pick = [0, 1, 2, 3].map(i => frames[Math.min(n - 1, Math.round(i * (n - 1) / 3))]);
  const hh = 192, ws = pick.map(f => Math.max(1, Math.round(f.width * hh / f.height))), c = canvas(ws.reduce((a, b) => a + b, 0) + 8 * 5, hh + 16), g = c.getContext('2d');
  g.fillStyle = '#8a8f98'; g.fillRect(0, 0, c.width, c.height);
  let x = 8; pick.forEach((f, i) => { g.drawImage(f, x, 8, ws[i], hh); x += ws[i] + 8; });
  return c;
}
function mfFit(id, job, sentence) {
  if (!job || !sentence || !mf.on || pickOn(BY[id])) return;
  const k = String(job), was = jsGet(FIT_KEY)[k], put = v => { const m = st.motions[id]; if (m && m.job === job && !m.ph) { m.fit = v; renderList(); refresh(); } };
  if (was && was.fail) { if (Date.now() - was.fail < 864e5) return; } // 못 한 판정은 하루 뒤에 다시(열 때마다 올리고 묻지 않게)
  else if (was) return put(was);
  const fail = () => { const now = jsGet(FIT_KEY); now[k] = { fail: Date.now() }; jsSet(FIT_KEY, now); };
  fitQ = fitQ.catch(() => {}).then(async () => {
    const m = st.motions[id]; if (!m || m.job !== job || m.ph || !m.frames.length) return;
    const png = await new Promise(ok => mfFitStrip(m.frames).toBlob(ok, 'image/png'));
    const ref = await mfApi(`${MF}api/refs?name=${encodeURIComponent(`펫 공방 동작 판정 ${BY[id].ko} #${job}`)}`, { body: png });
    const g = await guardAsk('result', { refs: [ref.id], text: String(sentence).slice(0, 3000), context: `[동작 판정] ${BY[id].ko}(${id}) — 왼쪽부터 시간 순서로 뽑은 장면 4장` });
    if (!g.ok || !g.fit || typeof g.fit.ok !== 'boolean') return fail(); // 판정 못 함 → 표시 안 함(되는 척 안 함)
    const now = jsGet(FIT_KEY), v = { ok: g.fit.ok, why: String(g.fit.why || '') }; now[k] = v; jsSet(FIT_KEY, now); put(v);
  }).catch(() => fail());
}
const awkIds = () => ALL.filter(m => awkWhy(m.id) && !pickOn(m)).map(m => m.id);
// 참고 펫 그림은 그 펫을 그대로 볼 때만(새 펫 완성 화면에 참고 펫 그림이 섞이지 않게):
// 새로 확정한 캐릭터가 있거나·이름이 그 참고 펫과 다르거나(새 펫 1단계는 이름 칸을 비움)·다른 펫을 열었으면 그 칸을 비움(= 아직 없음). 루키 이름 그대로 동작을 더하는 것(앱 '기본 펫에 더하기')은 그대로
const refOk = id => (!ch.char || ch.char.from === 'pet') && st.from === id && ($('pet-name').value || '').trim() === (REFS.find(r => r.id === id) || {}).ko; // from 'pet': 그 펫 쉬기 그림을 빌린 캐릭터(참고 펫 구경하기)
function refPurge() {
  let n = 0;
  for (const [id, x] of Object.entries(st.motions)) if (x && x.ref && !refOk(x.ref)) { delete st.motions[id]; n++; }
  if (n) st.rev++;
  return n;
}
function check() {
  refPurge();
  const problems = [], warns = [];
  if (!($('pet-name').value || '').trim()) problems.push(tl('이름을 적어 주세요'));
  if (!st.motions.idle) problems.push(tl('쉬기 동작이 비었어요 — 쉬기만 있으면 나머지는 없어도 돼요(없는 동작은 쉬기 그림으로 대신)'));
  for (const [id, m] of Object.entries(st.motions)) {
    if (m.w > H * 2) warns.push(tl('{name}: 칸이 너무 넓어요({w}점, 512점까지)', { name: tl(BY[id].ko), w: m.w }));
    if (!transparent(m.frames[0])) warns.push(tl('{name}: 바탕이 투명하지 않아요', { name: tl(BY[id].ko) }));
  }
  for (const id of awkIds()) warns.push(tl('{name} 어색함: {why} — 다시 만들면 좋아요', { name: tl(BY[id].ko), why: awkWhy(id) }));
  { const p = mfPlan(); if (p && p.old) warns.push(p.body === 'wheel' ? tl('예전에 AI 가 정한 칸 표현 {old}칸은 쓰지 않고 새 {body} 몸 문장(경사로로 벽 오르기·가스로 자세 잡기·문 열고 닫기·제자리 드리프트)으로 만들어요 — 이미 만든 영상은 그대로', { old: p.old, body: tl(BASE_KO[p.body] || '') }) : tl('예전에 AI 가 정한 칸 표현 {old}칸은 쓰지 않고 새 {body} 몸 문장으로 만들어요 — 이미 만든 영상은 그대로', { old: p.old, body: tl(BASE_KO[p.body] || '') })); }
  const ph = ALL.filter(m => st.motions[m.id] && st.motions[m.id].ph).map(m => tl(m.ko));
  if (ph.length) warns.push(tl('{list}: 아직 캐릭터 그림 한 장이에요 — 움직임을 만들면 바뀌어요', { list: ph.join('·') }));
  // 3D 굽기의 공중 동작(날기·떨어짐·착지 첫 칸·옆 점프)은 일부러 떠 있음(동작마다 배율 따로) → 이 경고에서 뺌
  const AIR3D = new Set(['jump', 'fly', 'fall', 'land']), air = id => st.motions[id].fixed === '3D 굽기' && (AIR3D.has(id) || /^x-jump-/.test(id));
  const bad = Object.keys(st.motions).filter(id => !st.motions[id].ph && !air(id) && footOf(id) > 0.25).map(id => tl(BY[id].ko));
  if (bad.length) warns.push(tl('{list}: 발이 칸 아래에서 너무 떠 있어요 — 그림 아래 빈 곳을 줄여 주세요', { list: bad.join('·') }));
  return { problems, warns };
}
function renderChecks() {
  $('n-req').textContent = `${ALL.filter(m => st.motions[m.id]).length}/${ALL.length}`;
  const list = $('checks'); list.textContent = '';
  const res = check();
  if (!res.problems.length && !res.warns.length) list.append(el('li', '', tl('내려받을 수 있어요')));
  const a = appLine(res);
  if (a) list.append(el('li', a.kind, a.text));
  for (const p of res.problems) list.append(el('li', 'bad', p));
  for (const w of res.warns) list.append(el('li', 'warn', w));
  $('save-pack').disabled = st.busy || !!res.problems.length;
  $('to-app').disabled = st.busy || app.busy || !!res.problems.length;
  appQueue(res);
}
const tcache = new WeakMap();
function transparent(c) {
  if (tcache.has(c)) return tcache.get(c);
  const g = c.getContext('2d', { willReadFrequently: true }), w = c.width, h = c.height;
  const ok = [[0, 0], [w - 1, 0], [0, h - 1], [w - 1, h - 1]].some(([x, y]) => g.getImageData(x, y, 1, 1).data[3] < 16);
  tcache.set(c, ok); return ok;
}
// 발 높이: 첫 칸에서 그림이 있는 가장 아래 줄 → 칸 아래에서 몇 몫 위인가
const fcache = new WeakMap();
const footUp = (m, v) => (m.up ? Math.round((v - m.up / H) * 1000) / 1000 : v); // 화면에 그릴 때: 사람이 올리고 내린 높이(위 +)만큼. 묶음에는 foot 은 잰 값 그대로, 올린 몫은 dy 로 따로 보냄(앱 0.9.6~ — 앱은 발 자리를 스스로 재고 dy 만큼 더 올림)
function footOf(id, raw) {
  const m = st.motions[id];
  if (!m) return 0;
  const c = m.frames[0];
  if (fcache.has(c)) return raw ? fcache.get(c) : footUp(m, fcache.get(c));
  const d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, c.width, c.height).data;
  let low = c.height - 1;
  find: for (; low >= 0; low--) for (let x = 0; x < c.width; x++) if (d[(low * c.width + x) * 4 + 3] > 40) break find;
  const v = low < 0 ? 0 : Math.round(((c.height - 1 - low) / c.height) * 1000) / 1000;
  fcache.set(c, v); return raw ? v : footUp(m, v);
}
function refresh() { refPurge(); renderStarts(); renderList(); renderEditor(); renderChecks(); renderCh(); renderWiz(); }

// ================================================================ 움직이기(편집 보기·바닥)
const view = $('view'), vg = view.getContext('2d');
let t0 = performance.now(), flipT = 0; // flipT: [좌우 뒤집어 보기]를 누른 때 — 돌아서기 그림이 있으면 그것을 한 번 보인 뒤 뒤집음(앱과 같게)
function frameAt(m, t, start, loop = m.loop) {
  const n = m.frames.length;
  if (n < 2) return m.frames[0];
  let i = Math.max(0, Math.floor(((t - start) / 1000) * m.fps)); // rAF 시각이 시작 시각보다 조금 이를 수 있음
  i = loop ? i % n : Math.min(i, n - 1);
  return m.frames[i];
}
let viewZoom = { key: '', z: 1 };
function drawView(t) {
  vg.clearRect(0, 0, view.width, view.height);
  const m = st.motions[st.sel], idle = st.motions.idle;
  if ($('view-empty').hidden !== !!m) { $('view-empty').hidden = !!m; $('foot-line').hidden = !m; }
  if (!m) return;
  const tm = st.motions.turn, turning = flipT && tm && !tm.ph && tm.frames.length > 1 && !reduced() && t - flipT < tm.frames.length / tm.fps * 1000;
  if (flipT && !turning) flipT = 0;
  const cur = turning ? tm : m, curId = turning ? 'turn' : st.sel;
  const mirror = turning ? !$('flip').checked : $('flip').checked; // 돌아서기 그림은 오른쪽 → 왼쪽. 왼쪽 → 오른쪽은 뒤집어서
  const f = turning ? frameAt(tm, t, flipT, false) : st.playing && !reduced() ? frameAt(m, t, t0, $('loop').checked) : m.frames[m.still];
  // 기본 크기 보기(크기를 맞출 때 견줄 것): 쉬기를 흐리게 깔고 그 위에 이 동작을 앱이 그리는 크기·발 높이로 그림.
  // 같은 배율 값(vs)이 있으면 쉬기 대비 진짜 크기, 없으면 칸 높이를 같게 봄
  const rel = x => (idle ? vsEff(idle) / vsEff(x) * (idle.scale || 1) : 1); // 쉬기에 맞춘 크기는 펫 전체에 곱함(앱 0.9.11~ 과 같게) — 쉬기를 키우면 쉬기가 커 보이고 다른 동작은 그대로
  const floorY = Math.round(view.height * 0.86), ghost = idle && !idle.ph && st.sel !== 'idle' ? idle.frames[idle.still] || idle.frames[0] : null;
  // 쉬기를 화면의 1/3 높이로 고정해 둠 — 예전엔 절반이라 넓거나 큰 동작(날기·놀람)은 처음부터 화면에 꽉 차서, 키우면 동작은 그대로고 쉬기만 작아져 "크기가 안 바뀐다"로 보였음
  let unit = view.height * 0.32;
  // 큰 동작이 화면에 들어오게 줄이는 배율은 동작을 고를 때(·창 크기가 바뀔 때·그림이 새로 들어올 때)만 정함 — 크기·자리를 바꾸는 동안엔 그대로 둬서
  // 흐린 쉬기 그림과 보던 화면이 같이 줄었다 늘었다 하지 않게. 넘치게 키우면 위가 잘려 보임 — 다시 고르면 맞춰 줌
  const zKey = `${curId}|${view.width}x${view.height}|${cur.job || ''}|${(cur.base || cur.frames).length}|${(cur.base || cur.frames)[0].width}`;
  if (viewZoom.key !== zKey) viewZoom = { key: zKey, z: Math.min(1, (floorY - 8) / (unit * rel(cur) * (1 - Math.min(0, footOf(curId)))), (view.width * 0.96) / (f.width * unit * rel(cur) / f.height)) };
  unit *= viewZoom.z;
  const put = (fr, x, id, alpha) => {
    const h = unit * rel(x), w = fr.width * h / fr.height;
    vg.save(); vg.globalAlpha = alpha; vg.translate(view.width / 2, 0);
    if (alpha === 1 && mirror) vg.scale(-1, 1);
    vg.drawImage(fr, -w / 2, floorY - h + footOf(id) * h, w, h);
    vg.restore();
    return w;
  };
  if (ghost) put(ghost, idle, 'idle', 0.3);
  const w = put(f, cur, curId, 1);
  vg.save(); vg.strokeStyle = 'rgba(120,140,255,.75)'; vg.lineWidth = 2; vg.setLineDash([8, 6]);
  if (MF_WALL.has(st.sel)) { const x = view.width / 2 + w / 2; vg.beginPath(); vg.moveTo(x, 0); vg.lineTo(x, floorY); vg.stroke(); } // 벽 자리 = 칸 오른쪽 끝
  vg.restore();
  if (ghost) { vg.save(); vg.font = '600 15px system-ui, sans-serif'; vg.fillStyle = 'rgba(150,160,200,.9)'; vg.fillText(tl('흐린 그림 = 쉬기(기본 크기) · 이 동작은 쉬기 키의 {pct}%', { pct: Math.round(rel(m) / rel(idle) * 100) }), 10, 22); vg.restore(); }
  $('foot-line').style.top = `${(floorY / view.height) * 100}%`;
}
// 바닥: 펫이 걷다 쉬다, 단추로 동작을 틈. 칸 높이 256 → 120점(앱과 비슷한 크기)
const stage = $('stage'), sc = $('stage-c'), sg = sc.getContext('2d');
const pet = { x: 80, dir: 1, act: 'idle', until: 0, start: 0, target: 0, roam: true, next: 0, after: null };
const PET_H = 120, SPEED = 70;
function setAct(act, ms) {
  pet.act = act; pet.start = performance.now(); pet.until = ms ? pet.start + ms : 0;
  const m = BY[act], have = st.motions[act];
  $('st-say').textContent = act === 'idle' || act === 'walk' ? '' : (have ? tl(m.ko) : tl('{name} — 그림이 없어 {art}(으)로 대신', { name: tl(m.ko), art: artName(act) }));
}
// 그림이 없으면 앱처럼 대신할 동작으로
function artId(act) {
  if (st.motions[act]) return act;
  const fb = ALL.find(m => m.ko === (BY[act] && BY[act].fallback));
  if (fb && st.motions[fb.id]) return fb.id;
  return st.motions.idle ? 'idle' : Object.keys(st.motions)[0] || null;
}
const artName = act => { const id = artId(act); return id ? tl(BY[id].ko) : tl('없음'); };
function stageTick(t, dt) {
  const r = stage.getBoundingClientRect(), dpr = devicePixelRatio || 1;
  if (sc.width !== Math.round(r.width * dpr) || sc.height !== Math.round(r.height * dpr)) { sc.width = Math.round(r.width * dpr); sc.height = Math.round(r.height * dpr); }
  sg.setTransform(dpr, 0, 0, dpr, 0, 0);
  sg.clearRect(0, 0, r.width, r.height);
  const floorY = r.height - 26;
  if (pet.until && t > pet.until) {
    pet.until = 0;
    if (pet.after === 'walk') { pet.after = null; setAct('walk'); } else { setAct('idle'); pet.next = t + 1500; }
  }
  if (pet.roam && !reduced() && !pet.until) {
    if (pet.act === 'walk') {
      pet.x += pet.dir * SPEED * dt;
      if ((pet.dir > 0 && pet.x >= pet.target) || (pet.dir < 0 && pet.x <= pet.target)) { setAct('idle'); pet.next = t + 1500 + Math.random() * 2500; }
    } else if (pet.act === 'idle' && t > pet.next && st.motions.walk) {
      pet.target = 60 + Math.random() * Math.max(10, r.width - 120);
      const nd = pet.target > pet.x ? 1 : -1;
      if (nd !== pet.dir && st.motions.turn) { pet.dir = nd; setAct('turn', 600); pet.after = 'walk'; }
      else { pet.dir = nd; setAct('walk'); }
    }
  }
  pet.x = Math.max(50, Math.min(r.width - 50, pet.x));
  const id = artId(pet.act), m = id && st.motions[id];
  if (!m) {
    sg.fillStyle = getComputedStyle(document.body).getPropertyValue('--ink-3');
    sg.font = '13px sans-serif'; sg.fillText(tl('그림을 넣으면 여기서 움직여요'), 14, floorY - 12);
    return;
  }
  const f = reduced() ? m.frames[m.still] : frameAt(m, t, pet.start);
  const k = PET_H / H, w = f.width * k, h = f.height * k;
  sg.save();
  sg.translate(pet.x, 0);
  if (pet.dir < 0) sg.scale(-1, 1);
  sg.drawImage(f, -w / 2, floorY - h + footOf(id) * h, w, h);
  sg.restore();
}
(() => {
  const box = $('st-btns');
  for (const id of ['hello', 'cheer', 'sad', 'think', 'work', 'sleep', 'look', 'surprised', 'love', 'dance']) {
    const b = el('button', 'btn sm ghost', tl(BY[id].ko)); b.type = 'button';
    b.onclick = () => { pet.after = null; setAct(id, 2600); };
    box.append(b);
  }
})();
let last = performance.now(), loopId = 0, viewOff = false; // viewOff: 앱이 이 창을 숨김(90-main appHidden)
function viewRun() { cancelAnimationFrame(loopId); if (!viewOff) { last = performance.now(); loopId = requestAnimationFrame(loop); } }
function loop(t) {
  const dt = Math.min(0.1, (t - last) / 1000); last = t;
  loopId = requestAnimationFrame(loop);
  if (document.body.dataset.tab === 'make' && !document.hidden) { drawView(t); stageTick(t, dt); }
}

// ================================================================ 묶음(zip) 만들기·읽기
function manifest() {
  refPurge();
  const motions = {};
  for (const m of ALL) {
    const x = st.motions[m.id];
    if (!x) continue;
    // 한 줄 최대 16칸, 그림 너비 8192점 안 — 그래픽 카드가 한 장으로 읽을 수 있게
    const cols = Math.max(1, Math.min(x.frames.length, 16, Math.floor(8192 / x.w)));
    motions[m.id] = { file: `motions/${m.id}.png`, frames: x.frames.length, w: x.w, cols, fps: x.fps, loop: x.loop, still: x.still, foot: footOf(m.id, true) };
    if (x.up) motions[m.id].dy = Math.round(x.up / H * 10000) / 10000;
    if (x.dx) motions[m.id].dx = x.dx; // 좌우 이동(칸 점) — 그림엔 이미 들어가 있음. 다시 열 때 빼고 값으로 되살림(앱이 char.json adjust 에 둠)
    if ((x.scale || 1) !== 1) motions[m.id].scale = x.scale; // 사람이 맞춘 크기(앱 0.9.11~ 은 idle 의 것을 모든 동작에 곱함 — 쉬기를 키우면 펫 전체가 커짐)
  }
  // 이 대상에 없는 칸은 비슷한 칸의 그림을 그대로 씀(같은 파일을 가리킴 — 앱은 칸 이름으로 찾으니 그대로 나옴)
  for (const m of ALL) { const u = mfUse(m.id); if (u && motions[u] && (!motions[m.id] || st.motions[m.id].ph)) motions[m.id] = { ...motions[u], use: u }; }
  // 아직 캐릭터 그림 한 장(ph)인 칸은 그 펫 자기 동작 중 비슷한 것(use — 없으면 쉬기)으로:
  // '없으면 쉬기'인 칸은 이 펫의 쉬기 움직임으로(쉬기도 아직 한 장이면 그 한 장), 걷기는 옆모습 한 장 그대로(앞모습 쉬기로 걸으면 옆으로 미끄러짐),
  // 그 밖의 칸은 묶음에서 뺌 → 앱이 같은 펫의 비슷한 그림으로 대신(pet.html ALT)
  { const idleOk = st.motions.idle && !st.motions.idle.ph && motions.idle;
    for (const m of ALL) { const x = st.motions[m.id]; if (!x || !x.ph || !motions[m.id] || motions[m.id].use || m.id === 'idle') continue; if (m.id === 'walk') continue; if (m.fallback !== '쉬기') delete motions[m.id]; else if (idleOk) motions[m.id] = { ...motions.idle, use: 'idle' }; } }
  // 대신 쓰는 칸이 가리키던 칸이 위에서 빠졌거나 그 칸도 다른 칸을 쓰게 됐으면 — 끝 칸을 따라가 그 파일로, 없으면 뺌(아니면 앱이 "climb 그림(motions/jump.png)이 묶음에 없어요"로 거절)
  for (const id of Object.keys(motions)) {
    let u = motions[id].use, hop = 0;
    while (u && motions[u] && motions[u].use && hop++ < 4) u = motions[u].use;
    if (!u) continue;
    if (!motions[u] || motions[u].use) delete motions[id]; else motions[id] = { ...motions[u], use: u };
  }
  // vscale 은 모든 동작에 있을 때만 넣음(하나라도 없으면 앱이 예전 방식으로 그리니 다 뺌 — 규격)
  if (Object.keys(motions).some(id => { const x = st.motions[motions[id].use || id]; return x.vs > 0 || (x.scale || 1) !== 1; })) for (const id of Object.keys(motions)) motions[id].vscale = Math.round(vsEff(st.motions[motions[id].use || id]) * 10000) / 10000; // 잰 값도 맞춘 크기도 없으면 안 적음(칸 높이를 같게 봄)
  const out = { format: 'iconpet-pet', version: 1, name: ($('pet-name').value || '').trim(), made: new Date().toISOString().slice(0, 10) };
  if (st.from) out.from = st.from;
  // 확정한 캐릭터 앞·옆·뒤(공방이 다시 열 때 씀 — 앱은 모르는 칸·파일이라 건너뜀, 규격 v1 그대로)
  if (ch.char) out.character = { body: ch.char.body, style: ch.char.style, base: (b => ({ legs: b.legs, pose: b.pose, view: b.view }))(mfBase()), front: 'character/front.png', side: 'character/side.png', back: 'character/back.png', ...(mfPlan() ? { plan: mfPlan() } : {}) };
  { const m = typeof d3Meta === 'function' && d3Meta(); if (m) (out.character = out.character || {}).d3 = m; } // 3D 캐릭터 길(55-d3.js): 모델·앞 각도·고정 창 — 다시 열 때 같은 크기로 다시 굽기
  { const ex = extraList(); if (ex.length) out.extras = ex; } // 더한 감정·행동(이름·설명·언제) — 그림은 motions 의 x-… 칸. 공방이 다시 열 때 씀
  return Object.assign(out, { h: H, foot: footOf('idle', true), preview: 'preview.png', motions });
}
function sheetOf(x, cols) {
  const rows = Math.ceil(x.frames.length / cols), c = canvas(x.w * cols, H * rows), g = c.getContext('2d');
  x.frames.forEach((f, i) => g.drawImage(f, (i % cols) * x.w, Math.floor(i / cols) * H));
  return c;
}
const pngBytes = async c => new Uint8Array(await (await new Promise(ok => c.toBlob(ok, 'image/png'))).arrayBuffer());
// forApp: 앱이 쓰는 동작(12개)만 — 미리보기·캐릭터 세 모습은 앱이 안 써서 뺌(작게 빨리 보내려고)
function appManifest() {
  const man = manifest();
  if (app.port && !appVerOk('0.9.9')) delete man.motions.wallplay; // 벽에서 놀기는 앱 0.9.9 부터(앱 없이 서버에만 올릴 땐 그대로 둠)
  if (man.character) { const { front, side, back, ...meta } = man.character; if (meta.d3) { const { file, ...d } = meta.d3; meta.d3 = d; } man.character = meta; } // glb 는 앱 묶음에 안 실음 // 기준(base)·칸 표현(plan)은 남김 — 앞·옆·뒤 그림만 뺌(작게). 앱은 모르는 칸을 건너뛰고 안드로이드는 plan.use 를 씀
  delete man.preview;
  return man;
}
async function buildPack(forApp = false) {
  const man = forApp ? appManifest() : manifest(), files = [['pet.json', new TextEncoder().encode(JSON.stringify(man, null, 2))]];
  // 칸 그림 PNG 는 한꺼번에 만듦(23동작을 하나씩 만들면 오래 걸림)
  // 대신 쓰는 칸(use)은 그 칸의 파일을 가리키기만 함 — 그림을 또 만들면 없는 칸에서 멈추거나
  // 한 장짜리 그림으로 원래 칸 파일(예: motions/idle.png)을 덮어씀
  files.push(...await Promise.all(Object.entries(man.motions).filter(([, info]) => !info.use).map(async ([id, info]) => [info.file, await pngBytes(sheetOf(st.motions[id], info.cols))])));
  if (forApp) return zip(files);
  const idle = st.motions.idle;
  if (idle) files.push(['preview.png', await pngBytes(idle.frames[idle.still])]);
  if (man.character && man.character.front) for (const [k] of CH_VIEWS) files.push([man.character[k], await pngBytes(ch.char[k])]);
  if (man.character && man.character.d3 && man.character.d3.file) files.push([man.character.d3.file, d3Bytes()]); // 3D 원본(glb) — 전체 묶음에만
  return zip(files);
}

