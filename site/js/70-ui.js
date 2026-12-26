'use strict';
// ===== 설정 칩 + 작은 창(공용 말투 3-2·3-9): 칩 [이름표 값 ▾] 을 누르면 바로 아래에 열리고, 바깥·Esc 로 닫히며 초점이 칩으로 돌아옴
const pcx = { open: null, raf: 0 };
const pcSel = id => { const e = $(id), o = e && e.selectedOptions && e.selectedOptions[0]; return o ? o.textContent.split(' ★')[0].trim() + (o.textContent.includes('★') ? ' ★' : '') : ''; };
const pcSeg = (id, sel) => [...$(id).querySelectorAll(sel || '.seg button[aria-pressed="true"]')].map(b => b.textContent.trim()).join(' · ');
const pcCut = (t, n) => (t.length > n ? t.slice(0, n - 1) + '…' : t);
const PC = {
  legs: () => baseKo(chBase()),
  style: () => pcSel('ch-style'),
  eng: () => pcSel('ch-hf') || tl('내 AI'),
  count: () => tl('{n}벌', { n: $('ch-count').value || 0 }),
  look: () => pcCut(($('ch-look').value || '').trim(), 18) || tl('없음'),
  base: () => $('base-now').textContent,
  fixall: () => pcCut(($('wiz-fix').value || '').trim(), 18) || tl('없음'),
  game: pc => gameDraw(pc._pop), // 게임 모드 자세 n/11(56-game)
  odd: pc => { const t = $('wiz3-t'); pc.hidden = t.hidden || !t.textContent; return t.textContent.split(' — ')[0]; },
  mfeng: () => ($('mf-eng').hidden ? $('mf-model').textContent : pcSel('mf-eng')),
  src: () => pcSeg('mf-src', 'button[aria-pressed="true"]'),
  fix: () => pcCut(($('mf-fix').value || '').trim(), 18) || tl('없음'),
  fps: () => tl('초당 {n}장', { n: $('fps').value }) + ($('flip').checked ? tl(' · 뒤집어 봄') : ''),
  sz: pc => { pc.firstElementChild.disabled = $('sz').hidden; pc.firstElementChild.title = $('sz').hidden ? tl('이 동작에 그림이 들어오면 크기를 맞출 수 있어요') : ''; return $('sz').hidden ? '—' : `${Math.round(((st.motions[st.sel] || {}).scale || 1) * 100)}%`; },
  pos: pc => { pc.firstElementChild.disabled = $('pos').hidden; pc.firstElementChild.title = $('pos').hidden ? tl('이 동작에 그림이 들어오면 자리를 맞출 수 있어요') : ''; return $('pos').hidden ? '—' : posText(st.motions[st.sel]); },
  info: () => tl('설명'),
  adv: () => tl('그림 · 칸 나누기'),
  agopt: pc => { // 칩에는 짧게 "Sonnet 5.5 · 가볍게" — 전체 이름(AI · 모델 · 노력도)은 풍선 글과 작은 창에
    const full = [pcSel('ag-ai-sel'), pcSel('ag-model-sel'), pcSel('ag-effort-sel')].filter(Boolean), b = pc.firstElementChild, tip = full.length ? tl('에이전트가 쓸 AI — {list}', { list: full.join(' · ') }) : tl('에이전트가 쓸 AI · 모델 · 노력도');
    if (b.title !== tip) b.title = tip;
    const n = agOptNow(); if (!n) return ag.opts ? tl('연결된 AI 없음') : full.join(' · ') || tl('받는 중…');
    return [n.ai.label || n.ai.id, n.model && n.model.id !== 'default' ? (n.model.label || n.model.id).replace(/^(Claude|GPT|Gemini)\s+/i, '') : '', n.effort ? EFFORT_KO[n.effort] || n.effort : ''].filter(Boolean).join(' · '); // 붙인 AI 이름이 늘 맨 앞("ChatGPT · 보통")
  },
};
function pcClose(focus) {
  const pc = pcx.open; if (!pc) return;
  pcx.open = null; pc._pop.hidden = true; pc.append(pc._pop);
  const b = pc.firstElementChild; b.setAttribute('aria-expanded', 'false'); if (focus) b.focus();
}
function pcPlace(first) {
  const pc = pcx.open; if (!pc) return;
  const b = pc.firstElementChild.getBoundingClientRect(), p = pc._pop;
  p.style.left = '0px'; p.style.top = '0px';
  const w = p.offsetWidth, h = p.offsetHeight;
  const x = Math.max(8, Math.min(b.left, innerWidth - w - 8));
  // 칩 아래·위·안쪽 중 어디에 둘지는 열 때 한 번만 정함 — 열어 둔 채 값을 바꾸다 창 높이가 조금 바뀌어도 아래↔위로 뒤집히지 않게
  // (안 그러면 자리 ↑ 한 번에 창이 위로 뛰어 다음 누름이 빈 곳을 누름)
  if (first || !pcx.side) pcx.side = b.bottom + 4 + h <= innerHeight - 8 ? 'below' : b.top - h - 4 >= 8 ? 'above' : 'in';
  const y = pcx.side === 'below' ? Math.min(b.bottom + 4, innerHeight - h - 8) : pcx.side === 'above' ? Math.max(8, b.top - h - 4) : Math.max(8, innerHeight - h - 8);
  p.style.left = `${Math.round(x)}px`; p.style.top = `${Math.round(Math.max(8, y))}px`;
}
function pcOpen(pc) {
  pcClose(false); pcx.open = pc;
  document.body.append(pc._pop); pc._pop.hidden = false; // 굴러가는 칸에 잘리지 않게 본문 바로 아래에 띄움
  pc.firstElementChild.setAttribute('aria-expanded', 'true'); pcPlace(true);
  const f = pc._pop.querySelector('input:not([type=file]):not([hidden]), select:not([hidden]), textarea, button:not([hidden]):not(:disabled)'); if (f) f.focus({ preventScroll: true });
}
function pcSync() {
  pcx.raf = 0;
  for (const pc of document.querySelectorAll('.pc[data-pc]')) {
    const f = PC[pc.dataset.pc], b = pc.firstElementChild.querySelector('b'); if (!f || !b) continue;
    let t = ''; try { t = f(pc) || ''; } catch (e) { t = ''; }
    if (b.textContent !== t) b.textContent = t;
  }
  { // 3단계 머리 줄: 주 단추 하나만 밖에, 나머지는 [⋯] 안에
    const main = $('wiz-main'), more = $('wiz-more');
    for (const x of [$('wiz-all'), $('wiz-next')]) { const to = x.classList.contains('primary') ? main : more; if (x.parentNode !== to) to.append(x); }
  }
  for (const f of document.querySelectorAll('.foot-t')) { // 바닥 글은 문장 하나 — 지금 상태가 먼저, 없으면 값. 나머지는 풍선 글(칩의 작은 창에도 값이 있음)
    const kids = [...f.children].filter(x => !x.hidden && x.textContent.trim()), pick = kids.find(x => x.classList.contains('status')) || kids[0];
    for (const x of f.children) if (x.classList.contains('on') !== (x === pick)) x.classList.toggle('on', x === pick);
    const tip = kids.filter(x => x !== pick).map(x => x.textContent.trim()).join('\n'); if ((f.getAttribute('title') || '') !== tip) f.setAttribute('title', tip);
  }
  for (const [a, b] of [['ch-cost', 'ch-cost2'], ['mf-cost', 'mf-cost2']]) { const x = $(a), y = $(b), t = x.hidden ? '' : x.textContent; if (y.textContent !== t) y.textContent = t; if (y.hidden !== !t) y.hidden = !t; }
  mtRender();
  if (pcx.open) pcPlace();
}
const pcLater = () => { if (!pcx.raf && !viewOff) pcx.raf = requestAnimationFrame(pcSync); };
for (const pc of document.querySelectorAll('.pc[data-pc]')) { pc._pop = pc.querySelector(':scope > .pop'); pc._pop.setAttribute('role', pc._pop.getAttribute('role') || 'dialog'); }
document.addEventListener('click', e => {
  const chip = e.target.closest && e.target.closest('.pc > .mkchip');
  if (chip) { const pc = chip.parentNode; if (pcx.open === pc) pcClose(true); else pcOpen(pc); return; }
  if (!pcx.open) return;
  const inside = e.composedPath().includes(pcx.open._pop);
  if (!inside || (pcx.open.classList.contains('menu') && e.target.closest('button'))) pcClose(false); // 차림표([⋯])는 고르면 닫힘, 설정 창은 고쳐도 열려 있음
});
document.addEventListener('keydown', e => { if (e.key === 'Escape' && pcx.open) { e.stopPropagation(); pcClose(true); } }, true);
addEventListener('resize', () => { pcClose(false); pcLater(); });
for (const ev of ['input', 'change', 'click']) document.addEventListener(ev, pcLater, true);
new MutationObserver(pcLater).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true, attributeFilter: ['hidden', 'aria-pressed', 'class', 'data-step', 'disabled'] });

