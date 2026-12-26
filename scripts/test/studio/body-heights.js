// 펫 묶음 동작마다 칸별 몸 높이(앱이 그리는 점, 펫 크기 SIZE) — 움직이는 PNG 를 크롬 ImageDecoder 로 칸마다 풀어 잼
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const DIR = process.argv[2], SIZE = +(process.argv[3] || 100);
const info = JSON.parse(fs.readFileSync(path.join(DIR, 'char.json')));
(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const page = await b.newPage();
  await page.route('http://localhost/**', r => r.fulfill({ status: 200, contentType: 'text/html', body: '<body></body>' })); await page.goto('http://localhost/');
  const out = {};
  for (const m of info.moves) {
    const data = fs.readFileSync(path.join(DIR, `move-${m}.png`)).toString('base64');
    const f = info.fit[m] || []; const rel = f.length >= 4 ? f[3] : 1;
    out[m] = await page.evaluate(async ({ data, rel, SIZE }) => {
      const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0));
      const dec = new ImageDecoder({ data: bytes, type: 'image/png' }); await dec.tracks.ready;
      const n = dec.tracks.selectedTrack.frameCount, hs = [], ws = [];
      for (let i = 0; i < n; i++) {
        const { image } = await dec.decode({ frameIndex: i });
        const W = image.displayWidth, H = image.displayHeight, c = new OffscreenCanvas(W, H), g = c.getContext('2d');
        g.drawImage(image, 0, 0); const d = g.getImageData(0, 0, W, H).data; image.close();
        let y0 = -1, y1 = -1, x0 = W, x1 = -1;
        for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (d[(y * W + x) * 4 + 3] > 40) { if (y0 < 0) y0 = y; y1 = y; if (x < x0) x0 = x; if (x > x1) x1 = x; }
        const k = SIZE * rel / H; hs.push(y0 < 0 ? 0 : Math.round((y1 - y0 + 1) * k)); ws.push(x1 < 0 ? 0 : Math.round((x1 - x0 + 1) * k));
      }
      return { n, rel, hs, ws };
    }, { data, rel, SIZE });
  }
  for (const [m, v] of Object.entries(out)) {
    const s = [...v.hs].sort((a, b) => a - b), mid = s[s.length >> 1];
    console.log(`${m.padEnd(10)} 칸 ${String(v.n).padStart(3)} ×${v.rel} 몸 높이 가운데 ${mid}px · 가장 작게 ${s[0]} · 가장 크게 ${s[s.length - 1]}`);
  }
  fs.writeFileSync(process.argv[4] || 'frames.json', JSON.stringify(out));
  await b.close();
})();
