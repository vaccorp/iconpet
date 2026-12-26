'use strict';
// 오래 켜 두면 커지는 자리를 하나씩 재고 지키는 시험(longrun.js 의 짝) — 화면 없는 브라우저, 화면에 창을 띄우지 않음.
// 쓰는 법: node scripts/test/longrun-parts.js                   (크롬 = 윈도우 길)
//          BROWSER=webkit node scripts/test/longrun-parts.js    (웹킷 = 맥 길)
//   PET_HTML·APP_HTML·SITE=<견줄 고치기 전 파일·폴더> · ONLY=chat,studio,pet(기본 셋),decode · PACKS=<펫 묶음 폴더들이 든 곳(decode 만)> · PW=<playwright 폴더>
// 보는 것(고침을 빼면 떨어짐)
//  chat   대화 기록 300·700·1,500개일 때 여는 시간 · 화면엔 마지막 300개만 · 창을 열어 둔 채 말이 쌓여도 300개 · 위로 올려 보는 중엔 자리가 안 튐
//  studio 공방 창이 숨었을 때(앱이 창만 숨겨 문서는 모를 때 / 문서가 알 때) 그리기가 멈춤 · 다시 열면 이어 그림 · 하던 일이 없을 때만 '놓아도 됨'을 앱에 알림
//  pet    찌르기·한 번 도는 동작을 되풀이해도 여백 기억이 안 늘어남 · '모두 차례로' 보는 중에 펫을 지우면 타이머도 사라짐
//  decode (재기만) 버렸던 동작을 다시 풀 때 화면이 막히는 길이 — 처음 푼 것과 이미 풀어 둔 것
const fs = require('fs'), path = require('path'), http = require('http');
const pw = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), KIT = process.env.BROWSER === 'webkit';
const at = (env, def) => path.resolve(process.env[env] || path.join(ROOT, def));
const PET = at('PET_HTML', 'ui/pet.html'), APP = at('APP_HTML', 'ui/app.html'), SITE = at('SITE', 'site');
const ONLY = (process.env.ONLY || 'chat,studio,pet').split(','), PACKS = process.env.PACKS || '';
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.png': 'image/png', '.webp': 'image/webp', '.webm': 'video/webm', '.svg': 'image/svg+xml', '.json': 'application/json' };
const I18N = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8').replace('/*I18N*/', () => "window.__L = 'ko'; window.__T = {};"); // 앱이 넣어 주는 자리(quick.js 와 같은 방식)
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };
const mid = a => [...a].sort((x, y) => x - y)[a.length >> 1];

// 오래 쓴 실제 기록과 비슷한 크기(답 가운데 188자·한 일 3개, 사람 글 21자)
const talk = (n, from = 0) => Array.from({ length: n }, (_, k) => {
  const i = from + k, t = 1766500000 + i * 400;
  return i % 2 ? { seq: i + 1, role: 'ai', provider: 'claude', model: 'claude-opus-5-6', ok: true, at: t, steps: ['파일 읽기 · 회의록.md', '찾기 · 견적', '파일 쓰기 · 정리.md'],
    text: `정리했어요 ${i}. 회의록에서 **해야 할 일 세 가지**를 뽑았어요.\n\n1. 견적서 보내기 — 금요일까지\n2. 현장 사진 모으기\n3. 다음 회의 날짜 잡기\n\n\`정리.md\` 에 적어 두었고, 날짜가 빠진 것은 뒤에 표시했어요. 더 넣을 것이 있으면 말해 주세요.` }
    : { seq: i + 1, role: 'user', provider: 'claude', ok: true, at: t, text: `회의록 정리해서 할 일만 뽑아 줘 ${i}` };
});

