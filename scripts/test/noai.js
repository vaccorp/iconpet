'use strict';
// 0.9.81 AI 없이 두면 펫이 잠만 자던 것
// — 화면 없는 크롬에서 ui/pet.html 실제 코드로(화면에 펫을 띄우지 않음).
// 쓰는 법: node scripts/test/noai.js [초=60]   (PW=<playwright 폴더>, PET_HTML=<다른 pet.html — 고치기 전 것과 견줄 때>)
// 보는 것: 네 마리를 AI 연결 0개(conn connected:false) 판과 AI 있는 판에 같이 놓고 같은 시간 동안 0.5초마다 그림을 봄
//  1. AI 0개 판: 잠 그림 비율이 낮음(35% 아래) · 네 마리 모두 두 번 넘게 자리를 옮기거나 몸짓을 함
//  2. AI 0개 판과 AI 있는 판의 잠 비율 차이가 작음(AI 가 있을 때의 동작은 그대로) · 'AI 연결이 필요해요' 말풍선은 그대로 뜸
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), SECS = Number(process.argv[2]) || 60;
const PET = process.env.PET_HTML ? path.resolve(process.env.PET_HTML) : path.join(ROOT, 'ui/pet.html');
const W = 1920, H = 1080;
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const open = async connected => {
    const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'light', deviceScaleFactor: 1 });
    await ctx.route('**/*', r => {
      const u = new URL(r.request().url());
      if (u.host !== 'pet.test') return r.abort();
      let f = u.pathname === '/ui/pet.html' ? PET : path.join(ROOT, decodeURIComponent(u.pathname));
      if (!fs.existsSync(f) && /move-(fly|fall|land|jump)\.png$/.test(f)) f = f.replace(/move-[\w-]+\.png$/, 'move-walk.png');
      if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
      r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
    });
    const pg = await ctx.newPage(), errs = [];
    pg.on('pageerror', e => errs.push(e.message));
    await pg.goto('http://pet.test/ui/pet.html?test');
    await pg.waitForFunction(() => window.pet && window.petTest);
    const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'climb', 'cling', 'jump'];
    await pg.evaluate(([MOVES, connected]) => {
      window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'win', wander: true,
        moves: { rooki: MOVES, nyangky: MOVES, mungky: MOVES }, ext: 'png', spots: {},
        pets: [{ id: 'a', name: '루키', character: 'rooki' }, { id: 'b', name: '냥키', character: 'nyangky' }, { id: 'c', name: '멍키', character: 'mungky' }, { id: 'd', name: '루키 2', character: 'rooki' }] });
      window.pet.on({ type: 'conn', connected, checking: false });
    }, [MOVES, connected]);
    await pg.waitForFunction(() => petTest.all().length === 4 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
    return { ctx, pg, errs };
  };
  try {
    const off = await open(false), on = await open(true);
    const sample = pg => pg.evaluate(() => petTest.all().map(p => ({ id: p.id, art: p.root.dataset.art || '', act: p.ov.act, x: Math.round(p.ov.x), wall: !!p.ov.wall,
      bubble: p.bubbleOn ? (p.root.querySelector('.bubble') || {}).textContent || '말풍선' : '' })));
    const stat = { off: { n: 0, sleep: 0, moves: {}, last: {}, bubble: '' }, on: { n: 0, sleep: 0, moves: {}, last: {}, bubble: '' } };
    const add = (s, list) => {
      for (const q of list) {
        s.n++; if (q.art === 'sleep') s.sleep++;
        const key = `${q.art}|${q.act}|${q.x}|${q.wall}`;
        if (s.last[q.id] !== undefined && s.last[q.id] !== key) s.moves[q.id] = (s.moves[q.id] || 0) + 1;
        s.last[q.id] = key;
        if (q.bubble && !s.bubble) s.bubble = q.bubble;
      }
    };
    const t0 = Date.now();
    while (Date.now() - t0 < SECS * 1000) {
      add(stat.off, await sample(off.pg)); add(stat.on, await sample(on.pg));
      await off.pg.waitForTimeout(500);
    }
    const pct = s => Math.round(s.sleep / Math.max(1, s.n) * 100);
    const changed = s => ['a', 'b', 'c', 'd'].map(id => s.moves[id] || 0);
    console.log(`AI 0개: 잠 그림 ${pct(stat.off)}% · 펫마다 바뀐 횟수 ${changed(stat.off).join('/')} · AI 있음: 잠 그림 ${pct(stat.on)}% · ${changed(stat.on).join('/')} (${SECS}초, 0.5초마다)`);
    ok(pct(stat.off) < 35, `AI 0개여도 잠은 가끔만(${pct(stat.off)}%)`);
    ok(changed(stat.off).every(n => n >= 2), `AI 0개여도 네 마리 모두 움직이고 몸짓함(${changed(stat.off).join('/')})`);
    ok(Math.abs(pct(stat.off) - pct(stat.on)) <= 25, `AI 0개와 AI 있음의 잠 비율 차이가 작음(${pct(stat.off)}% · ${pct(stat.on)}%)`);
    ok(/AI 연결/.test(stat.off.bubble), `AI 0개면 연결 안내 말풍선은 그대로(${stat.off.bubble || '없음'})`);
    ok(!off.errs.length && !on.errs.length, `화면 오류 없음${off.errs.length || on.errs.length ? ' — ' + [...off.errs, ...on.errs].join(' / ') : ''}`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}개` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
