'use strict';
// 윈도우 화면 판 점검(ui/pet.html winCheck) 시험 — 화면 없는 크롬에서 실제 코드로.
// 쓰는 법: node scripts/test/board-check.js   (PW=<playwright 폴더>)
// 보는 것:
//  1. 앱이 화면을 다시 불러올 때(언어 바꾸기 = 같은 주소로 다시 감, 새로 고침) 나는 hidden 은 고장으로 알리지 않음 — 두 번 이어서 바꿔도
//  2. 진짜로 가려지면(hidden) 알림 — 다시 불러온 화면에서도
//  3. 켠 지 3초에 가려져 있으면 알림(hidden-3s)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), PAGE = 'http://pet.test/ui/pet.html';
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const ctx = await b.newContext({ viewport: { width: 1440, height: 852 } });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url()), f = path.join(ROOT, decodeURIComponent(u.pathname));
      if (u.host !== 'pet.test') return r.abort();
      if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    // 떠나는 화면이 마지막에 보낸 말도 남게 — 다시 불러와도 지워지지 않는 자리(sessionStorage)에 적음
    await ctx.addInitScript(() => {
      const add = (k, s) => { sessionStorage[k] = `${sessionStorage[k] || ''}${s} `; };
      window.ipc = { postMessage: s => { const m = JSON.parse(s); if (m.cmd === 'board_bad') add('bad', m.why); } };
      addEventListener('pagehide', () => add('seen', 'pagehide'), true);
      document.addEventListener('visibilitychange', () => add('seen', document.visibilityState), true);
    });
    const pg = await ctx.newPage();
    const init = async () => {
      await pg.waitForFunction(() => window.pet && window.pet.test());
      await pg.evaluate(() => window.pet.on({
        type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'windows', wander: true, moves: { rooki: ['idle'], nyangky: ['idle'] }, ext: 'png',
        pets: [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }], spots: {},
      }));
      await pg.waitForFunction(() => petTest.all().length === 2 && petTest.all().every(p => p.root.classList.contains('placed')));
    };
    const said = () => pg.evaluate(() => { const r = { bad: (sessionStorage.bad || '').trim(), seen: (sessionStorage.seen || '').trim() }; sessionStorage.clear(); return r; });
    const cover = () => pg.evaluate(() => Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' }));
    const told = r => (r.bad ? ` — 알린 것: ${r.bad}` : '');

    await pg.goto(PAGE); await init(); await said();
    // 1. 앱이 다시 불러옴
    await pg.goto(PAGE); await init(); let r = await said();
    ok(/hidden/.test(r.seen), `다시 불러올 때 hidden 이 실제로 남 — 떠나는 화면이 받은 차례: ${r.seen}`);
    ok(!r.bad, `언어를 바꿔 다시 불러와도 고장으로 알리지 않음${told(r)}`);
    await pg.goto(PAGE); await init(); r = await said();
    ok(!r.bad, `바로 되돌려도(이어서 두 번째) 알리지 않음${told(r)}`);
    await pg.reload(); await init(); r = await said();
    ok(!r.bad, `새로 고침도 알리지 않음${told(r)}`);
    // 2. 진짜로 가려짐
    await cover(); await pg.evaluate(() => { for (let i = 0; i < 2; i++) document.dispatchEvent(new Event('visibilitychange')); }); r = await said();
    ok(r.bad === 'hidden', `다시 불러온 화면이 진짜로 가려지면 한 번 알림 — "${r.bad}"`);
    // 3. 처음부터 가려진 화면
    await pg.goto(PAGE); await said(); await cover();
    await init(); await pg.waitForTimeout(3300); r = await said();
    ok(r.bad === 'hidden-3s', `켠 지 3초에 가려져 있으면 알림 — "${r.bad}"`);
  } finally { await b.close(); }
  console.log(fails ? `실패 ${fails}개` : '모두 통과'); process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