async function chat(open) {
  const pg = await open('/ui/app.html');
  await pg.waitForFunction(() => document.querySelectorAll('#logIn .m').length > 0, null, { timeout: 8000 });
  const pet = await pg.evaluate(() => { let id = ''; const o = window.ipc.postMessage.bind(window.ipc); window.ipc.postMessage = s => { const m = JSON.parse(s); if (m.pet) id = m.pet; return o(s); }; document.querySelector('#tNew').click(); return id; });
  await pg.waitForFunction(() => !document.querySelector('#logIn .m')); await pg.waitForTimeout(300); // 데모의 새 대화가 비우기를 마친 뒤에
  const show = items => pg.evaluate(([pet, items]) => new Promise(done => {
    const t0 = performance.now(); window.app.on({ type: 'history', pet, items }); void document.querySelector('#log').scrollHeight; const t1 = performance.now();
    requestAnimationFrame(() => setTimeout(() => done({ ms: t1 - t0, paint: performance.now() - t0, m: document.querySelectorAll('#logIn .m').length, dom: document.querySelectorAll('*').length, last: document.querySelector('#logIn .m:last-child').textContent, day: !!document.querySelector('#logIn').firstElementChild.matches('.day') }), 0));
  }), [pet, items]);
  await show(talk(300)); // 처음 한 번은 글꼴·모양 읽는 값이 섞임
  const got = {};
  for (const n of [300, 700, 1500]) {
    const r = []; for (let i = 0; i < 5; i++) r.push(await show(talk(n)));
    got[n] = { ...r[0], ms: mid(r.map(x => x.ms)), paint: mid(r.map(x => x.paint)) };
    console.log(`  대화 ${n}개: 그리는 데 ${got[n].ms.toFixed(0)}ms(화면에 나오기까지 ${got[n].paint.toFixed(0)}ms) · 화면의 말 ${got[n].m}개 · DOM ${got[n].dom}`);
  }
  ok(got[1500].m === 300 && got[700].m === 300, `기록이 많아도 화면엔 마지막 300개만(700개 → ${got[700].m} · 1,500개 → ${got[1500].m})`);
  ok(/정리했어요 1499/.test(got[1500].last) && got[1500].day, '마지막 말이 맨 아래 · 첫 말 위에 날짜');
  // 창을 열어 둔 채 말이 쌓임
  await show(talk(300));
  const grow = await pg.evaluate(async ([pet, more]) => {
    const log = document.querySelector('#log'), $m = () => [...document.querySelectorAll('#logIn .m')];
    let peak = 0;
    for (const m of more) { window.app.on({ type: 'push', pet, msg: m }); peak = Math.max(peak, $m().length); }
    // 지금 하는 중인 답에 글이 붙는 길도 그대로여야 함
    window.app.on({ type: 'agent', pet, ev: { kind: 'text', text: ' 끝에 붙은 글' } });
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const all = $m(), first = document.querySelector('#logIn').firstElementChild;
    return { n: all.length, peak, last: all[all.length - 1].textContent, seq: all.every((e, i) => +e.dataset.i === i), day: first.matches('.day'), twoDays: [...document.querySelectorAll('#logIn .day + .day')].length, bottom: log.scrollHeight - log.scrollTop - log.clientHeight };
  }, [pet, talk(400, 300)]);
  console.log(`  열어 둔 채 400마디 더: 화면의 말 ${grow.n}개`);
  ok(grow.n <= 300, `창을 열어 둔 채 400마디가 더 쌓여도 300개까지(${grow.n})`);
  ok(/끝에 붙은 글/.test(grow.last) && grow.seq && grow.day && !grow.twoDays && grow.bottom < 4, `덜어 낸 뒤에도 답이 맨 아래 말에 이어 붙음 · 번호 차례 · 날짜 줄 · 맨 아래(남은 ${Math.round(grow.bottom)}px)`);
  // 위로 올려 옛 말을 보는 중
  await show(talk(300));
  const read = await pg.evaluate(async ([pet, more]) => {
    const log = document.querySelector('#log'); log.scrollTop = 2000; await new Promise(r => requestAnimationFrame(r));
    const see = () => { const y = log.getBoundingClientRect().top; const e = [...document.querySelectorAll('#logIn .m')].find(x => x.getBoundingClientRect().bottom > y + 4); return [(/정리해서 할 일만 뽑아 줘 \d+|정리했어요 \d+/.exec(e.textContent) || [''])[0], Math.round(e.getBoundingClientRect().top - y)]; };
    const a = see(); for (const m of more) window.app.on({ type: 'push', pet, msg: m });
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    return { a, b: see() };
  }, [pet, talk(40, 301).filter(m => m.role === 'ai')]);
  ok(read.a[0] === read.b[0] && Math.abs(read.a[1] - read.b[1]) < 2, `위로 올려 보는 중 새 말이 와도 보던 자리 그대로(${read.a.join(' ')} → ${read.b.join(' ')})`);
  // 창을 닫아 화면이 없어졌다가 다시 열림 — 그 사이 말이 쌓여 앞이 덜어져도 보던 말이 그 자리에
  await show(talk(300));
  const back = await pg.evaluate(async ([pet, more, gone]) => {
    const log = document.querySelector('#log'), wait = ms => new Promise(r => setTimeout(r, ms));
    const see = () => { const y = log.getBoundingClientRect().top; const e = [...document.querySelectorAll('#logIn .m')].find(x => x.getBoundingClientRect().bottom > y + 4); return [(/정리해서 할 일만 뽑아 줘 \d+|정리했어요 \d+/.exec(e.textContent) || [''])[0], Math.round(e.getBoundingClientRect().top - y)]; };
    let keep = null, init = null;
    const post = window.ipc.postMessage.bind(window.ipc), on = window.app.on;
    window.ipc.postMessage = s => { const m = JSON.parse(s); if (m.cmd === 'keep') keep = m; return post(s); };
    window.app.on = m => { if (m.type === 'init') { init = m; return; } on(m); };
    log.scrollTop = 9000; await wait(400); // 맡기는 것은 0.2초 뒤
    const a = see(); post(JSON.stringify({ cmd: 'ready' })); await wait(300); window.app.on = on;
    const reopen = items => { on({ ...init, active: pet, view: 'chat', keep, history: { pet, items } }); return see(); };
    const b = reopen(more), c = reopen(gone);
    return { a, b, c, top: Math.round(log.scrollTop), bottom: Math.round(log.scrollHeight - log.scrollTop - log.clientHeight) };
  }, [pet, talk(300, 20), talk(300, 500)]);
  ok(back.a[0] && back.a[0] === back.b[0] && Math.abs(back.a[1] - back.b[1]) < 2, `닫았다 열어도 보던 자리 그대로 — 그 사이 20마디가 덜어짐(${back.a.join(' ')} → ${back.b.join(' ')})`);
  ok(back.top === 0 && back.bottom > 0, `보던 말이 덜어졌으면 남은 말 맨 위(${back.c.join(' ')})`);
}

