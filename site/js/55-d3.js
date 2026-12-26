// 3D 캐릭터 길: glb 파일 넣기 → 돌려 보며 앞 맞추고 확정 → [24동작 굽기](이 화면 안 three.js) → 4 완성(묶음·앱 보내기는 영상 펫과 같은 단추)
// 2단계 아래 줄 [영상 펫 · 3D 캐릭터]에서 고름, 기본은 영상 펫.
// 크기·발 자리: 처음 구울 때 한 번 정한 창(stats.fixed)을 펫 기억(charmem d3)에 두고 다시 구울 때 그대로.
// 굽기 모듈(site/vendor/bake3d.js, three 포함 약 780KB)은 3D 길을 열 때만 받음.
const d3 = {
  way: 'video', name: null, yaw: 0, fixed: null, ok: false, fname: '', // 펫 기억(charmem 'd3')에 남는 값
  buf: null, key: '', info: null, viewer: null, vkey: '', vbusy: false, vfail: '', stale: false, mod: null, ual: null, // 이 화면에서만
  busy: '', prog: 0, say: '', sayKind: '', last: null,
};
const d3On = () => typeof wizOn === 'function' && wizOn() && d3.way === '3d';
const d3Legs = () => { const l = mfBase().legs; return l === 'two' ? 'two' : l || 'none'; };
const d3Mod = () => (d3.mod = d3.mod || import(new URL('vendor/bake3d.js', document.baseURI).href).catch(() => { d3.mod = null; throw new Error(tl('3D 굽기 모듈을 못 받았어요 — 새로 고침해 주세요')); }));
async function d3Ual() {
  if (!d3.ual) d3.ual = fetch(new URL('vendor/ual-anims.glb', document.baseURI).href, { cache: 'force-cache' }).then(r => { if (!r.ok) throw new Error(tl('동작 묶음을 못 받았어요')); return r.arrayBuffer(); }).catch(e => { d3.ual = null; throw e; });
  return d3.ual;
}
// 네 발 뼈대 재료(CC0 고양이) — 뼈 없는 네 발 모양에 다리 뼈를 세워 다리가 움직이게. 네 발일 때만 받음
async function d3Donor() {
  if (!d3.donor) d3.donor = fetch(new URL('vendor/cat.glb', document.baseURI).href, { cache: 'force-cache' }).then(r => { if (!r.ok) throw new Error(tl('네 발 뼈대 재료를 못 받았어요')); return r.arrayBuffer(); }).catch(e => { d3.donor = null; throw e; });
  return d3.donor;
}
// 재료 정보로 fn(asset, anims, donor) — 네 발 뼈 붙이기가 이 모양에서 안 되면 예전처럼 몸 전체 절차로 한 번 더(굽기·보기가 막히지 않게, 까닭은 d3.noRig 로 알림)
async function d3With(M, info, fn) {
  const asset = M.assetFor(d3Legs(), info), anims = asset.anims ? [await d3Ual()] : [];
  if (!asset.rigFrom) return fn(asset, anims, null);
  try { const r = await fn(asset, anims, await d3Donor()); d3.noRig = ''; return r; }
  catch (e) {
    d3.noRig = tl('네 발 뼈를 붙이지 못해 몸 전체로 움직여요(다리는 안 움직임) — {why}', { why: e.message || e });
    const a2 = M.assetFor(d3Legs(), { ...info, noRig: true });
    return fn(a2, a2.anims ? [await d3Ual()] : [], null);
  }
}
function d3Say(t, kind) { d3.say = t || ''; d3.sayKind = kind || ''; d3Render(); }
function d3Save() {
  const nm = ($('pet-name').value || '').trim();
  if (!nm) return;
  charPut(nm, 'd3', { way: d3.way, yaw: d3.yaw, fixed: d3.fixed, ok: d3.ok, fname: d3.fname });
}
// 3D 보기를 닫음 — 닫으면 그림 판(WebGL)이 끊겨 크롬이 흰 판·깨진 그림 표시를 남기므로 새 캔버스로 바꿔 둠(다음 열기도 새 판)
function d3Unview() {
  if (d3.viewer) { d3.viewer.dispose(); d3.viewer = null; }
  d3.vkey = '';
  const old = $('d3-cv'); old.replaceWith(old.cloneNode(false));
}
function d3Drop() { // 3D 바이트·보기를 내려놓음(다른 펫) — 굽기 진행·알림도 그 펫 것이라 비움
  d3Unview();
  d3.buf = null; d3.key = ''; d3.info = null; d3.vfail = '';
  d3.prog = 0; d3.say = ''; d3.sayKind = ''; d3.last = null;
}
const D3_EMPTY = { way: 'video', yaw: 0, fixed: null, ok: false, fname: '' };
// 펫 이름이 바뀌면 그 펫의 3D 기억으로(새 펫에 이름을 처음 적은 것이면 고른 길을 그 이름으로 남김)
function d3Sync() {
  const nm = ($('pet-name').value || '').trim();
  if (nm === d3.name) return;
  const prev = d3.name; d3.name = nm;
  const saved = nm && ((memRead(CHM_KEY)[nm] || {}).d3);
  if (saved && saved.way) {
    d3Drop();
    Object.assign(d3, D3_EMPTY, { way: saved.way, yaw: saved.yaw || 0, fixed: saved.fixed || null, fname: saved.fname || '' }); // 파일은 다시 넣어야 함(브라우저가 파일을 기억하지 않음) — 확정도 그때
    return;
  }
  if (!prev && nm) { if (d3.way === '3d') d3Save(); return; } // 새 펫에 이름을 적음 — 고른 길 그대로
  d3Drop(); Object.assign(d3, D3_EMPTY);
}
function d3Way(v) {
  if (d3.way === v) return;
  d3.way = v; d3Save();
  if (typeof refresh === 'function') refresh();
}
function d3Use(buf, key) {
  if (!buf || buf.byteLength < 12 || String.fromCharCode(...new Uint8Array(buf, 0, 4)) !== 'glTF') { d3Say(tl('glb(3D) 파일이 아니에요'), 'bad'); return false; }
  d3Unview();
  d3.buf = buf; d3.key = key; d3.info = null; d3.vfail = ''; d3.prog = 0; d3.stale = true; // 새 3D 는 아직 안 구움(지금 칸은 앞 3D 것)
  d3Render();
  return true;
}
// glb 파일 넣기 — 다른 곳에서 만든 3D
async function d3File(f) {
  if (!f) return;
  const key = `file:${f.name}:${f.size}:${f.lastModified}`;
  if (d3.key === key) return;
  const buf = await f.arrayBuffer(), again = d3.fname === f.name; // 같은 파일을 다시 넣음(브라우저를 다시 열었을 때) — 정한 앞·창 그대로
  if (!d3Use(buf, key)) return;
  Object.assign(d3, { fname: f.name, ok: false });
  if (!again) Object.assign(d3, { fixed: null, yaw: 0 });
  d3Save(); d3Say(tl('{name} — 돌려 보고 앞이 맞으면 [이 3D로 확정]', { name: f.name }));
}
// 3D 보기(굽기와 같은 무대) — 보일 때만 만들고 숨으면 내려놓음(그림 칩 메모리)
async function d3View() {
  const want = d3On() && wiz.step === 3 && !wiz.home && !!d3.buf && !viewOff;
  if (!want) { if (d3.viewer) d3Unview(); return; }
  if (d3.vbusy || (d3.viewer && d3.vkey === d3.key) || d3.vfail === d3.key) return; // 못 연 3D 는 다시 넣거나 만들 때까지 다시 열지 않음(되풀이 막기)
  d3.vbusy = true;
  const key = d3.key;
  try {
    const M = await d3Mod();
    if (!d3.info) d3.info = await M.look(d3.buf);
    await d3With(M, { yaw: d3.yaw, humanoid: d3.info.humanoid, clips: d3.info.clips, bones: d3.info.bones, legShare: d3.info.legShare }, async (asset, anims, donor) => {
      if (key !== d3.key || !(d3On() && wiz.step === 3)) return;
      d3Unview(); // 늘 새 캔버스에(끊긴 판을 다시 쓰면 열리지 않음)
      d3.viewer = await M.makeViewer($('d3-cv'), d3.buf, asset, anims, donor);
      d3.viewer.front(d3.yaw); d3.vkey = key;
    });
  } catch (e) { d3.vfail = key; d3Say(tl('3D 를 열지 못했어요 — {why}', { why: e.message || e }), 'bad'); }
  finally { d3.vbusy = false; d3Render(); }
}
// 3 굽기: 이 화면 안에서 24동작 → 공방 동작 칸(영상 펫과 같은 st.motions)
async function d3Bake() {
  if (d3.busy || !d3.buf || !d3.ok) return;
  d3.busy = 'bake'; d3.prog = 0; d3Say(tl('굽기를 준비하는 중…'), 'busy');
  const raw = ($('pet-name').value || '').trim(), name = raw || tl('펫'), key = d3.key;
  try {
    const M = await d3Mod();
    if (!d3.info) d3.info = await M.look(d3.buf);
    let n = 0;
    const r = await d3With(M, { id: 'studio', name, yaw: d3.yaw, humanoid: d3.info.humanoid, clips: d3.info.clips, bones: d3.info.bones, legShare: d3.info.legShare }, (asset, anims, donor) => { n = 0; return M.bake(d3.buf, asset, {
      anims, donor, fixed: d3.fixed || undefined,
      onProgress: t => { n++; const id = t.split(' ')[0]; d3.prog = Math.min(1, n / M.ORDER.length); d3.say = tl('굽는 중 — {name} ({n}/{total})', { name: BY[id] ? tl(BY[id].ko) : id, n, total: M.ORDER.length }); d3Render(); },
    }); });
    // 굽는 동안 다른 펫을 열거나 이름·길·3D 를 바꿨으면 그 펫에 넣지 않음
    if (d3.key !== key || ($('pet-name').value || '').trim() !== raw || !d3On()) { d3.busy = ''; d3.prog = 0; d3Say(tl('굽는 동안 펫이 바뀌어 이 결과는 넣지 않았어요'), 'bad'); return; }
    d3Say(tl('공방에 넣는 중…'), 'busy');
    const bytes = new Map(r.files.map(f => [f.name, f.bytes]));
    // 게임 모드 더한 동작(옆 점프 x-jump-side·공격 x-attack-hit — 굽기가 같이 구움)을 이 펫의 더한 칸으로(같은 id 는 새것으로)
    { const got = extraClean(r.pet.extras); if (got.length) { extraSave([...extraList().filter(y => !got.some(x => x.id === y.id)), ...got]); } }
    ++st.loadSeq; st.from = null; st.mine = true;
    for (const [id, info] of Object.entries(r.pet.motions)) {
      const png = BY[id] && bytes.get(info.file);
      if (!png) continue;
      const img = await loadImg(new Blob([png], { type: 'image/png' }));
      const frames = cutSheet(img, info.cols, Math.ceil(info.frames / info.cols), info.frames);
      setMotion(id, frames, { fps: info.fps, loop: info.loop, vs: +info.vscale || 1, fixed: '3D 굽기' });
      st.motions[id].still = Math.min(info.still || 0, frames.length - 1);
      adjApply(id); // 사람이 공방에서 맞춘 크기·자리는 그대로(다시 구워도)
    }
    document.body.dataset.c = '';
    const first = !d3.fixed;
    if (first) d3.fixed = r.stats.fixed; // 처음 한 번 정한 창 — 다음부터 같은 크기·발 자리
    d3.last = { ms: r.stats.totalMs, heap: r.stats.heapMB, frames: r.stats.frames, motions: r.stats.motionCount, bad: r.stats.check ? [r.stats.check.bad, r.stats.check.frames] : null };
    d3Save(); st.rev++;
    d3.busy = ''; d3.prog = 1; d3.stale = false;
    const ck = r.stats.check; // 칸마다 재기(굽기 모듈 checkFrame) — 발 뜸·꼬리 바닥 밑·벽 손발·찌그러짐, 0 이어야 함
    d3Say(tl('{m}동작 {f}칸을 구웠어요 — {s}초', { m: r.stats.motionCount, f: r.stats.frames, s: (r.stats.totalMs / 1000).toFixed(1) }) + (r.stats.heapMB ? tl(' · 메모리 {mb}MB', { mb: r.stats.heapMB }) : '') + (first ? tl(' · 크기·발 자리를 이 값으로 고정해요') : tl(' · 처음 정한 크기·발 자리 그대로')) + (d3.noRig ? ` · ${d3.noRig}` : '') + (ck ? tl(' · 재기 어긋난 칸 {bad}/{n}', { bad: ck.bad, n: ck.frames }) : ''), d3.noRig || ck?.bad ? 'bad' : 'ok');
    setStatus(tl('{name} 3D 캐릭터 {n}동작을 구웠어요 — 묶음을 내려받거나 아이콘펫에 넣을 수 있어요', { name, n: r.stats.motionCount }));
    wizGo(4);
  } catch (e) { d3.busy = ''; d3Say(tl('굽지 못했어요 — {why}', { why: e.message || e }), 'bad'); }
}
// 묶음에 싣는 3D 정보(공방이 다시 열 때 씀 — 앱은 모르는 칸이라 건너뜀). 전체 묶음엔 glb 도(character/model.glb)
function d3Meta() {
  if (d3.way !== '3d') return null;
  return { yaw: d3.yaw || 0, ok: d3.ok, ...(d3.fixed ? { fixed: d3.fixed } : {}), ...(d3.buf ? { file: 'character/model.glb' } : {}) };
}
const d3Bytes = () => (d3.way === '3d' && d3.buf ? new Uint8Array(d3.buf) : null);
function d3FromPack(meta, files, name) {
  d3Drop();
  d3.name = String(name || '').trim();
  if (!meta || typeof meta !== 'object') { Object.assign(d3, D3_EMPTY); return; }
  Object.assign(d3, D3_EMPTY, { way: '3d', yaw: +meta.yaw || 0, ok: !!meta.ok, fixed: meta.fixed && meta.fixed.scale > 0 ? { scale: +meta.fixed.scale, bottom: +meta.fixed.bottom } : null });
  const g = meta.file && files.get(meta.file);
  if (g) d3Use(g.buffer.slice(g.byteOffset, g.byteOffset + g.byteLength), `pack:${d3.name}:${g.byteLength}`);
  else d3.ok = false;
  d3Save();
}
function d3Render() {
  if (typeof wiz === 'undefined' || !wiz) return;
  d3Sync();
  const on = d3On(), at3 = on && wiz.step === 3 && !wiz.home;
  // 2단계 아래 줄: 두 길 고르기
  $('d3-way-box').hidden = !wizOn();
  for (const b of $('d3-way').children) b.setAttribute('aria-pressed', String(b.dataset.v === d3.way));
  { const li = $('wiz').children[2]; if (li) li.querySelector('span').textContent = on ? tl('3D·굽기') : tl('모션'); }
  document.body.dataset.d3 = on ? '1' : '';
  $('d3').hidden = !at3;
  if (at3) $('wiz3').hidden = true;
  if (on && wiz.step === 4) { $('wiz4-all').hidden = true; $('wiz-prev').textContent = tl('← 3D·굽기로'); } else $('wiz-prev').textContent = tl('← 모션 더 고치기');
  d3View();
  if (!at3) return;
  const name = ($('pet-name').value || '').trim() || tl('펫');
  $('d3-h').textContent = tl('{name} 3D 캐릭터', { name });
  $('d3-lead').textContent = tl('3D 파일(glb)을 넣으면 24동작을 이 화면에서 구워요(영상은 만들지 않아요).');
  // 1 3D 모델
  $('d3-src').textContent = d3.buf ? d3.fname || '3D' : d3.fname ? tl('{name} — 다시 넣어 주세요', { name: d3.fname }) : '';
  // 2 앞 맞추고 확정
  $('d3-yaw').textContent = d3.buf ? tl('앞 {yaw}°', { yaw: d3.yaw }) + (d3.ok ? tl(' · 확정') : '') : '';
  $('d3-turn').disabled = !d3.viewer || !!d3.busy;
  $('d3-ok').disabled = !d3.viewer || !!d3.busy || d3.ok;
  $('d3-ok').textContent = d3.ok ? tl('확정했어요') : tl('이 3D로 확정');
  // 3 굽기
  $('d3-fix').textContent = d3.fixed ? tl('크기·발 자리 고정됨') : d3.buf ? tl('처음 구울 때 크기를 정해요') : '';
  $('d3-bar').style.width = `${Math.round((d3.busy === 'bake' ? d3.prog : d3.prog >= 1 ? 1 : 0) * 100)}%`;
  $('d3-bake').disabled = !d3.ok || !!d3.busy || !d3.buf;
  const baked = !d3.stale && Object.values(st.motions).some(m => m && m.fixed === '3D 굽기');
  $('d3-bake').textContent = d3.busy === 'bake' ? tl('굽는 중…') : baked ? tl('24동작 다시 굽기') : tl('24동작 굽기');
  // 주 단추는 하나 — 지금 할 일
  const pick = $('d3-pick'), main = !d3.buf ? pick : !d3.ok ? $('d3-ok') : baked ? null : $('d3-bake');
  for (const b of [pick, $('d3-ok'), $('d3-bake')]) b.className = 'btn' + (b === main ? ' primary' : '');
  $('d3-s1').classList.toggle('now', !d3.buf); $('d3-s2').classList.toggle('now', !!d3.buf && !d3.ok); $('d3-s3').classList.toggle('now', d3.ok);
  $('d3-s2').classList.toggle('off', !d3.buf); $('d3-s3').classList.toggle('off', !d3.ok);
  // 보기 칸
  $('d3-empty').hidden = !!d3.viewer;
  $('d3-empty').textContent = d3.buf ? tl('3D 를 여는 중…') : tl('아직 3D 가 없어요 — 오른쪽 1에서 glb 파일을 넣어 주세요');
  $('d3-angle').hidden = !d3.viewer;
  const s = $('d3-status'); s.textContent = d3.say; s.className = 'status' + (d3.sayKind ? ' ' + d3.sayKind : '');
}
for (const b of $('d3-way').children) b.onclick = () => d3Way(b.dataset.v);
for (const b of $('d3-angle').children) b.onclick = () => { if (d3.viewer) d3.viewer.view(b.dataset.v); };
$('d3-pick').onclick = () => $('d3-file').click();
$('d3-file').onchange = e => { const f = e.target.files[0]; e.target.value = ''; d3File(f).catch(x => d3Say(x.message || tl('파일을 못 읽었어요'), 'bad')); };
// 앞을 바꾸면 몸 폭이 달라지므로 고정 창도 새로(다음 굽기에서 그 방향으로 한 번 정함), 지금 칸은 옛 방향 것
$('d3-turn').onclick = () => { if (!d3.viewer) return; d3.yaw = (d3.yaw + 90) % 360; d3.viewer.front(d3.yaw); d3.viewer.view('face'); d3.ok = false; d3.fixed = null; d3.stale = true; d3Save(); d3Render(); };
$('d3-ok').onclick = () => { if (!d3.viewer) return; d3.ok = true; d3Save(); d3Say(tl('확정했어요 — [24동작 굽기]를 누르면 이 화면에서 구워요(크레딧 없음)')); };
$('d3-bake').onclick = d3Bake;
