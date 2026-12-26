'use strict';
// ================================================================ 이어 붙이기
for (const b of $('mf-src').children) b.onclick = () => {
  if (b.dataset.src !== 'photo') { mf.pick = b.dataset.src; return renderMf(); }
  if (mf.photo && mf.src !== 'photo') { mf.pick = 'photo'; return renderMf(); }
  $('mf-file').click();
};
$('mf-file').onchange = e => { if (e.target.files[0]) mfPhoto(e.target.files[0]); e.target.value = ''; };
$('hf-left').onclick = () => hfLeft(true);
$('mf-go').onclick = () => { if (pickOn(BY[st.sel])) return; if (!mfReady()) return mfCheck(); const src = mfSource(); if (src) mfMake(st.sel, src, mf.src); };
$('mf-eng').onchange = e => { engSave('mf', e.target.value); mfSetEng(e.target.value); };
$('mf-all').onclick = mfAll;
$('ex-name').oninput = () => extraDraw(); $('ex-what').oninput = () => extraFull(); $('ex-name').onchange = () => extraFill(false); $('ex-name').onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); extraFill(false); } };
$('mlist').ondblclick = e => { const b = e.target.closest('.mrow[data-extra]'), m = b && BY[b.dataset.extra]; if (m && m.extra) extraOpen(m.x); }; // 더한 칸을 두 번 누르면 고치기·빼기(누를 때마다 목록을 다시 그려서 목록에 걸어 둠)
$('ex-form').onsubmit = e => e.preventDefault();
$('ex-full-d').ontoggle = () => { const b = $('ex-full-d').open && $('ex-full').querySelector('b'); if (b) $('ex-full').scrollTop = Math.max(0, b.offsetTop - $('ex-full').offsetTop - 8); }; // 펼치면 이 동작 문장 자리로
$('ex-ai').onclick = () => extraFill(true); $('ex-ok').onclick = extraOk; $('ex-del').onclick = extraDel; $('ex-cancel').onclick = () => $('ex-dlg').close();
// 동작 가이드(56-game): 머리 줄 칩 · 닫기 · Esc(창이 닫히면 그림 돌리기도 멈춤)
$('gd-open').onclick = () => guideOpen('game'); $('gd-close').onclick = guideClose; $('gd-dlg').addEventListener('close', guideClose);
$('mf-load').onclick = mfLoad;
$('mf-undo').onclick = () => {
  const u = mf.undo[st.sel];
  if (!u) return;
  if (u.prev) st.motions[st.sel] = u.prev; else delete st.motions[st.sel];
  delete mf.undo[st.sel];
  if (mf.jobs[st.sel]) mf.jobs[st.sel].done = tl('되돌렸어요');
  refresh();
};
$('pet-name').oninput = () => { if (!(wizOn() && wiz.step <= 2)) st.mine = true; chNameSave(); renderChecks(); mf.loadNote = ''; renderMf(); if (wizOn() && wiz.step <= 2) renderCh(); }; // 이름을 적으면 [이 이름으로 펫 만들기]가 바로 풀림
$('pick').onclick = () => $('file').click();
$('file').onchange = e => { if (e.target.files.length) takeFiles(e.target.files); e.target.value = ''; };
const drop = $('drop');
['dragenter', 'dragover'].forEach(k => drop.addEventListener(k, e => { e.preventDefault(); drop.classList.add('over'); }));
['dragleave', 'drop'].forEach(k => drop.addEventListener(k, e => { e.preventDefault(); drop.classList.remove('over'); }));
drop.addEventListener('drop', e => { if (e.dataTransfer.files.length) takeFiles(e.dataTransfer.files); });
['cut-cols', 'cut-rows', 'cut-count'].forEach(id => $(id).onchange = recut);
$('fps').onchange = () => { const m = st.motions[st.sel]; if (m) { m.fps = clampInt($('fps').value, 1, 60); t0 = performance.now(); renderEditor(); } };
$('loop').onchange = () => { t0 = performance.now(); renderEditor(); }; // 미리 보기만 — 기본은 되풀이. 앱에서 한 번만 도는 동작(놀람·착지 등)은 동작 종류로 정해짐
$('flip').onchange = () => { flipT = performance.now(); };
$('ed-play').onclick = () => { st.playing = !st.playing; t0 = performance.now(); renderEditor(); };
$('ed-clear').onclick = () => { delete st.motions[st.sel]; if (BY[st.sel].used) st.rev++; st.mine = true; refresh(); };
$('st-roam').onclick = () => { pet.roam = !pet.roam; $('st-roam').setAttribute('aria-pressed', String(pet.roam)); if (!pet.roam) setAct('idle'); };
$('save-pack').onclick = savePack;
$('to-app').onclick = () => appSend(true);
$('open-pack').onclick = () => $('pack-file').click();
$('pack-file').onchange = e => { if (e.target.files[0]) openPack(e.target.files[0]); e.target.value = ''; };

// 시험용 손잡이(브라우저 시험이 부름)
window.__workshop = { st, BY, ALL, startFrom, buildPack, app, appFind, appSend, appManifest, openPack, check, manifest, zip, unzip, crc32, setMotion, refresh, canvas, H, takeFiles, mf, mfStart, mfFrames, mfCells, keyGreen, keyBg, loopCut, cutBg, mfInit,
  ch, chSplit, chKey, chPrompt, chConfirm, chPhoto, renderCh, mfAct, fieldParams };