// ===== 좁은 화면(800 미만): 두 칸을 탭으로 바꿔 봄 — 차례는 그대로(공용 말투 2)
const mt = { step: null };
function mtRender() {
  const s = document.body.dataset.step, on = s === '1' || s === '2' || s === '3', box = $('mtabs');
  if (box.hidden !== !on) box.hidden = !on;
  if (!on) { mt.step = null; if (document.body.dataset.mt) delete document.body.dataset.mt; return; }
  if (mt.step !== s) { mt.step = s; document.body.dataset.mt = s === '2' ? 'b' : 'a'; } // 고르는 단계는 결과부터
  const [a, b] = box.children, n = $('ch-cands').querySelectorAll('.cand[role="button"]').length;
  const ta = s === '3' ? tl('동작 목록') : tl('만들기'), tb = s === '3' ? tl('{name} 만들기', { name: tl((BY[st.sel] && BY[st.sel].ko) || '동작') }) : tl('시안 {n}', { n });
  if (a.textContent !== ta) a.textContent = ta; if (b.textContent !== tb) b.textContent = tb;
  for (const x of [a, b]) { const v = String(x.dataset.mt === document.body.dataset.mt); if (x.getAttribute('aria-selected') !== v) x.setAttribute('aria-selected', v); }
}
$('mtabs').onclick = e => { const b = e.target.closest('button'); if (b) { document.body.dataset.mt = b.dataset.mt; mtRender(); } };
$('mlist').addEventListener('click', e => { if (e.target.closest('.mrow') && !e.target.closest('.mpick') && document.body.dataset.step === '3') { document.body.dataset.mt = 'b'; mtRender(); } }); // 동작을 누르면 그 동작 만들기 칸으로
pcSync();

