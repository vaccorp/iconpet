// 펫 공방 3단계 크기·자리 작은 창 시험: 같은 자리를 여러 번 누를 때 창이 안 움직이는지 · 숫자 칸(137·250→200·빈 칸) · 미리 보기 배율이 그대로인지
// 쓰는 법: fake-app.js 를 먼저 띄우고(127.0.0.1:47995) → W=1980 H=1186 OUT=<사진 폴더> node size-popup.js   (끝에 "| 실패 없음"이면 통과)
//   PET=<깔린 펫 묶음 폴더, 기본 루키> · PW=<playwright 폴더>. 화면 없는 크롬(headless)만 씀
const { chromium } = require(process.env.PW || 'playwright');
const fs = require('fs'), path = require('path');
const PORT = +process.env.PORT || 47995, U = `http://127.0.0.1:${PORT}`;
const DIR = process.env.PET || path.join(path.resolve(__dirname, '../../..'), 'assets/characters/rooki');
const W = +process.env.W || 1980, H = +process.env.H || 1186, OUT = process.env.OUT || 'shots', TAG = process.env.TAG || 'after';
const fails = []; const ok = (c, t) => { if (!c) fails.push(t); };
(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
  await ctx.route(u => /^http:\/\/127\.0\.0\.1:\d+/.test(u.href) && !u.href.startsWith(U), r => r.abort());
  const pg = await ctx.newPage(); const errs = []; pg.on('response', r => { if (r.status() === 404 && !/\/assets\/characters\//.test(r.url())) errs.push('404 ' + r.url().replace(U, '')); }); pg.on('pageerror', e => errs.push(e.message)); pg.on('console', m => { if (m.type() === 'error' && !/ERR_FAILED|status of 404/.test(m.text())) errs.push('콘솔: ' + m.text()); });
  await pg.request.get(`${U}/media/__reset`); await pg.goto(`${U}/studio/index.html`);
  await pg.waitForFunction(() => typeof st !== 'undefined' && !st.busy && st.from === 'rooki', null, { timeout: 30000 });
  const sheet = 'data:image/png;base64,' + fs.readFileSync(path.join(DIR, 'still-idle.png')).toString('base64'); // 캐릭터 그림 대신 쉬기 정지 그림 한 장
  const packs = {}; for (const m of ['idle', 'hello', 'cling']) packs[m] = fs.readFileSync(path.join(DIR, `move-${m}.png`)).toString('base64');
  await pg.evaluate(async ({ sheet, packs }) => {
    await startFrom(null);
    const blob = await (await fetch(sheet)).blob(), c = await imgCanvas(blob, 2048);
    ch.char = { front: c, side: c, back: c, body: 'keep', style: '3d', base: { legs: 'four', pose: 'stand', view: 'front' }, job: 366, plan: null };
    $('pet-name').value = '시험펫'; chFillPet(); wiz.home = false; wiz.step = 3;
    for (const [id, b64] of Object.entries(packs)) {
      const bytes = Uint8Array.from(atob(b64), ch => ch.charCodeAt(0)), dec = new ImageDecoder({ data: bytes, type: 'image/png' }); await dec.tracks.ready;
      const n = dec.tracks.selectedTrack.frameCount, frames = [];
      for (let i = 0; i < n; i++) { const { image } = await dec.decode({ frameIndex: i }); const cv = canvas(image.displayWidth, image.displayHeight); cv.getContext('2d').drawImage(image, 0, 0); image.close(); frames.push(cv); }
      setMotion(id, frames, { fps: 16, loop: true, vs: id === 'cling' ? 0.33 : 0.5, job: 901 });
    }
    st.sel = 'idle'; refresh(); renderMf();
  }, { sheet, packs });
  await pg.waitForTimeout(800);
  await pg.locator('#mlist .mrow', { hasText: '반가움' }).first().click(); await pg.waitForTimeout(400);
  // 사람처럼: 칩 줄이 보이게 내려 둔 뒤(좁은 화면) 그 자리에서 누름
  await pg.evaluate(() => document.querySelector('.pc[data-pc="sz"] > .mkchip').scrollIntoView({ block: 'center' })); await pg.waitForTimeout(300);
  const R = sel => pg.evaluate(s => { const e = document.querySelector(s); if (!e || !e.getClientRects().length) return null; const r = e.getBoundingClientRect(); return [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)]; }, sel);
  const zoom = () => pg.evaluate(() => viewZoom.z);
  const val = () => pg.evaluate(() => { const m = st.motions[st.sel]; return { k: m.scale || 1, dx: m.dx || 0, up: m.up || 0 }; });
  const log = (t, x) => console.log(`[${W}x${H}] ${t}`, JSON.stringify(x));
  const chip = await R('.pc[data-pc="sz"] > .mkchip'); await pg.mouse.click(chip[0] + 20, chip[1] + 18); await pg.waitForTimeout(250);
  let plus = await R('#sz-up'), pop0 = await R('.pop:not([hidden])'); const z0 = await zoom(); log('크기 창 열림', { plus, pop0, z0 });
  for (let i = 0; i < 4; i++) { await pg.mouse.click(plus[0] + 18, plus[1] + 18); await pg.waitForTimeout(200); const p = await R('.pop:not([hidden])'); const v = await val(); log(`＋ ${i + 1}`, { v, pop: p, input: await pg.inputValue('#sz-n') }); ok(JSON.stringify(p) === JSON.stringify(pop0), `크기 창이 움직임(${i + 1})`); }
  ok(Math.abs((await val()).k - 1.2) < 1e-9, '＋ 네 번 = 120% 아님');
  await pg.fill('#sz-n', '137'); await pg.press('#sz-n', 'Enter'); await pg.waitForTimeout(250);
  log('137 적고 Enter', { v: await val(), input: await pg.inputValue('#sz-n'), chip: await pg.locator('.pc[data-pc="sz"] > .mkchip b').textContent(), pop: await R('.pop:not([hidden])') });
  ok(Math.abs((await val()).k - 1.37) < 1e-9, '137 이 안 먹음');
  await pg.fill('#sz-n', '250'); await pg.press('#sz-n', 'Enter'); await pg.waitForTimeout(250);
  log('250 적고 Enter(가장 큰 값 200)', { v: await val(), input: await pg.inputValue('#sz-n') });
  ok(Math.abs((await val()).k - 2) < 1e-9 && (await pg.inputValue('#sz-n')) === '200', '250 → 200 아님');
  ok((await zoom()) === z0, `미리 보기 배율이 바뀜 ${z0} → ${await zoom()}`);
  await pg.screenshot({ path: `${OUT}/${TAG}-크기-${W}x${H}.png` });
  await pg.fill('#sz-n', ''); await pg.press('#sz-n', 'Enter'); await pg.waitForTimeout(200); log('빈 칸 Enter', { v: await val(), input: await pg.inputValue('#sz-n') }); ok(Math.abs((await val()).k - 2) < 1e-9 && (await pg.inputValue('#sz-n')) === '200', '빈 칸이 값을 바꿈');
  await pg.fill('#sz-n', '115'); await pg.press('#sz-n', 'Enter'); await pg.waitForTimeout(200);
  // 자리 창
  const pchip = await R('.pc[data-pc="pos"] > .mkchip'); await pg.mouse.click(pchip[0] + 20, pchip[1] + 18); await pg.waitForTimeout(250);
  const up = await R('#pos-u'), ppop0 = await R('.pop:not([hidden])'); log('자리 창 열림', { up, ppop0 });
  for (let i = 0; i < 4; i++) { await pg.mouse.click(up[0] + 18, up[1] + 18); await pg.waitForTimeout(200); const p = await R('.pop:not([hidden])'); log(`↑ ${i + 1}`, { v: await val(), pop: p, input: await pg.inputValue('#pos-up') }); ok(JSON.stringify(p) === JSON.stringify(ppop0), `자리 창이 움직임(${i + 1})`); }
  ok((await val()).up === 16, `↑ 네 번 = 16 아님 (${(await val()).up})`);
  await pg.fill('#pos-dx', '-24'); await pg.press('#pos-dx', 'Enter'); await pg.fill('#pos-up', '30'); await pg.press('#pos-up', 'Enter'); await pg.waitForTimeout(250);
  log('좌우 -24·높이 30 적음', { v: await val(), chip: await pg.locator('.pc[data-pc="pos"] > .mkchip b').textContent(), pop: await R('.pop:not([hidden])') });
  ok((await val()).dx === -24 && (await val()).up === 30, '자리 숫자가 안 먹음');
  ok((await zoom()) === z0, '자리 바꾼 뒤 미리 보기 배율이 바뀜');
  await pg.screenshot({ path: `${OUT}/${TAG}-자리-${W}x${H}.png` });
  // 저장된 값(다시 열면 그대로) — 공방 저장값
  log('저장값', await pg.evaluate(() => (adjAll()['시험펫'] || {}).hello));
  // 매달리기를 크게 키워도 흐린 쉬기 그림(배율)이 그대로인지
  await pg.keyboard.press('Escape'); await pg.evaluate(() => { st.sel = 'cling'; t0 = performance.now(); renderList(); renderEditor(); }); await pg.waitForTimeout(300);
  const zc = await zoom(); await pg.evaluate(() => sizeSet('cling', 1.9)); await pg.waitForTimeout(300); log('매달리기 190%', { 전: zc, 뒤: await zoom() }); ok((await zoom()) === zc, '매달리기 키울 때 배율이 바뀜');
  console.log(`[${W}x${H}] 오류`, errs.length ? errs.join(' | ') : '없음', '| 실패', fails.length ? fails.join(' / ') : '없음');
  await b.close();
})();
