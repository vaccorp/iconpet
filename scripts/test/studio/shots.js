'use strict';
// 펫 공방 단계별 사진(고치기 전·후 견주기) — 시계를 멈춰 두고(가짜 시계) 같은 차례로 찍어서, 코드가 같으면 사진도 바이트까지 같게.
// 쓰는 법: fake-app.js 를 먼저 띄우고(127.0.0.1:47995, SITE=<예전 site 폴더> 면 고치기 전 화면) →
//   W=1980 H=1186 OUT=<사진 폴더> node scripts/test/studio/shots.js   (끝에 "| 오류 없음"이면 통과)
//   견주기: node scripts/test/studio/shots.js --same <폴더 A> <폴더 B>
//   PET=<펫 묶음 폴더, 기본 루키> · PW=<playwright 폴더>. 화면 없는 크롬(headless)만 씀
const fs = require('fs'), path = require('path'), crypto = require('crypto');
if (process.argv[2] === '--same') {
  const [a, b] = process.argv.slice(3), names = [...new Set([...fs.readdirSync(a), ...fs.readdirSync(b)])].filter(n => n.endsWith('.png')).sort();
  const h = f => fs.existsSync(f) ? crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex') : '없음';
  const diff = names.filter(n => h(path.join(a, n)) !== h(path.join(b, n)));
  console.log(`사진 ${names.length}장 중 다른 것 ${diff.length}장${diff.length ? ': ' + diff.join(', ') : ''}`);
  process.exit(diff.length ? 1 : 0);
}
const { chromium } = require(process.env.PW || 'playwright');
const PORT = +process.env.PORT || 47995, U = `http://127.0.0.1:${PORT}`;
const DIR = process.env.PET || path.join(path.resolve(__dirname, '../../..'), 'assets/characters/rooki');
const W = +process.env.W || 1980, H = +process.env.H || 1186, OUT = process.env.OUT || 'shots';
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
  await ctx.route(u => /^http:\/\/127\.0\.0\.1:\d+/.test(u.href) && !u.href.startsWith(U), r => r.abort());
  // LS='{"키":"값"}': 처음 열 때 브라우저 기억을 미리 채움(예: 에이전트 창을 열어 둔 채 → 불러올 때 도는 길 시험)
  if (process.env.LS) await ctx.addInitScript(o => { if (!sessionStorage.getItem('__ls')) { sessionStorage.setItem('__ls', '1'); for (const [k, v] of Object.entries(o)) localStorage.setItem(k, v); } }, JSON.parse(process.env.LS));
  await ctx.addInitScript(() => { let s = 12345; Math.random = () => ((s = (s * 1103515245 + 12345) % 2147483648) / 2147483648); }); // 돌아다니기 등 무작위도 늘 같게
  const pg = await ctx.newPage(); const errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('response', r => { if (r.status() >= 400 && /\/studio\/(index\.html|css\/|js\/|$)/.test(new URL(r.url()).pathname)) errs.push(`${r.status()} ${new URL(r.url()).pathname}`); }); // 공방 자기 파일이 안 열리면 실패(참고 펫 그림 404 는 정상)
  pg.on('console', m => { if (m.type() === 'error' && !/ERR_FAILED|status of 404/.test(m.text())) errs.push('콘솔: ' + m.text()); });
  await pg.clock.install({ time: new Date('2026-12-12T12:00:00+09:00') });
  await pg.clock.pauseAt(new Date('2026-12-12T12:00:01+09:00'));
  // 기다림: 진짜 시간만 흐르게(그동안 가짜 시계는 멈춤) → 가짜 시계를 정한 만큼만 돌림
  const settle = async (ms = 1200) => { await pg.waitForTimeout(400); await pg.clock.runFor(ms); await pg.waitForTimeout(300); await pg.clock.runFor(200); };
  await pg.request.get(`${U}/media/__reset`); await pg.goto(`${U}/studio/index.html`);
  // 준비 기다림은 진짜 시간으로만(가짜 시계를 돌리면 연결 빠르기에 따라 펫 상태가 달라짐)
  let ready = false;
  for (let i = 0; i < 120 && !ready; i++) { await pg.waitForTimeout(250); ready = await pg.evaluate(() => typeof st !== 'undefined' && !st.busy && st.from === 'rooki'); }
  if (!ready) errs.push('30초 안에 준비되지 않음(st.from 루키·st.busy 끝)');
  // 준비가 끝난 때는 진짜 연결 빠르기에 따라 달라짐 → 찍을 때마다 정한 시각으로 건너뛰어 맞춤
  let at = Date.parse('2026-12-12T12:01:00+09:00');
  // 바닥 미리 보기 펫은 돌아다니는 자리가 앞 일에 따라 달라짐 → 찍기 전에 한 자리에 세움(화면 모양만 견줌)
  const shot = async n => { await pg.waitForTimeout(400); await pg.evaluate(() => { if (typeof pet === 'undefined') return; pet.x = 200; pet.dir = 1; pet.next = Infinity; pet.until = 0; pet.after = null; setAct('idle'); }); await pg.clock.pauseAt(new Date(at += 60000)); await settle(); await pg.screenshot({ path: `${OUT}/${n}-${W}x${H}.png`, animations: 'disabled', caret: 'hide' }); };
  await shot('0-처음');
  await pg.evaluate(() => { wiz.home = false; wizGo(1); }); await shot('1-캐릭터');
  // 깔린 펫 그림으로 3단계(size-popup.js 와 같은 차림)
  const sheet = 'data:image/png;base64,' + fs.readFileSync(path.join(DIR, 'still-idle.png')).toString('base64');
  const packs = {}; for (const m of ['idle', 'hello', 'cling']) packs[m] = fs.readFileSync(path.join(DIR, `move-${m}.png`)).toString('base64');
  await pg.evaluate(async ({ sheet, packs }) => {
    await startFrom(null);
    const blob = await (await fetch(sheet)).blob(), c = await imgCanvas(blob, 2048);
    ch.char = { front: c, side: c, back: c, body: 'keep', style: '3d', base: { legs: 'four', pose: 'stand', view: 'front' }, job: 366, plan: null };
    $('pet-name').value = '시험펫'; chFillPet(); wiz.home = false; wiz.step = 3;
    for (const [id, b64] of Object.entries(packs)) {
      const bytes = Uint8Array.from(atob(b64), x => x.charCodeAt(0)), dec = new ImageDecoder({ data: bytes, type: 'image/png' }); await dec.tracks.ready;
      const n = dec.tracks.selectedTrack.frameCount, frames = [];
      for (let i = 0; i < n; i++) { const { image } = await dec.decode({ frameIndex: i }); const cv = canvas(image.displayWidth, image.displayHeight); cv.getContext('2d').drawImage(image, 0, 0); image.close(); frames.push(cv); }
      setMotion(id, frames, { fps: 16, loop: true, vs: id === 'cling' ? 0.33 : 0.5, job: 901 });
    }
    st.sel = 'idle'; refresh(); renderMf();
  }, { sheet, packs });
  await shot('3-모션');
  await pg.evaluate(() => { st.sel = 'hello'; renderList(); renderEditor(); }); await shot('3-모션-반가움');
  await pg.evaluate(() => wizGo(2)); await shot('2-이름');
  await pg.evaluate(() => wizGo(4)); await shot('4-완성');
  await pg.evaluate(() => { wizGo(3); agOpen(true); }); await shot('3-에이전트');
  await pg.evaluate(() => { agOpen(false); wiz.home = true; refresh(); }); await shot('0-내펫');
  console.log(`[${W}x${H}] 사진 ${fs.readdirSync(OUT).filter(n => n.includes(`${W}x${H}`)).length}장 | 오류`, errs.length ? errs.join(' | ') : '없음');
  await b.close();
  process.exitCode = errs.length ? 1 : 0;
})();
