'use strict';
// 0.9.81 대화창 아래 [바로 열기] — 바탕화면 아이콘·바로가기를 AI 없이도 큰 창에서 바로 엶
// 화면 없는 크롬에서 ui/app.html 데모(앱 없이 도는 판)로 봄 — 화면에 창을 띄우지 않음. 목록 읽기·열기·자주 연 차례는 src/quick.rs 단위 시험이 봄.
// 쓰는 법: node scripts/test/quick.js   (PW=<playwright 폴더>)
// 보는 것
//  1. AI 가 하나도 없어도 칸이 보이고, 아이콘 그림·이름이 격자로 한 줄 이상 차 있음(세로 목록·접기 없음)
//  2. 개수 글(모두 n개 — 나머지는 이름 찾기로) · 찾기 칸이 좁혀 줌 · 없는 이름이면 그 자리에서 말함
//  3. 칸을 누르면 그 항목의 id 로 quick_open 을 보냄 · 찾기 칸 Enter 는 첫 결과를 엶 · Esc 는 찾기를 비움
//  4. 바로 열기 칸이 나타나도 대화 마지막 말이 가려지지 않음(맨 아래에 붙어 있음)
//  5. 바탕화면에 아이콘이 하나도 없으면 빈 칸 글 · 영어 화면에서 칸 글이 영어
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..');
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webp': 'image/webp', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml' };
// 앱(src/lang.rs ui_js)이 i18n.js 안 /*I18N*/ 자리에 고른 언어와 문구 모음을 넣어 줌 — 시험도 같게(scripts/test/i18n.js 와 같은 방식)
const JS = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8'), DICT = JSON.parse(fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8'));
const uiJs = l => JS.replace('/*I18N*/', () => l === 'ko' ? "window.__L = 'ko'; window.__T = {};" : `window.__L = 'en'; window.__T = ${JSON.stringify(DICT)};`);
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const open = async (q, W = 760, H = 600, lang = 'ko') => {
    const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url());
      if (u.host !== 'pet.test') return r.abort();
      if (u.pathname.endsWith('/i18n.js')) return r.fulfill({ status: 200, contentType: TYPES['.js'], body: uiJs(lang) });
      const f = path.join(ROOT, decodeURIComponent(u.pathname));
      if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    const pg = await ctx.newPage(), errs = [];
    pg.on('pageerror', e => errs.push(e.message));
    await pg.goto('http://pet.test/ui/app.html' + q);
    await pg.waitForFunction(() => document.querySelectorAll('#qGrid .q-tile, #qGrid .q-empty:not(:has(.spin))').length > 0, null, { timeout: 8000 });
    // 보낸 명령을 적어 둠(데모의 window.ipc 를 감쌈 — 데모 처리는 그대로)
    await pg.evaluate(() => { const o = window.ipc.postMessage.bind(window.ipc); window.__sent = []; window.ipc.postMessage = s => { window.__sent.push(JSON.parse(s)); return o(s); }; });
    return { ctx, pg, errs };
  };
  const sent = pg => pg.evaluate(() => window.__sent.filter(m => m.cmd === 'quick_open'));

  {
    const { ctx, pg, errs } = await open('?noai');
    const st = await pg.evaluate(() => {
      const box = document.querySelector('#quick'), grid = document.querySelector('#qGrid'), tiles = [...grid.querySelectorAll('.q-tile')];
      const cols = getComputedStyle(grid).gridTemplateColumns.split(' ').length;
      const log = document.querySelector('#log');
      return { shown: !box.hidden && box.getBoundingClientRect().height > 40, tiles: tiles.length, cols, img: tiles.filter(t => t.querySelector('img')).length,
        names: tiles.map(t => t.textContent.trim()), cnt: document.querySelector('#qCnt').textContent,
        bottom: log.scrollHeight - log.scrollTop - log.clientHeight, cut: tiles.some(t => { const s = t.lastElementChild; return s.scrollHeight > s.clientHeight + 1 && t.textContent.length < 18; }) };
    });
    ok(st.shown, 'AI 0개여도 바로 열기 칸이 보임');
    ok(st.tiles >= 6 && st.cols >= 6 && st.tiles === st.cols, `아이콘이 한 줄 격자로 참(${st.cols}칸 · ${st.tiles}개)`);
    ok(st.img === st.tiles, `칸마다 아이콘 그림(${st.img}/${st.tiles})`);
    ok(/모두 22개/.test(st.cnt) && /이름 찾기/.test(st.cnt), `개수 글: ${st.cnt}`);
    ok(st.bottom < 4, `대화 마지막 말이 가려지지 않음(아래 남은 ${Math.round(st.bottom)}px)`);
    ok(!st.cut, '짧은 이름(18자 아래)은 잘리지 않음(두 줄까지)');

    await pg.click('#qGrid .q-tile:nth-child(2)');
    let s = await sent(pg);
    ok(s.length === 1 && s[0].id === 'C:\\Users\\me\\Desktop\\' + st.names[1], `칸을 누르면 그 항목을 엶(${s[0] && s[0].id})`);

    await pg.fill('#qFind', 'power');
    const f = await pg.evaluate(() => ({ n: document.querySelectorAll('#qGrid .q-tile').length, first: (document.querySelector('#qGrid .q-tile') || {}).textContent, mark: !!document.querySelector('#qGrid .q-tile.first'), cnt: document.querySelector('#qCnt').textContent }));
    ok(f.n === 1 && /PowerPoint/.test(f.first) && f.mark, `찾기 'power' → PowerPoint 하나(${f.n}개 · ${f.cnt})`);
    await pg.press('#qFind', 'Enter');
    s = await sent(pg);
    ok(s.length === 2 && /PowerPoint$/.test(s[1].id), 'Enter 는 첫 결과를 엶');

    await pg.fill('#qFind', '없는이름zz');
    const none = await pg.textContent('#qGrid');
    ok(/없는이름zz/.test(none) && /없어요/.test(none), `없는 이름은 그 자리에서 말함: ${none.trim()}`);
    await pg.press('#qFind', 'Escape');
    const back = await pg.evaluate(() => ({ v: document.querySelector('#qFind').value, n: document.querySelectorAll('#qGrid .q-tile').length }));
    ok(back.v === '' && back.n === st.tiles, 'Esc 는 찾기를 비우고 처음 목록으로');
    ok(!errs.length, '화면 오류 없음' + (errs.length ? ': ' + errs.join(' | ') : ''));
    await ctx.close();
  }
  {
    // 높은 창: 두 줄
    const { ctx, pg } = await open('?noai', 740, 963);
    const r = await pg.evaluate(() => { const g = document.querySelector('#qGrid'); return { n: g.querySelectorAll('.q-tile').length, cols: getComputedStyle(g).gridTemplateColumns.split(' ').length }; });
    ok(r.n === r.cols * 2, `높은 창(740×963)은 두 줄(${r.cols}칸 × 2 = ${r.n})`);
    await ctx.close();
  }
  {
    const { ctx, pg, errs } = await open('?noai&noicons');
    const t = await pg.textContent('#qGrid');
    ok(/바탕화면에 아이콘이 없어요/.test(t), '바탕화면이 비면 빈 칸 글');
    ok(!errs.length, '빈 바탕화면 화면 오류 없음');
    await ctx.close();
  }
  {
    const { ctx, pg } = await open('?noai&oslang=en', 760, 600, 'en');
    const en = await pg.evaluate(() => ({ head: document.querySelector('.q-head b').textContent, ph: document.querySelector('#qFind').placeholder, cnt: document.querySelector('#qCnt').textContent }));
    const ko = /[가-힣]/;
    ok(!ko.test(en.head + en.ph + en.cnt), `영어 화면: ${en.head} · ${en.ph} · ${en.cnt}`);
    await ctx.close();
  }
  await b.close();
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
