'use strict';
// 앱 안 펫 공방 화면·글·바깥 요청 점검 — 화면 없는 크롬. 가짜 앱(fake-app.js)을 SCEN 마다 띄워 두고:
//   SCEN=hf PORT=47995 node scripts/test/studio/fake-app.js &  (gpt 47996, none 47997)
//   OUT=<사진 폴더> W=1100 H=900 node scripts/test/studio/app-shots.js hf=47995 gpt=47996 none=47997
// 하는 일: 펫 목록(이 PC)·펫 열기(동작)·에이전트 창을 찍고, 보이는 글에서 회사·서버 낱말과 크레딧 글을 찾고, 공방이 낸 모든 요청의 주소를 모아 앱 밖으로 나간 것이 있나 봄.
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const OUT = path.resolve(process.env.OUT || 'target/app-shots'), W = +process.env.W || 1100, H = +process.env.H || 900;
const BAD = /회사|워크|사내|메신저|서버|공장/;
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  let fail = 0;
  for (const arg of process.argv.slice(2)) {
    const [scen, port] = arg.split('='), U = `http://127.0.0.1:${port}`;
    const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
    const reqs = [], errs = [];
    const pg = await ctx.newPage();
    pg.on('request', r => reqs.push(r.url()));
    pg.on('pageerror', e => errs.push(e.message));
    pg.on('console', m => { if (m.type() === 'error' && !/status of 40[49]|ERR_FAILED|ERR_CONNECTION_REFUSED|ERR_BLOCKED/.test(m.text())) errs.push('콘솔: ' + m.text()); });
    await ctx.route(u => !u.href.startsWith(U) && /^https?:/.test(u.href) && !/^http:\/\/127\.0\.0\.1:\d+/.test(u.href) && !/^http:\/\/localhost:\d+/.test(u.href), r => r.abort()); // 바깥 주소는 끊고 요청만 기록
    await ctx.route(u => /^http:\/\/(127\.0\.0\.1|localhost):\d+/.test(u.href) && !u.href.startsWith(U), r => r.abort()); // 이 PC 앱 포트 찾기(없음으로)
    const until = async (fn, ms, what) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn)) return; if (Date.now() - t > ms) throw new Error(`${scen}: ${what} 안 됨`); await pg.waitForTimeout(300); } };
    const shot = async n => { await pg.waitForTimeout(500); await pg.screenshot({ path: path.join(OUT, `${scen}-${W}-${n}.png`) }); };
    const words = async tag => { // 보이는 글(+풍선 글·자리 글) 모아 낱말 찾기
      const t = await pg.evaluate(() => {
        const out = [], seen = new Set(), vis = e => { for (let x = e; x; x = x.parentElement) if (x.hidden || getComputedStyle(x).display === 'none') return false; return true; };
        const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = w.nextNode(); n; n = w.nextNode()) { const s = n.nodeValue.trim(); if (s && n.parentElement && !['SCRIPT', 'STYLE'].includes(n.parentElement.tagName) && vis(n.parentElement) && !seen.has(s)) { seen.add(s); out.push(s); } }
        for (const e of document.querySelectorAll('[title],[placeholder],[aria-label]')) if (vis(e)) for (const k of ['title', 'placeholder', 'aria-label']) { const s = (e.getAttribute(k) || '').trim(); if (s && !seen.has(s)) { seen.add(s); out.push(`(${k}) ${s}`); } }
        return out;
      });
      const hit = t.filter(s => BAD.test(s) || (scen !== 'hf' && /힉스필드|크레딧|credit/i.test(s) && !/AI 연결|Claude 에|붙이/.test(s) && !/^\(title\)|^\(aria/.test(s)));
      fs.writeFileSync(path.join(OUT, `${scen}-${W}-글-${tag}.txt`), t.join('\n'));
      return hit;
    };
    await pg.goto(`${U}/studio/index.html`);
    await until(() => typeof mf !== 'undefined' && mf.on && typeof wiz !== 'undefined' && Array.isArray(wiz.pets), 30000, '공방 준비');
    await pg.waitForTimeout(1500);
    const pending = await pg.evaluate(() => { const c = document.getElementById('ai-now'); return c && !c.hidden ? c.textContent : ''; }); // 읽기가 끝나기 전 머리 줄("AI 없음"으로 보이면 안 됨)
    await shot('0-읽는중');
    await until(() => typeof drawInfo !== 'undefined' && drawInfo.known, 240000, '그림 AI 읽기'); await pg.waitForTimeout(800);
    const log = [];
    await pg.evaluate(() => { wiz.home = true; refresh(); }); await shot('1-내펫'); log.push(...(await words('1-내펫')).map(s => `[내 펫] ${s}`));
    const names = await pg.evaluate(() => (wiz.pets || []).map(p => `${p.name}:${p.local ? p.local.moves.length : '-'}`));
    // 첫 펫(이 PC 의 복댕이 등)을 열어 동작 단계로
    const first = await pg.evaluate(() => { if (typeof petOpenLocal !== 'function') return ''; const p = (wiz.pets || []).find(x => x.local && x.name === '복댕이') || (wiz.pets || [])[0]; return p ? p.name : ''; });
    if (first) {
      await pg.evaluate(n => petOpenLocal((wiz.pets.find(p => p.name === n) || {}).local), first);
      await until(() => !st.busy && Object.values(st.motions).some(m => m && !m.ph), 60000, '펫 동작 읽기');
      await pg.evaluate(() => { wizGo(3); st.sel = 'walk'; refresh(); renderMf(); });
      await shot('2-동작'); log.push(...(await words('2-동작')).map(s => `[동작] ${s}`));
      await pg.evaluate(() => { agOpen(true); }); await pg.waitForTimeout(800); await shot('3-에이전트');
      log.push(...(await words('3-에이전트')).map(s => `[에이전트] ${s}`));
      await pg.evaluate(() => { document.getElementById('ag-ai-sel') && document.getElementById('ag-ai-sel').focus(); });
    }
    const info = await pg.evaluate(() => { const g = id => document.getElementById(id), t = (id, hid) => { const e = g(id); return !e || (hid && e.hidden) ? '' : e.textContent; }; return { chip: t('hf-left', 1), ai: t('ai-now', 1), go: t('mf-go'), all: t('mf-all'), redo: t('wiz-redo', 1), agNote: t('ag-opt-note'), agAi: t('ag-ai-sel'), mfCost: t('mf-cost', 1), chGo: t('ch-go'), chCost: t('ch-cost', 1) }; });
    const mine = reqs.filter(u => { const o = new URL(u); return o.origin !== U && !/^data:|^blob:/.test(u) && !/^http:\/\/127\.0\.0\.1:\d+/.test(u); });
    const ports = [...new Set(reqs.filter(u => /^http:\/\/127\.0\.0\.1:\d+/.test(u) && !u.startsWith(U)).map(u => new URL(u).port))];
    const media = [...new Set(reqs.filter(u => u.startsWith(`${U}/media/`)).map(u => new URL(u).pathname.replace(/\/\d+/g, '/N').slice(7)))].sort();
    const res = { scen, 읽는중칩: pending, 펫: names, 화면요소: info, 낱말걸림: log, 바깥요청: mine, 앱포트찾기: ports, 앱안요청길: media, 오류: errs };
    fs.writeFileSync(path.join(OUT, `${scen}-${W}-결과.json`), JSON.stringify(res, null, 1));
    console.log(JSON.stringify(res, null, 1));
    if (mine.length || errs.length) fail++;
    await ctx.close();
  }
  await b.close();
  console.log(fail ? `점검 실패 ${fail}` : '바깥 요청·화면 오류 없음');
  process.exit(fail ? 1 : 0);
})();
