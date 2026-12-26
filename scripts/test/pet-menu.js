'use strict';
// 펫 메뉴(ui/pet.html pmFit) 시험 — 화면 없는 크롬에서 실제 코드로.
// 쓰는 법: node scripts/test/pet-menu.js [사진 폴더]   (PW=<playwright 폴더> · UI=<다른 pet.html — 예전 판과 견줄 때>)
// 보는 것(한국어·영어, 화면 크기마다 — 맥은 메뉴 막대·Dock, 윈도우는 작업 표시줄을 뺀 높이):
//  1. 메뉴가 화면 안에 다 들어오고 [끝내기]를 바로 누를 수 있음
//  2. 줄·칸이 1px 도 안 어긋남(같은 줄은 위·높이가, 같은 칸은 왼쪽·너비가 똑같음)
//  3. 넉넉한 화면에서는 예전처럼 한 단, 더 보기를 펼쳐도 다 보임
//  4. 표현을 접었다 펴도 모양이 바뀌지 않음
//  5. 앱에 알리는 누르는 칸이 메뉴를 다 덮고, 앱이 버릴 만큼 큰 칸이 없음 · 닫으면 화면에서도 칸에서도 사라짐
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = process.argv[2];
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
const FACES = ['idle', 'walk', 'turn', 'hello', 'cheer', 'love', 'shy', 'surprised', 'sad', 'ouch', 'angry', 'bored', 'think', 'work', 'sleep', 'jump', 'dance', 'climb', 'cling'];
const JS = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8'), DICT = JSON.parse(fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8'));
const uiJs = l => JS.replace('/*I18N*/', () => `window.__L = '${l}'; window.__T = ${l === 'ko' ? '{}' : JSON.stringify(DICT)};`); // src/lang.rs ui_js 와 같게
const SHARE = Number(/MAX_HIT_SHARE: f64 = ([\d.]+)/.exec(fs.readFileSync(path.join(ROOT, 'src/overlay.rs'), 'utf8'))[1]); // 앱이 버리는 칸 크기(판 넓이의 몫)
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

// [이름, 너비, 높이, 더한 동작 수, 일하는 중, 바라는 단 수]
const CASES = [
  ['맥 1440×900', 1440, 789, 2, false, 2],
  ['높이 768', 1366, 720, 2, false, 2],
  ['높이 768 · 일하는 중', 1366, 720, 2, true, 2],
  ['높이 768 · 더한 동작 10', 1366, 720, 10, false, 3],
  ['1024×768', 1024, 720, 2, false, 2],
  ['1024×768 · 더한 동작 10', 1024, 720, 10, false, 3],
  ['1920×1200', 1920, 1152, 2, false, 1],
];

