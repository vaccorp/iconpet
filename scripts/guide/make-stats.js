// 동작 가이드: 기준 고양이 펫 묶음(풀어 둔 폴더 — pet.json + motions/*.png) → 동작마다 잰 값(JSON) + 가이드 움직임 그림 site/guide/bok-*.webp(높이 128, 칸 24장)
// node scripts/guide/make-stats.js <묶음 폴더> site/guide <stats.json>  (헤드리스 크롬 — 3Dtool 의 playwright)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const [DIR, OUT_IMG, OUT_JSON] = process.argv.slice(2);
const NAME = { 'x-poke-patrzf': 'attack', 'x-solo-73k9nq': 'sidejump' };
(async () => {
  const pet = JSON.parse(fs.readFileSync(path.join(DIR, 'pet.json'), 'utf8'));
  const b = await chromium.launch({ channel: 'chrome', headless: true }); const pg = await b.newPage();
  const res = {};
  for (const [id, m] of Object.entries(pet.motions)) {
    const url = 'data:image/png;base64,' + fs.readFileSync(path.join(DIR, m.file)).toString('base64');
    const r = await pg.evaluate(async ({ url, m }) => {
      const img = new Image(); img.src = url; await img.decode();
      const H = 256, w = m.w, n = m.frames, c = document.createElement('canvas'); c.width = w; c.height = H; const g = c.getContext('2d', { willReadFrequently: true });
      const boxes = [];
      for (let i = 0; i < n; i++) {
        g.clearRect(0, 0, w, H); g.drawImage(img, (i % m.cols) * w, Math.floor(i / m.cols) * H, w, H, 0, 0, w, H);
        const d = g.getImageData(0, 0, w, H).data; let x0 = w, x1 = -1, y0 = H, y1 = -1;
        for (let y = 0; y < H; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > 40) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
        boxes.push(x1 < 0 ? null : { x0, x1, y0, y1 });
      }
      const ok = boxes.filter(Boolean), med = a => { a = a.slice().sort((p, q) => p - q); return a[a.length >> 1]; };
      const hh = ok.map(b => b.y1 - b.y0 + 1), ww = ok.map(b => b.x1 - b.x0 + 1), cx = ok.map(b => (b.x0 + b.x1) / 2), bot = ok.map(b => b.y1);
      // 움직임 그림: 칸 최대 24장, 높이 128
      const k = Math.min(n, 24), pick = [...Array(k)].map((_, i) => Math.round(i * (n - 1) / Math.max(1, k - 1))), sw = Math.round(w / 2), sh = 128;
      const s = document.createElement('canvas'); s.width = sw * k; s.height = sh; const sg = s.getContext('2d');
      pick.forEach((i, j) => sg.drawImage(img, (i % m.cols) * w, Math.floor(i / m.cols) * H, w, H, j * sw, 0, sw, sh));
      return { h: med(hh), hMin: Math.min(...hh), hMax: Math.max(...hh), w: med(ww), drift: Math.round(Math.max(...cx) - Math.min(...cx)), bottom: med(bot), touchTop: ok.filter(b => b.y0 <= 1).length, k, sw, webp: s.toDataURL('image/webp', 0.82) };
    }, { url, m });
    const name = NAME[id] || id, file = `bok-${name}.webp`;
    fs.writeFileSync(path.join(OUT_IMG, file), Buffer.from(r.webp.split(',')[1], 'base64'));
    res[name] = { from: id, frames: m.frames, fps: m.fps, secs: +(m.frames / m.fps).toFixed(2), loop: m.loop, cellW: m.w, cellH: 256, scale: m.scale || 1, vscale: m.vscale, foot: m.foot, bodyH: r.h, bodyHMin: r.hMin, bodyHMax: r.hMax, bodyW: r.w, drift: r.drift, bottom: r.bottom, touchTop: r.touchTop, img: file, imgN: r.k, imgW: r.sw, imgH: 128 };
    console.log(name, JSON.stringify(res[name]));
  }
  const idle = res.idle.bodyH; for (const v of Object.values(res)) v.vsIdle = Math.round(100 * v.bodyH * (v.scale || 1) / idle) / 100;
  fs.writeFileSync(OUT_JSON, JSON.stringify({ pet: pet.name, base: pet.character && pet.character.base, made: pet.made, motions: res }, null, 1));
  await b.close();
})();
