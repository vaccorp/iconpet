'use strict';
// 오래 켜 둔 펫 화면이 무거워지는지 재는 도구 — 화면 없는 브라우저에서 ui/pet.html 실제 코드로.
// 쓰는 법: node scripts/test/longrun.js            (크롬 = 윈도우 길: 영상·움직이는 PNG 를 <img> 로)
//          BROWSER=webkit node scripts/test/longrun.js   (웹킷 = 맥 길: 움직이는 PNG 를 캔버스로)
//   SECS=되풀이 시간(초, 기본 60) · GAP=한 일 사이(ms, 크롬 50 · 웹킷 400 — 웹킷은 칸을 풀어야 해서 더 빽빽하면 밀리기만 함) · PET_HTML=<견줄 다른 pet.html(고치기 전 것)> · PACKS=<펫 묶음 폴더들이 든 곳(없으면 저장소 기본 그림)> · PW=<playwright 폴더> · OUT=<결과 json>
// 어떻게: 펫 4마리에게 평소보다 수십 배 자주 일을 시킴(기분·찌르기·걷기·벽 타기·말풍선·겨루기·게임 모드·창 옮김·크기 바꿈).
//   그림을 내려놓는 간격(60초·20초)도 같은 몫으로 줄여(3초·1초) 받기·풀기·버리기를 되풀이시킴.
//   0·25·50·75·100% 자리에서 일을 멈추고 안 쓰는 그림이 내려간 뒤 재고, 늘 같은 장면을 4초 틀어 그리는 빠르기를 잼.
// 맥 웹킷은 화면이 없으면 실제로 칠하지 않아 그래픽 메모리 새는 것은 여기서 안 드러남.
const fs = require('fs'), path = require('path'), http = require('http'), { execFileSync } = require('child_process');
const pw = require(process.env.PW || 'playwright');
const ROOT = path.resolve(__dirname, '../..'), KIT = process.env.BROWSER === 'webkit', SECS = +process.env.SECS || 60, GAP = +process.env.GAP || (KIT ? 400 : 50);
const PET = path.resolve(process.env.PET_HTML || path.join(ROOT, 'ui/pet.html')), PACKS = process.env.PACKS || '';
const TYPES = { '.html': 'text/html; charset=utf-8', '.png': 'image/png', '.webm': 'video/webm', '.json': 'application/json' };
const sh = (c, a) => { try { return execFileSync(c, a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }); } catch (e) { return ''; } };
const footMB = pid => { const m = /phys_footprint:\s*([\d.]+)\s*([KMG])B/.exec(sh('/usr/bin/footprint', ['-p', String(pid)])); return m ? Math.round(+m[1] * { K: 1 / 1024, M: 1, G: 1024 }[m[2]]) : null; };

// 고칠 것 없이 안을 들여다보게 넘겨줄 때만 바꿈(고치기 전 파일에도 똑같이)
function look(html) {
  for (const [a, b] of [
    ['const gapsMem = new Map();', 'const gapsMem = window.__gaps = new Map();'],
    ['const mem = new Map();', 'const mem = window.__mem = new Map();'],
    ['const cvMem = new Map();', 'const cvMem = window.__cv = new Map();'],
    ['const MEM_IDLE = 60000;', 'const MEM_IDLE = 3000;'],
    ['      mem.delete(url);\n    }\n  }, 20000);', '      mem.delete(url);\n    }\n  }, 1000);'],
  ]) {
    if (html.split(a).length !== 2) throw new Error('자리를 못 찾음(하나여야 함): ' + a.trim());
    html = html.replace(a, () => b);
  }
  return html;
}

