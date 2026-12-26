'use strict';
// 0.9.73 펫 화면 시험 — 화면 없는 크롬에서 ui/pet.html 실제 코드로(화면에 펫을 띄우지 않음).
// 쓰는 법: node scripts/test/goal.js [사진 폴더]   (PW=<playwright 폴더>)
// 보는 것:
//  1. 날기 두 마리: 셋이 다 날려 해도 둘만 뜸(셋째는 못 남) · 말로 "날아"를 맡긴 펫은 자리를 얻고 먼저 날던 펫 하나가 내려옴
//  2. 날기 길: 스스로 날 때 이웃 칸 사이 방향 바뀜이 작음(곧은 줄·갑자기 꺾임 없음) · 몸 기울기 8도 안
//  3. 평소 싸움: 게임 모드가 아니어도 가까운 둘이 짧게 한 판(부딪히기·한 대씩·점프) → 승패·화해 → 끝나면 둘 다 표가 떨어지고 평소대로 · 멀면 안 붙음
//  4. 말로 맡긴 펫은 저절로 겨루지 않음 · 맡긴 달리기는 그 자리(왼쪽 1/3) 안을 빠르게 오감 · 거두면(done) 한마디 하고 평소대로
//  5. 감정 기호: 좋아함 → 하트 몇 개 · 잠 → Zzz 천천히 되풀이 · 보는 쪽으로 · 크기는 펫 크기 따라 · 일하기 여러 가지(work 와 x-work-* 번갈아)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/goal-shots'));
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
    if (!fs.existsSync(f) && /move-(fly|fall|land|jump|x-work-\w+)\.png$/.test(f)) f = f.replace(/move-[\w-]+\.png$/, 'move-walk.png'); // 기본 펫엔 날기 그림이 없음 — 시험에선 걷기 그림을 날기 그림 자리로
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });
  try {
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'fly', 'fall', 'land', 'jump'];
    const init = async (pets, xs, extra = {}) => {
      await pg.evaluate(([pets, MOVES, extra]) => {
        window.pet.on(Object.assign({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true,
          moves: { rooki: MOVES, nyangky: MOVES, mungky: MOVES }, ext: 'png', pets, spots: {} }, extra));
        window.pet.on({ type: 'conn', connected: true, checking: false });
      }, [pets, MOVES, extra]);
      await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
      await pg.evaluate(xs => { const T = petTest; T.all().forEach((p, i) => { T.place(p, xs[i]); clearTimeout(p.ov.t); p.busy = false; p.soarNext = 1; }); clearTimeout(T.fg.near); }, xs);
      await pg.waitForTimeout(300);
    };
    const three = [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }, { id: 'c', name: '멍키', character: 'mungky' }];

    // ---- 1. 날기 두 마리
    await init(three, [300, 900, 1500]);
    const s1 = await pg.evaluate(() => { const T = petTest, [a, b, c] = T.all(); return [T.soar(a), T.soar(b), T.soar(c), T.flyingNow(null).map(p => p.id)]; });
    ok(s1[0] && s1[1] && !s1[2] && s1[3].length === 2, `셋이 날려 해도 둘만 뜸(${s1.slice(0, 3).join('·')}, 나는 펫 ${s1[3].join('·')})`);
    await pg.waitForTimeout(400);
    const s2 = await pg.evaluate(() => {
      const T = petTest, c = T.petOf('c');
      T.setGoal(c, T.okGoal({ act: 'fly', area: 'all', until: 0, since: Math.floor(Date.now() / 1000) }));
      clearTimeout(c.ov.t);
      const flew = T.soar(c, { keep: true });
      const down = T.all().filter(p => p !== c && p.ov.fly && p.ov.fly.ph === 'down').map(p => p.id);
      return { flew, down, up: T.flyingNow(null).map(p => p.id) };
    });
    ok(s2.flew && s2.down.length === 1 && s2.up.length === 2 && s2.up.includes('c'), `말로 "날아"를 맡긴 멍키가 뜨고 먼저 날던 ${s2.down.join('')} 가 내려옴(하늘엔 ${s2.up.join('·')})`);
    await pg.screenshot({ path: path.join(OUT, '1-날기두마리.png') });
    const s3 = await pg.evaluate(() => { const T = petTest, x = T.all().find(p => !p.ov.fly); if (!x) return null; x.goal = null; return T.soar(x); });
    ok(s3 === false || s3 === null, '하늘에 둘(맡긴 펫 포함)이면 맡기지 않은 펫은 못 뜸');

    // ---- 2. 날기 길이 부드러운지
    await init([{ id: 'a', name: '루키', character: 'rooki' }], [400]);
    const path1 = await pg.evaluate(async () => {
      const T = petTest, p = T.all()[0], pts = [], tilt = [];
      T.soar(p);
      const t0 = performance.now();
      await new Promise(done => { const tick = () => { if (p.ov.act === 'fly') { pts.push([p.ov.x, T.curTop(p)]); tilt.push(Math.abs(parseFloat(p.body.style.rotate) || 0)); } if (p.ov.act !== 'fly' || performance.now() - t0 > 9000) return done(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
      // 지나간 길을 10점마다 끊은 토막의 방향 — 이웃 토막 사이 각도(화면 점은 정수라 느릴 때 1점 반올림이 꺾임처럼 보이지 않게 거리로 끊음)
      let max = 0, n = 0;
      const seg = [];
      let last = pts[0];
      for (const q of pts) { const dx = q[0] - last[0], dy = q[1] - last[1]; if (Math.hypot(dx, dy) >= 10) { seg.push(Math.atan2(dy, dx)); last = q; } }
      for (let i = 1; i < seg.length; i++) { let d = Math.abs(seg[i] - seg[i - 1]); if (d > Math.PI) d = 2 * Math.PI - d; max = Math.max(max, d * 180 / Math.PI); n++; }
      return { max, n, frames: pts.length, tilt: Math.max(...tilt, 0), landed: p.ov.act !== 'fly' };
    });
    ok(path1.n > 20 && path1.max < 25, `날기 길 이웃 방향 바뀜 최대 ${path1.max.toFixed(1)}°(25° 안, ${path1.n}곳·${path1.frames}칸)`);
    ok(path1.tilt <= 8.01 && path1.tilt > 0.5, `오르내릴 때 몸 기울기 최대 ${path1.tilt.toFixed(1)}°(8° 안)`);

    // ---- 2b. 동작마다 보는 쪽(묶음 view): 앞모습 날기는 왼쪽으로 가도 안 뒤집고, 옆모습 날기는 뒤집음, 적히지 않으면 예전처럼 뒤집음
    const flipOf = async (views) => {
      await init([{ id: 'a', name: '루키', character: 'rooki' }], [900], { views });
      return pg.evaluate(async () => { const T = petTest, p = T.all()[0]; const sr = T.soar(p); await new Promise(r => setTimeout(r, 600)); /* 뛰어올라 뜬 뒤 날기 그림 */ p.root.dataset.face = 'left'; T.render(p); const a = p.root.querySelector('.art, .vid'), r = { art: p.root.dataset.art, view: p.root.dataset.view || '', scale: getComputedStyle(a).scale, face: p.root.dataset.face, sr, act: p.ov.act, fl: p.flash && p.flash.mood }; cancelAnimationFrame(p.flyRaf); return r; });
    };
    const vf = await flipOf({ rooki: { fly: 'front' } }), vs = await flipOf({ rooki: { fly: 'side' } }), vn = await flipOf({});
    ok(vf.view === 'front' && vf.scale === 'none', `앞모습 날기 + 왼쪽 → 안 뒤집음(${vf.scale})`);
    ok(vs.view === 'side' && /^-1/.test(vs.scale), `옆모습 날기 + 왼쪽 → 뒤집음(${vs.scale})`);
    ok(!vn.view && /^-1/.test(vn.scale), `보는 쪽이 안 적힌 예전 펫 날기 + 왼쪽 → 예전처럼 뒤집음(${vn.scale})`);

    // ---- 3. 평소 싸움(게임 모드 아님) — 가까운 둘
    await init([{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }], [700, 900]);
    await pg.evaluate(() => { petTest.fg.k = 0.5; });
    await pg.waitForFunction(() => petTest.all().every(p => petTest.fightable(p, true)), null, { timeout: 8000 });
    const f1 = await pg.evaluate(() => { const f = petTest.fightNear(true); window.__f = f; return f ? { short: f.short, game: !!petTest.gm.pet } : null; });
    ok(f1 && f1.short && !f1.game, '게임 모드가 아니어도 가까운 둘이 짧은 한 판을 시작');
    await pg.waitForFunction(() => window.__f && window.__f.phase === 'brawl', null, { timeout: 15000 });
    await pg.waitForTimeout(500);
    await pg.screenshot({ path: path.join(OUT, '2-평소싸움.png') });
    await pg.waitForFunction(() => !petTest.fg.cur, null, { timeout: 40000 });
    const f2 = await pg.evaluate(() => ({ log: window.__f.log, plan: window.__f.plan, a: petTest.petOf('a').fight, b: petTest.petOf('b').fight, near: !!petTest.fg.near }));
    ok(f2.plan.length === 4 && f2.log.includes('result') && f2.log.includes('makeup') && f2.log[f2.log.length - 1] === 'done', `짧은 몸싸움 ${f2.plan.join('·')} → ${f2.log.join(' → ')}`);
    ok(!f2.a && !f2.b && f2.near, '끝나면 둘 다 평소대로, 다음 평소 싸움 타이머가 잡힘');
    await pg.evaluate(() => { const T = petTest; T.fg.k = 1; clearTimeout(T.fg.near); T.place(T.petOf('b'), 1700); });
    await pg.waitForFunction(() => petTest.all().every(p => petTest.fightable(p, true)), null, { timeout: 12000 });
    ok(await pg.evaluate(() => !petTest.fightNearPair()), '멀리 떨어진 둘은 안 붙음');

    // ---- 4. 말로 맡긴 펫
    await pg.evaluate(() => { const T = petTest; T.place(T.petOf('b'), 900); });
    await pg.waitForFunction(() => petTest.all().every(p => petTest.fightable(p, true)), null, { timeout: 12000 });
    const g1 = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a');
      T.setGoal(a, T.okGoal({ act: 'run', area: 'left', until: Math.floor(Date.now() / 1000) + 600, since: Math.floor(Date.now() / 1000) }));
      clearTimeout(a.ov.t);
      const pair = T.fightNearPair();
      T.act(a);
      const [lo, hi] = T.goalRange(a);
      return { pair: !!pair, act: a.ov.act, to: a.ov.x1, lo, hi, w: innerWidth };
    });
    ok(!g1.pair, '달리기를 맡긴 루키는 가까이 있어도 저절로 안 겨룸');
    ok(g1.act === 'walk' && g1.to >= g1.lo - 2 && g1.to <= g1.hi + 2 && g1.hi < g1.w / 2, `맡긴 달리기는 왼쪽 자리(${Math.round(g1.lo)}~${Math.round(g1.hi)}) 안으로 감 → ${Math.round(g1.to)}`);
    const g2 = await pg.evaluate(async () => {
      const T = petTest, a = T.petOf('a');
      T.setGoal(a, null, true);
      await new Promise(r => setTimeout(r, 300));
      return { goal: a.goal, bubble: a.bubbleOn ? a.bubble.textContent.trim() : '' };
    });
    ok(!g2.goal && /평소대로|다 했어요|끝/.test(g2.bubble), `때가 되어 거두면 한마디 — "${g2.bubble}"`);
    ok(await pg.evaluate(() => petTest.okGoal({ act: 'run', until: Math.floor(Date.now() / 1000) - 5 }) === null), '이미 지난 때의 움직임은 받지 않음(다시 켤 때)');

    // ---- 5. 감정 기호·일하기 여러 가지
    await init([{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }], [700, 1100],
      { moves: { rooki: [...MOVES, 'x-work-laptop', 'x-work-book'], nyangky: MOVES, mungky: MOVES } });
    const e1 = await pg.evaluate(async () => {
      const T = petTest, a = T.petOf('a'), b = T.petOf('b');
      a.root.dataset.face = 'left';
      T.flash(a, 'love', 1800); // 루키는 좋아함 그림이 없어 대신 그림(기쁨) — 그래도 하트
      clearTimeout(b.ov.t); b.ov.act = 'rest'; T.render(b);
      await new Promise(r => setTimeout(r, 450));
      const hs = [...a.root.querySelectorAll('.emote.heart')], zs = [...b.root.querySelectorAll('.emote.zzz')];
      const left = hs.length && hs.every(h => parseFloat(h.style.left) < T.szOf(a) / 2 + 1);
      const fs = hs.map(h => parseFloat(h.style.fontSize));
      return { art: a.root.dataset.art, hearts: hs.length, zzz: zs.length, left, fs, sz: T.szOf(a) };
    });
    await pg.screenshot({ path: path.join(OUT, '3-감정기호.png'), clip: { x: 500, y: 0, width: 900, height: H } });
    ok(e1.hearts >= 3, `좋아함 → 하트 ${e1.hearts}개(그림은 ${e1.art})`);
    ok(e1.zzz >= 1, `잠 → Zzz ${e1.zzz}개`);
    ok(e1.left, '왼쪽을 볼 땐 기호도 왼쪽으로');
    ok(e1.fs.every(v => v >= 10 && v <= 24), `기호 크기 ${e1.fs.join('·')}px(펫 ${e1.sz}px 따라, 24px 안)`);
    await pg.waitForTimeout(2900);
    const e2 = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), b = T.petOf('b'); return { zzz: b.root.querySelectorAll('.emote.zzz').length, hearts: a.root.querySelectorAll('.emote.heart').length, emo: b.emoNow }; });
    ok(e2.zzz >= 1 && e2.emo === 'sleep', `자는 동안 Zzz 가 천천히 되풀이(${e2.zzz}개 떠 있음)`);
    ok(e2.hearts === 0, '하트는 한 번 떠오르고 사라짐(되풀이 안 함)');
    const e3 = await pg.evaluate(() => { const T = petTest, b = T.petOf('b'); b.ov.act = 'stand'; T.render(b); return { emo: b.emoNow }; });
    ok(e3.emo === '', '깨면 Zzz 멈춤');
    const w = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), b = T.petOf('b'), now = Date.now(), S = T.WORK_SWAP;
      a.busyAt = now; b.busyAt = now;
      const seq = [0, 1, 2, 3, 4].map(i => T.workArt(a, now + i * S + 50));
      clearTimeout(a.workT); a.workT = 0;
      const plain = [0, 1, 2].map(i => T.workArt(b, now + i * S + 50));
      return { seq, plain };
    });
    ok(w.seq[0] === 'work' && w.seq[2] === 'work' && w.seq[4] === 'work' && /^x-work-/.test(w.seq[1]) && /^x-work-/.test(w.seq[3]) && w.seq[1] !== w.seq[3], `일하기 여러 가지 차례 ${w.seq.join(' → ')}`);
    ok(w.plain.every(f => f === 'work'), '더한 일하기가 없는 펫은 예전처럼 일하기만');
    ok(!errs.length, `페이지 오류 없음${errs.length ? ': ' + errs.join(' / ') : ''}`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
