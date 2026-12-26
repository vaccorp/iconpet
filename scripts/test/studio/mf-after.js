'use strict';
// 영상 칸 다듬기(mfAfter) 시험 — 잔상·튀는 칸·이음·색
// 공방을 그대로 띄워(가짜 서버) 만든 칸으로: 잔상 칸 빼기 · 크기 튀는 칸 빼기 · 벽 타기 머리 흐름 되돌리기 · 걷기(다리만 바뀜)는 그대로 · 색 쉬기에 맞추기
//   fake-app.js 를 먼저 띄운 뒤 → node scripts/test/studio/mf-after.js   (끝에 "오류 없음"이면 통과)
const { chromium } = require(process.env.PW || 'playwright');
const PORT = +process.env.PORT || 47995, U = `http://127.0.0.1:${PORT}`;
(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const pg = await b.newPage(); const errs = [];
  pg.on('pageerror', e => errs.push(String(e)));
  await pg.goto(`${U}/studio/index.html`);
  await pg.waitForFunction(() => typeof mfAfter === 'function' && typeof st === 'object');
  const r = await pg.evaluate(() => {
    const W = 140, H = 200, WHITE = [230, 224, 212];
    // 고양이 비슷한 몸: 몸통·머리·귀·다리(leg = 다리 자세 0·1), dy·dx = 몸 자리, k = 크기, tint = 채널 곱
    const cat = ({ dx = 0, dy = 0, k = 1, leg = 0, tail = false, tint = [1, 1, 1] } = {}) => {
      const c = canvas(W, H), g = c.getContext('2d'), col = m => `rgb(${WHITE.map((v, i) => Math.round(v * m * tint[i])).join(',')})`;
      g.translate(70 + dx, 190 + dy); g.scale(k, k);
      g.fillStyle = col(1); g.beginPath(); g.ellipse(0, -60, 30, 45, 0, 0, 7); g.fill();
      g.beginPath(); g.arc(0, -125, 24, 0, 7); g.fill();
      g.beginPath(); g.moveTo(-20, -140); g.lineTo(-14, -162); g.lineTo(-4, -146); g.fill(); g.beginPath(); g.moveTo(20, -140); g.lineTo(14, -162); g.lineTo(4, -146); g.fill();
      g.fillStyle = col(0.8); g.fillRect(-22 + leg * 8, -20, 12, 20); g.fillRect(10 - leg * 8, -20, 12, 20);
      if (tail) { g.fillStyle = col(0.9); g.fillRect(-60, -18, 34, 10); }
      g.fillStyle = 'rgb(40,50,70)'; g.beginPath(); g.arc(-9, -128, 3, 0, 7); g.arc(9, -128, 3, 0, 7); g.fill();
      return c;
    };
    const top = c => cellStat(c).y0, out = {}, idle = Array.from({ length: 12 }, () => cat());
    const keep = st.motions.idle; st.motions.idle = { frames: idle };
    try {
      // ① 잔상: 10번 칸 = 두 장면을 반씩 겹친 칸 → 뺌
      const gh = Array.from({ length: 20 }, (_, i) => cat({ leg: i % 2 }));
      const two = canvas(W, H), tg = two.getContext('2d'); tg.globalAlpha = 0.5; tg.drawImage(cat(), 0, 0); tg.drawImage(cat({ dy: -25 }), 0, 0); gh[10] = two;
      let a = mfAfter(gh, 'look', false, 'off'); out.ghost = { n: a.cells.length, note: a.note, gone: !a.cells.includes(two) };
      // ② 크기: 7번 칸만 10% 큼 → 뺌(다른 칸 크기는 그대로)
      const sz = Array.from({ length: 20 }, () => cat()), big = cat({ k: 1.1 }); sz[7] = big;
      a = mfAfter(sz, 'look', false, 'off'); out.size = { n: a.cells.length, note: a.note, gone: !a.cells.includes(big) };
      // ③ 벽 타기: 한 바퀴(24칸)에 머리가 7점 올라가고 다리는 번갈아 → 바퀴 전체에 나눠 되돌림(머리 끝 줄이 고르게)
      const cl = Array.from({ length: 24 }, (_, i) => cat({ dy: -Math.round(i * 0.3), leg: Math.floor(i / 3) % 2 }));
      const t0 = cl.map(top);
      a = mfAfter(cl, 'climb', true, 'on'); const t1 = a.cells.map(top);
      out.climb = { note: a.note, before: Math.max(...t0) - Math.min(...t0), after: Math.max(...t1) - Math.min(...t1), h: a.cells[0].height };
      // ④ 걷기: 다리만 번갈아·꼬리는 첫 세 칸에만, 몸 자리는 그대로 → 옮기지 않음
      const wk = Array.from({ length: 24 }, (_, i) => cat({ leg: Math.floor(i / 3) % 2, tail: i < 3 }));
      a = mfAfter(wk, 'walk', true, 'on'); out.walk = { note: a.note, same: a.cells.every((c, i) => c === wk[i]) };
      // ⑤ 색: 분홍 기운(×0.95·0.88·0.87) 동작 → 쉬기 흰점에 맞춤
      const pk = Array.from({ length: 12 }, (_, i) => cat({ leg: i % 2, tint: [0.95, 0.88, 0.87] }));
      a = mfAfter(pk, 'cheer', false, 'off'); const t = toneOf(a.cells), ref = toneOf(idle);
      out.tone = { note: a.note, off: Math.max(...t.map((v, k) => Math.abs(ref[k] / v - 1))) };
      // ⑥ 쉬기 자신은 색 맞추기 기준이라 그대로
      a = mfAfter(idle.slice(), 'idle', true, 'on'); out.idle = { note: a.note };
    } finally { st.motions.idle = keep; }
    return out;
  });
  const fail = [];
  const ok = (c, m) => { if (!c) fail.push(m); };
  ok(r.ghost.n === 19 && r.ghost.gone && /잔상 1칸/.test(r.ghost.note), `잔상 칸 안 빠짐 ${JSON.stringify(r.ghost)}`);
  ok(r.size.n === 19 && r.size.gone && /튀는 칸 1칸/.test(r.size.note), `크기 튀는 칸 안 빠짐 ${JSON.stringify(r.size)}`);
  ok(/되풀이 이음 툭 \d+점 나눠 되돌림\(세로\)/.test(r.climb.note) && r.climb.before >= 6 && r.climb.after <= 1 && r.climb.h === 200, `벽 타기 흐름 그대로 ${JSON.stringify(r.climb)}`);
  ok(!/되풀이/.test(r.walk.note) && r.walk.same, `걷기를 옮김 ${JSON.stringify(r.walk)}`);
  ok(/색 쉬기에 맞춤/.test(r.tone.note) && r.tone.off < 0.01, `색 안 맞음 ${JSON.stringify(r.tone)}`);
  ok(r.idle.note === '', `쉬기를 고침 ${JSON.stringify(r.idle)}`);
  ok(!errs.length, `화면 오류 ${errs.join(' / ')}`);
  console.log(JSON.stringify(r));
  console.log(fail.length ? `실패 ${fail.length}\n- ${fail.join('\n- ')}` : '오류 없음');
  await b.close();
  process.exit(fail.length ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