(async () => {
  const srv = http.createServer((q, r) => {
    const p = decodeURIComponent(new URL(q.url, 'http://x').pathname), m = /^\/assets\/characters\/([^/]+)\/([^/]+)$/.exec(p);
    let f = p === '/ui/pet.html' ? PET : path.join(ROOT, p);
    if (m && PACKS && fs.existsSync(path.join(PACKS, m[1]))) f = path.join(PACKS, m[1], m[2]);
    if (!fs.existsSync(f) || fs.statSync(f).isDirectory()) { r.writeHead(404); return r.end(); }
    r.writeHead(200, { 'content-type': TYPES[path.extname(f)] || 'application/octet-stream', 'cache-control': 'no-store' });
    r.end(f === PET ? look(fs.readFileSync(f, 'utf8')) : fs.readFileSync(f));
  });
  await new Promise(ok => srv.listen(0, '127.0.0.1', ok));
  const b = await (KIT ? pw.webkit.launch({ headless: true }) : pw.chromium.launch({ channel: 'chrome', headless: true, args: ['--enable-precise-memory-info'] }));
  const pg = await (await b.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: KIT ? 2 : 1 })).newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  // 살아 있는 타이머·blob 주소·풀어 둔 칸 수
  await pg.addInitScript(() => {
    const n = window.__n = { to: new Set(), iv: new Set(), url: new Set(), bmp: 0 };
    const sT = window.setTimeout, cT = window.clearTimeout, sI = window.setInterval, cI = window.clearInterval;
    window.setTimeout = (f, ms, ...a) => { const id = sT(() => { n.to.delete(id); f(...a); }, ms); n.to.add(id); return id; };
    window.setInterval = (f, ms, ...a) => { const id = sI(f, ms, ...a); n.iv.add(id); return id; };
    window.clearTimeout = id => { n.to.delete(id); n.iv.delete(id); cT(id); };
    window.clearInterval = id => { n.to.delete(id); n.iv.delete(id); cI(id); };
    const mk = URL.createObjectURL, rm = URL.revokeObjectURL;
    URL.createObjectURL = o => { const u = mk.call(URL, o); n.url.add(u); return u; };
    URL.revokeObjectURL = u => { n.url.delete(u); rm.call(URL, u); };
    const cib = window.createImageBitmap, cl = ImageBitmap.prototype.close;
    window.createImageBitmap = async (...a) => { const x = await cib(...a); n.bmp++; return x; };
    ImageBitmap.prototype.close = function () { if (this.width) n.bmp--; return cl.call(this); };
  });
  await pg.goto(`http://127.0.0.1:${srv.address().port}/ui/pet.html?test`);
  await pg.waitForFunction(() => window.pet && window.petTest);

  // 넣은 묶음이 있으면 셋 + 기본 펫 하나(윈도우는 그 하나가 영상 길), 없으면 기본 펫만
  const base = fs.readdirSync(path.join(ROOT, 'assets/characters/rooki')).map(f => /^move-(.+)\.png$/.exec(f)).filter(Boolean).map(m => m[1]);
  const packs = PACKS ? fs.readdirSync(PACKS).filter(d => fs.existsSync(path.join(PACKS, d, 'char.json'))).map(id => ({ id, ...JSON.parse(fs.readFileSync(path.join(PACKS, id, 'char.json'), 'utf8')) })).filter(c => (c.moves || []).length > 20).slice(0, 3) : [];
  const by = k => Object.fromEntries(packs.map(c => [c.id, c[k]]).filter(x => x[1]));
  const chars = [...packs.map(c => c.id), 'rooki', 'nyangky', 'mungky', 'rooki'].slice(0, 4);
  const init = { type: 'init', board: true, width: 1920, height: 1080, scale: 0, os: KIT ? 'mac' : 'windows', canvas: KIT, ext: KIT ? 'png' : 'webm', wander: true, size: 100,
    moves: { rooki: base, nyangky: base, mungky: base, ...by('moves') }, once: by('once'), fits: by('fit'), labels: by('labels'), apng: packs.map(c => c.id), spots: {},
    pets: chars.map((c, i) => ({ id: 'abcd'[i], name: '펫' + (i + 1), character: c })) };
  await pg.evaluate(init => {
    window.ipc = { postMessage() {} };
    window.pet.on(init); window.pet.on({ type: 'conn', connected: true, checking: false });
    const T = petTest, on = m => window.pet.on(m), W = innerWidth, H = innerHeight;
    let i = 0;
    window.__acts = 0;
    // 한 번에 한 일 — 차례가 정해져 있어 고치기 전·뒤가 같은 일을 함
    window.__step = () => {
      const ps = T.all(), p = ps[i % 4], q = ps[(i + 1) % 4], mv = init.moves[p.ch].filter(m => !/^(walk|turn|turnin|turnout|climb|cling|wallplay|fall|fly|land)$/.test(m)), k = i++;
      window.__acts++;
      switch (k % 13) {
        case 0: case 4: case 8: T.flash(p, mv[(k * 7) % mv.length], 700); break;
        case 1: case 6: T.poke(p); T.poke(p); break;
        case 2: T.stroll(p, 100 + (k * 137) % (W - 300)); break;
        case 3: T.climb(p); break;
        case 5: T.express(p); break;
        case 7: on({ type: 'busy', pet: p.id, on: true }); on({ type: 'agent', pet: p.id, tag: '', ev: { kind: 'step', label: '파일 읽기', detail: 'a.md' } }); on({ type: 'agent', pet: p.id, tag: '', ev: { kind: 'text', text: '다 읽었어요. ' + k } });
          setTimeout(() => { on({ type: 'agent', pet: p.id, tag: '', ev: { kind: 'done', ok: k % 2 === 0, stopped: false, error: '' } }); on({ type: 'busy', pet: p.id, on: false }); }, 300); break;
        case 9: on({ type: 'world', wins: [[k, (k * 53) % 1200, 300, 500, 400, 1]], icons: [['ic', 60, 60, 64, 64, '메모']] }); break;
        case 10: for (let j = 0; j < 6; j++) T.onMouse({ x: 400 + j * 30, y: H - 40 }); break;
        case 11: if (k % 4 === 3) { T.fg.k = 0.1; T.fightGo(p, q); } else T.act(p); break;
        case 12: if (k % 5 === 0) on({ ...init, size: k % 10 ? 100 : 130 }); else if (k % 5 === 1) { T.gmStart(p); setTimeout(() => T.gmEnd(), 400); } else on({ type: 'say', pet: p.id, text: '안녕 ' + k, ms: 500 }); break;
      }
    };
    window.__quiet = () => {
      if (T.fg.cur) T.fightStop(T.fg.cur, 'test'); if (T.gm.pet) T.gmEnd();
      on({ type: 'world', wins: [], icons: [] }); T.onMouse({}); on({ ...init, size: 100 });
    };
    // 늘 같은 장면: 네 마리가 정한 자리에 서서 쉬기 둘·일하기 하나·기쁨 하나
    window.__scene = ms => new Promise(done => {
      T.all().forEach((p, j) => { p.flash = null; T.place(p, 300 + j * 350); clearTimeout(p.ov.t); T.render(p); });
      T.flash(T.all()[1], 'work', ms); T.flash(T.all()[2], 'cheer', ms);
      setTimeout(() => {
        let fr = 0, slow = 0, last = performance.now(); const t0 = last;
        const f = now => { if (now - last > 50) slow++; last = now; fr++; if (now - t0 < ms) requestAnimationFrame(f); else done({ fps: Math.round(fr / (now - t0) * 1000), slow }); };
        requestAnimationFrame(f);
      }, 700);
    });
  }, init);
  await pg.waitForFunction(() => petTest.all().length === 4 && petTest.all().every(p => p.ov && p.root.classList.contains('placed')), null, { timeout: 15000 });

  const cdp = KIT ? null : await pg.context().newCDPSession(pg), bs = KIT ? null : await b.newBrowserCDPSession();
  if (cdp) await cdp.send('Performance.enable');
  const procs = async () => {
    if (!KIT) return (await bs.send('SystemInfo.getProcessInfo')).processInfo.map(p => ({ pid: p.id, kind: p.type === 'renderer' ? 'page' : p.type === 'GPU' ? 'gpu' : 'etc', cpu: p.cpuTime }));
    return sh('ps', ['-axo', 'pid=,time=,command=']).split('\n').filter(l => l.includes('ms-playwright/webkit')).map(l => { const m = /^\s*(\d+)\s+([\d:.]+)\s+(.*)/.exec(l); return { pid: +m[1], cpu: m[2].split(':').reduce((a, x) => a * 60 + +x, 0), kind: /WebContent/.test(m[3]) ? 'page' : /GPU/.test(m[3]) ? 'gpu' : 'etc' }; });
  };
  const rows = [];
  const measure = async at => {
    await pg.evaluate(() => __quiet());
    await pg.waitForTimeout(5500); // 안 쓰는 그림이 내려갈 때까지(3초 + 살피는 간격)
    if (cdp) for (let i = 0; i < 2; i++) await cdp.send('HeapProfiler.collectGarbage');
    const c = cdp ? Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map(m => [m.name, m.value])) : {};
    const s = await pg.evaluate(() => ({ acts: __acts, dom: document.querySelectorAll('*').length, to: __n.to.size, iv: __n.iv.size, url: __n.url.size, bmp: __n.bmp, gaps: __gaps.size, mem: __mem.size, cv: __cv.size }));
    const p0 = await procs(), page = Math.max(...p0.filter(p => p.kind === 'page').map(p => footMB(p.pid) || 0)), gpu = Math.max(0, ...p0.filter(p => p.kind === 'gpu').map(p => footMB(p.pid) || 0));
    const sc = await pg.evaluate(() => __scene(4000)), p1 = await procs();
    const cpu = p1.reduce((a, p) => a + p.cpu - ((p0.find(x => x.pid === p.pid) || p).cpu), 0);
    const r = { at, ...s, page, gpu, heap: c.JSHeapUsedSize ? +(c.JSHeapUsedSize / 1048576).toFixed(2) : null, nodes: c.Nodes || null, lis: c.JSEventListeners || null, ...sc, cpu: +(cpu / 4.7 * 100).toFixed(0), load: +require('os').loadavg()[0].toFixed(1) };
    rows.push(r);
    console.log(`${String(at).padStart(3)}% 한 일 ${r.acts} · 화면 ${r.page}MB · 그리기 ${r.gpu}MB · 힙 ${r.heap ?? '—'}MB · DOM ${r.dom}(쥔 것 ${r.nodes ?? '—'}) · 리스너 ${r.lis ?? '—'} · 타이머 ${r.to}+${r.iv} · 주소 ${r.url} · 칸 ${r.bmp} · 여백 기억 ${r.gaps} · 그림 ${r.mem}/${r.cv} · ${r.fps}장/초 · 50ms 넘음 ${r.slow} · CPU ${r.cpu}% (기계 부하 ${r.load})`);
  };
  try {
    console.log(`${KIT ? '웹킷(맥 길)' : '크롬(윈도우 길)'} · ${path.relative(ROOT, PET)} · 펫 ${chars.join(', ')} · 되풀이 ${SECS}초(${GAP}ms 마다 한 일)`);
    await pg.evaluate(() => { for (let i = 0; i < 26; i++) __step(); }); // 처음 한 바퀴(처음 받는 그림은 0% 앞에)
    await pg.waitForTimeout(2500);
    await measure(0);
    for (const at of [25, 50, 75, 100]) {
      await pg.evaluate(gap => { window.__iv = setInterval(__step, gap); }, GAP);
      await pg.waitForTimeout(SECS * 250);
      await pg.evaluate(() => clearInterval(__iv));
      await measure(at);
    }
    if (errs.length) console.log('화면 오류: ' + [...new Set(errs)].slice(0, 5).join(' / '));
    if (process.env.OUT) fs.writeFileSync(process.env.OUT, JSON.stringify({ browser: KIT ? 'webkit' : 'chrome', pet: PET, chars, secs: SECS, rows, errs }, null, 1));
  } finally { await b.close(); srv.close(); }
})().catch(e => { console.error(e); process.exit(1); });
