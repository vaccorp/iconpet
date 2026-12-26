'use strict';
// 넣은 펫 칸 시험(지우기 확인 · 폴더 열기) — 화면 없는 크롬(화면에 창·펫을 띄우지 않음), 시험 모드 app.html 만(서버·실제 앱 없음)
// 쓰는 법: node scripts/test/char-del.js [사진 폴더]   (PW=<playwright 폴더>, 기본 사진 폴더 target/char-del-shots)
// 보는 것 (앱 언어 ko·en 마다, 펫 설정 서랍 760×600):
//  1. × 를 누르면 바로 지우지 않고 그 칸에서 확인이 뜬다(char_delete 신호 0번)
//  2. [그만두기] → 확인이 닫히고 칸이 그대로(char_delete 0번)
//  3. 다시 × → [지우기] 를 눌러야 char_delete 가 그 번호로 한 번 간다. 기본 펫 자리를 대신한 칸도 같은 '지울까요?'(되돌리기·원래대로 없음)
//     → 지우면 목록에서 사라지고 앱 안 기본 그림으로 되돌아오지 않음
//  4. 폴더 단추 → char_folder 가 그 번호로 간다(지우지 않음)
//  5. en 화면에 한글이 남지 않고 확인의 단추·글이 넘치지 않는다
//  6. 펫 설정 아래 띠 [이 펫 지우기] → 확인 한 번 '○○를 지울까요? [그만두기][지우기]'(보내기 글 없음), 확인 전엔 pet_delete 안 감
//  7. 펫 설정을 연 채 그 펫이 쓰던 캐릭터를 지우면 머리의 펫 그림이 바로 바뀐 캐릭터로
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/char-del-shots'));
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript; charset=utf-8', '.json': 'application/json', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.webp': 'image/webp' };
const DICT = fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8').trim();
const JS = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8');
const uiJs = l => JS.replace('/*I18N*/', () => l === 'ko' ? "window.__L = 'ko'; window.__T = {};" : `window.__L = 'en'; window.__T = ${JSON.stringify(JSON.parse(DICT))};`);
const CHARS = [{ id: 'rooki', name: '루키' }, { id: 'nyangky', name: '냥키' }, { id: 'mungky', name: '멍키' },
  { id: 'u1a2b3c4d5', name: '콩이', custom: true, from: 'rooki', moves: ['idle', 'walk'] },
  { id: 'u9z8y7x6w5', name: '멍키', custom: true, from: 'mungky', over: 'mungky', moves: ['idle', 'walk'] }];
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    for (const lang of ['ko', 'en']) {
      const ctx = await b.newContext({ viewport: { width: 760, height: 600 }, colorScheme: 'light', deviceScaleFactor: 1 });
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
      await pg.goto(`http://pet.test/ui/app.html?oslang=${lang}`);
      await pg.waitForFunction(() => window.app && document.body.dataset.view === 'chat', null, { timeout: 15000 });
      // 보낸 신호를 적어 둠(시험 모드의 가짜 껍데기는 그대로 두고 그 위에서 받아 적기만)
      await pg.evaluate(chars => {
        window.__sent = [];
        const old = window.ipc.postMessage.bind(window.ipc);
        window.__old = old; // 시험 모드 가짜 껍데기에 바로(7번: 쓰던 캐릭터 지우기)
        window.__chars = chars;
        // 시험 모드 가짜 껍데기는 이 시험이 넣은 펫을 모름 → 지우기 신호는 받아 적고 앱이 답하듯 줄어든 목록만 돌려줌
        window.ipc.postMessage = s => {
          const m = JSON.parse(s); window.__sent.push(m);
          if (m.cmd === 'char_delete') { const gone = window.__chars.find(c => c.id === m.id); window.__chars = window.__chars.filter(c => c.id !== m.id && !(gone && gone.over && c.id === gone.over)); window.app.on({ type: 'pack', state: 'removed', id: m.id, back: 'rooki', characters: window.__chars }); return; }
          old(s);
        };
        window.app.on({ type: 'pack', state: 'cancel', characters: chars });
        window.app.on({ type: 'view', view: 'pet_settings' });
      }, CHARS);
      await pg.waitForSelector('.char-cell', { timeout: 5000 });
      const sent = name => pg.evaluate(n => window.__sent.filter(m => m.cmd === n), name);
      const cell = i => pg.locator('.char-cell').nth(i);
      ok(await pg.locator('.char-cell').count() === 2, `${lang}: 넣은 펫 칸 둘(콩이·동작 더한 멍키)`);

      await pg.evaluate(() => document.querySelector('.chars').scrollIntoView({ block: 'center' })); // 사진에 캐릭터 칸이 한가운데 오게
      // 올리면 단추 둘(폴더·지우기)
      await cell(0).hover();
      await pg.waitForTimeout(150);
      await pg.screenshot({ path: path.join(OUT, `펫목록-${lang}.png`) });
      ok(await cell(0).locator('.char-acts button').count() === 2, `${lang}: 칸마다 폴더·지우기 단추 둘`);

      // 1·2. × → 확인 → 그만두기
      await cell(0).locator('.char-del').click();
      await pg.waitForSelector('.char-cell .confirm');
      await pg.screenshot({ path: path.join(OUT, `지우기확인-${lang}.png`) });
      ok((await sent('char_delete')).length === 0, `${lang}: ×를 눌러도 바로 지우지 않음`);
      const q = await pg.locator('.char-cell .confirm').first().innerText();
      ok(/콩이/.test(q) && (lang === 'ko' ? /지울까요/.test(q) : /Delete/.test(q)), `${lang}: 확인 글 — ${q.replace(/\s+/g, ' ')}`);
      const over = await pg.evaluate(() => [...document.querySelectorAll('.char-cell .confirm, .char-cell .confirm *')].filter(e => e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && getComputedStyle(e).overflow === 'visible').map(e => e.textContent.trim().slice(0, 30)));
      ok(over.length === 0, `${lang}: 확인 안에서 넘친 글 없음${over.length ? ' — ' + over.join(' | ') : ''}`);
      await cell(0).locator('.confirm .btn.ghost').click();
      ok(await pg.locator('.char-cell .confirm').count() === 0 && await cell(0).locator('.char-opt').count() === 1 && await cell(0).locator('.char-acts').count() === 1, `${lang}: 그만두기 → 칸이 그대로`);
      ok((await sent('char_delete')).length === 0, `${lang}: 그만두기 뒤에도 지운 신호 없음`);

      // 3. × → 지우기 → 그 번호로 한 번
      await cell(0).locator('.char-del').click();
      await cell(0).locator('.confirm .btn.danger').click();
      const del = await sent('char_delete');
      ok(del.length === 1 && del[0].id === 'u1a2b3c4d5', `${lang}: 지우기를 눌러야 지움(신호 ${del.length}번, 번호 ${del[0] && del[0].id})`);
      await pg.waitForTimeout(300);
      ok(await pg.locator('.char-cell').count() === 1, `${lang}: 지운 칸이 목록에서 빠짐`);

      // 4. 폴더 단추
      await cell(0).locator('.char-fol').click();
      const fol = await sent('char_folder');
      ok(fol.length === 1 && fol[0].id === 'u9z8y7x6w5', `${lang}: 폴더 단추 → char_folder 가 그 번호로(${fol[0] && fol[0].id})`);
      ok((await sent('char_delete')).length === 1, `${lang}: 폴더 단추는 지우지 않음`);

      // 5. en 에 한글이 남지 않음(펫 이름 빼고)
      if (lang === 'en') {
        const txt = await pg.evaluate(() => [...document.querySelectorAll('.char-cell [title],.char-cell [aria-label]')].map(e => e.title + ' ' + e.getAttribute('aria-label')).join(' '));
        ok(!/[가-힣]/.test(txt.replace(/콩이|멍키/g, '')), `en: 단추 이름에 한글 없음 — ${txt.trim().slice(0, 80)}`);
      }

      // 기본 펫 자리를 대신한 칸도 같은 물음·[지우기] → 지우면 사라지고 기본 그림으로 되돌아오지 않음
      await cell(0).locator('.char-del').click();
      const q2 = await pg.locator('.char-cell .confirm').first().innerText();
      ok(lang === 'ko' ? /멍키를 지울까요/.test(q2) && /지우기/.test(q2) && !/되돌|원래대로/.test(q2) : /Delete 멍키\?/.test(q2) && !/restore|reset/i.test(q2), `${lang}: 기본 자리 칸도 '지울까요?' 하나 — ${q2.replace(/\s+/g, ' ')}`);
      await pg.screenshot({ path: path.join(OUT, `지우기확인-기본자리-${lang}.png`) });
      await pg.evaluate(() => { window.__sent = []; });
      await cell(0).locator('.confirm .btn.danger').click();
      await pg.waitForTimeout(300);
      const del2 = await pg.evaluate(() => (window.__sent || []).filter(m => m.cmd === 'char_delete'));
      ok(del2.length === 1 && del2[0].id === 'u9z8y7x6w5', `${lang}: 기본 자리 칸도 [지우기]로 지움`);
      ok(await pg.locator('.char-cell').count() === 0, `${lang}: 지운 멍키 칸이 목록에서 빠짐`);

      // 6. 펫 설정 아래 띠 [이 펫 지우기](예전 이름 '이 펫 보내기'): 확인 한 번 '○○를 지울까요? [그만두기][지우기]'
      const foot = pg.locator('.sheet-acts .btn.danger');
      const fl = (await foot.innerText()).trim();
      ok(lang === 'ko' ? fl === '이 펫 지우기' : fl === 'Delete this pet', `${lang}: 아래 띠 단추 이름 — ${fl}`);
      if (await foot.isEnabled()) {
        await foot.click();
        const fq = (await pg.locator('.foot-confirm').innerText()).replace(/\s+/g, ' ');
        ok(lang === 'ko' ? /를 지울까요\?|을 지울까요\?/.test(fq) && /그만두기/.test(fq) && /지우기/.test(fq) && !/보내|원래대로|되돌/.test(fq) : /Delete .+\?/.test(fq) && /Cancel/.test(fq) && !/send|restore/i.test(fq), `${lang}: 펫 지우기 확인 한 번 — ${fq}`);
        await pg.screenshot({ path: path.join(OUT, `펫지우기확인-${lang}.png`) });
        ok((await sent('pet_delete')).length === 0, `${lang}: 펫 지우기도 확인 전엔 안 지움`);
        await pg.locator('.foot-confirm .btn.ghost').click();
      } else ok(false, `${lang}: 아래 띠 지우기 단추가 꺼져 있음(펫 하나뿐?)`);

      // 7. 펫 설정을 연 채 그 펫이 쓰던 캐릭터를 지우면 머리의 펫 그림도 바로 바뀐 캐릭터로(지운 루키 얼굴이 남아 보였음)
      const faceOf = () => pg.evaluate(() => { const i = document.querySelector('#sheetPet img'); return i ? decodeURIComponent(i.getAttribute('src')).split('/').slice(-2, -1)[0] : ''; });
      const before = await faceOf();
      await pg.evaluate(id => window.__old(JSON.stringify({ cmd: 'char_delete', id })), before);
      await pg.waitForTimeout(300);
      const after = await faceOf();
      ok(before && after && after !== before, `${lang}: 쓰던 캐릭터를 지우면 머리 그림도 바뀜(${before} → ${after})`);
      ok(!errs.length, `${lang}: 페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
      await ctx.close();
    }
  } finally { await b.close(); }
  console.log(fails ? `실패 ${fails}` : '모두 통과');
  console.log('사진:', OUT);
  process.exit(fails ? 1 : 0);
})();
