'use strict';
// 게임 모드 파이팅 시험 — 화면 없는 크롬에서 ui/pet.html 을 열어 실제 코드로 한 판씩 돌림(화면에 펫을 띄우지 않음).
// 쓰는 법: node scripts/test/fight.js [사진 폴더]   (PW=<playwright 폴더>, W·H = 판 크기, 기본 1920×1080)
// 보는 것:
//  1. 펫 메뉴 [파이팅] — 게임 모드 펫과 다른 펫: 다가가기 → 마주 서기 → 몸싸움 → 승패 → 화해 → 끝(차례 그대로), 이긴 펫 기쁨 · 진 펫 슬픔 그림,
//     화해 하트, 끝나면 둘 다 표가 떨어지고 게임 모드가 그 펫에 다시 붙음(창 초점 요청 없이). 그동안 앱에 펫 설정·상태를 바꾸는 명령을 안 보냄.
//  2. 게임 모드에서 저절로(fightAuto) — 키를 쉬는 게임 펫이 걸고 같은 차례로 끝남.
//  3. 겨루는 중 게임 키를 누르면 바로 그만두고 다시 조작.
//  4. 펫 설정에서 파이팅을 끈 펫은 안 낌(메뉴로 불러도 까닭을 말함) · 그림이 없는 감정은 머리 위 감정 기호로.
// 그림 파일은 저장소 assets/ 를 가짜 주소(http://pet.test/)로 넘겨 줌 — 바깥으로 나가는 요청 없음.
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/fight-shots'));
const W = +process.env.W || 1920, H = +process.env.H || 1080;
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'light', deviceScaleFactor: 1 });
  await ctx.route('**/*', r => {
    const u = new URL(r.request().url());
    if (u.host !== 'pet.test') return r.abort();
    const f = path.join(ROOT, decodeURIComponent(u.pathname));
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [], ipc = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (t.startsWith('[ipc] ')) { try { ipc.push(JSON.parse(t.slice(6))); } catch (e) {} } else if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });
  await pg.goto('http://pet.test/ui/pet.html?test');
  await pg.waitForFunction(() => window.pet && window.petTest);
  const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'climb', 'cling'];
  const init = async pets => {
    await pg.evaluate(([pets, MOVES]) => {
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true,
        moves: { rooki: MOVES, nyangky: MOVES, mungky: MOVES }, ext: 'png', pets, spots: {} });
      window.pet.on({ type: 'conn', connected: true, checking: false });
    }, [pets, MOVES]);
    await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
    await pg.evaluate(() => { const T = petTest, [a, b, c] = T.all(); T.place(a, 560); if (b) T.place(b, 1080); if (c) T.place(c, 1500); for (const p of T.all()) { clearTimeout(p.ov.t); p.busy = false; } });
    await pg.waitForTimeout(300);
  };
  // 한 판이 끝날 때까지 50ms 마다 차례·그림(잠깐 기분)·머리 위 기호·말풍선을 적음. shots = { 차례: 사진 이름 } — 그 차례에 들어서고 조금 뒤 한 장
  const watch = async (shots = {}, limit = 40000) => {
    const seen = [], taken = new Set(), t0 = Date.now();
    for (;;) {
      const s = await pg.evaluate(() => {
        const f = petTest.fg.cur, ps = petTest.all();
        return { on: !!f, phase: f ? f.phase : '',
          moods: Object.fromEntries(ps.map(p => [p.id, p.flash && p.flash.until > Date.now() ? p.flash.mood : ''])),
          emo: Object.fromEntries(ps.map(p => [p.id, [...p.root.querySelectorAll('.ouch-pop')].map(e => e.textContent)])),
          bubble: Object.fromEntries(ps.map(p => [p.id, p.bubbleOn ? (p.bubble.textContent || '').trim() : ''])) };
      });
      if (s.on) seen.push(s);
      const cur = seen.length ? seen[seen.length - 1].phase : '';
      const name = shots[cur], since = seen.length - seen.findIndex(x => x.phase === cur);
      if (name && !taken.has(cur) && since >= (cur === 'brawl' ? 8 : 14)) { taken.add(cur); await pg.screenshot({ path: path.join(OUT, name) }); }
      if (!s.on && seen.length) return seen;
      if (Date.now() - t0 > limit) return seen;
      await pg.waitForTimeout(50);
    }
  };
  const PH = await pg.evaluate(() => petTest.FIGHT_PHASES);

  // ---- 1. 펫 메뉴 [파이팅]: 게임 모드 펫(a)과 다른 펫(b)
  await init([{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }]);
  await pg.evaluate(() => petTest.gmStart(petTest.petOf('a')));
  ok(await pg.evaluate(() => petTest.gm.pet && petTest.gm.pet.id === 'a'), '게임 모드가 루키에 켜짐');
  await pg.evaluate(() => petTest.pmOpen({ pet: 'b' }));
  await pg.waitForTimeout(250);
  await pg.screenshot({ path: path.join(OUT, '0-메뉴.png') });
  const row = await pg.evaluate(() => [...document.querySelectorAll('.pm .pm-game')].map(b => b.textContent.trim()));
  ok(row.some(t => t.startsWith('파이팅')), `펫 메뉴에 [파이팅] 줄 — ${row.join(' / ')}`);
  const ipc0 = ipc.length;
  await pg.evaluate(() => { [...document.querySelectorAll('.pm .pm-game')].find(x => x.textContent.trim().startsWith('파이팅')).click(); window.__f = petTest.fg.cur; });
  ok(await pg.evaluate(() => !!window.__f && !!window.__f.gp && window.__f.gp.id === 'a' && !petTest.gm.pet), '[파이팅]을 누르면 냥키가 가장 가까운 루키(게임 펫)와 시작 — 그동안 키 조작은 쉼');
  const run1 = await watch({ approach: '1-다가가기.png', brawl: '2-몸싸움.png', result: '3-승패.png', makeup: '4-화해.png' });
  const f1 = await pg.evaluate(() => ({ log: window.__f.log, win: window.__f.win && window.__f.win.id, lose: window.__f.lose && window.__f.lose.id, over: window.__f.over }));
  ok(JSON.stringify(f1.log) === JSON.stringify(PH), `차례 ${f1.log.join(' → ')}`);
  ok(f1.over === 'done' && f1.win && f1.lose && f1.win !== f1.lose, `승패 — 이김 ${f1.win} · 짐 ${f1.lose}`);
  const inPh = (ph, fn) => run1.filter(s => s.phase === ph).some(fn);
  ok(inPh('result', s => s.moods[f1.win] === 'cheer'), '이긴 펫은 기쁨 그림');
  ok(inPh('result', s => s.moods[f1.lose] === 'sad'), '진 펫은 슬픔 그림');
  ok(inPh('result', s => s.bubble[f1.win]) && inPh('result', s => s.bubble[f1.lose]), '승패 말풍선 둘(이긴 펫 → 진 펫 차례로)');
  ok(inPh('brawl', s => Object.values(s.emo).flat().some(t => /퍽|콩|팡|쿵/.test(t))), '몸싸움 중 "퍽!·쿵!" 표시');
  ok(inPh('makeup', s => s.emo.a.includes('💕') && s.emo.b.includes('💕')), '화해 — 둘 다 하트');
  ok(inPh('approach', s => s.emo.b.includes('💢') || s.emo.a.includes('💢')) || inPh('ready', s => s.emo.a.includes('💢') || s.emo.b.includes('💢')), '화남 그림이 없는 기본 펫은 머리 위 💢 로 대신');
  const after1 = await pg.evaluate(() => ({ g: petTest.gm.pet && petTest.gm.pet.id, a: petTest.petOf('a').fight, b: petTest.petOf('b').fight, auto: !!petTest.fg.auto }));
  ok(after1.g === 'a' && !after1.a && !after1.b, '끝나면 표가 떨어지고 루키에 게임 모드가 다시 붙음');
  ok(after1.auto, '게임 모드가 켜져 있으니 다음 저절로 파이팅이 잡힘');
  const sent = ipc.slice(ipc0).map(m => m.cmd);
  ok(!sent.some(c => /^pet_|^focus$|^save|^settings/.test(c)), `그동안 앱에 보낸 것: ${[...new Set(sent)].join(', ') || '없음'} (펫 설정·상태 바꿈·창 초점 요청 없음)`);

  // ---- 2. 게임 모드에서 저절로: 키를 쉬는 게임 펫이 걺(시간 배율 0.5)
  await pg.evaluate(() => { const T = petTest; T.fg.k = 0.5; T.gm.inputAt = 0; T.place(T.petOf('b'), 1300); });
  await pg.waitForFunction(() => petTest.fightable(petTest.petOf('b'), true), null, { timeout: 8000 }); // 저절로는 말하는 중·잠깐 기분 중인 펫을 안 부름 — 화해 말풍선이 걷힐 때까지
  await pg.evaluate(() => { petTest.fightAuto(); window.__f = petTest.fg.cur; });
  ok(await pg.evaluate(() => !!window.__f && window.__f.a.id === 'a'), '저절로 — 키를 쉬던 게임 펫(루키)이 검');
  await watch();
  const f2 = await pg.evaluate(() => ({ log: window.__f.log, g: petTest.gm.pet && petTest.gm.pet.id }));
  ok(JSON.stringify(f2.log) === JSON.stringify(PH) && f2.g === 'a', `저절로 한 판 ${f2.log.join(' → ')} · 게임 모드 다시 ${f2.g}`);
  await pg.evaluate(() => { petTest.gm.inputAt = performance.now(); });
  ok(await pg.evaluate(() => !petTest.fightable(petTest.petOf('a'), true)), '키를 막 누른 게임 펫은 저절로 안 낌');

  // ---- 3. 겨루는 중 게임 키 → 바로 그만두고 다시 조작
  await pg.evaluate(() => { const T = petTest; T.gm.inputAt = 0; T.place(T.petOf('b'), 1300); });
  await pg.waitForFunction(() => petTest.fightable(petTest.petOf('b'), true) && petTest.fightable(petTest.petOf('a'), true), null, { timeout: 8000 });
  await pg.evaluate(() => { petTest.fightAuto(); window.__f = petTest.fg.cur; });
  await pg.waitForFunction(() => window.__f && window.__f.phase === 'brawl', null, { timeout: 15000 });
  await pg.keyboard.down('KeyD'); await pg.waitForTimeout(80); await pg.keyboard.up('KeyD');
  const f3 = await pg.evaluate(() => ({ log: window.__f.log, g: petTest.gm.pet && petTest.gm.pet.id, cur: !!petTest.fg.cur, b: petTest.petOf('b').fight }));
  ok(f3.log[f3.log.length - 1] === 'stop:key' && f3.g === 'a' && !f3.cur && !f3.b, `겨루는 중 D 키 → 그만(${f3.log.slice(-2).join(' → ')}) · 게임 모드 다시 ${f3.g}`);
  await pg.evaluate(() => petTest.gmEnd());

  // ---- 4. 파이팅을 끈 펫: 안 낌 · 메뉴로 부르면 까닭
  await pg.evaluate(() => { petTest.fg.k = 1; });
  await init([{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky', fight: false }]);
  await pg.evaluate(() => petTest.fightAsk(petTest.petOf('a')));
  const f4 = await pg.evaluate(() => ({ cur: !!petTest.fg.cur, say: (petTest.petOf('a').bubble.textContent || '').trim() }));
  ok(!f4.cur && /겨룰 펫이 없어요/.test(f4.say), `상대가 파이팅을 끔 → 시작 안 함 · "${f4.say}"`);
  await pg.evaluate(() => petTest.fightAsk(petTest.petOf('b')));
  const f5 = await pg.evaluate(() => ({ cur: !!petTest.fg.cur, say: (petTest.petOf('b').bubble.textContent || '').trim() }));
  ok(!f5.cur && /파이팅이 꺼져 있어요/.test(f5.say), `끈 펫 메뉴 → "${f5.say}"`);
  await pg.evaluate(() => petTest.pmOpen({ pet: 'b' }));
  await pg.waitForTimeout(200);
  const row2 = await pg.evaluate(() => [...document.querySelectorAll('.pm .pm-game')].map(b => b.textContent.trim()).find(t => t.startsWith('파이팅')) || '');
  ok(/꺼짐/.test(row2), `끈 펫 메뉴 줄 "${row2}"`);

  // ---- 5. 펫이 하나면 메뉴 줄 없음
  await init([{ id: 'a', name: '루키', character: 'rooki' }]);
  await pg.evaluate(() => petTest.pmOpen({ pet: 'a' }));
  await pg.waitForTimeout(150);
  ok(await pg.evaluate(() => ![...document.querySelectorAll('.pm .pm-game')].some(b => b.textContent.trim().startsWith('파이팅'))), '펫이 하나면 [파이팅] 줄 없음');

  ok(!errs.length, `화면 오류 ${errs.length ? errs.join(' | ') : '없음'}`);
  await b.close();
  console.log(`\n사진: ${OUT}\n${fails ? `실패 ${fails}개` : '모두 통과'}`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(2); });
