// 움직이는 그림을 칸으로 나누는 두 길이 같은 칸을 내는지 — ImageDecoder(윈도우 웹뷰·크롬)와 직접 나누기(그것이 없는 맥 웹뷰, site/js/00-base.js splitApng).
// 쓰는 법: fake-app.js 를 먼저 띄우고(127.0.0.1:47995) → node apng-split.js · PW=<playwright 폴더>. 화면 없는 크롬(headless)만 씀
const { chromium } = require(process.env.PW || 'playwright');
const U = `http://127.0.0.1:${+process.env.PORT || 47995}`;
let bad = 0; const say = (ok, t) => { if (!ok) bad++; console.log(`${ok ? '통과' : '실패'} · ${t}`); };
(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const open = async old => {
    const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } }), pg = await ctx.newPage();
    await ctx.route(u => /^http/.test(u.href) && !u.href.startsWith(U), r => r.abort());
    if (old) await pg.addInitScript(() => { delete window.ImageDecoder; });
    pg.on('pageerror', e => say(false, `화면 오류 ${e.message}`));
    await pg.goto(`${U}/studio/index.html`);
    await pg.waitForFunction(() => typeof st !== 'undefined' && !st.busy && st.from === 'rooki', null, { timeout: 60000 });
    return pg;
  };
  const [now, old] = await Promise.all([open(false), open(true)]);
  // 펫마다 동작 그림 모두: 칸 수·빠르기가 같고, 칸마다 가장 많이 다른 점이 눈에 안 보이는 만큼
  const pets = await Promise.all(['rooki', 'nyangky', 'mungky'].map(pet => now.evaluate(async pet => {
    const out = { pet, n: 0, cells: 0, worst: 0, bad: [] };
    for (const m of ALL) {
      const r = await fetch(`${REF_BASE}${pet}/move-${m.id}.png`); if (!r.ok) continue;
      const blob = await r.blob(), a = await decodeAnimated(blob), c = await splitApng(blob, 0);
      if (!a || !c || a.frames.length !== c.frames.length || a.fps !== c.fps) { out.bad.push(`${m.id} ${a && a.frames.length}칸·${a && a.fps} ↔ ${c && c.frames.length}칸·${c && c.fps}`); continue; }
      out.n++; out.cells += a.frames.length;
      for (let i = 0; i < a.frames.length; i += 3) {
        const [x, y] = [a, c].map(k => { const f = k.frames[i], t = canvas(f.width, f.height), g = t.getContext('2d'); g.fillStyle = '#808080'; g.fillRect(0, 0, t.width, t.height); g.drawImage(f, 0, 0); return g.getImageData(0, 0, t.width, t.height).data; });
        let d = 0; for (let k = 0; k < x.length; k++) d = Math.max(d, Math.abs(x[k] - y[k]));
        out.worst = Math.max(out.worst, d); if (d > 6) out.bad.push(`${m.id} ${i}번 칸 차이 ${d}`);
      }
    }
    return out;
  }, pet)));
  for (const p of pets) say(p.n > 5 && !p.bad.length, `${p.pet}: 동작 ${p.n} · 칸 ${p.cells} · 가장 큰 색 차이 ${p.worst}/255${p.bad.length ? ' · ' + p.bad.slice(0, 5).join(' · ') : ''}`);
  // 공방 화면에 보이는 칸 수
  const film = pg => pg.evaluate(async () => { wiz.view = true; wiz.home = false; await startFrom(REFS[0]); wiz.step = 3; st.sel = 'idle'; refresh(); renderEditor(); return { film: document.getElementById('film-h').textContent, n: Object.fromEntries(Object.entries(st.motions).map(([k, m]) => [k, m.frames.length])), said: document.getElementById('load-status').textContent }; });
  const [x, y] = await Promise.all([film(now), film(old)]);
  say(x.n.idle > 1 && /\d/.test(y.film) && JSON.stringify(x) === JSON.stringify(y), `ImageDecoder 가 없어도 화면이 같음: "${x.film}" ↔ "${y.film}" · ${y.said}${JSON.stringify(x) === JSON.stringify(y) ? '' : ' · ' + JSON.stringify([x, y])}`);
  // PNG 가 아니거나 한 장짜리면 나누지 않음
  const none = await old.evaluate(async () => [await decodeAnimated(new Blob([new Uint8Array(80)], { type: 'image/gif' })), await decodeAnimated(await (await fetch(`${REF_BASE}rooki/still-idle.png`)).blob()), await decodeAnimated(new Blob([(await (await fetch(`${REF_BASE}rooki/move-idle.png`)).arrayBuffer()).slice(0, 5000)]))]);
  say(none.every(v => v === null), '움직이는 PNG 가 아니거나 깨진 파일은 null');
  await b.close(); console.log(bad ? `실패 ${bad}건` : '모두 통과'); process.exit(bad ? 1 : 0);
})();
