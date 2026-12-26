'use strict';
// 걷는 빠르기 시험 — 화면 없는 크롬에서 ui/pet.html 실제 코드로(화면에 펫을 띄우지 않음).
// 쓰는 법: node scripts/test/walk-pace.js   (PW=<playwright 폴더> · UI=<다른 pet.html — 예전 판과 견줄 때>)
// 보는 것:
//  1. 발이 느린 펫은 걷기 그림을 먼저 빨리 돌리고(1.5배까지) 모자란 만큼만 천천히(45px/초까지) — 펫 크기를 따라감 · 못 잰 펫은 64px/초·1배 · 아래위 끝
//     그림을 도는 세 갈래(<img> · 캔버스 · 영상)가 모두 같은 배수로 돎
//  2. 쫓기 같은 빠른 걸음은 그대로(다리는 제 걸음보다 느려지지 않음) · 맞춘 걸음은 빠른 걸음으로 치지 않음
//  3. 말로 시킨 달리기(타임바)는 맞춘 빠르기와 상관없이 끝 때에 끝에 닿음
//  4. 같이 걷기: 빠르기가 다른 둘이 나란히(사이가 그대로) · 빠른 쪽은 다리도 늦춤 · 만나러 가기: 앞에 서서 만남 · 겨루기 화해: 둘 다 닿은 뒤 다음 차례
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..');
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
// 앱이 화면에 넘기는 기본 펫의 발 빠르기(pack.rs builtin_pace)
const rs = fs.readFileSync(path.join(ROOT, 'src/pack.rs'), 'utf8');
const PACE = Object.fromEntries([...rs.slice(rs.indexOf('fn builtin_pace')).slice(0, 400).matchAll(/"(\w+)" => ([\d.]+)/g)].map(m => [m[1], Number(m[2])]));
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const open = async () => {
    const ctx = await b.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url());
      if (u.host !== 'pet.test') return r.abort();
      let f = path.join(ROOT, decodeURIComponent(u.pathname));
      if (u.pathname === '/ui/pet.html' && process.env.UI) f = path.resolve(process.env.UI);
      if ((!f.startsWith(ROOT) && !process.env.UI) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    const pg = await ctx.newPage();
    pg.on('pageerror', e => ok(false, `화면 오류: ${e.message}`));
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    return pg;
  };
  const init = async (pg, pets, xs, paces, way = {}) => { // way: 그림을 도는 갈래 — 없으면 <img>, { canvas: true } 캔버스, { ext: 'webm', os: 'windows' } 영상
    await pg.evaluate(([pets, paces, way]) => {
      const M = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep'];
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true, moves: { rooki: M, nyangky: M, mungky: M }, ext: 'png', pets, spots: {}, paces, ...way });
      window.pet.on({ type: 'conn', connected: true, checking: false });
    }, [pets, paces, way]);
    await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
    await pg.evaluate(xs => { const T = petTest; T.all().forEach((p, i) => { T.place(p, xs[i]); clearTimeout(p.ov.t); p.soarNext = 1; }); clearTimeout(T.fg.near); }, xs);
    await pg.waitForTimeout(200);
  };
  const three = (size = 0) => [{ id: 'a', name: '루키', character: 'rooki', size }, { id: 'b', name: '냥키', character: 'nyangky', size }, { id: 'c', name: '멍키', character: 'mungky', size }];
  // 스스로 걷기(말로 시킨 걷기와 같은 길)로 걸을 때 화면에서 실제로 옮겨 간 빠르기
  const speeds = async pg => {
    await pg.evaluate(() => { const T = petTest; for (const p of T.all()) { T.stroll(p, p.ov.x + 260); } });
    await pg.waitForFunction(() => petTest.all().every(p => p.ov.act === 'walk' && performance.now() > p.ov.turnUntil + 50), null, { timeout: 5000 });
    const at = () => pg.evaluate(() => ({ t: performance.now(), x: petTest.all().map(p => p.root.getBoundingClientRect().x) }));
    const p0 = await at(); await pg.waitForTimeout(1500); const p1 = await at();
    const fast = await pg.evaluate(() => petTest.all().map(p => p.ov.fast));
    return { v: p1.x.map((x, i) => (x - p0.x[i]) / (p1.t - p0.t) * 1000), fast };
  };
  // 걷기 그림이 지금 몇 배로 도는지 — <img> 는 칸마다 머무는 시간을 본래 그림과 견줌
  const rates = pg => pg.evaluate(async () => {
    const loop = async u => { const v = new DataView(await (await fetch(u)).arrayBuffer()); let ms = 0; for (let i = 8; i + 12 <= v.byteLength; i += 12 + v.getUint32(i)) if (v.getUint32(i + 4) === 0x6663544c) ms += v.getUint16(i + 28) / (v.getUint16(i + 30) || 100); return ms; };
    return Promise.all(petTest.all().map(async p => {
      if (p.root.dataset.art !== 'walk') return -1;
      if (p.root.dataset.anim === 'video') return p.vids[p.vi].playbackRate;
      if (p.cvRun) return p.cvRun.rate || 1;
      return await loop(p.img.dataset.shown.split('#')[0]) / await loop(p.img.src);
    }));
  });
  const ART = { rooki: 1.04, nyangky: 0.95, mungky: 1 }; // 기본 펫 걷기 그림의 배율(ART_K.walk) — 그림은 1/배율 높이로 그려짐
  const foot = (ch, size) => PACE[ch] / ART[ch] * size;
  const CH = ['rooki', 'nyangky', 'mungky'];
  const legs = (ch, size) => Math.min(1.5, Math.max(1, Math.max(45, Math.min(64, foot(ch, size) * 1.5)) / foot(ch, size))); // 그림 배수
  const pace = (ch, size) => Math.min(80, Math.max(45, foot(ch, size) * legs(ch, size))); // 걷는 빠르기
  const near = (a, b, by) => Math.abs(a - b) <= by;

  await Promise.all([
    (async () => { // 1. 빠르기
      const pg = await open();
      await init(pg, three(), [200, 800, 1400], PACE);
      const s = await speeds(pg), r = await rates(pg);
      ok(s.v.every((v, i) => near(v, pace(CH[i], 96), 2)), `빠르기: ${CH.map((c, i) => `${c} ${s.v[i].toFixed(1)}(발 ${foot(c, 96).toFixed(1)})`).join(' · ')} — 45 아래로 안 내려감`);
      ok(r.every((v, i) => near(v, legs(CH[i], 96), 0.04)), `그림을 먼저 빨리 돌림(<img>): ${r.map(v => v.toFixed(2)).join(' · ')}배`);
      ok(s.fast.every(f => !f), '맞춘 걸음은 빠른 걸음으로 치지 않음');
      await init(pg, three(200), [200, 800, 1400], PACE);
      const s2 = await speeds(pg), r2 = await rates(pg);
      ok(s2.v.every((v, i) => near(v, pace(CH[i], 192), 3)) && r2.every((v, i) => near(v, legs(CH[i], 192), 0.04)), `펫을 두 배로 키우면 그림을 덜 빨리 돌려도 됨: ${s2.v.map((v, i) => `${v.toFixed(1)}·${r2[i].toFixed(2)}배`).join(' / ')}`);
      await init(pg, three(), [200, 800, 1400], { rooki: 5, nyangky: 0, mungky: 'x' });
      const s3 = await speeds(pg);
      ok(near(s3.v[0], 80, 3) && !s3.fast[0], `너무 빠른 값은 위 끝 80에서 멈춤(${s3.v[0].toFixed(1)})`);
      const r3 = await rates(pg);
      ok(near(s3.v[1], 64, 3) && near(s3.v[2], 64, 3) && r3.every(v => near(v, 1, 0.01)), `못 잰 펫은 64 · 1배(${s3.v[1].toFixed(1)} · ${s3.v[2].toFixed(1)}), 발이 빠른 펫도 1배`);
    })(),
    ...[['캔버스', { canvas: true }], ['영상', { ext: 'webm', os: 'windows' }]].map(async ([name, way]) => { // 1-2. 다른 두 갈래
      const pg = await open();
      await init(pg, three(), [200, 800, 1400], PACE, way);
      const s = await speeds(pg), r = await rates(pg);
      ok(s.v.every((v, i) => near(v, pace(CH[i], 96), 2)) && r.every((v, i) => near(v, legs(CH[i], 96), 0.01)), `${name}도 같은 빠르기·배수: ${s.v.map((v, i) => `${v.toFixed(1)}·${r[i].toFixed(2)}배`).join(' / ')}`);
      const c = await pg.evaluate(() => { const T = petTest; for (const p of T.all()) T.walk(p, p.ov.x - 300, 64 * 1.8); }).then(() => pg.waitForFunction(() => petTest.all().every(p => p.ov.act === 'walk' && performance.now() > p.ov.turnUntil + 50 && p.root.dataset.art === 'walk'), null, { timeout: 5000 })).then(() => rates(pg));
      ok(c.every((v, i) => v >= r[i] - 0.01 && v <= 1.71), `${name}: 쫓을 때 다리가 제 걸음보다 느려지지 않음(${c.map(v => v.toFixed(2)).join(' · ')}배)`);
    }),
    (async () => { // 2·3. 쫓기 · 타임바
      const pg = await open();
      await init(pg, three(), [200, 800, 1400], PACE);
      const c = await pg.evaluate(() => { const T = petTest, a = T.petOf('a'); T.walk(a, 600, 64 * 1.8); return { fast: a.ov.fast, v: Math.abs(a.ov.x1 - a.ov.x0) / a.ov.ms * 1000 }; });
      ok(c.fast && near(c.v, 115.2, 1), `쫓기는 그대로 115px/초 · 다리도 빨리(${c.v.toFixed(1)})`);
      await init(pg, three().slice(0, 1), [900], PACE);
      const SEC = 8;
      await pg.evaluate(SEC => { const T = petTest, a = T.petOf('a'), s = Math.floor(Date.now() / 1000); T.setGoal(a, T.okGoal({ act: 'run', area: 'all', until: s + SEC, since: s, bar: 'lr' })); }, SEC);
      const tr = [];
      for (let i = 0; i < 13; i++) { await pg.waitForTimeout(500); tr.push(await pg.evaluate(() => { const T = petTest, a = T.petOf('a'), g = a.goal; return { x: T.curX(a), want: T.barX(a, g, Date.now()), fast: a.ov.fast, end: a.ov.t0 + a.ov.ms - performance.now() - (g.until * 1000 - Date.now()), hi: T.hiX(a), x1: a.ov.x1 }; })); }
      const mid = tr.slice(4);
      ok(mid.every(r => Math.abs(r.x - r.want) < 70 && Math.abs(r.end) < 120 && r.x1 === r.hi && r.fast), `타임바 달리기: 내내 그 시각의 자리(차이 ${Math.max(...mid.map(r => Math.abs(r.x - r.want))).toFixed(0)}px 안) · 끝 때와 ${Math.max(...mid.map(r => Math.abs(r.end))).toFixed(0)}ms 안에 끝에 닿음`);
    })(),
    (async () => { // 4-1. 같이 걷기
      const pg = await open();
      await init(pg, [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'c', name: '멍키', character: 'mungky' }], [300, 390], { ...PACE, mungky: 0.6 });
      const started = await pg.evaluate(() => { const T = petTest; return T.walkWith(T.petOf('a'), T.petOf('c'), 1, 900); });
      await pg.waitForFunction(() => petTest.all().every(p => p.ov.act === 'walk' && performance.now() > p.ov.turnUntil + 50), null, { timeout: 8000 }).catch(() => {});
      const gap = [], r = await rates(pg);
      for (let i = 0; i < 6; i++) { gap.push(await pg.evaluate(() => { const T = petTest, [a, c] = T.all(); return { d: T.curX(c) - T.curX(a), both: a.ov.act === 'walk' && c.ov.act === 'walk' }; })); await pg.waitForTimeout(500); }
      const on = gap.filter(g => g.both).map(g => g.d);
      ok(near(r[0], 1.5, 0.04) && near(r[1], 45 / 57.6, 0.04), `같이 걷기: 느린 쪽(45)에 맞추면 발이 빠른 쪽은 다리도 늦춤(${r.map(v => v.toFixed(2)).join(' · ')}배)`);
      ok(started && on.length >= 4 && Math.max(...on) - Math.min(...on) < 12, `같이 걷기: 발 빠르기가 다른 둘의 사이가 그대로(${on.map(d => d.toFixed(0)).join('·')})`);
    })(),
    (async () => { // 4-2. 만나러 가기 · 화해
      const pg = await open();
      await init(pg, [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'c', name: '멍키', character: 'mungky' }], [300, 480], PACE);
      await pg.evaluate(() => { const T = petTest; Math.random = () => 0.9; T.stroll(T.petOf('a'), 900); });
      const met = await pg.waitForFunction(() => { const T = petTest, a = T.petOf('a'); return T.st.met.size && Math.abs(T.petOf('c').ov.x - T.curX(a)) < T.szOf(a) * 1.4; }, null, { timeout: 12000 }).then(() => true, () => false);
      ok(met, '만나러 가기: 쉬는 펫 앞까지 걸어가 인사');
      await init(pg, [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'c', name: '멍키', character: 'mungky' }], [600, 800], PACE);
      const began = await pg.evaluate(() => { const T = petTest; window.seen = []; const go = T.fightGo(T.petOf('a'), T.petOf('c')); window.watch = setInterval(() => { const f = T.fg.cur; const ph = f ? f.phase : ''; const l = window.seen.at(-1); const w = T.all().filter(p => p.ov.act === 'walk').length; if (!l || l.ph !== ph) window.seen.push({ ph, w, t: Date.now() }); }, 40); return !!go; });
      const done = await pg.waitForFunction(() => window.seen.some(s => s.ph) && window.seen.at(-1).ph === '', null, { timeout: 45000 }).then(() => true, () => false);
      const seen = await pg.evaluate(() => { clearInterval(window.watch); return window.seen; }), mk = seen.findIndex(s => s.ph === 'makeup');
      ok(began && done && mk >= 0 && seen[mk + 1] && seen[mk + 1].w === 0, `겨루기: 화해까지 끝나고 둘 다 선 채로 마침(${seen.map(s => s.ph || '끝').join('→')} · 화해 ${mk >= 0 && seen[mk + 1] ? ((seen[mk + 1].t - seen[mk].t) / 1000).toFixed(1) : '?'}초)`);
    })(),
  ]);
  await b.close();
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
