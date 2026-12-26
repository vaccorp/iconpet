'use strict';
// ================================================================ 아이콘펫 앱으로 바로 넣기(내려받아 손으로 넣지 않아도 만들며 적용됨)
// 이 컴퓨터에 켜진 앱(127.0.0.1)을 찾아, 쉬기 동작이 생기면 저절로 보내고, 동작이 더 생기면 모아서 다시 보냄.
// 앱이 없으면(다른 컴퓨터·안 켬) [펫 묶음 내려받기] 그대로. 보여 주는 것은 앱이 실제로 답한 것만.
const APP_PORTS = [39741, 28741, 18741]; // 앱 studio.rs PORTS 와 같게
const APP_IDS = 'petStudio.appIds';
const app = { port: 0, ver: '', id: '', sent: '', busy: false, again: false, t: 0, findT: 0, finding: false, done: null, err: '', tried: false, gate: '', tidy: 0, pets: [], redo: new Map(), latest: {}, snapN: 0 };
// tidy: 앱이 그림을 다듬는 판(hello 답) · pets: 앱에 넣어 둔 펫 [{id,name,tidy}] — 예전 판으로 넣은 펫은 공방이 저절로 다시 보냄(appRetidy)
// gate: 크롬이 이 컴퓨터(127.0.0.1) 연결을 'ask' 묻는 중 · 'denied' 막음 — 그때만 한 줄 보임. tried: 한 번은 찾아봤음
// done: 앱이 넣었다고 답한 것 { sig, count } · err: 앱이 못 넣은 까닭(같은 그림이면 다시 안 보냄)
async function appFetch(port, path, init = {}, ms = 1500) {
  const ac = new AbortController(), t = setTimeout(() => ac.abort(), ms);
  try { return await fetch(`http://127.0.0.1:${port}${path}`, { ...init, cache: 'no-store', signal: ac.signal }); }
  finally { clearTimeout(t); }
}
async function appFind() {
  if (app.finding) return;
  app.finding = true;
  clearTimeout(app.findT);
  let found = 0;
  // 앱이 있으면 바로, 없으면 바로 실패함 — 1.5초 넘게 답이 없으면 크롬이 "로컬 네트워크" 허용을 묻고 있는 것
  const ask = setTimeout(() => { app.gate = 'ask'; renderApp(); renderChecks(); }, 1500);
  for (const p of APP_PORTS) {
    try {
      const d = await (await appFetch(p, '/pet/hello', {}, 60000)).json();
      if (d && d.app === 'iconpet') { found = p; app.ver = d.version || ''; app.tidy = Number(d.tidy) || 0; app.extras = Array.isArray(d.extras); app.pets = Array.isArray(d.pets) ? d.pets : []; break; }
    } catch (e) { if (e.name === 'AbortError') break; /* 허용 창이 1분 넘게 그대로 — 다음에 다시 / 그 밖은 이 포트엔 앱 없음 */ }
  }
  // 앱은 켜져 있는데 이 공방 주소를 아직 안 받는 예전 판인지: 답 내용을 못 읽는 방식으로 한 번 더 두드려 봄
  app.old = false;
  if (!found) for (const p of APP_PORTS) {
    try { await appFetch(p, '/pet/hello', { mode: 'no-cors' }, 1500); app.old = true; break; } catch (e) { /* 이 포트엔 아무것도 없음 */ }
  }
  clearTimeout(ask);
  app.finding = false; app.tried = true;
  app.gate = !found && await lnaState() === 'denied' ? 'denied' : '';
  const was = app.port;
  app.port = found;
  renderApp();
  if (!found) renderChecks();
  if (found && !was) renderChecks(); // 찾았으면 채워진 펫을 바로 보냄
  if (found && !was) appRedoRun(); // 꺼져 있던 동안 못 넣은 고침을 다시 넣음
  if (found) appRetidy();
  if (!found) app.findT = setTimeout(appFind, document.hidden ? 60000 : 20000); // 나중에 켜도 이어 가게
}
// 크롬의 이 컴퓨터 연결 허락(로컬 네트워크 접근) — 판마다 이름이 달라 차례로 물음. 허락으로 바뀌면 바로 다시 찾음
// 이 컴퓨터 주소(127.0.0.1·localhost)에서 연 공방 사본엔 그 허락이 안 걸림(크롬이 아닌 창은 늘 '막음'으로 답하기도 함) — 그땐 안 물음
let lnaPerm, lnaOn = !/^(127\.\d+\.\d+\.\d+|localhost|\[::1\])$/.test(location.hostname);
async function lnaState() {
  if (!lnaOn) return '';
  if (lnaPerm === undefined) {
    lnaPerm = null;
    for (const name of ['loopback-network', 'local-network-access', 'local-network']) {
      try { lnaPerm = await navigator.permissions.query({ name }); break; } catch (e) { /* 이 이름은 모름 */ }
    }
    if (lnaPerm) lnaPerm.onchange = () => { if (lnaPerm.state !== 'denied') appFind(); else if (!app.port) { app.gate = 'denied'; renderApp(); renderChecks(); } };
  }
  return lnaPerm ? lnaPerm.state : '';
}
function renderApp() {
  const on = !!app.port;
  $('to-app').hidden = !on;
  $('save-pack').classList.toggle('primary', !on);
}
// 이 펫(확정한 캐릭터)을 전에 앱에 넣었을 때 받은 번호
const appKey = () => (ch.char && ch.char.job ? `job:${ch.char.job}:${ch.char.index}` : '');
function appRecall() {
  app.sent = ''; app.done = null; app.err = '';
  try { app.id = (JSON.parse(localStorage.getItem(APP_IDS) || '{}') || {})[appKey()] || ''; } catch (e) { app.id = ''; }
}
function appForget() { app.id = ''; app.sent = ''; app.done = null; app.err = ''; clearTimeout(app.t); }
function appRemember(id) {
  app.id = id;
  const k = appKey();
  if (!k) return;
  try {
    const m = JSON.parse(localStorage.getItem(APP_IDS) || '{}') || {};
    delete m[k]; m[k] = id;
    const keys = Object.keys(m); while (keys.length > 30) delete m[keys.shift()];
    localStorage.setItem(APP_IDS, JSON.stringify(m));
  } catch (e) { /* 기억만 못 함 */ }
}
const appSig = () => JSON.stringify([st.rev, appManifest()]);
// 참고 펫(루키·냥키·멍키)을 그 이름 그대로 고치는 중:
// 앱에는 이미 그 기본 펫이 있어서, 보내면 같은 이름의 새 펫이 하나 더 생김 — 보내지 않음. 이름을 바꾸면 새 펫이라 보냄.
// 앱 0.9.2부터: 기본 펫에 동작 더하기(POST /pet/import?base=rooki — 새 펫을 만들지 않고 그 기본 펫 자리를 대신함), 앱의 펫 지우기(DELETE /pet/<id>)
const appVerOk = need => { const a = String(app.ver || '').split('.').map(Number), b = need.split('.').map(Number); for (let i = 0; i < 3; i++) { if ((a[i] || 0) !== b[i]) return (a[i] || 0) > b[i]; } return true; };
const appRefStuck = () => appIsRef() && !appVerOk('0.9.2'); // 예전 판 앱이면 참고 펫은 못 보냄
const appIsRef = () => { const n = ($('pet-name').value || '').trim(); return !!st.from && REFS.some(r => r.id === st.from && r.ko === n); };
// 앱에 이미 있는 같은 이름 펫의 번호 — 이름으로 연 펫(캐릭터 기억 없음)도 새 펫으로 겹쳐 들어가지 않게
const appPrev = name => app.id || ((app.pets || []).find(p => p.name === name) || {}).id || '';
// 앱이 예전 판으로 넣어 둔 펫(tidy 가 앱보다 작음)을 사람이 누르지 않아도 한 번 다시 보냄(0.9.0 부터의 새 동작·다듬기가 들어가려면 묶음을 다시 받아야 함).
// 내 펫 화면에 머문 채 뒤에서 그 펫을 열어 동작을 불러오고, 다 차면 평소처럼 저절로 보냄. 펫마다·판마다 한 번만(브라우저에 기억).
const APP_TIDY = 'petStudio.appTidy';
async function appRetidy() {
  if (!app.port || !app.tidy || !wizOn() || !wiz.home || wiz.quiet || !wiz.petsAt || st.mine || ch.char || mf.loading || app.busy) return;
  let tried = {}; try { tried = JSON.parse(localStorage.getItem(APP_TIDY) || '{}') || {}; } catch (e) { /* 새로 */ }
  // 앱 기억에서 더 새 크기·자리·고른 영상을 받은 펫(mem.fresh)도 아이콘펫에 다시 넣음
  const old = (app.pets || []).find(p => ((Number(p.tidy) || 0) < app.tidy && tried[p.id] !== app.tidy || mem.fresh.has(p.name)) && (wiz.pets || []).some(w => w.name === p.name));
  // 앱에 아직 없는 펫:
  // 예전엔 앱에 이미 있는 펫만 다시 넣어서, 앱에 없는 펫은 하나씩 열어야 들어갔음 → 앱에 없는 펫도, 영상을 골라 둔 기본 펫(루키·냥키·멍키)도 차례로 넣음
  wiz.sent = wiz.sent || new Set(); // 이번에 열어 본 이름(못 넣는 펫을 되풀이하지 않게 — 공방을 다시 열면 또 해 봄)
  if (!old) {
    const ref = REFS.find(r => !wiz.sent.has(r.ko) && Object.keys(picks()[r.ko] || {}).length && !(app.pets || []).some(p => p.over === r.id));
    if (ref && appVerOk('0.9.2')) {
      wiz.sent.add(ref.ko); wiz.quiet = ref.ko; renderPets();
      await startFrom(ref); wizSync(); wiz.step = 3; $('pet-name').value = ref.ko; await mfLoad(); if (st.from === ref.id && wiz.quiet === ref.ko) $('pet-name').value = ref.ko; refresh();
      if (wiz.quiet === ref.ko && (!st.mine || check().problems.length)) { wiz.quiet = ''; if (wiz.home) startFrom(null); renderPets(); setTimeout(appRetidy, 500); }
      return;
    }
    const miss = (wiz.pets || []).find(w => !wiz.sent.has(w.name) && !(app.pets || []).some(p => p.name === w.name));
    if (!miss) return;
    wiz.sent.add(miss.name); wiz.quiet = miss.name; renderPets();
    await petOpen(miss.name, true);
    if (wiz.quiet === miss.name && (!Object.values(st.motions).some(m => m && !m.ph) || check().problems.length)) { wiz.quiet = ''; if (wiz.home) startFrom(null); renderPets(); setTimeout(appRetidy, 500); } // 못 넣는 펫(쉬기가 빔) — 다음 펫으로
    return;
  }
  mem.fresh.delete(old.name);
  tried[old.id] = app.tidy;
  const keys = Object.keys(tried); while (keys.length > 60) delete tried[keys.shift()];
  try { localStorage.setItem(APP_TIDY, JSON.stringify(tried)); } catch (e) { /* 기억만 못 함 */ }
  wiz.quiet = old.name; renderPets();
  await petOpen(old.name, true);
  if (wiz.quiet === old.name && !Object.values(st.motions).some(m => m && !m.ph)) { wiz.quiet = ''; renderPets(); } // 불러올 동작이 없었음
}
// 확인 목록에 보일 아이콘펫 한 줄 — 앱이 실제로 답한 것만(앱이 없으면 안 보임)
function appLine(res) {
  if (!app.port) {
    if (app.gate === 'ask') return { kind: 'wait', text: tl('크롬이 "로컬 네트워크" 허용을 묻고 있어요 — [허용]을 누르면 이 컴퓨터의 아이콘펫에 바로 넣어요') };
    if (app.gate === 'denied') return { kind: 'warn', text: tl('크롬이 이 컴퓨터의 아이콘펫 연결을 막았어요 — 주소창 왼쪽 사이트 설정에서 "로컬 네트워크"를 허용으로 바꾸면 바로 넣어요') };
    if (app.old && st.mine) return { kind: 'warn', text: tl('아이콘펫이 켜져 있지만 예전 판이라 이 주소에서 보낸 펫을 받지 못해요 — 앱이 새 판으로 바뀌면 저절로 넣어요. 지금은 [펫 묶음 내려받기]로 넣을 수 있어요') };
    if (app.tried && st.mine && !matchMedia('(pointer: coarse)').matches) return { kind: 'wait', text: tl('이 컴퓨터에 켜진 아이콘펫(0.7.0 이상)이 없어요 — 앱을 켜면 저절로 넣어요') };
    return null;
  }
  if (res.problems.length) return !st.mine ? null : mf.loading ? { kind: 'wait', text: tl('불러오기가 끝나면 아이콘펫에 넣어요') } : { kind: 'warn', text: tl('아이콘펫에 아직 안 넣었어요 — {why}', { why: res.problems[0] }) }; // 안 넣는 까닭을 숨기지 않음
  if (appRefStuck()) return st.mine ? { kind: 'warn', text: tl('{name}는 아이콘펫의 기본 펫이라 아직 넣지 않았어요 — 앱이 새 판(0.9.2)으로 바뀌면 새로 만든 동작을 저절로 넣어요', { name: ($('pet-name').value || '').trim() }) } : null;
  if (app.busy) return { kind: 'busy', text: tl('아이콘펫에 넣는 중…') };
  const sig = appSig();
  if (app.done && app.done.sig === sig) return { kind: 'ok', text: tl('아이콘펫에 넣었어요 · {n}동작', { n: app.done.count }) };
  if (app.err && app.sent === sig) return { kind: 'bad', text: tl('아이콘펫에 못 넣었어요: {err}', { err: app.err }) };
  if (st.mine) return { kind: 'wait', text: mf.loading ? tl('불러오기가 끝나면 아이콘펫에 넣어요') : tl('곧 아이콘펫에 넣어요') };
  return null;
}
// 바뀔 때마다 부름 — 보낼 만하면 잠깐(모아서) 기다렸다 보냄.
// 처음은 쉬기가 생기는 대로, 그 뒤 여러 개 불러오는 중이면 다 불러온 뒤 한 번에(불러오기 끝에 refresh 가 다시 부름)
// 뒤에서 넣기(보관함에서 저절로) 한 마리 끝 — 다음 펫으로
function quietNext(name) {
  if (wiz.quiet !== name) return;
  wiz.quiet = ''; wiz.quietDone = name; if (wiz.home) startFrom(null); renderPets(); setTimeout(appRetidy, 500);
}
function appQueue(res) {
  if (!app.port || !st.mine || st.busy || res.problems.length || appRefStuck()) return;
  if (appSig() === app.sent) return;
  if (appHold()) return;
  clearTimeout(app.t);
  app.t = setTimeout(() => appSend(false), 2500);
}
// 불러오는 중: 쉬기가 진짜 움직임이 되면 처음 한 번, 그 뒤는 다 불러온 다음(캐릭터 그림 한 장짜리를 먼저 보내지 않게)
const appHold = () => mf.loading && (!!wiz.quiet || !!app.sent || !ALL.every(m => !m.req || !mfOpen(m.id)));
// 지금 연 펫을 보낼 것으로 붙잡음 — 이름·앱 번호(base·prev)·값·그림을 이 순간 것으로(buildPack 은 부르는 순간의 칸·값을 잡고 PNG 만 뒤에서 만듦).
// 전엔 보내는 동안 다른 펫을 열면 끝날 때 앞 펫 번호가 새 펫에 남아, 새 펫을 고치면 앞 펫 자리를 덮었음
// (판다 묶음이 호랑이 번호로 들어가 "값이 초기화돼요 · 다른 펫이 안 열려요"로 보임)
function appSnap() {
  const name = ($('pet-name').value || '').trim(), ref = appIsRef();
  const body = buildPack(true); body.catch(() => { /* 보낼 때 알림 */ });
  const n = ++app.snapN; app.latest[name] = n;
  return { name, n, seq: st.loadSeq, sig: appSig(), base: ref ? st.from : '', prev: ref ? '' : appPrev(name), body };
}
// 넣지 못한 고침(앱이 꺼졌거나 답이 끊김) — 펫마다 가장 새것만 두었다가 앱을 다시 찾으면 넣음.
// 전엔 넣는 데 2분이 넘으면(앱이 다른 묶음을 넣는 중이면 줄을 섬) '앱이 꺼졌어요'로 끝나고, 뒤에 줄 선 다른 펫 고침까지 0.8초 만에 모두 버려졌음
// (한 펫이 120초에 끊기면 뒤의 두 펫 고침이 사라져 "고친 값이 다시 열면 초기화"로 보임)
function appRedo(s) {
  if (app.latest[s.name] === s.n) app.redo.set(s.name, s);
  if (s.seq === st.loadSeq && app.sent === s.sig) app.sent = ''; // 이 화면의 펫이면 '넣음'으로 두지 않음
}
function appRedoRun() {
  const list = [...app.redo.values()].filter(s => app.latest[s.name] === s.n);
  app.redo.clear();
  for (const s of list) app.chain = (app.chain || Promise.resolve()).then(() => appPost(s));
}
// 앱이 아직 답하는가(포트를 다시 찾음)
async function appAlive() {
  for (let i = 0; i < 40 && app.finding; i++) await new Promise(r => setTimeout(r, 250));
  if (app.port) { try { const d = await (await appFetch(app.port, '/pet/hello', {}, 8000)).json(); if (d && d.app === 'iconpet') return true; } catch (e) { /* 아래에서 다시 찾음 */ } }
  app.port = 0; await appFind(); return !!app.port;
}
// 다른 펫을 열기 직전: 고치고 아직 안 보낸 것이 있으면 그 펫 것으로 붙잡아 뒤에서 보냄(기다리지 않음) — 고친 값이 사라지지 않게
function appFlush() {
  clearTimeout(app.t);
  if (!app.port || !st.mine || st.busy || check().problems.length || appHold()) return;
  if (appRefStuck() || appSig() === app.sent) return;
  const s = appSnap(); app.sent = s.sig;
  app.chain = (app.chain || Promise.resolve()).then(() => appPost(s));
}
async function appSend(force) {
  if (!app.port || appRefStuck()) return;
  if (app.busy) { app.again = true; return; }
  if (check().problems.length || st.busy || (!force && appHold())) return;
  const sig = appSig();
  if (!force && sig === app.sent) return;
  const s = appSnap();
  app.busy = true; renderChecks();
  await (app.chain = (app.chain || Promise.resolve()).then(() => appPost(s)));
  app.busy = false;
  renderChecks();
  if (app.again) { app.again = false; appQueue(check()); }
}
// 앱에 넣기 하나 — 붙잡은 펫(s) 것만 씀. 지금 연 펫이 그 펫일 때만 이 화면의 앱 번호·보낸 표시를 바꿈
async function appPost(s) {
  const cur = () => s.seq === st.loadSeq;
  app.posting = (app.posting || 0) + 1; // 다른 펫을 열며 뒤에서 보내는 것은 app.busy 에 안 잡힘
  if (cur()) setStatus(tl('아이콘펫에 넣는 중… ({name})', { name: s.name }), 'busy');
  try {
    const body = await s.body;
    let r;
    // 앱은 묶음을 하나씩 다듬어 넣어(다른 펫·서버 받기가 먼저면 줄을 섬) 오래 걸릴 수 있음 — 10분까지 기다림.
    // 끊기면 앱이 아직 답하는지 보고, 답하면 같은 묶음을 두 번까지 다시 보냄(같은 번호로 넣어 겹치지 않음). 꺼졌으면 앱을 다시 찾을 때 넣음
    for (let tries = 0; ; tries++) {
      if (app.latest[s.name] !== s.n) return; // 그 사이 같은 펫의 더 새 고침이 줄을 섬 — 그것만 넣음
      try {
        r = await appFetch(app.port, `/pet/import${s.base ? `?base=${encodeURIComponent(s.base)}` : s.prev ? `?prev=${encodeURIComponent(s.prev)}` : ''}`, { method: 'POST', headers: { 'Content-Type': 'application/zip' }, body }, 600000);
        break;
      } catch (e) {
        if (tries < 2 && await appAlive()) continue;
        app.port = 0; renderApp(); if (!app.finding) appFind();
        appRedo(s);
        throw new Error(tl('아이콘펫 앱이 꺼졌어요 — 앱을 켜면 고친 것을 저절로 넣어요(아니면 [펫 묶음 내려받기])'));
      }
    }
    const d = await r.json().catch(() => null);
    if (cur()) app.sent = s.sig;
    if (!d || !d.ok) { const err = (d && d.error) || tl('앱이 답하지 않았어요({status})', { status: r.status }); if (cur()) app.err = err; throw new Error(err); }
    { const had = (app.pets || []).find(p => p.id === d.id || p.name === s.name); if (had) { had.id = d.id; had.name = s.name; had.tidy = app.tidy; } else app.pets.push({ id: d.id, name: s.name, tidy: app.tidy }); }
    if (cur()) { app.err = ''; app.done = { sig: s.sig, count: d.count }; appRemember(d.id); }
    quietNext(s.name); // 뒤에서 다시 넣기 끝 — 다음 펫
    setStatus(`${cur() ? '' : `${s.name}: `}${tl('아이콘펫에 넣었어요 · {n}동작', { n: d.count })}${d.note ? ' — ' + d.note : ''}`);
    if (typeof appPetsLoad === 'function' && (wiz.home || !cur())) appPetsLoad(); // 내 펫 목록도 앱이 가진 그대로(번호·판)
  } catch (e) {
    setStatus(`${cur() ? '' : `${s.name}: `}${tl('아이콘펫에 못 넣었어요 — {err}', { err: e.message || e })}`, 'bad');
  } finally { app.posting--; }
}
async function savePack() {
  if (check().problems.length) return;
  st.busy = true; renderChecks();
  setStatus(tl('묶음 만드는 중…'), 'busy');
  try {
    const blob = await buildPack();
    const a = el('a'); a.href = URL.createObjectURL(blob);
    a.download = `${(($('pet-name').value || '').trim() || 'pet').replace(/[\\/:*?"<>|]/g, '_')}-펫묶음.zip`;
    document.body.append(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 60000);
    setStatus(tl('내려받았어요 · {mb}MB', { mb: (blob.size / 1048576).toFixed(1) }));
  } catch (e) { setStatus(tl('묶음을 못 만들었어요: {err}', { err: e.message || e }), 'bad'); }
  st.busy = false; renderChecks();
}
// 그림 지문(이미 만든 펫에 섞인 다른 펫 그림을 읽을 때 거름): 몸 둘레(불투명 점)를 12×12 로 나눠 칸마다 색×불투명 평균 + 가로세로 비.
// 크기·자리가 달라도 같은 그림이면 거의 같음 — 연 묶음의 칸을 참고 펫(루키·냥키·멍키) 정지 그림 24장·움직이는 그림 고른 칸과 견줌. 앱 pack.rs sig_of·Sheet::foreign 과 같은 셈
// (잰 값: 같은 그림 0~0.02, 다른 참고 펫끼리 0.126~, 자동차 펫 0.208~)
const SIG_N = 12, SIG_SAME = 0.05;
function sigOf(c) {
  const w = c.width, h = c.height, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, w, h).data;
  let x0 = w, y0 = h, x1 = -1, y1 = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > 40) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
  if (x1 < 0) return null;
  const bw = x1 - x0 + 1, bh = y1 - y0 + 1, s = new Float32Array(SIG_N * SIG_N * 4), n = new Float32Array(SIG_N * SIG_N);
  for (let y = y0; y <= y1; y++) {
    const cy = Math.min(SIG_N - 1, Math.floor((y - y0) * SIG_N / bh));
    for (let x = x0; x <= x1; x++) {
      const i = (y * w + x) * 4, a = d[i + 3] / 255, k = cy * SIG_N + Math.min(SIG_N - 1, Math.floor((x - x0) * SIG_N / bw));
      s[k * 4] += d[i] * a / 255; s[k * 4 + 1] += d[i + 1] * a / 255; s[k * 4 + 2] += d[i + 2] * a / 255; s[k * 4 + 3] += a; n[k]++;
    }
  }
  for (let k = 0; k < n.length; k++) if (n[k]) for (let j = 0; j < 4; j++) s[k * 4 + j] /= n[k];
  return { s, r: bw / bh };
}
const sigDist = (a, b) => { let t = 0; for (let i = 0; i < a.s.length; i++) t += Math.abs(a.s[i] - b.s[i]); return t / a.s.length + Math.abs(Math.log(a.r / b.r)) * 0.2; };
let refSigs = null;
const REF_STILLS = ['idle', 'look', 'think', 'work', 'hello', 'cheer', 'sad', 'sleep'];
function refSigsLoad() {
  if (!refSigs) refSigs = (async () => {
    const out = [];
    for (const ref of REFS) {
      for (const m of REF_STILLS.map(id => ({ id }))) {
        try { const r = await fetch(`${REF_BASE}${ref.id}/still-${m.id}.png`); if (!r.ok) continue; const g = sigOf(await imgCanvas(await r.blob(), 1024)); if (g) out.push({ ref, g }); } catch (e) { /* 그 한 장만 못 견줌 */ }
      }
      // 정지 그림이 없는 걷기·돌아서기·벽 타기·매달리기도 — 움직이는 그림에서 고르게 16장
      for (const m of ALL.filter(m => m.used)) {
        try { const r = await fetch(`${REF_BASE}${ref.id}/move-${m.id}.png`); if (!r.ok) continue; const a = await decodeAnimated(await r.blob(), 16); for (const f of a ? a.frames : []) { const g = sigOf(f); if (g) out.push({ ref, g }); } } catch (e) { /* 그 동작만 못 견줌 */ }
      }
    }
    return out;
  })();
  return refSigs;
}
// 칸들 중 참고 펫 그림과 같은 것이 있으면 그 펫(없으면 null). 칸은 고르게 12장까지
async function foreignOf(frames, skip) {
  const refs = (await refSigsLoad()).filter(x => x.ref.id !== skip);
  if (!refs.length || !frames.length) return null;
  const step = Math.max(1, Math.floor(frames.length / 12));
  for (let i = 0; i < frames.length; i += step) {
    const g = sigOf(frames[i]); if (!g) continue;
    for (const x of refs) if (sigDist(g, x.g) < SIG_SAME) return x.ref;
  }
  return null;
}
async function openPack(blob) {
  appFlush();
  ++st.loadSeq; if (typeof mf !== 'undefined') mf.sel.clear();
  mf.loadNote = '';
  setStatus(tl('묶음 여는 중…'), 'busy');
  try {
    const files = await unzip(new Uint8Array(await blob.arrayBuffer()));
    const raw = files.get('pet.json');
    if (!raw) throw new Error(tl('pet.json 이 없어요 — 아이콘펫 펫 묶음이 아니에요'));
    const man = JSON.parse(new TextDecoder().decode(raw));
    if (man.format !== 'iconpet-pet') throw new Error(tl('아이콘펫 펫 묶음이 아니에요'));
    if (man.version > 1) throw new Error(tl('더 새 규격(v{v})이에요 — 공방을 새로 고침해 주세요', { v: man.version }));
    st.motions = {}; st.from = man.from || null;
    st.mine = true; appForget(); // 연 묶음은 고쳐서 넣으려는 것
    $('pet-name').value = man.name || '';
    { const mine = extraList(), got = extraClean(man.extras).filter(x => !mine.some(y => y.id === x.id)); if (got.length) extraSave([...mine, ...got]); else extraSync(); } // 묶음에 실린 더한 칸(이 브라우저에 없던 것만 더함)
    document.body.dataset.c = st.from || '';
    const skipped = [];
    for (const [id, info] of Object.entries(man.motions || {})) {
      const png = BY[id] && files.get(info.file);
      if (!png) { skipped.push(id); continue; }
      const img = await loadImg(new Blob([png], { type: 'image/png' }));
      const frames = cutSheet(img, info.cols, Math.ceil(info.frames / info.cols), info.frames);
      setMotion(id, frames, { fps: info.fps, loop: info.loop, vs: +info.vscale || 0 });
      st.motions[id].still = Math.min(info.still || 0, frames.length - 1);
    }
    // 섞인 남의 그림 거르기: 이 묶음이 그 참고 펫 자체(이름 그대로 동작을 더한 것)가 아니면 참고 펫 그림과 같은 칸을 뺌 → 아직 없음
    const own = REFS.find(r => r.ko === String(man.name || '').trim());
    const foreign = [], unchecked = !(await refSigsLoad()).length; // 참고 펫 그림을 못 읽으면(로그인 전 등) 견주지 못했다고 알림
    for (const id of Object.keys(st.motions)) { const r = await foreignOf(st.motions[id].frames, own && own.id); if (r) { foreign.push(`${tl(BY[id].ko)}(${r.ko})`); delete st.motions[id]; } }
    if (foreign.length) st.rev++;
    // 공방에서 확정해 담은 캐릭터가 있으면 다시 확정, 없으면 내려놓음
    const cm = man.character;
    if (cm && CH_VIEWS.every(([k]) => typeof cm[k] === 'string' && files.get(cm[k]))) {
      const v = {};
      for (const [k] of CH_VIEWS) v[k] = await imgCanvas(new Blob([files.get(cm[k])], { type: 'image/png' }), 4096);
      ch.char = { ...v, body: cm.body === 'two' ? 'two' : 'keep', base: baseClean(cm.base), style: chStyle(cm.style)[0], job: null, index: 0, res: null, plan: planClean(cm.plan) };
      ch.restore = null; ch.fold = true; chRemember();
    } else {
      chDrop();
      // 그림 없이 기준·표현만 실린 묶음(앱에 넣은 것): 이 펫 이름으로 기억해 다음에 만들 때 씀
      const nm = String(man.name || '').trim(), b = cm && baseClean(cm.base), pp = cm && planClean(cm.plan);
      if (nm && b && b.legs) { const ba = baseAll(); ba[nm] = { legs: b.legs, pose: b.pose, view: b.view }; try { localStorage.setItem(BASE_KEY, JSON.stringify(ba)); } catch (e) { /* 기억만 못 함 */ } charPut(nm, 'base', ba[nm]); }
      if (nm && pp) { const pa = jsGet(PLAN_KEY); pa[nm] = pp; jsSet(PLAN_KEY, pa); charPut(nm, 'plan', pp); }
    }
    if (typeof d3FromPack === 'function') d3FromPack(cm && cm.d3, files, man.name); // 3D 캐릭터 길: 모델·고정 창(실려 있으면 glb 도)
    setStatus(tl('"{name}" 묶음을 열었어요', { name: man.name }) + (skipped.length ? tl(' (모르는 동작 {list}은 뺌)', { list: skipped.join('·') }) : '') + (foreign.length ? tl(' — 다른 펫 그림이 섞여 있어 뺐어요: {list} → 아직 없음', { list: foreign.join('·') }) : '') + (unchecked ? tl(' (참고 펫 그림을 못 읽어 다른 펫 그림이 섞였는지는 못 봤어요)') : ''));
  } catch (e) { setStatus(e.message || tl('묶음을 못 열었어요'), 'bad'); }
  st.busy = false;
  refresh();
}