async function studio(open) {
  // 앱이 내주는 것과 같은 답을 하는 가짜 앱 서버(AI·크레딧 없이)
  const port = 47996, fake = require('child_process').spawn(process.execPath, [path.join(__dirname, 'studio/fake-app.js')], { env: { ...process.env, SITE, SCEN: 'hf', PORT: port, CHARS: '/nonexistent' }, stdio: ['ignore', 'pipe', 'inherit'] });
  try { await new Promise((done, no) => { fake.stdout.once('data', done); fake.once('exit', () => no(new Error('가짜 앱 서버가 안 켜짐'))); }); await studioRun(open, `http://127.0.0.1:${port}/studio/index.html?app=1`); } finally { fake.kill(); }
}
async function studioRun(open, url) {
  const pg = await open(url, () => { window.__ipc = []; window.ipc = { postMessage: s => window.__ipc.push(JSON.parse(s)) }; });
  await pg.waitForFunction(() => window.__workshop && !st.busy && mf.on, null, { timeout: 20000 });
  await pg.waitForTimeout(1000);
  const n = await pg.evaluate(async () => { wiz.view = true; wiz.home = false; await startFrom(REFS[0]); wiz.step = 3; refresh(); return Object.keys(st.motions).length; }); // 참고 펫 한 벌을 연 상태(그림이 도는 자리)
  if (n < 4) throw new Error(`참고 펫을 못 열음(동작 ${n}개)`);
  const run = ms => pg.evaluate(ms => new Promise(done => { const a = [__c.draw, __c.raf]; setTimeout(() => done({ draw: __c.draw - a[0], raf: __c.raf - a[1] }), ms); }), ms);
  const tell = on => pg.evaluate(on => window.appHidden && window.appHidden(on), on);
  const doc = on => pg.evaluate(on => { Object.defineProperty(document, 'hidden', { configurable: true, get: () => on }); document.dispatchEvent(new Event('visibilitychange')); }, on);
  const line = (k, r) => console.log(`  ${k}: 2초에 그림 ${r.draw}번 · 고리 ${r.raf}번`);
  // 만드는 화면을 열어 둔 채(그림이 도는 자리)
  const show = await run(2000); line('보일 때', show);
  await doc(true); const know = await run(2000); line('숨음(문서가 앎)', know); await doc(false);
  const blink = () => pg.evaluate(() => document.getAnimations().filter(a => a.playState === 'running').length);
  await pg.evaluate(() => { const d = document.createElement('i'); d.id = 't-blink'; d.className = 'dot busy'; document.body.append(d); }); const b0 = await blink();
  await tell(true); await pg.waitForTimeout(100); const b1 = await blink(), hid = await run(2000); line('숨음(앱이 창만 숨김)', hid);
  ok(show.draw > 20, '보일 때는 그림이 돎');
  ok(b0 > 0 && b1 === 0, `앱이 창만 숨기면 깜빡임(CSS)도 멈춤(도는 것 ${b0} → ${b1})`);
  ok(know.draw === 0, '문서가 숨음을 알면 안 그림');
  ok(hid.draw === 0 && hid.raf === 0, `앱이 창만 숨겨도 그리기가 멈춤(그림 ${hid.draw}번·고리 ${hid.raf}번)`);
  await tell(false); await pg.waitForTimeout(100); const back = await run(2000); line('다시 열었을 때', back);
  ok(back.draw > 20 && back.raf < show.raf * 1.5, '다시 열면 이어서 그림(고리는 하나)');
  // 하는 일이 있으면 놓지 않음 → 끝나면 놓음
  const free = () => pg.evaluate(() => __ipc.filter(m => m.cmd === 'studio_free').length);
  const can = f => pg.evaluate(f => window.appFree ? new Function(f)() : null, f);
  const why = {};
  for (const [k, on, off] of [
    ['내 펫 목록에서 아무 일 없음', '', ''],
    ['동작 영상 만드는 중', "mf.jobs['idle'] = { busy: true };", "delete mf.jobs['idle'];"],
    ['캐릭터 그림 그리는 중', "ch.jobs.push({ id: 'x', busy: true, res: [] });", 'ch.jobs.pop();'],
    ['펫을 열어 만들던 중', 'wiz.home = false;', 'wiz.home = true;'],
    ['에이전트가 답하는 중', 'ag.busy = true;', 'ag.busy = false;'],
    ['3D 굽는 중', "d3.busy = 'bake';", "d3.busy = '';"],
    ['앱에 넣는 중', 'app.busy = true;', 'app.busy = false;'],
    ['못 넣은 고침이 남음', "app.redo.set('x', {});", "app.redo.delete('x');"],
  ]) why[k] = await can(`wiz.home = true; ${on} const r = appFree(); ${off} return r;`);
  console.log('  놓아도 되나: ' + Object.entries(why).map(([k, v]) => `${k} ${v}`).join(' · '));
  ok(why['내 펫 목록에서 아무 일 없음'] === true && Object.entries(why).slice(1).every(x => x[1] === false), '하던 일이 하나라도 있으면 놓지 않고, 없을 때만 놓음');
  if (why['펫을 열어 만들던 중'] !== null) {
    await pg.evaluate(() => { wiz.home = true; mf.jobs['idle'] = { busy: true }; });
    await tell(true); await pg.waitForTimeout(2000); const a = await free(); // 살피는 간격 5초를 시험에서만 0.5초로(아래 addInitScript)
    await pg.evaluate(() => { delete mf.jobs['idle']; });
    await pg.waitForTimeout(2000); const b = await free();
    ok(a === 0 && b >= 1, `숨은 동안: 일하는 중엔 안 놓고(${a}번) 끝나면 놓아도 된다고 앱에 알림(${b}번)`);
    // 앱이 내려놓은 뒤 다시 엶 = 새 화면(같은 저장소). 기억해 둔 펫이 있어도 목록에서 닫았으면 목록부터, 그다음 새로 고침은 예전처럼 하던 펫으로
    const again = async () => { await pg.reload(); await pg.waitForFunction(() => window.__workshop && !st.busy && mf.on, null, { timeout: 20000 }); return pg.evaluate(() => { wiz.reach = 0; st.mine = true; wizSync(); return wiz.home; }); };
    const first = await again(), second = await again();
    ok(first === true && second === false, `목록에서 닫아 내려놓은 창은 다시 열면 목록부터(${first}) · 그다음 새로 고침은 하던 펫으로(${second})`);
  }
}

