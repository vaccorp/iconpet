'use strict';
// 0.9.78 시킨 동작·날기 중 쓰는 창 앞 안 들어가기 + 남은 시간 표시·눌러서 멈추기 — 화면 없는 크롬에서 ui/pet.html 실제 코드로.
// 쓰는 법: node scripts/test/front.js [사진 폴더]   (PW=<playwright 폴더>)
// 보는 것:
//  1. 타임바 달리기 중 넓은(가로를 다 덮는) 앞 창 → 창을 덜 가리는 한쪽 끝에 머묾 · 타이핑 자리가 사라져(10초) 지나도 창 앞으로 안 돌아옴
//  2. 앞 창이 아이콘펫 대화창(own)이어도 피함 · 펫 몸에 조금만 걸친 창도 피함 · 시킨 동작이 없는 펫은 예전 그대로
//  3. 남은 시간: 42:10 · 1:02:10 꼴 · 끝 시각이 있는 동작만 펫 옆에 표시 · 1초마다 줄어듦 · 누르면 멈추고 "그만 뛸게요" + 앱에 order_stop
//  4. 날기: 날 목표 자리가 앞 창 가로 구간 안에 안 잡히고, 나는 동안 창 앞으로 안 들어감 · 창이 화면을 다 덮으면 안 낢
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/front-shots'));
const W = 1920, H = 1080;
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
    let f = path.join(ROOT, decodeURIComponent(u.pathname));
    if (!fs.existsSync(f) && /move-(fly|fall|land|jump)\.png$/.test(f)) f = f.replace(/move-[\w-]+\.png$/, 'move-walk.png'); // 기본 펫엔 날기 그림이 없음 — 시험에선 걷기 그림을 날기 그림 자리로
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });
  const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'fly'];
  const init = async pets => {
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    await pg.evaluate(([pets, MOVES]) => {
      window.sent = [];
      window.ipc = { postMessage: s => window.sent.push(JSON.parse(s)) };
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true, moves: { rooki: MOVES }, ext: 'png', pets, spots: {} });
      window.pet.on({ type: 'conn', connected: true, checking: false });
    }, [pets, MOVES]);
    await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
  };
  const shot = n => pg.screenshot({ path: path.join(OUT, n + '.png') });
  const world = (wins, extra = {}) => pg.evaluate(([wins, extra]) => window.pet.on({ type: 'world', wins, icons: [], ...extra }), [wins, extra]);
  const keep = zones => pg.evaluate(zones => window.pet.on({ type: 'keep', zones }), zones);
  const where = () => pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), act: a.ov.act, want: a.goal && a.goal.bar ? T.barX(a, a.goal, Date.now()) : null, sp: T.spans(a), min: T.loX(a), max: T.maxX(a) }; });
  const inSpan = r => r.sp.some(s => s.a < r.x && r.x < s.b);
  try {
    // ---- 1. 타임바 + 가로를 다 덮는 앞 창(최대화 메모장) — 타이핑 뒤 10초가 지나도 창 앞으로 안 옴
    await init([{ id: 'a', name: '루키', character: 'rooki' }]);
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000);
      T.place(a, 900); clearTimeout(a.ov.t);
      T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + 120, since: s - 60, bar: 'lr' })); // 지금 시각 자리 = 화면 가운데쯤
    });
    await pg.waitForTimeout(2500);
    const B0 = await where();
    ok(Math.abs(B0.x - B0.want) < 90, `타임바 달리는 중 — 자리 ${Math.round(B0.x)} (지금 시각 자리 ${Math.round(B0.want)})`);
    await world([['np', 0, 0, W, H - 40, 1]]); // 메모장을 최대화해 앞에 둠(가로를 다 덮음)
    await keep([[Math.round(B0.x) - 40, H - 160, 300, 120, true]]); // 그 앞에서 타이핑
    await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return a.ov.act === 'stand' && T.spans(a).every(s => !(s.a < T.curX(a) && T.curX(a) < s.b)); }, null, { timeout: 12000 }).catch(() => {});
    const B1 = await where();
    ok(!inSpan(B1), `가로를 다 덮는 창 → 한쪽 끝으로 비킴(자리 ${Math.round(B1.x)} · 오른쪽 끝 ${B1.max} · ${B1.act} · ${JSON.stringify(B1.sp)})`);
    ok(Math.abs(B1.x - B1.max) < 60, `창을 덜 가리는 한쪽 끝(오른쪽) — ${Math.round(B1.x)}`);
    await keep([]); // 타이핑 멈춤(앱은 10초 뒤 타이핑 자리를 지움 — 여기선 바로)
    await pg.waitForTimeout(12000);
    const B2 = await where();
    ok(!inSpan(B2) && Math.abs(B2.x - B2.max) < 60, `타이핑이 끝나고 12초 지나도 창 앞(지금 시각 자리 ${Math.round(B2.want)})으로 안 돌아옴 — 자리 ${Math.round(B2.x)}`);
    await shot('1-최대화창-끝에머묾');
    await world([]); // 창을 닫음 → 지금 시각 자리로 돌아와 이어 감
    await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return a.goal && Math.abs(T.curX(a) - T.barX(a, a.goal, Date.now())) < 90; }, null, { timeout: 15000 }).catch(() => {});
    const B3 = await where();
    ok(Math.abs(B3.x - B3.want) < 90, `창이 없어지면 지금 시각 자리로 돌아와 이어 감 — ${Math.round(B3.x)} (자리 ${Math.round(B3.want)})`);

    // ---- 1-2. 보통 크기 메모장(바닥 조금 위에서 끝나 펫 몸 위쪽에 걸침) 앞에서 타이핑 → 비킨 뒤 10초 넘게 지나도 그 창 앞으로 안 옴
    const B4 = await where();
    await world([['np', Math.round(B4.x) - 300, 300, 800, H - 300 - 50, 1]]);
    await keep([[Math.round(B4.x) - 40, H - 160, 300, 120, true]]);
    await pg.waitForTimeout(3000);
    await keep([]);
    await pg.waitForTimeout(12000);
    const B5 = await where();
    ok(!inSpan(B5) && B5.sp.length > 0, `펫 몸에 조금 걸친 창도 앞으로 안 옴 — 자리 ${Math.round(B5.x)} · 창 구간 ${B5.sp.map(s => `${s.a}~${s.b}`).join(',')}`);
    const TB = await pg.evaluate(() => { const a = petTest.petOf('a'), r = a.tmr.getBoundingClientRect(), w = petTest.st.wins[0]; return { hidden: a.tmr.hidden, l: r.left, r: r.right, wl: w.x, wr: w.x + w.w }; });
    ok(!TB.hidden && (TB.l >= TB.wr || TB.r <= TB.wl), `남은 시간 표시도 창에 안 걸침 — 표시 ${Math.round(TB.l)}~${Math.round(TB.r)} · 창 ${TB.wl}~${TB.wr}`);
    await shot('2-메모장-비킨뒤');

    // ---- 2. 앞 창이 아이콘펫 대화창(own)
    await world([], { own: [Math.round(B5.x) - 250, 200, 600, H - 200] });
    await pg.waitForTimeout(3000);
    const O1 = await where();
    ok(!inSpan(O1) && O1.sp.length > 0, `아이콘펫 대화창이 앞이어도 그 앞에서 비킴 — 자리 ${Math.round(O1.x)}`);
    // 시킨 동작이 없는 펫: 예전처럼(최대화 창은 피할 구간 없음 · 대화창은 창 구간 아님)
    const N = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a');
      T.setGoal(a, null);
      window.pet.on({ type: 'world', wins: [['np', 0, 0, innerWidth, innerHeight - 40, 1]], icons: [] });
      const maxed = T.workSpan(a);
      window.pet.on({ type: 'world', wins: [], icons: [], own: [300, 200, 600, innerHeight - 200] });
      const own = T.workSpan(a);
      window.pet.on({ type: 'world', wins: [['np', 0, 0, innerWidth, innerHeight - 40, 1]], icons: [], full: true }); // 전체 화면 게임 위
      const full = T.workSpan(a);
      window.pet.on({ type: 'world', wins: [], icons: [] });
      return { maxed, own, full: full && full.edge };
    });
    ok(N.maxed === null && N.own === null, '시킨 동작이 없으면 예전 그대로(최대화 창·대화창은 바닥 구간 아님)');
    ok(N.full === true, '전체 화면 프로그램 위면 시킨 동작이 없어도 한쪽 끝만 남김');

    // ---- 3. 남은 시간 표시·멈추기
    const L = await pg.evaluate(() => [petTest.leftText(2530), petTest.leftText(3730), petTest.leftText(59), petTest.leftText(0)]);
    ok(L.join(' ') === '42:10 1:02:10 0:59 0:00', `남은 시간 글 — ${L.join(' · ')}`);
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.place(a, 700); T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: 0, since: s })); });
    await pg.waitForTimeout(300);
    const T0 = await pg.evaluate(() => petTest.petOf('a').tmr.hidden);
    ok(T0 === true, '끝 시각이 없는 동작은 표시 없음');
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.setGoal(a, null); T.place(a, 700); T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + 2530, since: s })); });
    await pg.waitForTimeout(400);
    const T1 = await pg.evaluate(() => { const a = petTest.petOf('a'), r = a.tmr.getBoundingClientRect(), pr = a.body.getBoundingClientRect(); return { hidden: a.tmr.hidden, t: a.tmrT.textContent, title: a.tmr.title, h: r.height, bottom: r.bottom, pb: pr.bottom, side: r.left > pr.right - 20 || r.right < pr.left + 20 }; });
    await pg.waitForTimeout(2100);
    const T2 = await pg.evaluate(() => petTest.petOf('a').tmrT.textContent);
    ok(!T1.hidden && /^42:(10|09|08)$/.test(T1.t) && T2 !== T1.t, `펫 옆 표시 ${T1.t} → 2초 뒤 ${T2} (1초마다 줄어듦)`);
    ok(T1.title === '누르면 멈춰요' && T1.side && Math.abs(T1.bottom - T1.pb) < 30, `아이콘 자리(펫 옆 바닥) · 도움말 "${T1.title}" · 높이 ${Math.round(T1.h)}px`);
    await shot('3-남은시간');
    await pg.evaluate(() => petTest.petOf('a').tmr.click());
    await pg.waitForTimeout(500);
    const T3 = await pg.evaluate(() => { const a = petTest.petOf('a'); return { goal: a.goal, hidden: a.tmr.hidden, bubble: a.bubbleOn ? a.bubble.textContent.trim() : '', sent: window.sent.filter(m => m.cmd === 'order_stop').map(m => m.pet) }; });
    ok(!T3.goal && T3.hidden && T3.bubble === '그만 뛸게요' && T3.sent.join() === 'a', `표시를 누르면 멈춤 — 동작 ${T3.goal ? '그대로' : '거둠'} · 표시 ${T3.hidden ? '사라짐' : '남음'} · "${T3.bubble}" · 앱에 ${T3.sent.join() || '안 보냄'}`);
    await shot('4-눌러멈춤');
    // 끝 시각이 지나면 표시가 사라짐
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.setGoal(a, T.okGoal({ act: 'walk', area: 'all', until: s + 2, since: s })); });
    await pg.waitForTimeout(3500);
    ok(await pg.evaluate(() => petTest.petOf('a').tmr.hidden), '끝 시각이 지나면 표시가 사라짐');

    // ---- 4. 날기: 목표 자리·나는 길이 앞 창 밖
    await init([{ id: 'a', name: '루키', character: 'rooki' }]);
    const win = [700, 150, 900, 800];
    await world([['np', ...win, 1]]);
    const F0 = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a');
      T.place(a, 200); clearTimeout(a.ov.t);
      const okFly = T.soar(a);
      return { okFly, tx: a.ov.fly && a.ov.fly.tx, ban: T.flyBan(a) };
    });
    ok(F0.okFly && F0.tx <= F0.ban.a, `날 목표 자리가 앞 창 밖 — 목표 ${Math.round(F0.tx)} (창 구간 ${Math.round(F0.ban.a)}~${Math.round(F0.ban.b)})`);
    let maxX = 0;
    for (let i = 0; i < 24; i++) { await pg.waitForTimeout(250); const x = await pg.evaluate(() => petTest.curX(petTest.petOf('a'))); maxX = Math.max(maxX, x); if (i === 6) await shot('5-날기-창밖'); }
    ok(maxX <= F0.ban.a + 1, `나는 동안 창 앞으로 안 들어감(가장 오른쪽 ${Math.round(maxX)} · 창 구간 시작 ${Math.round(F0.ban.a)})`);
    // 맡긴 날기(keep): 창 밖 지금 쪽 안에서만 오감
    await pg.waitForFunction(() => petTest.petOf('a').ov.act !== 'fly', null, { timeout: 30000 }).catch(() => {});
    await world([['np', 300, 150, 700, 800, 1]]); // 창 오른쪽에 날 자리가 넉넉하게
    const ban2 = await pg.evaluate(() => petTest.flyBan(petTest.petOf('a')));
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.place(a, 1750); a.ov.ledge = null; T.setGoal(a, T.okGoal({ act: 'fly', area: 'all', until: s + 60, since: s })); clearTimeout(a.ov.t); T.act(a); });
    let minX = 1e9; const acts = [];
    for (let i = 0; i < 32; i++) { await pg.waitForTimeout(250); const r = await pg.evaluate(() => { const a = petTest.petOf('a'); return { x: petTest.curX(a), act: a.ov.act }; }); acts.push(r.act); minX = Math.min(minX, r.x); }
    ok(acts.includes('fly') && minX >= ban2.b - 1, `맡긴 날기도 창 오른쪽 밖에서만 오감(가장 왼쪽 ${Math.round(minX)} · 창 끝 ${Math.round(ban2.b)})`);
    // 날다가 창이 펫 쪽으로 옮겨 옴 → 가까운 바깥으로 비켜 남
    await world([['np', 1300, 100, 500, 900, 1]]);
    await pg.waitForTimeout(3000);
    const F2 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), b = T.flyBan(a), x = T.curX(a); return { x, a: b.a, b: b.b, act: a.ov.act }; });
    ok(F2.act === 'fly' && !(F2.x > F2.a + 2 && F2.x < F2.b - 2), `날다가 창이 옮겨 오면 창 밖으로 비킴 — 자리 ${Math.round(F2.x)} (창 구간 ${Math.round(F2.a)}~${Math.round(F2.b)} · ${F2.act})`);
    // 창 옆에 비켜 선(바닥 구간 끝) 펫도 뜰 수 있음 — 바닥 구간과 날기 구간 끝이 같음(가상 PC 에서 창 옆 펫이 못 뜨던 것)
    await world([['np', 0, 300, 640, 700, 1]]);
    const F4 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.setGoal(a, null); if (a.ov.fly) { a.ov.fly.keep = false; } T.place(a, 1000); a.ov.ledge = null;
      T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + 60, since: s })); const sp = T.spans(a)[0]; T.setGoal(a, null); T.place(a, sp.b); a.ov.ledge = null; return { side: T.flySide(a, sp.b), soar: T.soar(a), b: sp.b }; });
    ok(F4.side && F4.soar, `창 옆(바닥 구간 끝 ${F4.b})에 선 펫도 창 밖 쪽으로 날아오름 — soar ${F4.soar}`);
    // 전체 화면(가로를 다 덮는 창)이면 날지 않음
    await world([['game', 0, 0, W, H, 1]], { full: true });
    const F3 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); T.setGoal(a, null); T.place(a, 400); return T.soar(a); });
    ok(F3 === false, `가로를 다 덮는 창(게임 전체 화면)이면 가로질러 날지 않음 — soar ${F3}`);
    ok(!errs.length, `페이지 오류 없음${errs.length ? ': ' + errs.join(' / ') : ''}`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
