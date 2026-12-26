'use strict';
// 3D 캐릭터 길 끝까지 시험 — 화면 없는 크롬으로 공방을 사람처럼: 두 길 고르기 → glb 넣기 → 앞 확정 → 24동작 굽기 → 4 완성 → 묶음 zip
//   다시 굽기(같은 크기·발 자리) · 묶음 다시 열기 · 네 발(뼈대 없음) · 영상 길로 되돌리기까지.
// 쓰는 법: PORT=47995 node scripts/test/studio/fake-app.js 를 먼저 띄우고 →
//   TWO=<두 발 glb> FOUR=<네 발 glb> W=1980 H=1186 OUT=target/d3-e2e node scripts/test/studio/d3-e2e.js   (끝에 "오류 없음"이면 통과)
//   FOUR_TURN=<네 발 glb 의 앞을 맞추려고 누를 [90° 돌리기] 수, 기본 0> · SHOTS_ONLY=1 이면 사진만(굽기는 한 번)
// 결과: OUT/시험펫.zip(전체)·시험펫-app.zip(앱용)·result-<W>x<H>.json
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../../..');
const PORT = +process.env.PORT || 47995, U = `http://127.0.0.1:${PORT}`;
const W = +process.env.W || 1980, H = +process.env.H || 1186, OUT = path.resolve(process.env.OUT || path.join(ROOT, 'target/d3-e2e'));
const { TWO, FOUR } = process.env, FOUR_TURN = +process.env.FOUR_TURN || 0;
if (!TWO) { console.error('TWO=<두 발 glb 파일> 이 있어야 해요'); process.exit(2); }
const tag = `${W}x${H}`;
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true, args: ['--enable-precise-memory-info', '--disable-background-timer-throttling'] });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
  await ctx.route(u => /^http:\/\/127\.0\.0\.1:\d+/.test(u.href) && !u.href.startsWith(U), r => r.abort());
  const pg = await ctx.newPage(); const errs = [], res = { size: tag };
  pg.on('pageerror', e => errs.push(e.message)); pg.on('crash', () => errs.push('쪽이 죽음(crash)'));
  pg.on('response', r => { if (r.status() >= 400 && /\/studio\/(index\.html|css\/|js\/|vendor\/|$)/.test(new URL(r.url()).pathname)) errs.push(`${r.status()} ${new URL(r.url()).pathname}`); });
  pg.on('console', m => { if (m.type() === 'error' && !/ERR_FAILED|status of 404/.test(m.text())) errs.push('콘솔: ' + m.text()); });
  const shot = async n => { await pg.waitForTimeout(500); await pg.screenshot({ path: `${OUT}/${n}-${tag}.png`, caret: 'hide' }); };
  const until = async (fn, ms, what) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn)) return Date.now() - t; if (Date.now() - t > ms) { errs.push(`${what} — ${ms / 1000}초 안에 안 됨`); return -1; } await pg.waitForTimeout(150); } };
  await pg.request.get(`${U}/media/__reset`); await pg.goto(`${U}/studio/index.html`);
  await until(() => typeof st !== 'undefined' && !st.busy && st.from === 'rooki' && typeof mf !== 'undefined' && mf.on, 30000, '공방 준비');
  // 확정한 캐릭터 — 그림은 단색 판
  const setChar = async (name, legs) => pg.evaluate(async ({ name, legs }) => {
    await startFrom(null);
    const c = canvas(512, 512), g = c.getContext('2d'); g.fillStyle = '#ddd'; g.fillRect(160, 80, 192, 360);
    ch.char = { front: c, side: c, back: c, body: legs === 'two' ? 'two' : 'keep', style: '3d', base: { legs, pose: 'stand', view: 'front' }, job: null, plan: null };
    $('pet-name').value = name; st.mine = true; wiz.home = false; refresh(); wizGo(2);
  }, { name, legs });
  await setChar('시험펫', 'two');
  await pg.click('#d3-way button[data-v="3d"]');
  res.wayPicked = await pg.evaluate(() => d3.way);
  res.pill = await pg.evaluate(() => $('wiz').children[2].textContent.trim());
  await shot('2-두길');
  await pg.evaluate(() => wizGo(3)); await shot('3-빈');
  res.emptyMain = await pg.evaluate(() => [...document.querySelectorAll('#d3 .btn.primary')].map(x => x.id));
  // glb 넣기 → 3D 보기
  await pg.setInputFiles('#d3-file', TWO);
  res.viewMs = await until(() => !!d3.viewer, 30000, '두 발 3D 보기');
  res.humanoid = await pg.evaluate(() => d3.info && d3.info.humanoid);
  await pg.click('#d3-angle button[data-v="face"]'); await shot('3-두발-앞');
  if (!process.env.SHOTS_ONLY) { await pg.click('#d3-angle button[data-v="side"]'); await shot('3-두발-옆'); }
  await pg.click('#d3-ok');
  res.mainAfterOk = await pg.evaluate(() => [...document.querySelectorAll('#d3 .btn.primary')].map(x => x.id));
  await shot('3-확정');
  // 굽기
  const bake = async () => {
    await pg.click('#d3-bake');
    const ms = await until(() => !d3.busy && wiz.step === 4, 120000, '굽기');
    const m = await pg.evaluate(() => ({ last: d3.last, fixed: d3.fixed, say: d3.say, n: Object.values(st.motions).filter(x => x && !x.ph && x.fixed === '3D 굽기').length,
      frames: Object.fromEntries(Object.entries(st.motions).map(([k, v]) => [k, [v.frames.length, v.w, v.frames[0].height, v.vs]])), heapNow: performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1048576) : null }));
    return { ms, ...m };
  };
  res.bake1 = await bake();
  await shot('4-완성');
  // 묶음(전체·앱용) → 파일
  const pack = async forApp => Buffer.from(await pg.evaluate(async f => { const blob = await buildPack(f); const u = new Uint8Array(await blob.arrayBuffer()); let s = ''; for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000)); return btoa(s); }, forApp), 'base64');
  const full = await pack(false), forApp = await pack(true);
  fs.writeFileSync(path.join(OUT, '시험펫.zip'), full); fs.writeFileSync(path.join(OUT, '시험펫-app.zip'), forApp);
  res.pack = { full: full.length, app: forApp.length, d3: await pg.evaluate(() => manifest().character && manifest().character.d3), appD3: await pg.evaluate(() => appManifest().character && appManifest().character.d3) };
  if (!process.env.SHOTS_ONLY) {
    // 다시 굽기: 처음 정한 크기·발 자리 그대로
    await pg.evaluate(() => wizGo(3)); await until(() => !!d3.viewer, 30000, '다시 3D 보기');
    res.bake2 = await bake();
    res.sameWindow = JSON.stringify(res.bake1.fixed) === JSON.stringify(res.bake2.fixed) && Object.keys(res.bake1.frames).every(k => res.bake1.frames[k][2] === res.bake2.frames[k][2]);
    // 묶음 다시 열기 → 3D 정보·glb 가 돌아옴
    await pg.evaluate(async b64 => { const u = Uint8Array.from(atob(b64), c => c.charCodeAt(0)); await openPack(new Blob([u])); }, full.toString('base64'));
    res.reopen = await pg.evaluate(() => ({ way: d3.way, buf: !!d3.buf, fixed: d3.fixed, ok: d3.ok, motions: Object.keys(st.motions).length, name: $('pet-name').value }));
    if (FOUR) {
    // 네 발(뼈대 없음 → 다리 뼈를 세우거나 몸 전체 절차 동작)
    await setChar('네발시험', 'four');
    await pg.click('#d3-way button[data-v="3d"]'); await pg.evaluate(() => wizGo(3));
    await pg.setInputFiles('#d3-file', FOUR);
    res.fourViewMs = await until(() => !!d3.viewer, 60000, '네 발 3D 보기');
    for (let i = 0; i < FOUR_TURN; i++) // 사람처럼 [90° 돌리기]로 얼굴을 앞으로
      await pg.click('#d3-turn');
    res.fourYaw = await pg.evaluate(() => d3.yaw);
    res.fourBarBefore = await pg.evaluate(() => $('d3-bar').style.width); // 앞 펫 굽기 진행이 남지 않아야 함
    await pg.click('#d3-angle button[data-v="front"]'); await shot('3-네발');
    await pg.click('#d3-ok');
    res.four = await bake();
    await shot('4-네발');
    }
    // 영상 길로 되돌리면 3단계는 예전 모션 화면
    await pg.evaluate(() => wizGo(2)); await pg.click('#d3-way button[data-v="video"]'); await pg.evaluate(() => wizGo(3));
    res.backToVideo = await pg.evaluate(() => ({ d3Hidden: $('d3').hidden, wiz3: !$('wiz3').hidden, pill: $('wiz').children[2].textContent.trim() }));
  }
  res.seen = (await (await pg.request.get(`${U}/media/__seen`)).json()).filter(x => /api\/jobs/.test(x) && x.startsWith('POST'));
  res.errors = errs;
  fs.writeFileSync(path.join(OUT, `result-${tag}.json`), JSON.stringify(res, null, 1));
  console.log(JSON.stringify({ size: tag, bake1: { ms: res.bake1.ms, n: res.bake1.n, last: res.bake1.last }, bake2: res.bake2 && { ms: res.bake2.ms, last: res.bake2.last }, sameWindow: res.sameWindow, four: res.four && { ms: res.four.ms, n: res.four.n, last: res.four.last }, pack: res.pack, reopen: res.reopen, backToVideo: res.backToVideo, posts: res.seen }, null, 1));
  console.log(`[${tag}] 오류`, errs.length ? errs.join(' | ') : '없음');
  await b.close();
  process.exitCode = errs.length ? 1 : 0;
})();