$('mf-fix').oninput = e => { mf.fix[st.sel] = e.target.value; fixSave(); };
$('wiz-fix').oninput = e => { mf.fixAll = e.target.value; fixSave(); };
$('wiz-load').onclick = () => mfLoad();
$('mf-find-btn').onclick = () => { const box = $('mf-find-box'); box.hidden = !box.hidden; $('mf-find-btn').setAttribute('aria-expanded', String(!box.hidden)); if (!box.hidden) { if (find.loaded !== find.type) findLoad(true); else renderFind(); $('mf-find-q').focus(); } };
$('mf-find-q').oninput = () => renderFind();
$('mf-find-type').onchange = () => { find.type = $('mf-find-type').value; findLoad(true); };
$('mf-find-more').onclick = () => findLoad(false);
$('wiz-save').onclick = () => savePack();
$('sz-dn').onclick = () => sizeSet(st.sel, ((st.motions[st.sel] || {}).scale || 1) - 0.05);
$('sz-up').onclick = () => sizeSet(st.sel, ((st.motions[st.sel] || {}).scale || 1) + 0.05);
// 숫자 칸: 다 적고 Enter·칸 밖을 누르면(change) 그 값으로 — 적는 도중(1 → 11 → 115)엔 바꾸지 않음. 넘는 값은 가장자리 값으로 맞추고 칸에도 그 값을 다시 적음
const adjNum = (id, set) => { const x = $(id); x.addEventListener('input', () => { x.dataset.edit = '1'; }); x.addEventListener('blur', () => { delete x.dataset.edit; }); x.addEventListener('change', () => { delete x.dataset.edit; const v = parseFloat(String(x.value).replace(',', '.')); if (Number.isFinite(v)) set(v); renderEditor(); }); x.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); x.blur(); x.focus({ preventScroll: true }); } }); };
adjNum('sz-n', v => sizeSet(st.sel, v / 100));
adjNum('pos-dx', v => sizeSet(st.sel, undefined, v));
adjNum('pos-up', v => sizeSet(st.sel, undefined, undefined, v));
$('sz-fit').onclick = () => sizeFit(st.sel);
$('sz-reset').onclick = () => sizeSet(st.sel, 1);
{ const mv = (ax, d) => () => { const m = st.motions[st.sel] || {}; ax ? sizeSet(st.sel, undefined, undefined, (m.up || 0) + d) : sizeSet(st.sel, undefined, (m.dx || 0) + d); };
  $('pos-l').onclick = mv(0, -4); $('pos-r').onclick = mv(0, 4); $('pos-u').onclick = mv(1, 4); $('pos-d').onclick = mv(1, -4);
  $('pos-reset').onclick = () => sizeSet(st.sel, undefined, 0, 0); }