const measure = () => {
  const pm = document.querySelector('.pm'), box = e => { const r = e.getBoundingClientRect(); return { x: r.left, y: r.top, r: r.right, b: r.bottom, w: r.width, h: r.height }; };
  const shown = e => e.offsetParent !== null;
  const bad = [];
  // 브라우저가 자리를 재는 가장 작은 단위(1/64px)까지는 같은 것으로 봄
  const same = (what, list) => { const lo = Math.min(...list), hi = Math.max(...list); if (hi - lo > 0.02) bad.push(`${what} ${lo.toFixed(2)}~${hi.toFixed(2)}`); };
  // 칸이 나란한 묶음 — 줄마다 위·높이, 칸마다 왼쪽·너비
  for (const sel of ['.pm-top', '.pm-face', '.pm-xs', '.seg', '.pm-sw', '.pm-more div']) {
    const g = pm.querySelector(sel); if (!g || !shown(g)) continue;
    const it = [...g.children].filter(e => e.tagName === 'BUTTON' && shown(e)).map(box); if (!it.length) continue;
    const cols = getComputedStyle(g).gridTemplateColumns.split(' ').length;
    for (let i = 0; i < it.length; i += cols) { const row = it.slice(i, i + cols); same(`${sel} ${i / cols + 1}줄 위`, row.map(r => r.y)); same(`${sel} ${i / cols + 1}줄 높이`, row.map(r => r.h)); }
    for (let c = 0; c < cols; c++) { const col = it.filter((_, i) => i % cols === c); if (col.length) same(`${sel} ${c + 1}칸 왼쪽`, col.map(r => r.x)); }
    same(`${sel} 칸 너비`, it.map(r => r.w));
  }
  // 단 — 같은 단에 쌓인 줄은 왼쪽·오른쪽 끝이 같고, 단마다 위·너비가 같음
  const lanes = {};
  for (const b of [...pm.querySelectorAll('.pm-top, .pm-game, .pm-exp, .pm-sec')].filter(shown).map(box)) (lanes[Math.round(b.x)] ||= []).push(b);
  const L = Object.values(lanes);
  L.forEach((l, i) => { same(`${i + 1}단 왼쪽`, l.map(b => b.x)); same(`${i + 1}단 오른쪽`, l.map(b => b.r)); });
  same('단 위', L.map(l => Math.min(...l.map(b => b.y))));
  same('단 너비', L.map(l => l[0].w));
  const m = box(pm), quit = pm.querySelector('.pm-more .bad'), q = shown(quit) ? box(quit) : null;
  const hit = q && document.elementFromPoint((q.x + q.r) / 2, (q.y + q.b) / 2);
  return { bad, lanes: L.length, in: m.x >= 0 && m.y >= 0 && m.r <= innerWidth && m.b <= innerHeight, menu: `${Math.round(m.w)}×${Math.round(m.h)} (${Math.round(m.x)},${Math.round(m.y)})`, quit: !!hit && quit.contains(hit), scroll: pm.scrollHeight > pm.clientHeight + 1 };
};