async function pet(open) {
  const pg = await open('/ui/pet.html?test');
  const art = path.join(ROOT, 'assets/characters/rooki'), moves = fs.readdirSync(art).map(f => /^move-(.+)\.png$/.exec(f)).filter(Boolean).map(m => m[1]);
  const init = { type: 'init', board: true, width: 1400, height: 800, scale: 0, os: KIT ? 'mac' : 'windows', canvas: KIT, ext: KIT ? 'png' : 'webm', wander: false, size: 100, once: { rooki: moves }, moves: { rooki: moves }, fits: {}, labels: {}, apng: ['rooki'], spots: {}, pets: ['a', 'b'].map(id => ({ id, name: id, character: 'rooki' })) };
  await pg.evaluate(init => { window.ipc = { postMessage() {} }; window.pet.on(init); window.pet.on({ type: 'conn', connected: true, checking: false }); }, init);
  await pg.waitForFunction(() => petTest.all().length === 2 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 15000 });
  const poke = n => pg.evaluate(async n => { const T = petTest, L = ['hello', 'cheer', 'sad', 'love', 'surprised']; for (let i = 0; i < n; i++) { T.flash(T.all()[0], L[i % 5], 400); await new Promise(r => setTimeout(r, 60)); } await new Promise(r => setTimeout(r, 600)); return __gaps.size; }, n);
  await poke(10); const g1 = await poke(20), g2 = await poke(80);
  console.log(`  한 번 도는 동작 30번 뒤 여백 기억 ${g1}개 → 110번 뒤 ${g2}개`);
  ok(g2 <= g1 + 2, `같은 동작을 되풀이해도 여백 기억이 안 늘어남(${g1} → ${g2})`);
  // 개수로 세면 다른 타이머가 마침 끝날 때 흔들려, '모두 차례로' 타이머 번호로 봄
  const t = await pg.evaluate(async init => {
    window.pet.on({ type: 'show', pet: 'b', mood: 'all' });
    const id = petTest.all().find(p => p.id === 'b').showT, on = __n.iv.has(id); window.pet.on({ ...init, pets: init.pets.slice(0, 1) });
    await new Promise(r => setTimeout(r, 400)); return { on, left: __n.iv.has(id), pets: petTest.all().length };
  }, init);
  ok(t.on && !t.left && t.pets === 1, `'모두 차례로' 보는 중에 펫을 지우면 타이머도 사라짐(보는 중 ${t.on ? '있음' : '없음'} → 지운 뒤 ${t.left ? '남음' : '없음'} · 남은 펫 ${t.pets})`);
}