$('wiz-fit').onclick = () => { for (const m of ALL.filter(m => st.motions[m.id] && st.motions[m.id].odd && m.id !== 'idle')) sizeFit(m.id); };
$('wiz-app').onclick = () => appSend(true);
// 크기가 어색한 동작만 확정한 캐릭터에서 다시(힉스필드는 크레딧이라 한 번 물음)
$('wiz-redo').onclick = () => {
  const odd = awkIds().filter(id => !mfBusy(id)).map(id => BY[id]); // 크기만이 아니라 스스로 검사에 걸린 동작 모두
  if (!odd.length || !ch.char || !mfReady()) return;
  const per = mf.costKey === mfCostKey() ? mf.cost : null;
  if (!confirm(tl('{by} 어색한 동작 {n}개({list})를 다시 만들어요{cost}. 만들까요?', { by: tl('내 힉스필드로'), n: odd.length, list: odd.map(m => tl(m.ko)).join('·'), cost: per != null ? tl(' — 약 {n}크레딧', { n: fmtCr(per * odd.length) }) : '' }))) return;
  for (const m of odd) mfMake(m.id, chView(m.id), 'char');
};
// 화면 연결
for (const b of $('ch-tabs').children) b.onclick = () => {
  ch.tab = b.dataset.tab; chSay('');
  if (ch.tab === 'gallery' && !ch.gal.items.length && !ch.gal.busy) chGallery(false);
};
$('ch-photo-pick').onclick = () => $('ch-photo-file').click();
$('ch-mine-pick').onclick = () => $('ch-mine-file').click();
$('ch-mine-file').onchange = e => { const f = [...e.target.files]; e.target.value = ''; if (f.length) chMine(f); };
{ // 내 그림: 오른쪽 칸 어디에 끌어 놓아도
  const z = $('ch-mine'), col = z.closest('.ch-res'), files = e => [...(e.dataTransfer && e.dataTransfer.types || [])].includes('Files');
  ['dragenter', 'dragover'].forEach(k => col.addEventListener(k, e => { if (!files(e)) return; e.preventDefault(); z.classList.add('over'); }));
  col.addEventListener('dragleave', e => { if (!col.contains(e.relatedTarget)) z.classList.remove('over'); });
  col.addEventListener('drop', e => { if (!files(e)) return; e.preventDefault(); z.classList.remove('over'); chMine(e.dataTransfer.files); });
}
$('ch-photo-file').onchange = e => { if (e.target.files[0]) chFile(e.target.files[0]); e.target.value = ''; };
$('ch-what').onchange = () => { chRules(); }; // 글을 다 적으면(Enter·다른 곳 누름) 판정 + 규칙
$('ch-what').onkeydown = e => { if (e.key === 'Enter') e.target.blur(); };
$('ch-what').oninput = e => {
  ch.what = e.target.value;
  // 대상이 바뀌면 앞 대상에 맞춘 AI 표현·몸 기준을 비움(고양이에 자동차 표현이 실리지 않게)
  const p = ch.plan; if (p && p.by === 'ai' && p.what && p.what !== ch.what.trim()) { if (ch.base && ch.base.legs === p.body) ch.base = { ...ch.base, legs: '' }; ch.plan = null; chSay(tl('대상이 바뀌어 앞에서 정한 표현을 비웠어요 — [AI 가 동작 정하기]를 다시 눌러 주세요')); }
  renderCh();
};
$('ch-what').onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); chPlanAsk(); } };
$('ch-plan-ai').onclick = () => chRules(true);
$('ch-acts-t').onclick = () => { ch.actsOpen = !ch.actsOpen; renderPlan(); };
{
  const d = $('ch-drop');
  ['dragenter', 'dragover'].forEach(k => d.addEventListener(k, e => { e.preventDefault(); d.classList.add('over'); }));
  ['dragleave', 'drop'].forEach(k => d.addEventListener(k, e => { e.preventDefault(); d.classList.remove('over'); }));
  d.addEventListener('drop', e => { const f = [...e.dataTransfer.files].find(x => /^(image|video)\//.test(x.type)); if (f) chFile(f); });
}
for (const b of $('ch-tools').children) {
  if (b.dataset.color) b.onclick = () => { ch.sk.color = b.dataset.color; ch.sk.erase = false; renderCh(); };
  if (b.dataset.size) b.onclick = () => { ch.sk.size = Number(b.dataset.size); renderCh(); };
  if (b.dataset.erase) b.onclick = () => { ch.sk.erase = !ch.sk.erase; renderCh(); };
}
$('ch-sk-undo').onclick = skUndo;
$('ch-sk-clear').onclick = skClear;
for (const b of $('ch-gtype').children) b.onclick = () => { if (ch.gtype === b.dataset.type) return; ch.gtype = b.dataset.type; ch.gal.pick = null; chGallery(false); };
$('ch-gmore').onclick = () => chGallery(true);
for (const x of $('ch-legs').querySelectorAll('.seg button')) x.onclick = () => { ch.base[x.parentNode.dataset.k] = x.dataset.v; ch.body = chBase().legs === 'two' ? 'two' : 'keep'; renderCh(); };
$('ch-style').onchange = e => { ch.style = e.target.value; };
$('ch-look').oninput = e => { ch.look = e.target.value.trim(); if (!ch.base.legs) renderCh(); };
$('ch-hf').onchange = e => { ch.hf = e.target.value; chHfInfo(); renderCh(); };
$('ch-count').addEventListener('input', () => chCostLine());
$('ch-count').oninput = () => { ch.countSet = true; };
$('ch-go').onclick = chGo;
$('ch-ok').onclick = async () => {
  if (!ch.pick || !ch.pick.r.views) return;
  if (wizOn() && ch.char && ch.char.res === ch.pick.r) return wizGo(3);
  const name = ($('pet-name').value || '').trim(); // 펫을 새로 만들 때 이름 칸이 비워지므로 적어 둔 이름을 다시 넣음
  await chConfirm(ch.pick.j, ch.pick.r, false);
  if (wizOn() && name) { $('pet-name').value = name; chNameSave(); refresh(); }
};
$('ch-fold').onclick = () => { ch.fold = !ch.fold; renderCh(); };
skInit();

