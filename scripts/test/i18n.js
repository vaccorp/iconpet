'use strict';
// 화면 글자 언어 시험(운영체제의 언어를 따라가나) — 화면 없는 크롬(화면에 창·펫을 띄우지 않음).
// 쓰는 법: node scripts/test/i18n.js [사진 폴더]   (PW=<playwright 폴더>, 기본 사진 폴더 target/i18n-shots)
// 앱 언어 en·ko 마다(앱이 내주는 i18n.js 를 src/lang.rs ui_js 와 같은 방식으로 채워 줌):
//  1. 설정(app.html 시험 모드 → 톱니 → 앱 설정 서랍) 760×600(대화창 기본 크기)
//  2. 펫 메뉴(pet.html → 펫 메뉴 판, 파이팅 칸 포함) 1920×1080
//  3. 트레이·메뉴 막대 — 운영체제 메뉴라 헤드리스로 못 찍음 → src/tray.rs 의 항목을 같은 문구 모음으로 메뉴 모양에 그려 한 장
//  4. 펫 공방 첫 화면(가짜 앱 서버 scripts/test/studio/fake-app.js, 127.0.0.1 만) 1280×860
// 보는 것: en 화면에 남은 한글(펫 이름·시험 자료 빼고), 단추·칩에서 넘친 영어, 페이지 오류. ko 화면은 한국어로 보이는지.
const fs = require('fs'), path = require('path'), { spawn } = require('child_process');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/i18n-shots'));
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript; charset=utf-8', '.json': 'application/json', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.webp': 'image/webp' };
const DICT = fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8').trim();
const JS = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8');
const uiJs = l => JS.replace('/*I18N*/', () => l === 'ko' ? "window.__L = 'ko'; window.__T = {};" : `window.__L = 'en'; window.__T = ${JSON.stringify(JSON.parse(DICT))};`); // src/lang.rs ui_js 와 같게(한 줄 JSON)
// 번역하지 않는 것: 펫·캐릭터 이름, 언어 이름, 시험 모드 가짜 자료(가짜 펫·대화·폴더 — app.html·pet.html 의 시험 자료 칸에 적힌 글).
// 가짜 자료 안의 앱 상태 글 흉내는 진짜 앱에선 Rust 가 lang::t 로 보내므로(cargo test lang:: 이 확인) 여기선 뺌
const KEEP = /^(루키|냥키|멍키|콩이|팡키|바오바오|한국어)$/;
const DEMO = (() => {
  const a = fs.readFileSync(path.join(ROOT, 'ui/app.html'), 'utf8'), p = fs.readFileSync(path.join(ROOT, 'ui/pet.html'), 'utf8');
  return a.slice(a.indexOf('const first = /setup/.test(location.hash)')) + p.slice(p.indexOf('function exposeTest()'));
})();
const fake = w => KEEP.test(w) || DEMO.includes(w.replace(/[“”"'!?.:,]+$|^[“”"']+/g, ''));
const HANGUL = /[가-힣ㄱ-ㅎㅏ-ㅣ]/;
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

// 보이는 글(글 마디 + title·placeholder·aria-label)과 넘친 단추·칩
async function look(pg) {
  return pg.evaluate(() => {
    const out = [], seen = new Set(), over = [];
    const pathOf = e => { const a = []; for (let x = e; x && x !== document.body; x = x.parentElement) a.unshift(x.tagName.toLowerCase() + (x.classList.length ? '.' + [...x.classList].join('.') : '')); return a.join('>'); };
    const vis = e => { for (let x = e; x; x = x.parentElement) { if (x.hidden) return false; const cs = getComputedStyle(x); if (cs.display === 'none' || cs.visibility === 'hidden') return false; } return true; };
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const s = n.nodeValue.trim(), pe = n.parentElement;
      if (s && pe && !['SCRIPT', 'STYLE'].includes(pe.tagName) && vis(pe) && !seen.has(s)) { seen.add(s); out.push(s); }
    }
    for (const e of document.querySelectorAll('[title],[placeholder],[aria-label]')) if (vis(e)) for (const k of ['title', 'placeholder', 'aria-label']) {
      const s = (e.getAttribute(k) || '').trim(); if (s && !seen.has(s)) { seen.add(s); out.push(s); }
    }
    // 말줄임(…)으로 잘린 글: 어느 요소든. 넘친 글: 단추·칩·탭
    for (const e of document.querySelectorAll('body *')) {
      if (!e.childElementCount && e.textContent.trim() && e.getClientRects().length && getComputedStyle(e).textOverflow === 'ellipsis' && e.scrollWidth > e.clientWidth + 1 && vis(e))
        over.push(`잘림: ${e.textContent.trim().slice(0, 50)} @${pathOf(e)}`);
    }
    for (const e of document.querySelectorAll('button, .chip, [role=tab], label, select, .tab')) {
      if (!vis(e) || !e.textContent.trim() || !e.getClientRects().length) continue;
      const cs = getComputedStyle(e);
      if (cs.overflow === 'visible' && cs.textOverflow !== 'ellipsis' && e.scrollWidth > e.clientWidth + 2 && e.clientWidth > 0) over.push(`${e.textContent.trim().slice(0, 40)} (${e.scrollWidth}>${e.clientWidth})`);
    }
    return { text: out, over };
  });
}
// 사람이 쓴 글을 일부러 한 줄로 자르는 칸(번역 글이 아님): 대화 머리의 성격 한 줄
const USER_CUT = ['header.head>div.who>span.sub>span.ell'];
const koCut = {}; // 한국어 화면에서 잘린 자리(화면 이름별)
function judge(name, lang, r) {
  if (lang === 'ko') koCut[name] = new Set(r.over.filter(o => o.startsWith('잘림:')).map(o => o.split(' @')[1]));
  fs.writeFileSync(path.join(OUT, `${name}-${lang}-글.txt`), r.text.join('\n') + (r.over.length ? '\n\n[넘침]\n' + r.over.join('\n') : ''));
  if (lang === 'en') {
    const ko = r.text.filter(s => HANGUL.test(s) && !s.split(/[\s·,()—]+/).filter(w => HANGUL.test(w)).every(fake));
    ok(ko.length === 0, `${name} en: 남은 한글 ${ko.length}줄${ko.length ? ' — ' + ko.slice(0, 12).join(' | ') : ''}`);
    // 펫 이름만 든 칸·한국어 화면에서도 같은 자리가 잘리는 칸(성격 한 줄 요약처럼 원래 말줄임인 곳)은 뺌
    const over = r.over.filter(o => /[A-Za-z]{2}/.test(o.replace(/\(\d+>\d+\)$/, '').split(' @')[0]) && !(koCut[name] && koCut[name].has(o.split(' @')[1])) && !USER_CUT.some(p => (o.split(' @')[1] || '').endsWith(p)));
    ok(over.length === 0, `${name} en: 넘친 영어 단추·칩 ${over.length}${over.length ? ' — ' + over.slice(0, 8).join(' | ') : ''}`);
  } else {
    ok(r.text.some(s => HANGUL.test(s)), `${name} ko: 한국어로 보임`);
  }
}

async function page(b, lang, vw, vh) {
  const ctx = await b.newContext({ viewport: { width: vw, height: vh }, colorScheme: 'light', deviceScaleFactor: 1 });
  await ctx.route('**/*', r => {
    const u = new URL(r.request().url());
    if (u.pathname.endsWith('/i18n.js')) return r.fulfill({ status: 200, contentType: TYPES['.js'], body: uiJs(lang) });
    if (u.host !== 'pet.test') return r.fallback();
    const f = path.join(ROOT, decodeURIComponent(u.pathname));
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  return { ctx, pg, errs };
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  // 가짜 앱(공방) — 이 PC 펫 폴더는 빈 임시 폴더로(쓰던 펫 자료를 안 읽음), 127.0.0.1 만
  const port = 47990 + Math.floor(Math.random() * 4), chars = fs.mkdtempSync(path.join(require('os').tmpdir(), 'i18n-chars-'));
  const fake = spawn(process.execPath, [path.join(ROOT, 'scripts/test/studio/fake-app.js')], { env: { ...process.env, SCEN: 'none', PORT: String(port), CHARS: chars }, stdio: 'ignore' });
  try {
    for (const lang of ['ko', 'en']) {
      // 1. 설정
      {
        const { ctx, pg, errs } = await page(b, lang, 760, 600);
        await pg.goto(`http://pet.test/ui/app.html?oslang=${lang}`);
        await pg.waitForFunction(() => window.app && document.body.dataset.view === 'chat', null, { timeout: 15000 }).catch(() => {});
        if (errs.length) console.log('설정 페이지 오류:', errs.join(' | '));
        await pg.waitForTimeout(400);
        await pg.click('#gearBtn');
        await pg.waitForTimeout(600);
        await pg.screenshot({ path: path.join(OUT, `설정-${lang}.png`) });
        judge('설정', lang, await look(pg));
        ok(!errs.length, `설정 ${lang}: 페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
        await ctx.close();
      }
      // 2. 펫 메뉴
      {
        const { ctx, pg, errs } = await page(b, lang, 1920, 1080);
        await pg.goto('http://pet.test/ui/pet.html?test');
        await pg.waitForFunction(() => window.pet && window.petTest);
        const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'climb', 'cling'];
        await pg.evaluate(MOVES => {
          window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true,
            moves: { rooki: MOVES, nyangky: MOVES }, ext: 'png', spots: {},
            pets: [{ id: 'a', name: '루키', ch: 'rooki', state: 'idle', game: true, fight: true }, { id: 'b', name: '냥키', ch: 'nyangky', state: 'idle', fight: true }] });
          window.pet.on({ type: 'conn', connected: true, checking: false });
        }, MOVES);
        await pg.waitForFunction(() => petTest.all().length === 2 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
        await pg.evaluate(() => { const [a, c] = petTest.all(); petTest.place(a, 760); petTest.place(c, 1100); for (const p of petTest.all()) { clearTimeout(p.ov.t); p.busy = false; } });
        await pg.waitForTimeout(300);
        await pg.evaluate(() => petTest.pmOpen({ pet: 'b' }));
        await pg.waitForTimeout(700);
        await pg.screenshot({ path: path.join(OUT, `펫메뉴-${lang}.png`), clip: { x: 560, y: 300, width: 1000, height: 780 } });
        judge('펫메뉴', lang, await look(pg));
        ok(!errs.length, `펫메뉴 ${lang}: 페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
        await ctx.close();
      }
      // 3. 트레이(src/tray.rs 의 항목 차례 그대로)
      {
        const T = lang === 'ko' ? {} : JSON.parse(DICT), t = s => T[s] || s;
        const rs = fs.readFileSync(path.join(ROOT, 'src/tray.rs'), 'utf8');
        // `let x = MenuItem::new(lang::t("…")` · 판에 따라 글이 갈리는 줄(업데이트)은 `….unwrap_or("…")` 의 공식 판 글
        const label = name => { const m = rs.match(new RegExp(`let ${name} = (?:Check)?MenuItem::new\\(lang::t\\("([^"]+)"\\)`)) || rs.match(new RegExp(`let ${name} = MenuItem::new\\([^\\n]*?unwrap_or\\("([^"]+)"\\)`)); return m ? m[1] : null; };
        const order = (rs.match(/menu\.append_items\(&\[([\s\S]*?)\]\)/) || [, ''])[1].split(',').map(s => s.trim().replace(/^&/, '')).filter(Boolean);
        const sizes = [...(rs.match(/SIZES: \[[^\]]*\] = \[([^;]*)\];/) || [, ''])[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
        const shows = [...(rs.match(/SHOWS: \[[^\]]*\] = \[([\s\S]*?)\];/) || [, ''])[1].matchAll(/\("[^"]+", "([^"]+)"\)/g)].map(m => m[1]);
        const sub = { show_menu: ['표현 보기', shows], size_menu: ['펫 크기', sizes] };
        const checks = ['wander', 'names', 'voice', 'fullscreen', 'mouse_ignore', 'autostart'];
        const rows = order.map(n => n.startsWith('PredefinedMenuItem::separator') ? '<hr>'
          : sub[n] ? `<div class=i>${t(sub[n][0])}<span>›</span></div>`
          : n === 'show' ? `<div class=i>${t('펫 숨기기')}</div>`
          : label(n) ? `<div class=i>${checks.includes(n) ? '<i>✓</i>' : ''}${t(label(n))}</div>` : `<div class=i style="color:red">?${n}</div>`);
        const subHtml = k => `<div class=m>${sub[k][1].map((s, i) => `<div class=i>${t(s)}</div>${k === 'show_menu' && i === 0 ? '<hr>' : ''}`).join('')}</div>`;
        const html = `<!doctype html><meta charset=utf-8><style>body{margin:0;padding:24px;background:#dfe3ea;font:13px -apple-system,"Apple SD Gothic Neo",sans-serif;display:flex;gap:10px;align-items:flex-start}
          .m{background:rgba(246,246,246,.97);border-radius:8px;padding:5px;box-shadow:0 8px 30px rgba(0,0,0,.25);min-width:200px}.i{padding:4px 22px;border-radius:4px;white-space:nowrap;position:relative}
          .i i{position:absolute;left:7px;font-style:normal}.i span{float:right;margin-left:16px}hr{border:0;border-top:1px solid #d6d6d6;margin:5px 8px}</style>
          <div class=m>${rows.join('')}</div>${subHtml('show_menu')}${subHtml('size_menu')}`;
        const { ctx, pg } = await page(b, lang, 820, 640);
        await pg.setContent(html);
        await pg.screenshot({ path: path.join(OUT, `트레이-${lang}.png`) });
        judge('트레이', lang, await look(pg));
        ok(order.length > 10 && !rows.some(r => r.includes('?')), `트레이 ${lang}: tray.rs 항목 ${order.length}개를 모두 읽음`);
        await ctx.close();
      }
      // 4. 공방 첫 화면
      {
        const { ctx, pg, errs } = await page(b, lang, 1280, 860);
        const U = `http://127.0.0.1:${port}`;
        await ctx.route(u => /^https?:/.test(u.href) && !u.href.startsWith(U) && !u.pathname.endsWith('/i18n.js'), r => r.abort());
        for (let i = 0; i < 40; i++) { try { await pg.goto(`${U}/studio/index.html?app=1`); break; } catch (e) { await pg.waitForTimeout(250); } }
        await pg.waitForFunction(() => typeof mf !== 'undefined' && mf.on && typeof wiz !== 'undefined', null, { timeout: 30000 }).catch(() => {});
        await pg.waitForTimeout(1500);
        await pg.screenshot({ path: path.join(OUT, `공방-${lang}.png`) });
        judge('공방', lang, await look(pg));
        const bad = errs.filter(e => !/Failed to fetch|NetworkError|ERR_/.test(e));
        ok(!bad.length, `공방 ${lang}: 페이지 오류 없음${bad.length ? ' — ' + bad.join(' | ') : ''}`);
        await ctx.close();
      }
    }
  } finally {
    fake.kill();
    await b.close();
    fs.rmSync(chars, { recursive: true, force: true });
  }
  console.log(fails ? `\n실패 ${fails}개 — 사진·글: ${OUT}` : `\n모두 통과 — 사진·글: ${OUT}`);
  process.exit(fails ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
