'use strict';
// 받은 펫 빠진 모션 표시 시험 — 헤드리스 크롬(화면에 창·펫을 띄우지 않음)
// 쓰는 법: node scripts/test/missing-motions.js [사진 폴더]
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/missing-motions-shots'));
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript; charset=utf-8', '.json': 'application/json', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.webp': 'image/webp' };
const DICT = fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8').trim();
const JS = fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8');
const uiJs = l => JS.replace('/*I18N*/', () => l === 'ko' ? "window.__L = 'ko'; window.__T = {};" : `window.__L = 'en'; window.__T = ${JSON.stringify(JSON.parse(DICT))};`);
const ALL24 = ['idle', 'walk', 'turn', 'think', 'work', 'sleep', 'hello', 'cheer', 'sad', 'look', 'climb', 'cling', 'fly', 'surprised', 'ouch', 'angry', 'love', 'shy', 'bored', 'jump', 'fall', 'land', 'dance', 'wallplay'];
const CHARS = [
  { id: 'u9a138a8935', name: '복댕이', custom: true, from: 'rooki', official: 'refbok', moves: ALL24, missing: [], broken: [] },
  { id: 'u0fdd34cbe9', name: '루키', custom: true, from: 'rooki', official: 'refrooki', moves: ALL24.filter(m => m !== 'wallplay'), missing: ['wallplay'], broken: [] },
  { id: 'u1111111111', name: '리트리버', custom: true, from: 'mungky', moves: ALL24.filter(m => m !== 'land' && m !== 'wallplay'), missing: ['land', 'wallplay'], broken: [] },
  { id: 'ub79c63f9c4', name: '호롱이', custom: true, from: 'rooki', moves: [], missing: ALL24, broken: [] },
  { id: 'u2222222222', name: '깨진펫', custom: true, from: 'nyangky', moves: ALL24.filter(m => m !== 'walk' && m !== 'fly'), missing: ['walk', 'fly'], broken: ['walk', 'fly'] },
];
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    for (const lang of ['ko', 'en']) {
      const ctx = await b.newContext({ viewport: { width: 760, height: 640 }, colorScheme: 'light', deviceScaleFactor: 1 });
      await ctx.route('**/*', r => {
        const u = new URL(r.request().url());
        if (u.pathname.endsWith('/i18n.js')) return r.fulfill({ status: 200, contentType: TYPES['.js'], body: uiJs(lang) });
        if (u.host !== 'pet.test') return r.fallback();
        // 시험용 가짜 커스텀 캐릭터 얼굴은 기본 캐릭터 face.png 로 대체
        if (/\/characters\/u[0-9a-f]+\/face\.png$/.test(u.pathname)) {
          return r.fulfill({ status: 200, contentType: 'image/png', body: fs.readFileSync(path.join(ROOT, 'assets/characters/rooki/face.png')) });
        }
        const f = path.join(ROOT, decodeURIComponent(u.pathname));
        if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
        r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
      });
      const pg = await ctx.newPage(), errs = [];
      pg.on('pageerror', e => errs.push(e.message));
      await pg.goto(`http://pet.test/ui/app.html?oslang=${lang}`);
      await pg.waitForFunction(() => window.app && document.body.dataset.view === 'chat', null, { timeout: 15000 });
      await pg.evaluate(chars => {
        window.app.on({ type: 'pack', state: 'cancel', characters: chars });
        window.app.on({ type: 'view', view: 'pet_settings' });
      }, CHARS);
      await pg.waitForSelector('.char-cell', { timeout: 5000 });
      await pg.evaluate(() => document.querySelector('.chars').scrollIntoView({ block: 'center' }));

      // 1. 각 칸의 배지·색 상태 확인
      const state = await pg.evaluate(() => [...document.querySelectorAll('.chars .char-opt[data-id]')].map(b => ({
        id: b.dataset.id,
        warn: b.classList.contains('miss-warn'),
        bad: b.classList.contains('miss-bad'),
        badge: b.querySelector('.char-miss')?.textContent.trim() || '',
        title: b.title || '',
      })));
      const by = id => state.find(x => x.id === id);
      ok(!by('u9a138a8935').warn && !by('u9a138a8935').bad && by('u9a138a8935').badge === '', `${lang}: 복댕이(24/24) 배지 없음`);
      ok(by('u0fdd34cbe9').warn && !by('u0fdd34cbe9').bad && by('u0fdd34cbe9').badge === '1', `${lang}: 루키(1 빠짐) 주의 배지 1`);
      ok(by('u1111111111').warn && !by('u1111111111').bad && by('u1111111111').badge === '2', `${lang}: 리트리버(2 빠짐) 주의 배지 2`);
      ok(by('ub79c63f9c4').bad && by('ub79c63f9c4').badge === '24', `${lang}: 호롱이(0/24) 빨강 배지 24`);
      ok(by('u2222222222').bad && by('u2222222222').badge === '2', `${lang}: 깨진펫(파일 손상) 빨강 배지 2`);

      // 2. 리트리버 선택 → 빠진 모션 칩 2개 표시 + 대표 사진 저장
      await pg.locator('.char-opt[data-id="u1111111111"]').click();
      await pg.waitForSelector('.char-miss-box:not([hidden])');
      const chips2 = await pg.locator('.char-miss-box .char-miss-chip').allInnerTexts();
      ok(chips2.length === 2, `${lang}: 리트리버 빠진 모션 칩 2개 (${chips2.join(', ')})`);
      if (lang === 'ko') await pg.screenshot({ path: path.join(OUT, '빠진모션-주의-ko.png') });

      // 3. 호롱이 선택 → 빨강 박스 + 24칩 표시
      await pg.locator('.char-opt[data-id="ub79c63f9c4"]').click();
      const isBadBox = await pg.locator('.char-miss-box.bad').count();
      const chips24 = await pg.locator('.char-miss-box .char-miss-chip').count();
      ok(isBadBox === 1 && chips24 === 24, `${lang}: 호롱이 선택 시 빨강 표시·칩 24개`);
      if (lang === 'ko') await pg.screenshot({ path: path.join(OUT, '빠진모션-없음-ko.png') });

      // 4. 복댕이(완전한 펫) 선택 → 빠진 모션 상자 숨김
      await pg.locator('.char-opt[data-id="u9a138a8935"]').click();
      ok(await pg.locator('.char-miss-box:not([hidden])').count() === 0, `${lang}: 빠진 모션 없는 펫 선택 시 표시 숨김`);

      // 5. 영어 화면 한글 누출 없음
      if (lang === 'en') {
        await pg.locator('.char-opt[data-id="u1111111111"]').click();
        const txt = await pg.evaluate(() => [
          document.querySelector('.char-miss-box')?.innerText || '',
          ...[...document.querySelectorAll('.char-opt[data-id]')].map(b => b.title || ''),
        ].join(' '));
        ok(!/[가-힣]/.test(txt), `en: 빠진 모션 UI·툴팁에 한글 없음 — ${txt.slice(0, 100)}`);
      }
      ok(!errs.length, `${lang}: 페이지 오류 없음${errs.length ? ' — ' + errs.join(' | ') : ''}`);
      await ctx.close();
    }
  } finally { await b.close(); }
  console.log(fails ? `실패 ${fails}` : '모두 통과');
  console.log('사진:', OUT);
  process.exit(fails ? 1 : 0);
})();
