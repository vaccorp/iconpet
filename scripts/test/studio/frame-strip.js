// 한 동작의 여러 칸을 앱이 그리는 크기(SIZE×rel)로 바닥을 맞춰 나란히 — 몸이 커졌다 작아졌다 하는지 눈으로
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const [DIR, specs, OUT] = [process.argv[2], process.argv[3], process.argv[4]]; // specs: "idle:0,hello:13,hello:14,..."
const info = JSON.parse(fs.readFileSync(path.join(DIR, 'char.json'))); const SIZE = 200;
(async () => {
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const page = await b.newPage({ viewport: { width: 1800, height: 420 } });
  await page.route('http://localhost/**', r => r.fulfill({ status: 200, contentType: 'text/html', body: '<body style="margin:0;background:#223"></body>' })); await page.goto('http://localhost/');
  const list = specs.split(',').map(s => s.split(':'));
  const data = {}; for (const [m] of list) if (!data[m]) data[m] = fs.readFileSync(path.join(DIR, `move-${m}.png`)).toString('base64');
  const rels = {}; for (const [m] of list) { const f = info.fit[m] || []; rels[m] = f.length >= 4 ? f[3] : 1; }
  await page.evaluate(async ({ list, data, rels, SIZE }) => {
    const cv = document.createElement('canvas'); cv.width = 1800; cv.height = 420; document.body.append(cv); const g = cv.getContext('2d');
    g.strokeStyle = '#6af'; g.beginPath(); g.moveTo(0, 380.5); g.lineTo(1800, 380.5); g.stroke();
    g.strokeStyle = 'rgba(255,255,255,.25)'; g.beginPath(); g.moveTo(0, 380.5 - SIZE * 0.97); g.lineTo(1800, 380.5 - SIZE * 0.97); g.stroke();
    let x = 10; g.fillStyle = '#fff'; g.font = '14px sans-serif';
    for (const [m, i] of list) {
      const bytes = Uint8Array.from(atob(data[m]), c => c.charCodeAt(0)), dec = new ImageDecoder({ data: bytes, type: 'image/png' }); await dec.tracks.ready;
      const { image } = await dec.decode({ frameIndex: +i }); const H = SIZE * rels[m], W = image.displayWidth * H / image.displayHeight;
      g.drawImage(image, x, 380 - H, W, H); image.close(); g.fillText(`${m} ${i}`, x + 4, 404); x += Math.max(W * 0.75, 110);
    }
  }, { list, data, rels, SIZE });
  await page.screenshot({ path: OUT }); await b.close();
})();
