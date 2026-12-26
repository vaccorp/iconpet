'use strict';
// 설정 창(ui/app.html)이 기본 펫을 받는 동안 그 줄만 바뀌는가 — 화면 없는 크롬에서 실제 코드로.
// 쓰는 법: node scripts/test/settings-row.js   (PW=<playwright 폴더> · UI=<다른 app.html — 예전 판과 견줄 때>)
// 보는 것: 받는 동안 고르던 목록(언어)이 그대로 있고 초점도 그대로 · 바뀐 곳은 [기본 펫] 줄뿐 · 줄이 생기고 없어지고 단추가 붙는 것 · 다른 설정이 바뀌면 예전처럼 다시 그림
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..');
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const ctx = await b.newContext({ viewport: { width: 760, height: 600 } });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url()), p = decodeURIComponent(u.pathname);
      if (u.host !== 'pet.test') return r.abort();
      const f = p === '/ui/app.html' && process.env.UI ? path.resolve(process.env.UI) : path.join(ROOT, p);
      if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    await ctx.addInitScript(() => { window.sent = []; window.ipc = { postMessage: s => window.sent.push(JSON.parse(s)) }; });
    const pg = await ctx.newPage(), errs = [];
    pg.on('pageerror', e => errs.push(e.message));
    await pg.goto('http://pet.test/ui/app.html');
    await pg.waitForFunction(() => window.app);
    const send = (official, more) => pg.evaluate(([official, more]) => {
      const settings = { work_dir: '/t', default_work_dir: '/t', autostart: true, wander: true, setup_seen: true, lang: '', lang_os: 'ko', lang_now: 'ko', ui_langs: ['ko', 'en'], langs: [['ko', '한국어'], ['en', 'English']],
        update: { code: 'idle', text: '', version: '0.0.0' }, voices: [], tts: {}, pet_size: 100, official, ...more };
      window.app.on(window.inited ? { type: 'settings', settings } : { type: 'init', version: '0.0.0', os: 'mac', settings, characters: [{ id: 'rooki', name: '루키' }], statuses: [], pets: [{ id: 'a', name: '루키', character: 'rooki', provider: 'claude' }], active: 'a', view: 'chat' });
      window.inited = true;
    }, [official, more || {}]);
    const down = (done, mb) => ({ phase: 'downloading', done, total: 4, current: '루키', total_mb: 120, done_mb: mb });
    const row = () => pg.evaluate(() => { const r = [...document.querySelectorAll('.set-row')].find(e => /기본 펫/.test(e.textContent)); return r ? r.textContent : ''; });

    await send(down(0, 0));
    await pg.click('#gearBtn');
    const pick = 'select[aria-label="언어"]';
    await pg.waitForSelector(pick);
    await pg.waitForTimeout(300); // 창을 열면 잠깐 뒤 창 머리로 초점이 감 — 그 뒤에 고름
    await pg.focus(pick);
    // 고르던 목록에 표시를 달고, 그 뒤로 바뀌는 자리를 다 적음
    await pg.evaluate(pick => {
      const s = document.querySelector(pick); s.dataset.mine = '1';
      window.seen = [];
      new MutationObserver(l => l.forEach(m => { const e = m.target.nodeType === 1 ? m.target : m.target.parentElement, r = e && e.closest('.set-row'); window.seen.push(r ? r.textContent.slice(0, 12) : (e && (e.className || e.id || e.tagName))); })).observe(document.querySelector('#sheet'), { childList: true, subtree: true, characterData: true });
    }, pick);
    for (const mb of [10, 24, 38, 52]) { await send(down(1, mb)); await pg.waitForTimeout(30); }
    const s = await pg.evaluate(pick => { const e = document.querySelector(pick); return { same: e.dataset.mine === '1', focus: document.activeElement === e, where: [...new Set(window.seen)] }; }, pick);
    ok(/68MB/.test(await row()), `받은 양이 바뀜 — ${await row()}`);
    ok(s.same && s.focus, `받는 동안 고르던 언어 목록이 그대로(같은 칸 ${s.same} · 초점 ${s.focus})`);
    ok(s.where.length === 1 && /기본 펫/.test(s.where[0]), `바뀐 곳은 [기본 펫] 줄뿐 — ${s.where.join(' | ').slice(0, 160)}`);

    // 단추가 붙고 없어지고, 줄이 없어지고 다시 생김 — 그래도 목록은 그대로
    const mine = () => pg.evaluate(pick => document.querySelector(pick).dataset.mine === '1', pick);
    await send({ phase: 'error', total: 4, total_mb: 120 });
    ok(/멈췄어요.*지금 받기/.test(await row()) && await mine(), `멈추면 [지금 받기]가 붙음 — ${await row()}`);
    await pg.getByRole('button', { name: '지금 받기' }).click();
    ok(await pg.evaluate(() => window.sent.some(m => m.cmd === 'official_kick')), '[지금 받기]가 눌림');
    await send({ phase: 'done', total: 4 });
    ok(/다 받았어요/.test(await row()) && !/지금 받기/.test(await row()) && await mine(), '다 받으면 단추가 없어짐');
    await send({ phase: 'none' });
    ok(!(await row()) && await mine(), '끝나면 줄이 없어짐');
    await send(down(2, 60));
    ok(/60MB/.test(await row()) && await mine(), '다시 받으면 줄이 생김');
    ok(await pg.evaluate(() => { const r = [...document.querySelectorAll('.set-row')], i = r.findIndex(e => /기본 펫/.test(e.textContent)); return /업데이트/.test(r[i - 1].textContent); }), '자리는 [업데이트] 바로 아래');
    // 다른 설정이 바뀌면 다시 그림
    await send(down(2, 60), { pet_size: 160 });
    ok(!(await mine()), '다른 설정이 바뀌면 예전처럼 다시 그림');
    // 맥 임시 자리: [옮기기]가 안 되면 까닭을 보이고 다시 누를 수 있음(같은 설정이 또 와도)
    await send(down(2, 60), { temp_place: true });
    const move = pg.getByRole('button', { name: '옮기기' }).last();
    await move.click();
    ok(await move.isDisabled() && await pg.evaluate(() => window.sent.some(m => m.cmd === 'move_app')), '[옮기기]를 누르면 도는 동안 막힘');
    await pg.evaluate(() => window.app.on({ type: 'move_err', text: '옮기지 못했어요 — 까닭' }));
    await send(down(2, 62), { temp_place: true });
    ok(await move.isEnabled() && await pg.evaluate(() => document.body.textContent.includes('옮기지 못했어요 — 까닭')), '못 옮기면 까닭이 보이고 다시 누를 수 있음');
    ok(!errs.length, `페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
  } finally { await b.close(); }
  console.log(fails ? `\n실패 ${fails}` : '\n모두 통과');
  process.exit(fails ? 1 : 0);
})();
