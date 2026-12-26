'use strict';
// 게임 모드 벽 붙기 → 스페이스 반대쪽 점프 시험 — 화면 없는 크롬에서 ui/pet.html 실제 코드로.
// 쓰는 법: node scripts/test/wall-jump.js [사진 폴더]   (PW=<playwright 폴더>)
// 보는 것:
//  1. 오른쪽 벽에 붙어 위 방향키를 누른 채(반복 입력 포함) 스페이스 → 즉시 점프(act=fall·wall=null·face=left), 벽에 다시 안 붙고 왼쪽으로 포물선 이동
//  2. 왼쪽 벽에 붙어 위 방향키를 누른 채 스페이스 → 즉시 점프(face=right), 벽에 다시 안 붙고 오른쪽으로 이동
//  3. 천장 끝까지 오른 벽 상태에서 위 키 + 스페이스 → 천장에 막혀도 덜덜거리지 않고 반대쪽으로 떨어져 나감
//  4. 벽 쪽 방향키 + 위 키를 같이 누른 채 스페이스 → 벽을 차고 반대쪽으로 떨어져 나감
//  5. 창 옆 벽에서 위 키 + 스페이스 → 같은 창 벽에 다시 안 붙고 반대쪽으로 점프
//  6. 벽에서 위 키를 누른 채 반대쪽 방향키로 손 놓기 → 매 프레임 다시 붙지 않고 떨어짐
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/wall-jump-shots'));
const W = 1920, H = 1080;
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.js': 'text/javascript', '.json': 'application/json', '.css': 'text/css' };
let fails = 0;
const ok = (cond, msg) => { console.log(`${cond ? '통과' : '실패'} · ${msg}`); if (!cond) fails++; };

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'light', deviceScaleFactor: 1 });
  await ctx.route('**/*', r => {
    const u = new URL(r.request().url());
    if (u.host !== 'pet.test') return r.abort();
    const f = path.join(ROOT, decodeURIComponent(u.pathname));
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });

  const MOVES = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'climb', 'cling'];
  await pg.goto('http://pet.test/ui/pet.html?test');
  await pg.waitForFunction(() => window.pet && window.petTest);
  await pg.evaluate(MOVES => {
    window.ipc = { postMessage: () => {} };
    window.pet.on({ type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true,
      moves: { rooki: MOVES }, ext: 'png', pets: [{ id: 'a', name: '루키', character: 'rooki' }], spots: {} });
    window.pet.on({ type: 'conn', connected: true, checking: false });
  }, MOVES);
  await pg.waitForFunction(() => petTest.all().length && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });

  const keyEv = (type, code, key, repeat = false) => pg.evaluate(([type, code, key, repeat]) => {
    document.dispatchEvent(new KeyboardEvent(type, { code, key, repeat, bubbles: true, cancelable: true }));
  }, [type, code, key, repeat]);
  const state = () => pg.evaluate(() => {
    const T = petTest, a = T.petOf('a'), g = T.gm;
    return { x: a.ov.x, y: g.y, act: a.ov.act, wall: a.ov.wall, face: g.face, vx: g.vx, vy: g.vy, draw: T.gmDraw.name };
  });
  const attachWall = async (side, yPos) => {
    await pg.evaluate(([side, yPos]) => {
      const T = petTest, a = T.petOf('a');
      T.gmEnd();
      T.place(a, side === 'r' ? innerWidth - 96 : 0);
      T.gmStart(a);
      T.gm.y = yPos;
      const w = T.gmWallAt(a);
      if (!w) throw new Error('벽을 찾지 못함: ' + side);
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'ArrowUp', key: 'ArrowUp', bubbles: true, cancelable: true }));
    }, [side, yPos]);
    await pg.waitForTimeout(80);
  };

  try {
    // 1. 오른쪽 벽 + 위 키 누른 채(반복 포함) 스페이스
    await attachWall('r', 560);
    const r0 = await state();
    ok(r0.wall === 'r' && r0.act === 'cling', `오른쪽 벽 붙기 확인(wall=${r0.wall}, act=${r0.act}, x=${Math.round(r0.x)})`);
    await keyEv('keydown', 'Space', ' ');
    const rImm = await state();
    ok(rImm.act === 'fall' && !rImm.wall && rImm.face === 'left' && rImm.vx < -150 && rImm.vy < -400,
      `오른쪽 벽 스페이스 직후 점프 전환(act=${rImm.act}, wall=${rImm.wall}, face=${rImm.face}, vx=${Math.round(rImm.vx)}, vy=${Math.round(rImm.vy)})`);
    let rRegrab = false, rMinY = rImm.y;
    for (let i = 0; i < 8; i++) {
      await keyEv('keydown', 'ArrowUp', 'ArrowUp', true); // OS 위 키 반복 입력 흉내
      await pg.waitForTimeout(45);
      const s = await state();
      if (s.wall) rRegrab = true;
      if (s.y < rMinY) rMinY = s.y;
      if (i === 3) await pg.screenshot({ path: path.join(OUT, 'wall-jump-right.png') });
    }
    const r1 = await state();
    ok(!rRegrab && r1.x < r0.x - 60 && rMinY < r0.y - 40,
      `오른쪽 벽→왼쪽 점프 유지(재붙기=${rRegrab}, x ${Math.round(r0.x)}→${Math.round(r1.x)}, 최고높이 y=${Math.round(rMinY)} < ${Math.round(r0.y)})`);
    await keyEv('keyup', 'Space', ' ');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');

    // 2. 왼쪽 벽 + 위 키 누른 채 스페이스
    await attachWall('l', 560);
    const l0 = await state();
    ok(l0.wall === 'l' && l0.act === 'cling', `왼쪽 벽 붙기 확인(wall=${l0.wall}, x=${Math.round(l0.x)})`);
    await keyEv('keydown', 'Space', ' ');
    const lImm = await state();
    ok(lImm.act === 'fall' && !lImm.wall && lImm.face === 'right' && lImm.vx > 150 && lImm.vy < -400,
      `왼쪽 벽 스페이스 직후 점프 전환(act=${lImm.act}, face=${lImm.face}, vx=${Math.round(lImm.vx)}, vy=${Math.round(lImm.vy)})`);
    let lRegrab = false;
    for (let i = 0; i < 8; i++) {
      await keyEv('keydown', 'ArrowUp', 'ArrowUp', true);
      await pg.waitForTimeout(45);
      if ((await state()).wall) lRegrab = true;
    }
    const l1 = await state();
    ok(!lRegrab && l1.x > l0.x + 60, `왼쪽 벽→오른쪽 점프 유지(재붙기=${lRegrab}, x ${Math.round(l0.x)}→${Math.round(l1.x)})`);
    await keyEv('keyup', 'Space', ' ');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');

    // 3. 천장 끝까지 오른 벽 + 위 키 누른 채 스페이스
    await attachWall('r', 0);
    await keyEv('keydown', 'Space', ' ');
    let cRegrab = false;
    for (let i = 0; i < 7; i++) {
      await keyEv('keydown', 'ArrowUp', 'ArrowUp', true);
      await pg.waitForTimeout(45);
      if ((await state()).wall) cRegrab = true;
    }
    const c1 = await state();
    ok(!cRegrab && c1.x < r0.x - 50, `천장 끝 벽에서도 재붙기 없이 반대쪽 이동(재붙기=${cRegrab}, x=${Math.round(c1.x)})`);
    await keyEv('keyup', 'Space', ' ');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');

    // 4. 벽 쪽 방향키(오른쪽) + 위 키를 같이 누른 채 스페이스
    await attachWall('r', 560);
    await keyEv('keydown', 'ArrowRight', 'ArrowRight');
    await keyEv('keydown', 'Space', ' ');
    await pg.waitForTimeout(160);
    const push1 = await state();
    ok(!push1.wall && push1.x < r0.x - 25, `벽 쪽 방향키를 같이 눌러도 반대쪽으로 차고 나감(wall=${push1.wall}, x ${Math.round(r0.x)}→${Math.round(push1.x)})`);
    await keyEv('keyup', 'Space', ' ');
    await keyEv('keyup', 'ArrowRight', 'ArrowRight');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');

    // 5. 창 옆 벽에서 위 키 + 스페이스
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a');
      T.gmEnd();
      window.pet.on({ type: 'world', wins: [['w1', 800, 200, 500, 700, 1]], icons: [] });
      T.place(a, 800 - 96);
      T.gmStart(a);
      T.gm.y = 500;
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'ArrowUp', key: 'ArrowUp', bubbles: true, cancelable: true }));
    });
    await pg.waitForTimeout(80);
    const w0 = await state();
    await keyEv('keydown', 'Space', ' ');
    let wRegrab = false;
    for (let i = 0; i < 7; i++) {
      await keyEv('keydown', 'ArrowUp', 'ArrowUp', true);
      await pg.waitForTimeout(45);
      if ((await state()).wall) wRegrab = true;
    }
    const w1 = await state();
    ok(w0.wall === 'r' && !wRegrab && w1.x < w0.x - 50,
      `창 옆 벽에서도 재붙기 없이 반대쪽 점프(초기wall=${w0.wall}, 재붙기=${wRegrab}, x ${Math.round(w0.x)}→${Math.round(w1.x)})`);
    await keyEv('keyup', 'Space', ' ');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');
    await pg.evaluate(() => window.pet.on({ type: 'world', wins: [], icons: [] }));

    // 6. 벽에서 위 키를 누른 채 반대쪽 방향키로 손 놓기
    await attachWall('r', 560);
    await keyEv('keydown', 'ArrowLeft', 'ArrowLeft');
    let relRegrab = false;
    for (let i = 0; i < 6; i++) {
      await keyEv('keydown', 'ArrowUp', 'ArrowUp', true);
      await pg.waitForTimeout(45);
      if ((await state()).wall) relRegrab = true;
    }
    const rel1 = await state();
    ok(!relRegrab && rel1.x < r0.x - 20, `위 키 누른 채 반대 방향키 손 놓기도 재붙기 없음(재붙기=${relRegrab}, x ${Math.round(r0.x)}→${Math.round(rel1.x)})`);
    await keyEv('keyup', 'ArrowLeft', 'ArrowLeft');
    await keyEv('keyup', 'ArrowUp', 'ArrowUp');

    ok(errs.length === 0, `콘솔·페이지 오류 없음(${errs.length}건${errs.length ? ': ' + errs[0] : ''})`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}건` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