(async () => {
  if (OUT) fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const one = async (lang, [name, w, h, extra, busy, want]) => {
    const ctx = await b.newContext({ viewport: { width: w, height: h }, colorScheme: 'light' });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url()), p = decodeURIComponent(u.pathname);
      if (u.host !== 'pet.test') return r.abort();
      if (p.endsWith('/i18n.js')) return r.fulfill({ status: 200, contentType: TYPES['.js'], body: uiJs(lang) });
      const f = p === '/ui/pet.html' && process.env.UI ? path.resolve(process.env.UI) : path.join(ROOT, p);
      if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    const pg = await ctx.newPage(), errs = [], t = `${name} ${lang}`;
    pg.on('pageerror', e => errs.push(e.message));
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    await pg.evaluate(() => { window.sent = []; window.ipc = { postMessage: s => window.sent.push(JSON.parse(s)) }; }); // 앱으로 가는 말을 받아 둠
    await pg.evaluate(([FACES, extra]) => {
      const xs = Array.from({ length: extra }, (_, i) => `x-m${i}`), moves = [...FACES, ...xs];
      const labels = Object.fromEntries(xs.map((x, i) => [x, i % 2 ? '옆모습으로 점프후 착지하기' : '냥냥펀치공격하기']));
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true, moves: { rooki: moves, nyangky: moves }, labels: { rooki: labels, nyangky: labels }, ext: 'png', spots: {},
        pets: [{ id: 'a', name: '루키', ch: 'rooki', state: 'idle', game: true, fight: true }, { id: 'b', name: '냥키', ch: 'nyangky', state: 'idle', fight: true }] });
      window.pet.on({ type: 'conn', connected: true, checking: false });
    }, [FACES, extra]);
    await pg.waitForFunction(() => petTest.all().length === 2 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
    // 화면 오른쪽·가운데·왼쪽에 선 펫
    for (const [at, x] of [['오른쪽', w - 200], ['가운데', w / 2 - 60], ['왼쪽', 160]]) {
      await pg.evaluate(([x, busy]) => {
        const [a, c] = petTest.all(); petTest.place(a, 40); petTest.place(c, x);
        for (const p of [a, c]) { clearTimeout(p.ov.t); p.busy = false; }
        c.busy = busy;
        petTest.pmOpen({ pet: 'b', size: 100, sizes: [75, 100, 130, 160, 220, 300].map(v => [v, `${v}`]), on: { wander: true, names: true } });
      }, [x, busy]);
      await pg.waitForTimeout(150);
      let r = await pg.evaluate(measure);
      if (want === 1) {
        ok(r.in && r.lanes === 1 && !r.bad.length, `${t} · ${at}: 예전처럼 한 단 ${r.menu}${r.bad.length ? ' — ' + r.bad.join(', ') : ''}`);
        await pg.click('.pm-more > button'); await pg.waitForTimeout(80); r = await pg.evaluate(measure);
      }
      ok(r.in && r.quit && !r.scroll, `${t} · ${at}: 다 보이고 [끝내기]를 누를 수 있음 ${r.menu}`);
      ok(r.lanes === want, `${t} · ${at}: ${want}단 (지금 ${r.lanes})`);
      ok(!r.bad.length, `${t} · ${at}: 줄·칸 어긋남 0${r.bad.length ? ' — ' + r.bad.join(', ') : ''}`);
      const h = await pg.evaluate(() => {
        const m = document.querySelector('.pm').getBoundingClientRect(), last = window.sent.filter(m => m.cmd === 'hit').pop() || { rects: [], shape: [] }, all = [...last.rects, ...last.shape];
        const over = l => { for (let x = m.left + 2; x < m.right - 1; x += 7) for (let y = m.top + 2; y < m.bottom - 1; y += 7) if (!l.some(r => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)) return false; return true; };
        return { big: Math.max(...all.map(r => r.w * r.h)) / innerWidth / innerHeight, rects: over(last.rects), shape: over(last.shape) };
      });
      ok(h.rects && h.shape && h.big <= SHARE, `${t} · ${at}: 누르는 칸·보이는 칸이 메뉴를 다 덮고 가장 큰 칸 ${(h.big * 100).toFixed(0)}%(버리는 기준 ${SHARE * 100}%)`);
      if (OUT && at === '가운데') await pg.screenshot({ path: path.join(OUT, `${name.replace(/[ ·×]+/g, '-')}-${lang}.png`) });
    }
    // 표현을 접었다 펴도 단 수가 그대로
    const face = '.pm-top button:nth-child(2)', lanes = () => pg.evaluate(() => document.querySelector('.pm').dataset.w || '');
    const w0 = await lanes();
    await pg.click(face, { timeout: 3000 }); const w1 = await lanes();
    await pg.click(face, { timeout: 3000 }); const w2 = await lanes();
    ok(w0 === w1 && w1 === w2, `${t}: 표현을 접었다 펴도 모양 그대로`);
    await pg.click('.pm-x', { timeout: 3000 }); await pg.waitForTimeout(60);
    const gone = await pg.evaluate(() => { const r = document.querySelector('.pm').getBoundingClientRect(), last = window.sent.filter(m => m.cmd === 'hit').pop(); return { seen: r.width * r.height > 0, big: Math.max(...last.rects.map(r => r.w)) }; });
    ok(!gone.seen && gone.big < 300, `${t}: 닫으면 사라짐(보임 ${gone.seen} · 가장 넓은 칸 ${gone.big})`);
    ok(!errs.length, `${t}: 페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
    await ctx.close();
  };
  try {
    await Promise.all(['ko', 'en'].flatMap(l => CASES.map(c => one(l, c).catch(e => ok(false, `${c[0]} ${l}: ${String(e.message).split('\n')[0]}`)))));
  } finally { await b.close(); }
  console.log(fails ? `\n실패 ${fails}` : '\n모두 통과');
  process.exit(fails ? 1 : 0);
})();
