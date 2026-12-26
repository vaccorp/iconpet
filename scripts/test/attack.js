'use strict';
// 게임 모드 때리기 + 파이팅 모드 공격 모션·거리 시험 — 화면 없는 크롬에서 ui/pet.html 실제 코드로.
// 쓰는 법: node scripts/test/attack.js [사진 폴더]   (PW=<playwright 폴더>)
// 보는 것:
//  1. 게임 모드 때리기(공격 모션 x-attack-punch 보유): 몸 덜컹(body.animate) 없이 모션 재생 · 재생 중 F 연타해도 끊지 않고 끝 프레임까지 재생 · 끝난 뒤 다음 때리기 이어 감
//  2. 때릴 대상(아이콘·다른 펫·창 옆)에 너무 붙어 겹쳤을 때 알맞은 거리로 물러서서 때림(연속 때리기에도 자리 유지)
//  3. 공격 모션이 없는 펫은 기존처럼 몸으로 덤빔(body.animate) 유지
//  3-1. 그림을 푸는 데 오래 걸려도(느린 PC) 게임 모드를 켜고 처음 누른 때리기가 끝 프레임까지 보임
//  3-2. 게임 모드에서 1분 넘게 쉬다 때려도 멈칫하지 않고 바로 보임
//  4. 파이팅 모드(공격 모션 보유 펫): 두 펫이 겹치지 않는 거리(>= 1.2 * S)로 마주 서서 lunge 덜컹 없이 공격 모션 재생 · 끝 프레임까지 안 잘림 · 오른쪽 펫은 왼쪽을 보고 좌우 반전
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/attack-shots'));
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
    let pth = decodeURIComponent(u.pathname);
    let f = path.join(ROOT, pth);
    // 시험용 공격 모션(x-attack-punch · attack): 실제 다중 프레임 APNG(move-walk.png)로 대체
    if (!fs.existsSync(f) && /\/move-(x-attack-[\w-]+|attack)\.png$/.test(pth)) {
      f = path.join(ROOT, pth.replace(/\/move-[\w-]+\.png$/, '/move-walk.png'));
    }
    if (!f.startsWith(ROOT) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.fulfill({ status: 404, body: '' });
    r.fulfill({ status: 200, contentType: TYPES[path.extname(f)] || 'application/octet-stream', body: fs.readFileSync(f) });
  });
  const pg = await ctx.newPage(), errs = [];
  // 오래 쉰 것처럼: 펫 화면의 시계를 앞으로 밀고 20초마다 도는 정리를 바로 부름
  await pg.addInitScript(() => {
    const real = performance.now.bind(performance), every = window.setInterval, frame = window.requestAnimationFrame; let skip = 0; const tidy = [];
    performance.now = () => real() + skip;
    window.requestAnimationFrame = f => frame.call(window, t => f(t + skip));
    window.setInterval = (f, ms, ...a) => { if (ms === 20000) tidy.push(f); return every.call(window, f, ms, ...a); };
    window.idleFor = ms => { skip += ms; for (const f of tidy) f(); return tidy.length; };
  });
  pg.on('pageerror', e => errs.push(e.message));
  pg.on('console', m => { const t = m.text(); if (m.type() === 'error' && !/404|ERR_/.test(t)) errs.push(t); });

  const BASE = ['idle', 'walk', 'turn', 'cheer', 'hello', 'think', 'work', 'sleep', 'climb', 'cling'];
  await pg.goto('http://pet.test/ui/pet.html?test');
  await pg.waitForFunction(() => window.pet && window.petTest);
  await pg.evaluate(BASE => {
    window.ipc = { postMessage: () => {} };
    window.pet.on({
      type: 'init', board: true, width: innerWidth, height: innerHeight, scale: 0, os: 'mac', wander: true,
      moves: { rooki: [...BASE, 'x-attack-punch'], nyangky: [...BASE, 'attack'], mungky: [...BASE] },
      once: { rooki: ['x-attack-punch'], nyangky: ['attack'] },
      ext: 'png',
      pets: [
        { id: 'a', name: '루키', character: 'rooki' },
        { id: 'b', name: '냥키', character: 'nyangky' },
        { id: 'c', name: '멍키', character: 'mungky' },
      ],
      spots: {},
    });
    window.pet.on({ type: 'conn', connected: true, checking: false });
  }, BASE);
  await pg.waitForFunction(() => petTest.all().length === 3 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 8000 });
  await pg.evaluate(() => {
    const T = petTest;
    window.__animLog = [];
    for (const p of T.all()) {
      clearTimeout(p.ov.t);
      const orig = p.body.animate.bind(p.body);
      p.body.animate = (kf, opt) => {
        window.__animLog.push({ id: p.id, kf: Array.isArray(kf) ? kf : [] });
        return orig(kf, opt);
      };
    }
  });

  try {
    // ---- 1. 게임 모드 때리기: 공격 모션(x-attack-punch) 끝 프레임까지 재생 + 몸 덜컹 없음 + 아이콘 거리 확보
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), b = T.petOf('b'), c = T.petOf('c');
      T.place(a, 500); T.place(b, 1200); T.place(c, 1500);
      window.pet.on({ type: 'world', wins: [], icons: [['ic1', 530, innerHeight - 80, 64, 64, '메모']] }); // 루키와 겹친 아이콘
      T.gmStart(a);
    });
    await pg.waitForTimeout(350); // gmStart 가 공격 모션 APNG 를 미리 받아 길이를 알도록 대기
    await pg.evaluate(() => { window.__animLog.length = 0; });
    await pg.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
    });
    await pg.waitForTimeout(60);
    const h1 = await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), r = a.cvRun, ic = T.st.icons[0];
      return {
        x: a.ov.x, gap: ic.x - (a.ov.x + 96), art: a.root.dataset.art, xatk: T.gm.xatk,
        hitN: T.gm.hitN, atkEnd: T.gm.atkEnd, now: performance.now(),
        t0: r && r.t0, frames: r && r.c && r.c.frames ? r.c.frames.length : 0,
        bodyAnims: window.__animLog.filter(x => x.id === 'a').length,
      };
    });
    ok(h1.art === 'x-attack-punch' && h1.xatk === 'x-attack-punch' && h1.frames > 1,
      `게임 모드 공격 모션 재생 시작(art=${h1.art}, frames=${h1.frames})`);
    ok(h1.bodyAnims === 0, `공격 모션 보유 펫은 몸 덜컹(body.animate) 없음(${h1.bodyAnims}회)`);
    ok(h1.gap >= 18 && h1.gap <= 58, `아이콘과 겹치지 않는 알맞은 거리에서 때림(x=${h1.x}, gap=${Math.round(h1.gap)}px)`);

    // 재생 중 F 연타 → 끊거나 재시작하지 않고 끝 프레임까지 도달하는지 확인
    await pg.waitForTimeout(160);
    await pg.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
    });
    const mid = await pg.evaluate(() => ({
      hitN: petTest.gm.hitN, t0: petTest.petOf('a').cvRun && petTest.petOf('a').cvRun.t0,
      bodyAnims: window.__animLog.filter(x => x.id === 'a').length,
    }));
    ok(mid.hitN === h1.hitN && mid.t0 === h1.t0 && mid.bodyAnims === 0,
      `재생 중 F 연타해도 모션 끊김·재시작·덜컹 없음(hitN ${h1.hitN}→${mid.hitN})`);

    // 끝 프레임까지 도달 확인
    let maxIdx = 0, totalFrames = h1.frames;
    for (let k = 0; k < 25; k++) {
      const s = await pg.evaluate(() => {
        const a = petTest.petOf('a'), r = a.cvRun;
        return { i: r ? r.i : -1, n: r && r.c && r.c.frames ? r.c.frames.length : 0, left: petTest.gm.atkEnd - performance.now() };
      });
      if (s.i > maxIdx) maxIdx = s.i;
      if (s.n > totalFrames) totalFrames = s.n;
      if (s.left <= -40) break;
      await pg.waitForTimeout(45);
    }
    ok(totalFrames > 1 && maxIdx === totalFrames - 1, `공격 모션 끝 프레임까지 재생 완료(도달 ${maxIdx}/${totalFrames - 1})`);

    // 모션 종료 뒤 다음 F 입력 → 새 때리기 정상 이어감 + 거리 그대로 유지
    await pg.waitForTimeout(40);
    const xBefore2 = await pg.evaluate(() => petTest.petOf('a').ov.x);
    await pg.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
    });
    await pg.waitForTimeout(40);
    const h2 = await pg.evaluate(() => ({
      hitN: petTest.gm.hitN, x: petTest.petOf('a').ov.x, t0: petTest.petOf('a').cvRun && petTest.petOf('a').cvRun.t0,
    }));
    ok(h2.hitN === h1.hitN + 1 && h2.t0 !== h1.t0 && h2.x === xBefore2,
      `모션 종료 후 다음 때리기 이어 감 · 자리 흔들림 없음(hitN ${h1.hitN}→${h2.hitN}, x=${h2.x})`);

    // ---- 2. 창 옆·다른 펫 가까이에서도 겹치지 않는 거리 확보
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a');
      T.gmEnd();
      window.pet.on({ type: 'world', wins: [['w1', 700, 200, 400, 880, 1]], icons: [] });
      T.place(a, 700 - 96); // 창 왼쪽 벽에 바짝 붙임
      T.gmStart(a);
      T.gm.face = 'right';
    });
    await pg.waitForTimeout(120);
    await pg.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
    });
    await pg.waitForTimeout(40);
    const winGap = await pg.evaluate(() => 700 - (petTest.petOf('a').ov.x + 96));
    ok(winGap >= 18, `창 옆에 바짝 붙어 때려도 알맞은 거리 확보(gap=${Math.round(winGap)}px)`);
    await pg.evaluate(() => { petTest.gmEnd(); window.pet.on({ type: 'world', wins: [], icons: [] }); });

    // ---- 3. 공격 그림이 없는 펫(멍키)은 기존처럼 몸으로 덤빔(body.animate) 유지
    await pg.evaluate(() => {
      const T = petTest, c = T.petOf('c');
      T.place(c, 800);
      T.gmStart(c);
      window.__animLog.length = 0;
    });
    await pg.waitForTimeout(80);
    await pg.evaluate(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
    });
    await pg.waitForTimeout(60);
    const noArtHits = await pg.evaluate(() => window.__animLog.filter(x => x.id === 'c').length);
    ok(noArtHits > 0, `공격 그림이 없는 펫은 기존 덤빔 움직임 유지(${noArtHits}회)`);
    await pg.evaluate(() => petTest.gmEnd());

    // ---- 3-1. 그림을 푸는 데 오래 걸리는 PC(칸마다 지연): 게임 모드를 켜고 바로 누른 첫 때리기도 끝 프레임까지 보임
    const slow = await pg.evaluate(async () => {
      const T = petTest, b = T.petOf('b'), real = window.createImageBitmap, out = { drawn: 0, top: -1, n: 0, first: 0 };
      window.createImageBitmap = async (...a) => { await new Promise(r => setTimeout(r, 40)); return real.call(window, ...a); };
      T.place(b, 900); T.gmStart(b);
      await new Promise(r => setTimeout(r, 120));
      const t0 = performance.now();
      document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
      document.dispatchEvent(new KeyboardEvent('keyup', { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
      while (performance.now() - t0 < 6000) {
        const r = b.cvRun;
        if (r && /-attack\.png/.test(r.c.url)) { if (!out.drawn++) out.first = Math.round(performance.now() - t0); out.top = Math.max(out.top, r.i); out.n = r.c.frames.length; }
        else if (out.drawn) break;
        await new Promise(r => requestAnimationFrame(r));
      }
      out.hits = T.gm.hitN; window.createImageBitmap = real; T.gmEnd();
      return out;
    });
    ok(slow.n > 1 && slow.top === slow.n - 1, `느린 PC 에서도 첫 때리기가 끝 프레임까지 보임(${slow.drawn ? `${slow.first}ms 뒤 시작, ${slow.top}/${slow.n - 1}` : '그림이 안 나옴'})`);

    // ---- 3-2. 게임 모드에서 1분 넘게 쉬다 때려도 바로 보임(그림을 다시 푸는 동안 멈추지 않음) · 게임 모드가 끝나면 내려놓음
    const rest = await pg.evaluate(async () => {
      const T = petTest, b = T.petOf('b'), real = window.createImageBitmap, wait = ms => new Promise(r => setTimeout(r, ms));
      const hit = async () => {
        const t0 = Date.now(), n = T.gm.hitN;
        for (const type of ['keydown', 'keyup']) document.dispatchEvent(new KeyboardEvent(type, { code: 'KeyF', key: 'f', bubbles: true, cancelable: true }));
        while (Date.now() - t0 < 5000) {
          const r = b.cvRun;
          if (T.gm.hitN > n && r && /-attack\.png/.test(r.c.url) && !r.off) return Date.now() - t0;
          await new Promise(r => requestAnimationFrame(r));
        }
        return 5000;
      };
      const kept = () => [...T.cvMem.values()].filter(c => /nyangky.*-attack\.png/.test(c.url)).length;
      window.createImageBitmap = async (...a) => { await wait(40); return real.call(window, ...a); };
      T.place(b, 900); T.gmStart(b);
      while (T.cvMem.size === 0 || [...T.cvMem.values()].some(c => c.busy)) await wait(50);
      const first = await hit(); await wait(1500);
      const jobs = window.idleFor(70000); await wait(100);
      const again = await hit(); await wait(1500);
      T.gmEnd(); window.createImageBitmap = real;
      for (let i = 0; i < 60 && b.cvRun && /-attack\.png/.test(b.cvRun.c.url); i++) await wait(50);
      window.idleFor(70000); await wait(100);
      const left = kept();
      return { first, again, jobs, left };
    });
    ok(rest.jobs > 0 && rest.again <= rest.first + 100, `1분 넘게 쉬다 때려도 바로 보임(바로 ${rest.first}ms · 쉰 뒤 ${rest.again}ms)`);
    ok(rest.left === 0, `게임 모드가 끝나고 1분 뒤에는 공격 그림을 내려놓음(남은 것 ${rest.left})`);

    // ---- 4. 파이팅 모드(루키 x-attack-punch vs 냥키 attack): 거리·공격 모션·끝 프레임·좌우 반전·lunge 없음
    await pg.evaluate(() => {
      const T = petTest, a = T.petOf('a'), b = T.petOf('b'), c = T.petOf('c');
      T.place(a, 620); T.place(b, 1020); T.place(c, 1700);
      c.fightOn = false;
      window.__animLog.length = 0;
      window.__f = T.fightGo(a, b);
    });
    await pg.waitForFunction(() => window.__f && window.__f.phase === 'brawl', null, { timeout: 15000 });
    let minGap = Infinity, sawLeftAtk = false, sawRightAtk = false, rightFlipped = false, maxFightIdx = 0, fightTotal = 0, shotDone = false;
    const t0 = Date.now();
    while (Date.now() - t0 < 20000) {
      const s = await pg.evaluate(() => {
        const f = window.__f, T = petTest;
        if (!f || f.phase !== 'brawl') return { brawl: false, phase: f ? f.phase : '' };
        const l = f.l, r = f.r;
        const gap = (T.curX(r) + 48) - (T.curX(l) + 48);
        const lArt = l.root.dataset.art || '', rArt = r.root.dataset.art || '';
        const rArtEl = r.cv && !r.cv.hidden ? r.cv : r.img;
        const rScale = getComputedStyle(rArtEl).scale;
        const lRun = l.cvRun, rRun = r.cvRun;
        const lr = lRun && lArt === 'x-attack-punch' ? { i: lRun.i, n: lRun.c.frames.length } : null;
        const rr = rRun && rArt === 'attack' ? { i: rRun.i, n: rRun.c.frames.length } : null;
        return { brawl: true, gap, lArt, rArt, rFace: r.root.dataset.face, rScale, lr, rr };
      });
      if (!s.brawl) break;
      if (s.gap < minGap) minGap = s.gap;
      if (s.lArt === 'x-attack-punch') sawLeftAtk = true;
      if (s.rArt === 'attack') {
        sawRightAtk = true;
        if (s.rFace === 'left' && /^-1/.test(String(s.rScale || ''))) rightFlipped = true;
      }
      for (const rr of [s.lr, s.rr]) {
        if (rr && rr.n > 1) {
          if (rr.i > maxFightIdx) maxFightIdx = rr.i;
          if (rr.n > fightTotal) fightTotal = rr.n;
        }
      }
      if (!shotDone && (sawLeftAtk || sawRightAtk)) {
        shotDone = true;
        await pg.screenshot({ path: path.join(OUT, 'fight-attack.png') });
      }
      await pg.waitForTimeout(40);
    }
    const lungeCount = await pg.evaluate(() => window.__animLog.filter(x =>
      (x.id === 'a' || x.id === 'b') && x.kf.some(k => /^-?6deg$/.test(String(k.rotate || '')))
    ).length);
    ok(minGap >= 115, `파이팅 모드 두 펫이 겹치지 않는 거리 유지(중심 간격 ${Math.round(minGap)}px >= 115px)`);
    ok(sawLeftAtk && sawRightAtk, `파이팅 모드 공격 모션 재생(왼쪽 x-attack-punch=${sawLeftAtk}, 오른쪽 attack=${sawRightAtk})`);
    ok(rightFlipped, `파이팅 모드 오른쪽 펫 공격 시 왼쪽으로 좌우 반전(${rightFlipped})`);
    ok(lungeCount === 0, `파이팅 모드 공격 모션 보유 펫은 몸 덜컹(lunge) 없음(${lungeCount}회)`);
    ok(fightTotal > 1 && maxFightIdx === fightTotal - 1, `파이팅 모드 공격 모션 끝 프레임까지 재생(${maxFightIdx}/${fightTotal - 1})`);

    ok(errs.length === 0, `콘솔·페이지 오류 없음(${errs.length}건${errs.length ? ': ' + errs[0] : ''})`);
  } finally {
    await b.close();
  }
  console.log(fails ? `실패 ${fails}건` : '모두 통과');
  process.exit(fails ? 1 : 0);
})();