refresh();
viewRun();
// 처음엔 루키에서 시작(저장소 안에서 열었을 때). 못 읽으면 빈 펫
startFrom(REFS[0]);
if (localStorage.getItem(HOME_STAY)) { localStorage.removeItem(HOME_STAY); wiz.stay = true; } // 목록에서 닫아 앱이 내려놓았던 창 — 하던 펫으로 넘어가지 않고 목록부터(한 번)
if (localStorage.getItem(BOOT_KEY) === '1') wiz.boot = true; // 지난번에 됐으면 확인을 기다리지 않고 내 펫부터 보임
mfInit();
// 이 컴퓨터에 아이콘펫 앱이 켜져 있으면 바로 넣기
appFind();
// 앱의 [AI 연결]에서 돌아오면(창이 다시 포커스) 그림·영상 AI 를 다시 읽음 — 붙인 직후 바로 바뀌게(안 되던 때만, 30초에 한 번)
{ let lastFocus = 0; window.addEventListener('focus', async () => { if (!mf.on || (drawInfo.hf && ch.hfReady) || Date.now() - lastFocus < 30000) return; lastFocus = Date.now(); await hfLeft(true); chCheck(); }); }
// 앱 본창의 [AI 연결]에서 [연결]·[연결 끊기]를 누르면 앱이 부름 — 머리 줄·크레딧·에이전트 AI 를 그 상태로 새로 읽음
window.appAiChanged = async () => { ag.opts = null; agOptLoad(); await chCheck(); await hfLeft(false); refresh(); };
// 앱 안 공방 창은 브라우저 단축키가 없어 F5 가 안 먹음 — 새로 고침을 직접 받음.
// 고치고 아직 안 보낸 것은 먼저 그 펫 것으로 보내고(15초까지 기다림) 새로 엶. 앱이 펫 묶음을 새로 넣으면(묶음 넣기·사진으로 만들기) 내 펫 목록도 새로 읽음
document.addEventListener('keydown', async e => {
  const k = (e.key || '').toLowerCase();
  if (!(e.key === 'F5' || ((e.ctrlKey || e.metaKey) && !e.altKey && k === 'r'))) return;
  e.preventDefault(); e.stopPropagation();
  appFlush();
  setStatus(tl('새로 여는 중…'), 'busy');
  await Promise.race([app.chain || Promise.resolve(), new Promise(r => setTimeout(r, 15000))]).catch(() => {});
  location.reload();
}, true);
window.appPetsChanged = () => appPetsLoad();
// ---- 앱이 이 창을 숨김(오래 켜 두어도 느려지지 않게) ----
// 닫기는 창 숨기기만 해서(만들던 일이 이어지게) 윈도우 웹 화면은 숨은 줄 모르고(document.hidden 이 그대로 false) 앱을 끌 때까지 매 프레임 그렸음.
// 앱이 알려 주면 그리기만 멈추고 하던 일은 그대로 감. 내 펫 목록에 있고 하는 일·안 보낸 고침·적던 글이 하나도 없으면 앱에 알려 이 화면을 내려놓게 함 — 다음에 열면 목록 그대로
function appFree() {
  if (!wizOn() || !wiz.home || wiz.quiet || wiz.deleting || st.busy || (ch.char && !st.mine) || chDraftHas()) return false;
  if (st.mine && appSig() !== app.sent) return false; // 고치고 아직 앱에 안 들어감
  if (mf.loading || Object.values(mf.jobs).some(j => j.busy) || ch.jobs.some(j => j.busy) || ch.gal.busy || find.busy || d3.busy) return false;
  if (ag.busy || ag.msgs.some(m => (m.pets || []).some(p => p.busy)) || exd.busy) return false;
  if (app.busy || app.posting || app.redo.size || mfApi.n > 0 || Object.values(mem.wait).some(Boolean)) return false;
  return !document.querySelector('dialog[open]') && ![...document.querySelectorAll('textarea, input:not([type="file"], [type="checkbox"], [type="radio"], [type="range"], [type="color"])')].some(e => e.offsetParent && e.value.trim());
}
let freeT = 0, freeN = 0;
window.appHidden = on => {
  viewOff = !!on; document.documentElement.classList.toggle('view-off', viewOff); viewRun(); pcLater(); // 칩 맞추기도 매 프레임 돌던 것 — 숨은 동안 쉬고 다시 열 때 한 번 맞춤
  if (!d3.busy) d3View(); // 3D 보기도 숨으면 내려놓고 다시 열면 다시 만듦
  clearInterval(freeT); freeN = 0; localStorage.removeItem(HOME_STAY);
  if (viewOff) freeT = setInterval(() => {
    freeN = appFree() ? freeN + 1 : 0;
    if (freeN < 2) return; // 잇따른 일의 사이 틈에 놓지 않게 5초 간격으로 두 번 이어서 비었을 때만
    localStorage.setItem(HOME_STAY, '1'); appTell('studio_free');
  }, 5000);
};
appTell('studio_on'); // 다 열림 — 여는 사이 창을 닫았으면 앱이 바로 appHidden 을 부름