// zip — 압축 없이 담기(PNG 는 이미 압축됨). 읽기는 담기·deflate 둘 다
const CRC = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0; } return t; })();
function crc32(d) { let c = 0xFFFFFFFF; for (let i = 0; i < d.length; i++) c = CRC[(c ^ d[i]) & 255] ^ (c >>> 8); return (c ^ 0xFFFFFFFF) >>> 0; }
function zip(files) {
  const enc = new TextEncoder(), parts = [], central = [];
  let off = 0;
  const now = new Date();
  const dt = ((now.getHours() << 11) | (now.getMinutes() << 5) | (now.getSeconds() >> 1)) & 0xFFFF;
  const dd = (((now.getFullYear() - 1980) << 9) | ((now.getMonth() + 1) << 5) | now.getDate()) & 0xFFFF;
  for (const [name, data] of files) {
    const nb = enc.encode(name), crc = crc32(data);
    const lh = new DataView(new ArrayBuffer(30));
    lh.setUint32(0, 0x04034b50, true); lh.setUint16(4, 20, true); lh.setUint16(6, 0x0800, true);
    lh.setUint16(10, dt, true); lh.setUint16(12, dd, true); lh.setUint32(14, crc, true);
    lh.setUint32(18, data.length, true); lh.setUint32(22, data.length, true); lh.setUint16(26, nb.length, true);
    parts.push(new Uint8Array(lh.buffer), nb, data);
    const ch = new DataView(new ArrayBuffer(46));
    ch.setUint32(0, 0x02014b50, true); ch.setUint16(4, 20, true); ch.setUint16(6, 20, true); ch.setUint16(8, 0x0800, true);
    ch.setUint16(12, dt, true); ch.setUint16(14, dd, true); ch.setUint32(16, crc, true);
    ch.setUint32(20, data.length, true); ch.setUint32(24, data.length, true); ch.setUint16(28, nb.length, true);
    ch.setUint32(42, off, true);
    central.push(new Uint8Array(ch.buffer), nb);
    off += 30 + nb.length + data.length;
  }
  const csize = central.reduce((s, p) => s + p.length, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true); end.setUint16(8, files.length, true); end.setUint16(10, files.length, true);
  end.setUint32(12, csize, true); end.setUint32(16, off, true);
  return new Blob([...parts, ...central, new Uint8Array(end.buffer)], { type: 'application/zip' });
}
async function unzip(u8) {
  const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength), out = new Map(), dec = new TextDecoder();
  let e = u8.length - 22;
  while (e >= 0 && dv.getUint32(e, true) !== 0x06054b50) e--;
  if (e < 0) throw new Error(tl('zip 파일이 아니에요'));
  const n = dv.getUint16(e + 10, true);
  let p = dv.getUint32(e + 16, true);
  for (let i = 0; i < n; i++) {
    if (dv.getUint32(p, true) !== 0x02014b50) throw new Error(tl('zip 이 깨졌어요'));
    const method = dv.getUint16(p + 10, true), crc = dv.getUint32(p + 16, true), csz = dv.getUint32(p + 20, true);
    const nl = dv.getUint16(p + 28, true), xl = dv.getUint16(p + 30, true), cl = dv.getUint16(p + 32, true), lo = dv.getUint32(p + 42, true);
    const name = dec.decode(u8.subarray(p + 46, p + 46 + nl));
    const start = lo + 30 + dv.getUint16(lo + 26, true) + dv.getUint16(lo + 28, true);
    const raw = u8.subarray(start, start + csz);
    let data = null;
    if (method === 0) data = raw;
    else if (method === 8 && 'DecompressionStream' in window) data = new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer());
    if (data && crc32(data) !== crc) throw new Error(tl('zip 안 {name} 이 깨졌어요', { name }));
    if (data) out.set(name, data);
    p += 46 + nl + xl + cl;
  }
  return out;
}