// 재기만: 버렸던 동작을 다시 풀 때 화면이 막히는 길이(칸 사이가 가장 벌어진 때)와 다 풀 때까지 걸린 때. 맥은 감정 동작마다, 두 쪽 다 겨루기(윈도우도 공격 그림은 풀어서 그림)
async function decode(open) {
  const pg = await open('/ui/pet.html?test&idle=1');
  const packs = PACKS && fs.existsSync(PACKS) ? fs.readdirSync(PACKS).filter(d => fs.existsSync(path.join(PACKS, d, 'char.json'))).map(id => ({ id, ...JSON.parse(fs.readFileSync(path.join(PACKS, id, 'char.json'), 'utf8')) })).filter(c => (c.moves || []).some(m => /attack/.test(m))).slice(0, 2) : [];
  if (packs.length < 2) return console.log('  공격 동작이 있는 펫 묶음 둘이 있어야 잼(PACKS=<characters 폴더>)');
  const by = k => Object.fromEntries(packs.map(c => [c.id, c[k]]).filter(x => x[1]));
  const init = { type: 'init', board: true, width: 1400, height: 800, scale: 0, os: KIT ? 'mac' : 'windows', canvas: KIT, ext: KIT ? 'png' : 'webm', wander: false, size: 100, once: by('once'), moves: by('moves'), fits: by('fit'), labels: by('labels'), apng: packs.map(c => c.id), spots: {}, pets: packs.map((c, i) => ({ id: 'ab'[i], name: 'ab'[i], character: c.id })) };
  await pg.evaluate(init => {
    window.ipc = { postMessage() {} }; window.pet.on(init); window.pet.on({ type: 'conn', connected: true, checking: false });
    window.__watch = ms => new Promise(done => { let last = performance.now(), max = 0, over = 0; const t0 = last; const f = now => { const d = now - last; last = now; if (d > 50) over++; if (d > max) max = d; if (now - t0 < ms) requestAnimationFrame(f); else done({ max: Math.round(max), over }); }; requestAnimationFrame(f); });
  }, init);
  await pg.waitForFunction(() => petTest.all().length === 2 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 15000 });
  await pg.waitForTimeout(3000);
  const say = (k, a) => console.log(`  ${k}: 가장 길게 막힌 때 가운데 ${mid(a.map(x => x.max))}ms · 가장 큰 것 ${Math.max(...a.map(x => x.max))}ms · 50ms 넘음 ${a.reduce((s, x) => s + x.over, 0)}번(${a.length}번 가운데)${a[0].ms !== undefined ? ` · 다 풀기까지 가운데 ${mid(a.map(x => x.ms))}ms` : ''}`);
  if (KIT) {
    const list = ['hello', 'cheer', 'love', 'shy', 'sad', 'angry', 'think', 'bored'].filter(m => (init.moves[packs[0].id] || []).includes(m)), cold = [], warm = [];
    for (const m of list) for (const a of [cold, warm]) a.push(await pg.evaluate(async m => {
      const has = () => [...__cv.values()].some(c => c.url.includes(`move-${m}.`) && c.frames), t0 = performance.now(); let ms = has() ? 0 : -1;
      const iv = setInterval(() => { if (ms < 0 && has()) ms = Math.round(performance.now() - t0); }, 5);
      petTest.flash(petTest.all()[0], m, 1500); const r = await __watch(1600); clearInterval(iv); return { ...r, ms };
    }, m));
    say(`감정 동작 처음(버렸다 다시 풂) ${list.length}가지`, cold); say('이미 풀어 둔 것', warm);
  }
  const cold = [], warm = [];
  for (let i = 0; i < (KIT ? 2 : 3); i++) {
    await pg.waitForFunction(() => ![...__cv.keys()].some(k => /attack/.test(k)), null, { timeout: 10000 });
    for (const a of [cold, warm]) a.push(await pg.evaluate(async () => { const T = petTest; T.fg.k = 0.3; T.fightGo(T.all()[0], T.all()[1]); const r = await __watch(5000); if (T.fg.cur) T.fightStop(T.fg.cur, 'test'); return r; }));
  }
  say('겨루기 5초 — 공격 그림을 다시 풂', cold); say('겨루기 5초 — 풀어 둔 채', warm);
}

