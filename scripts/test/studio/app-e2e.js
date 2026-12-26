'use strict';
// 앱 안 펫 공방 끝까지 시험 — 화면 없는 크롬으로 사람처럼:
//   시험 사진(우리 강아지 3D 모델 tools/bake/assets/dog.glb 를 공방 3D 보기로 찍은 것) → 캐릭터(내 Claude 의 힉스필드) → 확정
//   → 쉬기·걷기 영상(Seedance) → 칸 → 앱으로 보내기(시험 데이터 폴더) 까지.
// 쓰는 법: MYPET_DATA_DIR=/tmp/mypet-e2e cargo test --bin mypet studio_serve -- --ignored --nocapture 를 먼저 띄우고 →
//   OUT=target/app-e2e node scripts/test/studio/app-e2e.js
// 실제 크레딧을 씀(그림 1장 약 1.5 + 영상 2개 약 24). 운영 앱(39741)에는 보내지 않음(그 포트는 막음).
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../../..');
const U = 'http://127.0.0.1:8767', APP = +process.env.APP_PORT || 28741;
const OUT = path.resolve(process.env.OUT || path.join(ROOT, 'target/app-e2e'));
const MOVES = (process.env.MOVES ?? 'idle,walk').split(',').filter(Boolean);
const W = 1440, H = 900;
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const res = { t0: new Date().toISOString() }, errs = [];
  const say = (...a) => { console.log(new Date().toISOString().slice(11, 19), ...a); };
  const b = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-background-timer-throttling'] });
  const keepLocal = async ctx => ctx.route(u => /^http:\/\/(127\.0\.0\.1|localhost):\d+/.test(u.href) && !u.href.startsWith(U) && !u.href.includes(`:${APP}/`), r => r.abort());
  const open = async () => {
    const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
    await keepLocal(ctx);
    const pg = await ctx.newPage();
    pg.on('pageerror', e => errs.push(e.message));
    pg.on('console', m => { if (m.type() === 'error' && !/status of 404|ERR_FAILED/.test(m.text())) errs.push('콘솔: ' + m.text()); });
    return { ctx, pg };
  };
  const until = async (pg, fn, ms, what, arg) => { const t = Date.now(); for (;;) { const v = await pg.evaluate(fn, arg); if (v) return v; if (Date.now() - t > ms) throw new Error(`${what} — ${ms / 1000}초 안에 안 됨`); await pg.waitForTimeout(1000); } };

  // ① 시험 사진: 강아지 3D 모델을 공방 3D 보기에서 앞모습으로 찍음
  const photo = path.join(OUT, 'test-dog.png');
  if (!fs.existsSync(photo)) {
    const { ctx, pg } = await open();
    await pg.goto(`${U}/studio/index.html`);
    await until(pg, () => typeof st !== 'undefined' && !st.busy && typeof mf !== 'undefined' && mf.on, 120000, '공방 준비');
    await pg.evaluate(async () => {
      await startFrom(null);
      const c = canvas(512, 512); c.getContext('2d').fillRect(0, 0, 1, 1);
      ch.char = { front: c, side: c, back: c, body: 'keep', style: '3d', base: { legs: 'four', pose: 'stand', view: 'front' }, job: null, plan: null };
      $('pet-name').value = '사진용'; st.mine = true; wiz.home = false; refresh(); wizGo(2);
    });
    await pg.click('#d3-way button[data-v="3d"]'); await pg.evaluate(() => wizGo(3));
    await pg.setInputFiles('#d3-file', path.join(ROOT, 'tools/bake/assets/dog.glb'));
    await until(pg, () => !!d3.viewer, 60000, '강아지 3D 보기');
    await pg.click('#d3-angle button[data-v="face"]'); await pg.waitForTimeout(1500);
    await pg.locator('#d3-cv').screenshot({ path: photo });
    await ctx.close();
    say('시험 사진 찍음', photo);
  }

  // ② 앱 안 공방 그대로(새 펫) — 사람이 하듯 사진을 넣으면 내 Claude 가 판정·규칙
  const { pg } = await open();
  const shot = async n => { await pg.waitForTimeout(400); await pg.screenshot({ path: path.join(OUT, `${n}.png`) }); };
  // 앱에 넣기: 지금 묶음(appSig)이 앱에 들어갈 때까지(만든 동작이 늘면 공방이 다시 보냄)
  const toApp = async () => {
    await until(pg, () => app.port > 0, 60000, '앱 찾기');
    await pg.evaluate(() => appSend(true));
    try { await until(pg, () => !app.busy && ((app.done && app.done.sig === appSig()) || !!app.err), 300000, '앱에 넣기'); }
    catch (e) { console.log('진단', JSON.stringify(await pg.evaluate(() => ({ port: app.port, busy: app.busy, again: app.again, stBusy: st.busy, check: check(), ref: appIsRef(), stuck: appRefStuck(), done: app.done && app.done.count, same: app.done && app.done.sig === appSig(), err: app.err, status: $('status') && $('status').textContent, mine: st.mine })))); throw e; }
    return pg.evaluate(() => ({ port: app.port, count: app.done && app.done.count, err: app.err, status: $('status') ? $('status').textContent : '' }));
  };
  if (process.env.REOPEN) { // 다시 열기: 공방 [내 펫]에서 열어 만든 영상을 그대로 불러옴(크레딧 없음) → 앱에 넣기
    await pg.goto(`${U}/studio/index.html`);
    await until(pg, n => typeof wiz !== 'undefined' && Array.isArray(wiz.pets) && wiz.pets.some(p => p.name === n), 240000, '내 펫 목록', process.env.REOPEN);
    await shot('7-내펫');
    await pg.evaluate(n => petOpen(n), process.env.REOPEN);
    await until(pg, () => !mf.loading && st.motions.idle && !st.motions.idle.ph && st.motions.walk && !st.motions.walk.ph, 240000, '만든 동작 불러오기');
    res.reopen = await pg.evaluate(() => Object.fromEntries(Object.entries(st.motions).filter(([, m]) => !m.ph).map(([id, m]) => [id, { frames: m.frames.length, fps: m.fps, w: m.w, h: m.frames[0].height }])));
    say('다시 엶', JSON.stringify(res.reopen));
    await pg.evaluate(() => { wiz.step = 4; refresh(); renderMf(); }); await shot('8-완성');
    res.app = await toApp();
    say('앱', JSON.stringify(res.app));
    res.errs = errs; fs.writeFileSync(path.join(OUT, 'result-reopen.json'), JSON.stringify(res, null, 2));
    await b.close(); say(errs.length ? `오류 ${errs.length}: ${errs.slice(0, 5).join(' | ')}` : '오류 없음'); return;
  }
  await pg.goto(`${U}/studio/index.html`);
  await until(pg, () => typeof mf !== 'undefined' && mf.on && ch.hfReady && !!ch.hfInfo, 240000, '공방 준비(힉스필드 확인)');
  res.models = await pg.evaluate(() => ({ image: ch.hf, video: mf.eng, credits: $('hf-left').textContent }));
  say('준비', JSON.stringify(res.models));
  // 사람처럼 [새 펫 만들기](petNew — 홈을 떠나야 공방의 '뒤에서 앱에 넣기'가 끼어들지 않음)
  await until(pg, () => !wiz.quiet, 240000, '뒤에서 넣기 끝');
  await pg.click('#home-new');
  await until(pg, () => !wiz.home && wiz.step === 1, 30000, '새 펫 화면');
  await pg.evaluate(() => { $('pet-name').value = '시험멍멍'; refresh(); });
  await shot('1-처음');
  await pg.setInputFiles('#ch-photo-file', photo);
  await until(pg, () => ch.guard && !ch.planBusy, 400000, '재료 판정·펫 규칙(내 Claude)');
  res.guard = await pg.evaluate(() => ({ ok: ch.guard.ok, why: ch.guard.why || '', body: ch.plan && ch.plan.body, what: ch.plan && ch.plan.what, base: chBase(), say: ch.say }));
  say('판정', JSON.stringify(res.guard));
  await shot('2-재료');
  // ③ 캐릭터 한 벌(앞·옆·뒤)
  await pg.evaluate(() => { $('ch-count').value = 1; });
  res.canGo = await pg.evaluate(() => chCanGo());
  await pg.evaluate(() => chGo());
  const t1 = Date.now();
  await until(pg, () => ch.jobs.length && ch.jobs.every(j => !j.busy), 1200000, '캐릭터 그림(힉스필드)');
  res.charSecs = Math.round((Date.now() - t1) / 1000);
  res.charJob = await pg.evaluate(() => { const j = ch.jobs[0]; return { id: j.id, err: j.err || '', sets: j.res.filter(r => r.views).length }; });
  say('캐릭터', JSON.stringify(res.charJob), res.charSecs + '초');
  await shot('3-캐릭터');
  if (!res.charJob.sets) throw new Error('캐릭터를 못 만듦: ' + res.charJob.err);
  await pg.evaluate(async () => { const j = ch.jobs[0], r = j.res.find(x => x.views); await chConfirm(j, r, false); });
  await until(pg, () => !!ch.char && !!mf.hfFields && mf.eng === 'seedance_2_5', 60000, '캐릭터 확정');
  res.confirmed = await pg.evaluate(() => ({ base: ch.char.base, motions: Object.keys(st.motions).length, cost: mf.cost, params: mfHfParams() }));
  say('확정', JSON.stringify(res.confirmed));
  await shot('4-확정');
  // ④ 동작 영상(쉬기·걷기) — 공방 [고른 동작 만들기]와 같은 길(캐릭터 그림에서 시작)
  const t2 = Date.now();
  await pg.evaluate(ids => { for (const id of ids) mfMake(id, chView(id), 'char'); refresh(); renderMf(); }, MOVES);
  await until(pg, ids => ids.every(id => mf.jobs[id] && !mf.jobs[id].busy), 2400000, '동작 영상(힉스필드)', MOVES);
  res.moveSecs = Math.round((Date.now() - t2) / 1000);
  res.moves = await pg.evaluate(ids => Object.fromEntries(ids.map(id => { const m = st.motions[id], j = mf.jobs[id]; return [id, { done: j.done || '', err: j.err || '', frames: m && !m.ph ? m.frames.length : 0, fps: m && m.fps, w: m && m.w, h: m && m.frames[0].height, fixed: m && m.fixed, odd: m && m.odd }]; })), MOVES);
  say('동작', JSON.stringify(res.moves), res.moveSecs + '초');
  await shot('5-동작');
  // ⑤ 앱으로(공방이 저절로 보냄 — 다 만든 묶음이 들어갈 때까지)
  res.app = await toApp();
  say('앱', JSON.stringify(res.app));
  await shot('6-앱');
  res.errs = errs;
  fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(res, null, 2));
  await b.close();
  say(errs.length ? `오류 ${errs.length}: ${errs.slice(0, 5).join(' | ')}` : '오류 없음');
})().catch(e => { console.error('실패:', e.message); process.exit(1); });
