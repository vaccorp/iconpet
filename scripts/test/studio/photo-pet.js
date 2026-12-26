'use strict';
// 사진 한 장 → 펫(내 AI 로) 끝까지 시험 — 화면 없는 크롬으로 사람처럼: 새 펫 → 사진 넣기 → 규칙 → 앞·옆·뒤 만들기 → 확정 → 쉬기·걷기 영상 → 묶음 zip → 다시 열기.
// AI·크레딧을 쓰지 않음(가짜 앱이 만든 그림·영상). 진짜 AI 로는 app-e2e.js.
// 쓰는 법: PORT=47995 node scripts/test/studio/fake-app.js 를 먼저 띄우고 → OUT=target/photo-pet node scripts/test/studio/photo-pet.js   (끝에 "오류 없음"이면 통과)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../../..'), U = `http://127.0.0.1:${+process.env.PORT || 47995}`;
const OUT = path.resolve(process.env.OUT || path.join(ROOT, 'target/photo-pet')), PHOTO = process.env.PHOTO || path.join(ROOT, 'assets/characters/mungky/face.png');
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true }), errs = [], res = {};
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: 'dark' });
  await ctx.route(u => /^https?:/.test(u.href) && !u.href.startsWith(U), r => r.abort());
  const pg = await ctx.newPage(), reqs = [];
  // 맥 웹킷은 앱 전용 주소로 보내는 Blob 몸통을 비워 넘김 — 크롬에선 그대로 가서 안 보이니 여기서 셈
  await pg.addInitScript(() => { window.__blobs = []; const f = window.fetch; window.fetch = (u, o) => { if (o && o.body instanceof Blob) window.__blobs.push(String(u).slice(0, 40)); return f(u, o); }; });
  pg.on('pageerror', e => errs.push(e.message)); pg.on('dialog', d => { (res.asked = res.asked || []).push(d.message()); d.accept(); });
  pg.on('request', r => reqs.push(r.url())); pg.on('response', r => { if (r.status() >= 400 && r.url().includes('/media/')) errs.push(`${r.status()} ${r.url().replace(U, '')}`); });
  const until = async (fn, ms, what, arg) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn, arg)) return; if (Date.now() - t > ms) throw new Error(`${what} — ${ms / 1000}초 안에 안 됨`); await pg.waitForTimeout(200); } };
  const shot = async n => { await pg.waitForTimeout(300); await pg.screenshot({ path: path.join(OUT, `${n}.png`) }); };
  try {
    await pg.request.get(`${U}/media/__reset`); await pg.goto(`${U}/studio/index.html`);
    await until(() => typeof mf !== 'undefined' && mf.on && ch.hfReady && !!ch.hfInfo && !wiz.quiet, 30000, '공방 준비');
    await pg.click('#home-new'); await until(() => !wiz.home && wiz.step === 1, 10000, '새 펫 화면');
    await pg.setInputFiles('#ch-photo-file', PHOTO);
    await until(() => ch.guard && !ch.planBusy, 20000, '재료 판정·펫 규칙');
    res.plan = await pg.evaluate(() => ({ ok: ch.guard.ok, body: ch.plan && ch.plan.body, cost: $('ch-cost').textContent })); await shot('1-재료');
    await pg.click('#ch-go');
    await until(() => ch.jobs.length && ch.jobs.every(j => !j.busy), 30000, '앞·옆·뒤 만들기');
    res.sets = await pg.evaluate(() => ({ jobs: ch.jobs.length, sets: ch.jobs.reduce((a, j) => a + j.res.filter(r => r.views).length, 0), err: ch.jobs.map(j => j.err || '').join('') })); await shot('2-앞옆뒤');
    if (!res.sets.sets) throw new Error('앞·옆·뒤를 못 만듦 ' + res.sets.err);
    await pg.evaluate(async () => { const j = ch.jobs[0]; await chConfirm(j, j.res.find(r => r.views), false); $('pet-name').value = '사진펫'; $('pet-name').oninput(); });
    await until(() => !!ch.char && mfReady() && !!mf.hfFields, 20000, '확정');
    await pg.evaluate(() => { wizGo(3); for (const id of ['idle', 'walk']) mfMake(id, chView(id), 'char'); refresh(); renderMf(); }); await shot('3-만드는중');
    await until(() => ['idle', 'walk'].every(id => mf.jobs[id] && !mf.jobs[id].busy), 90000, '동작 영상');
    res.moves = await pg.evaluate(() => Object.fromEntries(['idle', 'walk'].map(id => { const m = st.motions[id], j = mf.jobs[id]; return [id, { done: j.done || '', err: j.err || '', frames: m && !m.ph ? m.frames.length : 0, fps: m && m.fps }]; }))); await shot('4-모션');
    for (const [id, m] of Object.entries(res.moves)) if (!m.frames) errs.push(`${id} 동작이 안 들어옴 ${m.err}`);
    const zip = await pg.evaluate(async () => { const u = new Uint8Array(await (await buildPack(false)).arrayBuffer()); let s = ''; for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000)); return btoa(s); });
    fs.writeFileSync(path.join(OUT, '사진펫.zip'), Buffer.from(zip, 'base64'));
    await pg.evaluate(async z => { await startFrom(null); await openPack(new Blob([Uint8Array.from(atob(z), c => c.charCodeAt(0))])); }, zip);
    res.reopen = await pg.evaluate(() => ({ name: $('pet-name').value, moves: Object.entries(st.motions).filter(([, m]) => m && !m.ph).map(([id]) => id) }));
    if (res.reopen.name !== '사진펫' || !['idle', 'walk'].every(id => res.reopen.moves.includes(id))) errs.push('묶음을 다시 열었는데 이름·동작이 다름');
    res.blobs = await pg.evaluate(() => window.__blobs); if (res.blobs.length) errs.push('Blob 그대로 보냄 ' + res.blobs.join(' '));
    // 만든 일이 그 사람 AI 길로만 갔나 · 앱 밖으로 나간 요청이 없나(앱 찾기 127.0.0.1 만 빼고)
    res.posts = (await (await pg.request.get(`${U}/media/__seen`)).json()).filter(x => x.startsWith('POST')).map(x => x.slice(0, 60));
    res.out = reqs.filter(u => /^https?:/.test(u) && !/^http:\/\/127\.0\.0\.1:/.test(u)); if (res.out.length) errs.push('바깥 요청 ' + res.out.join(' '));
  } catch (e) { errs.push(e.message); await shot('실패'); }
  console.log(JSON.stringify(res, null, 1)); console.log('오류', errs.length ? errs.join(' | ') : '없음');
  await b.close(); process.exitCode = errs.length ? 1 : 0;
})();