if (require.main === module) (async () => {
  const srv = http.createServer((q, r) => {
    const p = decodeURIComponent(new URL(q.url, 'http://x').pathname);
    const send = (body, type, st = 200) => { r.writeHead(st, { 'content-type': type, 'cache-control': 'no-store' }); r.end(body); };
    if (p.endsWith('/i18n.js')) return send(I18N, TYPES['.js']);
    const f = p === '/ui/pet.html' ? PET : p === '/ui/app.html' ? APP : path.join(ROOT, p);
    const pk = /^\/assets\/characters\/([^/]+\/[^/]+)$/.exec(p); if (pk && PACKS && fs.existsSync(path.join(PACKS, pk[1]))) return send(fs.readFileSync(path.join(PACKS, pk[1])), TYPES[path.extname(p)]);
    if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) return send('', 'text/plain', 404);
    let body = fs.readFileSync(f);
    if (f === PET) body = String(body).replace('const gapsMem = new Map();', () => 'const gapsMem = window.__gaps = new Map();');
    if (f === PET && /idle=1/.test(q.url)) for (const [a, b] of [['const cvMem = new Map();', 'const cvMem = window.__cv = new Map();'], ['const MEM_IDLE = 60000;', 'const MEM_IDLE = 1500;'], ['      mem.delete(url);\n    }\n  }, 20000);', '      mem.delete(url);\n    }\n  }, 300);']]) { if (body.split(a).length !== 2) throw new Error('자리를 못 찾음: ' + a.trim()); body = body.replace(a, () => b); }
    send(body, TYPES[path.extname(f)] || 'application/octet-stream');
  });
  await new Promise(done => srv.listen(0, '127.0.0.1', done));
  const b = await (KIT ? pw.webkit.launch({ headless: true }) : pw.chromium.launch({ channel: 'chrome', headless: true })), errs = [];
  const open = async (url, before) => {
    const pg = await (await b.newContext({ viewport: { width: 1400, height: 800 }, colorScheme: 'dark' })).newPage();
    pg.on('pageerror', e => errs.push(`${url} ${e.message}`));
    await pg.addInitScript(() => {
      const c = window.__c = { draw: 0, raf: 0 }, n = window.__n = { iv: new Set() };
      const d = CanvasRenderingContext2D.prototype.drawImage; CanvasRenderingContext2D.prototype.drawImage = function (...a) { c.draw++; return d.apply(this, a); };
      const r = window.requestAnimationFrame.bind(window); window.requestAnimationFrame = f => { c.raf++; return r(f); };
      const sI = window.setInterval.bind(window), cI = window.clearInterval.bind(window);
      window.setInterval = (f, ms, ...a) => { const id = sI(f, ms === 5000 ? 500 : ms, ...a); n.iv.add(id); return id; }; window.clearInterval = id => { n.iv.delete(id); cI(id); };
    });
    if (before) await pg.addInitScript(before);
    await pg.goto(url.startsWith('/') ? `http://127.0.0.1:${srv.address().port}${url}` : url);
    return pg;
  };
  try {
    console.log(`${KIT ? '웹킷(맥 길)' : '크롬(윈도우 길)'} · ${path.relative(ROOT, PET)} · ${path.relative(ROOT, APP)} · ${path.relative(ROOT, SITE)}`);
    for (const [k, f] of [['chat', chat], ['studio', studio], ['pet', pet], ['decode', decode]]) if (ONLY.includes(k)) { console.log(`[${k}]`); await f(open).catch(e => ok(false, `${k} 를 끝까지 못 봄: ${e.message.split('\n')[0]}`)); }
    ok(!errs.length, `화면 오류 없음${errs.length ? ': ' + [...new Set(errs)].slice(0, 4).join(' / ') : ''}`);
  } finally { await b.close(); srv.close(); }
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
