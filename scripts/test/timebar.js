'use strict';
// 0.9.75 타임바 달리기 시험 — 화면 없는 크롬에서 ui/pet.html 실제 코드로(화면에 펫을 띄우지 않음).
// 쓰는 법: node scripts/test/timebar.js [사진 폴더]   (PW=<playwright 폴더>)
// 보는 것: 자리 계산(시작 0%·반 50%·끝 100%·오른→왼 반대·같은 값이면 같은 자리) · 14초 타임바를 실제로 돌려 처음→가운데→끝(되돌아감 없음) ·
//  끝 때에 앱이 보낸 마무리(끝 자리·말풍선) · 끌어 놓으면 지금 시각의 자리로 돌아감 · 다시 켜도(init) 지금 시각의 자리
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/timebar-shots'));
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
    const f = path.join(ROOT, decodeURIComponent(u.pathname));
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });
  const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep'];
  const init = async pets => {
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    await pg.evaluate(([pets, MOVES]) => {
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true, moves: { rooki: MOVES }, ext: 'png', pets, spots: {} });
      window.pet.on({ type: 'conn', connected: true, checking: false });
    }, [pets, MOVES]);
    await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
  };
  const shot = n => pg.screenshot({ path: path.join(OUT, n + '.png') });
  try {
    // ---- 1. 자리 계산
    await init([{ id: 'a', name: '루키', character: 'rooki' }]);
    const A = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), lo = T.loX(a), hi = T.hiX(a), g = { bar: 'lr', since: 1000, until: 4600 }, r = { bar: 'rl', since: 1000, until: 4600 };
      const now = Math.floor(Date.now() / 1000), mk = act => T.okGoal({ act, area: 'all', since: now, until: now + 60, bar: 'lr' });
      return { lo, hi, x0: T.barX(a, g, 1000e3), xm: T.barX(a, g, 2800e3), x1: T.barX(a, g, 4600e3), again: T.barX(a, g, 2800e3), early: T.barX(a, g, 0), late: T.barX(a, g, 9999e3),
        r0: T.barX(a, r, 1000e3), rm: T.barX(a, r, 2800e3), r1: T.barX(a, r, 4600e3), run: mk('run'), fly: mk('fly') };
    });
    ok(A.x0 === A.lo && Math.abs(A.xm - (A.lo + A.hi) / 2) < 0.5 && A.x1 === A.hi, `왼→오: 시작 0%=${Math.round(A.x0)} · 반 50%=${Math.round(A.xm)} · 끝 100%=${Math.round(A.x1)} (왼쪽 끝 ${A.lo} · 오른쪽 끝 ${A.hi})`);
    ok(A.r0 === A.hi && Math.abs(A.rm - (A.lo + A.hi) / 2) < 0.5 && A.r1 === A.lo, `오→왼: 시작 ${Math.round(A.r0)} · 반 ${Math.round(A.rm)} · 끝 ${Math.round(A.r1)}`);
    ok(A.again === A.xm && A.early === A.lo && A.late === A.hi, '같은 때면 늘 같은 자리(다시 켜도 같음) · 시작 전은 시작 자리 · 끝 뒤는 끝 자리');
    ok(A.run && A.run.bar === 'lr' && A.run.area === 'all' && A.fly && A.fly.bar === '', '달리기·걷기만 타임바(날기는 아님)');

    // ---- 2. 14초 타임바를 실제로 돌림
    const SEC = 14;
    await pg.evaluate(SEC => {
      const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000);
      T.place(a, 900); clearTimeout(a.ov.t);
      T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + SEC, since: s, bar: 'lr' }));
    }, SEC);
    const trace = [];
    for (let i = 0; i < 29; i++) {
      await pg.waitForTimeout(500);
      const r = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), g = a.goal; return g ? { x: T.curX(a), want: T.barX(a, g, Date.now()), act: a.ov.act, e: Date.now() / 1000 - g.since } : null; });
      if (r) trace.push(r);
      if (i === 2) await shot('1-처음'); // 약 1.5초
      if (i === 13) await shot('2-가운데'); // 약 7초
    }
    const tr = trace.filter(r => r.e > 1.5 && r.e < SEC - 1);
    ok(tr.length > 15 && tr.every(r => Math.abs(r.x - r.want) < 70), `달리는 내내 그 시각의 자리와 70px 안(가장 큰 차이 ${Math.round(Math.max(...tr.map(r => Math.abs(r.x - r.want))))}px)`);
    let back = 0; for (let i = 1; i < trace.length; i++) if (trace[i].x < trace[i - 1].x - 2) back++;
    ok(back === 0, `되돌아가지 않음(오른쪽으로만 — 뒷걸음 ${back}번)`);
    ok(trace[0].x < A.lo + 0.2 * (A.hi - A.lo) && trace.at(-1).x > A.hi - 0.15 * (A.hi - A.lo), `처음 ${Math.round(trace[0].x)} → 끝 ${Math.round(trace.at(-1).x)} (왼쪽 끝 ${A.lo} · 오른쪽 끝 ${A.hi})`);
    ok(trace.every(r => r.act === 'walk'), '내내 달리기(걷기 그림) 동작을 하며 나아감');
    // 끝 때: 앱이 마무리를 보냄
    await pg.evaluate(() => window.pet.on({ type: 'order', pet: 'a', order: null, done: true, bar: 'lr', say: '14초 다 달렸어요!' }));
    await pg.waitForTimeout(500);
    const E = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { goal: a.goal, x: T.curX(a), hi: T.hiX(a), bubble: a.bubbleOn ? a.bubble.textContent.trim() : '', face: a.root.dataset.face, act: a.ov.act }; });
    ok(!E.goal && Math.abs(E.x - E.hi) <= 20 && E.act === 'stand', `끝 자리(오른쪽 끝 ${E.hi})에 서서 마무리 — 자리 ${Math.round(E.x)}`); // 기뻐하는 그림이 더 넓으면 끝이 그만큼 안쪽
    ok(E.bubble === '14초 다 달렸어요!', `말풍선 "${E.bubble}"`);
    await shot('3-끝');

    // ---- 3. 끌어 놓으면 지금 시각의 자리로 돌아감(오른→왼, 걷기 — 40초)
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000);
      T.setGoal(a, null); T.place(a, 900); clearTimeout(a.ov.t);
      T.setGoal(a, T.okGoal({ act: 'walk', area: 'all', until: s + 40, since: s, bar: 'rl' }));
    });
    await pg.waitForTimeout(3000);
    const D0 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), want: T.barX(a, a.goal, Date.now()), face: a.root.dataset.face }; });
    ok(D0.face === 'left' && Math.abs(D0.x - D0.want) < 70, `오른쪽 → 왼쪽 걷기: 왼쪽을 보며 ${Math.round(D0.x)} (지금 시각의 자리 ${Math.round(D0.want)})`);
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); T.halt(a, true); T.place(a, T.loX(a)); clearTimeout(a.ov.t); T.act(a); }); // 사람이 끌어 맨 왼쪽에 놓음
    await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return a.goal && Math.abs(T.curX(a) - T.barX(a, a.goal, Date.now())) < 90; }, null, { timeout: 20000 }).catch(() => {});
    const D1 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), want: T.barX(a, a.goal, Date.now()) }; });
    ok(Math.abs(D1.x - D1.want) < 90, `끌어 놓은 뒤 빨리 달려 지금 시각의 자리로 돌아와 이어 감 — ${Math.round(D1.x)} (자리 ${Math.round(D1.want)})`);
    await pg.evaluate(() => petTest.setGoal(petTest.petOf('a'), null));

    // ---- 5. 방해(타이핑): 달리다 비킴 → 방해가 없어지면 지금 시각의 자리로 돌아와 이어 감
    const keep = zones => pg.evaluate(zones => window.pet.on({ type: 'keep', zones }), zones);
    const inside = () => pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), act: a.ov.act, inn: T.spans(a).some(s => s.a < T.curX(a) && T.curX(a) < s.b), want: a.goal ? T.barX(a, a.goal, Date.now()) : null }; });
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000);
      T.setGoal(a, null); T.place(a, 900); clearTimeout(a.ov.t);
      T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + 30, since: s, bar: 'lr' }));
    });
    await pg.waitForTimeout(4000);
    const X0 = await inside();
    const H = H0 => [[Math.round(X0.x - 40), 1080 - 120, 300, 120, true]];
    await keep(H());                                   // 펫 앞에서 사람이 타이핑 시작
    await pg.waitForTimeout(2500);
    const X1 = await inside();
    ok(!X1.inn && X1.act !== 'hop', `타이핑 자리가 덮자 펫이 비킴(안에 없음, 자리 ${Math.round(X1.x)})`);
    await pg.waitForTimeout(3000);
    const X2 = await inside();
    ok(!X2.inn && Math.abs(X2.x - X1.x) < 400 && (X2.x < X0.x - 100 || X2.x > X0.x + 340), `방해가 있는 동안 그 자리로 들어가지 않음(${Math.round(X2.x)} · 바 자리 ${Math.round(X2.want)}) — 시간은 계속 흐름`);
    await shot('5-비킴');
    await keep([]);                                    // 타이핑 멈춤
    await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return a.goal && Math.abs(T.curX(a) - T.barX(a, a.goal, Date.now())) < 90; }, null, { timeout: 15000 }).catch(() => {});
    const X3 = await inside();
    ok(Math.abs(X3.x - X3.want) < 90, `방해가 없어지자 지금 시각의 자리로 돌아와 이어 감 — ${Math.round(X3.x)} (자리 ${Math.round(X3.want)})`);
    await shot('6-돌아옴');
    await pg.evaluate(() => petTest.setGoal(petTest.petOf('a'), null));

    // 비켜 있는 동안 끝 시각이 지나면: 방해가 풀린 뒤 끝 자리로 돌아와 마무리
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000);
      T.place(a, 900); clearTimeout(a.ov.t);
      T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + 16, since: s, bar: 'lr' }));
    });
    const hiX = await pg.evaluate(() => petTest.hiX(petTest.petOf('a')));
    await keep([[hiX - 500, 1080 - 120, 700, 120, true]]); // 끝 자리를 덮는 타이핑
    await pg.waitForTimeout(16600);
    await pg.evaluate(() => window.pet.on({ type: 'order', pet: 'a', order: null, done: true, bar: 'lr', say: '16초 다 달렸어요!' }));
    await pg.waitForTimeout(600);
    const Y1 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), inn: T.spans(a).some(s => s.a < T.curX(a) && T.curX(a) < s.b), bubble: a.bubbleOn ? a.bubble.textContent.trim() : '', hi: T.hiX(a) }; });
    ok(!Y1.inn && Y1.x < Y1.hi - 300 && Y1.bubble === '16초 다 달렸어요!', `끝 자리가 막혀 있으면 막힌 앞에서 마무리(자리 ${Math.round(Y1.x)} · 끝 ${Y1.hi}) — "${Y1.bubble}"`);
    await pg.evaluate(() => petTest.setGoal(petTest.petOf('a'), null));
    // 막힌 채 끝났다가 방해가 풀린 뒤에 끝난 경우: 달려서 끝 자리로 돌아와 마무리
    await keep([]);
    await pg.waitForTimeout(3600); // 앞 기뻐하기(3.2초)가 끝난 뒤
    await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); clearTimeout(a.flashT); a.flash = null; T.place(a, 300); clearTimeout(a.ov.t); });
    await pg.evaluate(() => window.pet.on({ type: 'order', pet: 'a', order: null, done: true, bar: 'lr', say: '끝났어요!' }));
    await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return a.bubbleOn && a.bubble.textContent.trim() === '끝났어요!'; }, null, { timeout: 16000 }).catch(() => {});
    const Y2 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return { x: T.curX(a), hi: T.hiX(a), bubble: a.bubbleOn ? a.bubble.textContent.trim() : '' }; });
    ok(Math.abs(Y2.x - Y2.hi) <= 20 && Y2.bubble === '끝났어요!', `끝 시각에 멀리 있었으면 달려서 끝 자리로 돌아와 마무리(자리 ${Math.round(Y2.x)} · 끝 ${Y2.hi})`);

    // ---- 4. 앱을 다시 켜도(init 에 맡긴 움직임이 실려 옴) 지금 시각의 자리
    const s0 = Math.floor(Date.now() / 1000);
    await init([{ id: 'a', name: '루키', character: 'rooki', order: { act: 'run', area: 'all', since: s0 - 30, until: s0 + 30, bar: 'lr' } }]);
    await pg.waitForTimeout(3000);
    const R = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); return a.goal ? { x: T.curX(a), want: T.barX(a, a.goal, Date.now()), lo: T.loX(a), hi: T.hiX(a) } : null; });
    ok(R && Math.abs(R.x - R.want) < 100 && R.x > R.lo + 0.3 * (R.hi - R.lo), `다시 켠 뒤에도 이어 감 — ${R && Math.round(R.x)} (자리 ${R && Math.round(R.want)})`);
    await shot('4-다시켠뒤');
    // 창 위(발판)에 올라가 있어도 달리기 중이면 내려와 이어 달림(창 위에서 쉬며 자지 않음)
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), x = T.curX(a) - 200;
      window.pet.on({ type: 'world', wins: [['w1', x, 600, 500, 400, 0]], icons: [] });
      if (a.ov.act === 'walk') T.halt(a, true);
      clearTimeout(a.ov.t);
      a.ov.ledge = { kind: 'win', id: 'w1', y: 600, x0: x, x1: x + 500, z: 0 };
      T.act(a);
    });
    await pg.waitForTimeout(2500);
    const L = await pg.evaluate(() => { const a = petTest.petOf('a'); return { ledge: !!a.ov.ledge, act: a.ov.act }; });
    ok(!L.ledge, `달리기 중 창 위에 있으면 내려옴(발판 ${L.ledge ? '그대로' : '벗어남'} · ${L.act})`);
    ok(!errs.length, `페이지 오류 없음${errs.length ? ': ' + errs.join(' / ') : ''}`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
