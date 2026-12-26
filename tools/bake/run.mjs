#!/usr/bin/env node
// 펫 굽기 실행 — 화면 없는 크롬(headless)으로 bake.html 을 열어 브라우저 안의 굽는 코드를 부른다.
// 서버를 띄우지 않는다: https://bake.local/ 길을 가로채 디스크 파일을 바로 준다. 끝나면 브라우저를 닫는다.
//
//   node run.mjs inspect <파일>...            재료 살펴보기(동작·뼈·모양 키)
//   node run.mjs convert <입력> <출력.glb> [mtl 또는 -] [남길동작,… 또는 - 또는 none] [흰 재질 색 #rrggbb 또는 -]   (MIXAMO=1: 사람형 뼈 이름을 Mixamo 식으로, SHAPE=1: 뼈·이름 없는 한 덩어리 모양으로)
//   node run.mjs bake [재료id…]               assets/assets.json 의 재료를 굽기 → target/bake/<id>/
//   node run.mjs measure                      구운 묶음·깔린 영상 펫을 재기 → target/bake/measure.json
//   node run.mjs check [펫…]                  칸마다 그림으로 재기(발 뜸·바닥 밑·벽 손발·넓이, src/framecheck.js) → target/bake/check.json
//                                             펫 = 구운 id(target/bake) · 묶음 폴더(pet.json) · 묶음 .zip · 깔린 펫 id 나 이름(앱 char.json). 없으면 구운 것 + 깔린 영상 펫 모두
//   node run.mjs shots                        사진 → target/shots/1212-bake/
//   node run.mjs live [재료id]                실시간 그리기 자원 재기(2단계 판단용)
import { chromium } from 'playwright-core';
import { readFile, writeFile, mkdir, readdir, stat } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '../..');
const OUT = path.join(REPO, 'target/bake');
const SHOTS = path.join(REPO, 'target/shots/1212-bake');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
// 깔린 펫(영상으로 만든 것) — 재기에서 견줄 때만 읽음(바꾸지 않음)
const PETS = process.env.MYPET_CHARS || path.join(os.homedir(), 'Library/Application Support/mypet/characters');

/** 가로챈 길 → 디스크(읽기 허락한 곳만) */
const ROOTS = { '/in/': '/', '/pets/': PETS + '/', '/target/': path.join(REPO, 'target') + '/' };
function diskOf(url) {
  const p = decodeURIComponent(new URL(url).pathname);
  for (const [k, v] of Object.entries(ROOTS)) if (p.startsWith(k)) return path.join(v, p.slice(k.length));
  const f = path.join(HERE, p);
  return f.startsWith(HERE) ? f : null;
}
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.png': 'image/png', '.glb': 'model/gltf-binary' };

/** 이 실행이 띄운 모든 프로세스(크롬 묶음)의 메모리 합(MB) */
function treeRssMB() {
  const rows = execFileSync('ps', ['-A', '-o', 'pid=,ppid=,rss=']).toString().trim().split('\n').map(l => l.trim().split(/\s+/).map(Number));
  const kids = new Map();
  for (const [pid, ppid, rss] of rows) { if (!kids.has(ppid)) kids.set(ppid, []); kids.get(ppid).push([pid, rss]); }
  let sum = 0;
  const walk = p => { for (const [c, rss] of kids.get(p) || []) { sum += rss; walk(c); } };
  walk(process.pid);
  return sum / 1024;
}
/** 크롬 묶음의 CPU 시간 합(초) */
function treeCpuSecs() {
  const rows = execFileSync('ps', ['-A', '-o', 'pid=,ppid=,time=']).toString().trim().split('\n').map(l => l.trim().split(/\s+/));
  const kids = new Map();
  for (const [pid, ppid, t] of rows) { if (!kids.has(+ppid)) kids.set(+ppid, []); kids.get(+ppid).push([+pid, t]); }
  const secs = t => t.split(':').reduce((a, v) => a * 60 + parseFloat(v), 0);
  let sum = 0;
  const walk = p => { for (const [c, t] of kids.get(p) || []) { sum += secs(t); walk(c); } };
  walk(process.pid);
  return sum;
}

async function open() {
  const browser = await chromium.launch({ executablePath: CHROME, headless: true, args: ['--enable-precise-memory-info', '--disable-background-timer-throttling'] });
  const page = await browser.newPage({ viewport: { width: 800, height: 600 } });
  page.on('console', m => { if (m.type() === 'error' || m.type() === 'warning') console.log('  [페이지]', m.text().slice(0, 300)); });
  page.on('pageerror', e => console.log('  [페이지 오류]', e.message));
  await page.route('https://bake.local/**', async r => {
    const f = diskOf(r.request().url());
    try {
      if (!f) throw new Error('막은 길');
      const body = await readFile(f);
      await r.fulfill({ status: 200, body, headers: { 'content-type': TYPES[path.extname(f)] || 'application/octet-stream' } });
    } catch { await r.fulfill({ status: 404, body: '' }); }
  });
  await page.exposeFunction('saveFile', async (rel, b64) => {
    const f = path.resolve(REPO, rel);
    if (!f.startsWith(path.join(REPO, 'target') + path.sep)) throw new Error('target/ 밖에는 쓰지 않음');
    await mkdir(path.dirname(f), { recursive: true });
    await writeFile(f, Buffer.from(b64, 'base64'));
  });
  await page.goto('https://bake.local/bake.html');
  await page.waitForFunction(() => window.ready === true, null, { timeout: 30000 });
  return { browser, page };
}

const inUrl = f => 'https://bake.local/in' + encodeURI(path.resolve(f));

async function main() {
  const [cmd, ...args] = process.argv.slice(2);
  const { browser, page } = await open();
  try {
    if (cmd === 'inspect') {
      for (const f of args) {
        const kind = path.extname(f).slice(1).toLowerCase();
        const mtl = kind === 'obj' ? f.replace(/\.obj$/i, '.mtl') : null;
        const r = await page.evaluate(async ([u, kind, mu]) => {
          const buf = await (await fetch(u)).arrayBuffer();
          const mtl = mu ? await (await fetch(mu)).text() : null;
          return B.convert.inspect(buf, kind, mtl);
        }, [inUrl(f), kind, mtl && inUrl(mtl)]);
        console.log('==', f, JSON.stringify(r, null, 1));
      }
    } else if (cmd === 'convert') {
      const [src, dst, mtl, keep, color] = args;
      const kind = path.extname(src).slice(1).toLowerCase();
      const b64 = await page.evaluate(async ([u, kind, mu, keep, color, mixamo, shape]) => {
        const buf = await (await fetch(u)).arrayBuffer();
        const mtl = mu ? await (await fetch(mu)).text() : null;
        const out = await B.convert.toGlb(buf, kind, mtl, { keep: keep && keep !== '-' ? keep.split(',') : null, color: color && color !== '-' ? color : null, mixamo, shape, base: u.slice(0, u.lastIndexOf('/') + 1) });
        let s = ''; for (let i = 0; i < out.length; i += 0x8000) s += String.fromCharCode(...out.subarray(i, i + 0x8000));
        return btoa(s);
      }, [inUrl(src), kind, mtl && mtl !== '-' ? inUrl(mtl) : null, keep, color, !!process.env.MIXAMO, !!process.env.SHAPE]);
      await writeFile(dst, Buffer.from(b64, 'base64'));
      console.log('glb 저장:', dst, (await stat(dst)).size, 'B');
    } else if (cmd === 'bake') {
      const list = JSON.parse(await readFile(process.env.ASSETS || path.join(HERE, 'assets/assets.json'), 'utf8'));
      const pick = args.length ? list.filter(a => args.includes(a.id)) : list;
      const all = [];
      const baseRss = treeRssMB(); // 페이지만 열린 크롬
      for (const a of pick) {
        let peak = treeRssMB();
        const cpu0 = treeCpuSecs();
        const timer = setInterval(() => { peak = Math.max(peak, treeRssMB()); }, 150);
        const t0 = Date.now();
        const rep = await page.evaluate(async ([a, only, noFx]) => {
          // 재료 자리: '/target/…' 처럼 / 로 시작하면 그 길, 아니면 assets/ 안(힉스필드 시험 파일은 target 에만 둠)
          const at = f => (f.startsWith('/') ? f : 'assets/' + f);
          const buf = await (await fetch(at(a.file))).arrayBuffer();
          // 동작만 가져올 다른 glb(사람형 — 힉스필드 동작 묶음처럼)
          const anims = await Promise.all((a.anims || []).map(async f => (await fetch(at(f))).arrayBuffer()));
          // 뼈대 없는 네 발 모양에 붙일 네 발 뼈대·동작 재료(quadrig.js)
          const donor = a.rigFrom ? await (await fetch(at(a.rigFrom))).arrayBuffer() : null;
          return B.bake.bakeToDisk(buf, a, `target/${noFx ? 'bake-nofx' : 'bake'}/${a.id}`, { only, noFx, anims, donor });
        }, [a, process.env.ONLY ? process.env.ONLY.split(',') : null, !!process.env.NOFX]);
        clearInterval(timer);
        peak = Math.max(peak, treeRssMB());
        rep.wallMs = Date.now() - t0;
        rep.cpuSecs = +(treeCpuSecs() - cpu0).toFixed(1);
        rep.peakRssMB = Math.round(peak);
        rep.baseRssMB = Math.round(baseRss);
        const outDir = process.env.NOFX ? OUT + '-nofx' : OUT;
        await writeFile(path.join(outDir, a.id, 'report.json'), JSON.stringify(rep, null, 1));
        console.log(`${a.id}: ${rep.tris.after < rep.tris.before ? `면 ${rep.tris.before}→${rep.tris.after}(${rep.tris.ms}ms) · ` : ''}${rep.motionCount}동작 ${rep.frames}칸 ${(rep.wallMs / 1000).toFixed(1)}초 · CPU ${rep.cpuSecs}초 · 크롬 메모리 최고 ${rep.peakRssMB}MB(바탕 ${rep.baseRssMB}MB) · JS 힙 ${rep.heapMB}MB · 묶음 ${(rep.zipBytes / 1024).toFixed(0)}KB${rep.check ? ` · 재기 어긋난 칸 ${rep.check.bad}/${rep.check.frames}` : ' · 재기 없음(부위를 못 나눔)'}`);
        if (rep.check?.bad) for (const [id, r] of Object.entries(rep.check.motions)) if (r.bad) console.log(`  어긋남 ${id}: ${r.bad}/${r.n}칸 — ${(r.why || []).join(', ')}`);
        all.push(rep);
      }
      await writeFile(path.join(process.env.NOFX ? OUT + '-nofx' : OUT, 'bake-report.json'), JSON.stringify(all, null, 1));
    } else if (cmd === 'measure') {
      // 효과 없이 구운 같은 칸(NOFX=1 bake → target/bake-nofx)이 있으면 그것으로 — 하트·Zzz 가 몸 높이·색에 섞이지 않게
      //  단, 효과 없는 칸이 보통 칸보다 오래됐으면(동작 표를 고친 뒤 NOFX 로 다시 안 구움) 쓰지 않음
      const mt = async d => { try { return Math.min(...await Promise.all((await readdir(d, { withFileTypes: true })).filter(e => e.isDirectory()).map(e => e.name).map(async id => (await stat(path.join(d, id, 'pet.json'))).mtimeMs))); } catch { return 0; } };
      const fresh = (await mt(OUT + '-nofx')) >= (await stat(OUT).then(async () => Math.max(...await Promise.all((await readdir(OUT, { withFileTypes: true })).filter(d => d.isDirectory()).map(async d => (await stat(path.join(OUT, d.name, 'pet.json')).catch(() => ({ mtimeMs: 0 }))).mtimeMs))), () => 0)) - 600e3;
      const MDIR = fresh ? 'bake-nofx' : 'bake';
      if (!fresh) console.log('  효과 없는 칸(bake-nofx)이 없거나 오래돼 효과 든 칸으로 잼 — NOFX=1 node run.mjs bake 로 다시 구우면 효과를 빼고 잼');
      const baked = (await readdir(path.join(REPO, 'target', MDIR), { withFileTypes: true })).filter(d => d.isDirectory()).map(d => d.name);
      let video = [];
      try {
        for (const d of await readdir(PETS)) {
          try { const j = JSON.parse(await readFile(path.join(PETS, d, 'char.json'), 'utf8')); if (j.moves?.length >= 6 && !['rooki', 'nyangky', 'mungky'].includes(d)) video.push({ id: d, name: j.name, moves: j.moves }); } catch {}
        }
      } catch {}
      // 기본 펫(루키·냥키·멍키)이나 그것을 대신한 것(over)은 재지 않음 — 공방 영상으로 만든 펫만
      video = video.filter(v => !['루키', '냥키', '멍키'].includes(v.name));
      const r = await page.evaluate(([baked, video, dir]) => B.measure.all(baked, video, dir), [baked, video, MDIR]);
      await writeFile(path.join(OUT, 'measure.json'), JSON.stringify(r, null, 1));
      console.log(B_table(r));
    } else if (cmd === 'check') {
      const pets = [];
      try {
        for (const d of await readdir(PETS)) {
          try { const j = JSON.parse(await readFile(path.join(PETS, d, 'char.json'), 'utf8')); pets.push({ id: d, name: j.name, n: j.moves?.length || 0 }); } catch {}
        }
      } catch {}
      const isFile = f => stat(f).then(s => s.isFile(), () => false);
      const srcs = [];
      for (const a of args) {
        const abs = path.resolve(a);
        if (a.endsWith('.zip') && await isFile(abs)) {
          const dir = path.join(REPO, 'target/check-in', path.basename(a, '.zip'));
          await mkdir(dir, { recursive: true });
          execFileSync('unzip', ['-o', '-q', abs, '-d', dir]);
          srcs.push({ kind: 'pack', root: '/in' + dir + '/', name: path.basename(a, '.zip') });
        } else if (await isFile(path.join(abs, 'pet.json'))) srcs.push({ kind: 'pack', root: '/in' + abs + '/', name: path.basename(abs) });
        else if (await isFile(path.join(OUT, a, 'pet.json'))) srcs.push({ kind: 'pack', root: `/target/bake/${a}/`, name: a });
        else {
          const p = pets.find(p => p.id === a || p.name === a);
          if (!p) throw new Error(`못 찾음: ${a}`);
          srcs.push({ kind: 'app', root: `/pets/${p.id}/`, name: `${p.name}(앱)` });
        }
      }
      if (!args.length) {
        for (const d of await readdir(OUT, { withFileTypes: true })) if (d.isDirectory() && await isFile(path.join(OUT, d.name, 'pet.json'))) srcs.push({ kind: 'pack', root: `/target/bake/${d.name}/`, name: d.name });
        for (const p of pets) if (p.n >= 6 && !['rooki', 'nyangky', 'mungky'].includes(p.id) && !['루키', '냥키', '멍키'].includes(p.name)) srcs.push({ kind: 'app', root: `/pets/${p.id}/`, name: `${p.name}(앱)` });
      }
      const r = await page.evaluate(s => B.framecheck.check(s), srcs);
      await writeFile(path.join(OUT, 'check.json'), JSON.stringify(r, null, 1));
      for (const [name, x] of Object.entries(r)) {
        console.log(`${name}: 칸 ${x.frames} · 어긋남 ${x.bad}`);
        for (const [id, m] of Object.entries(x.motions)) if (m.bad) console.log(`  ${id.padEnd(14)} ${m.bad}/${m.n}칸 — ${m.why.join(', ')}${m.gap ? `  뜸 ${m.gap.join('~')}` : ''}  넓이 ${m.area.join('~')} 한 칸 변화 ${m.step}${m.wall.some(Boolean) ? `  벽(위·아래) ${m.wall.join('·')}` : ''}${m.tap != null ? `  톡톡 가장 가까이 ${m.tap}` : ''}`);
      }
      console.log(`→ ${path.join(OUT, 'check.json')} (동작마다 gaps = 칸마다 뜸, 점)`);
    } else if (cmd === 'compare') {
      // node run.mjs compare <id1> <id2>: 같은 재료를 다르게 구운 두 묶음을 칸마다 견줌(면 줄이기 전·뒤)
      const res = await page.evaluate(([x, y]) => B.measure.compare(x, y), args);
      console.log(`${args[0]} ↔ ${args[1]}:`, JSON.stringify(res));
    } else if (cmd === 'shots') {
      const baked = (await readdir(OUT, { withFileTypes: true })).filter(d => d.isDirectory()).map(d => d.name);
      // ALL_IDS=a,b ALL_NAME=hf: 모아 보기 한 장을 그 재료만으로(hf.png)
      const allIds = process.env.ALL_IDS ? process.env.ALL_IDS.split(',') : null;
      const files = await page.evaluate(([b, name]) => B.shots.make(b, 'target/shots/1212-bake', name), [allIds ? allIds.filter(x => baked.includes(x)) : baked, process.env.ALL_NAME || 'all']);
      console.log('사진:', files.join(', '));
    } else if (cmd === 'live') {
      const id = args[0] || 'robot';
      const list = JSON.parse(await readFile(process.env.ASSETS || path.join(HERE, 'assets/assets.json'), 'utf8'));
      const a = list.find(x => x.id === id);
      const opt = { mode: process.env.LIVE_MODE || '3d', fps: +(process.env.LIVE_FPS || 60), size: +(process.env.LIVE_SIZE || 300), dpr: +(process.env.LIVE_DPR || 1) };
      // 바탕: 페이지만 열린 크롬이 3초 동안 쓰는 CPU·메모리
      const idle = treeRssMB();
      const b0 = treeCpuSecs();
      await new Promise(r => setTimeout(r, 3000));
      const idleCpuPct = +((treeCpuSecs() - b0) / 3 * 100).toFixed(1);
      const cpu0 = treeCpuSecs();
      const secs = +(process.env.LIVE_SECS || 20);
      let peak = idle;
      const timer = setInterval(() => { peak = Math.max(peak, treeRssMB()); }, 200);
      const t0 = Date.now();
      const r = await page.evaluate(([a, secs, opt]) => B.live.run(a, secs, opt), [a, secs, opt]);
      clearInterval(timer);
      const wall = (Date.now() - t0) / 1000;
      r.cpuPct = +((treeCpuSecs() - cpu0) / wall * 100).toFixed(1);
      r.idleCpuPct = idleCpuPct;
      r.rssIdleMB = Math.round(idle);
      r.rssPeakMB = Math.round(peak);
      r.rssAddMB = Math.round(peak - idle);
      r.wallSecs = +wall.toFixed(1);
      await mkdir(OUT, { recursive: true });
      await writeFile(path.join(OUT, `live-${id}-${opt.mode}-${opt.fps}fps-x${opt.dpr}.json`), JSON.stringify(r, null, 1));
      console.log(JSON.stringify(r));
    } else {
      console.log('명령: inspect | convert | bake | measure | compare | shots | live');
    }
  } finally {
    await browser.close();
  }
}

/** 재기 결과 한 줄씩 */
function B_table(r) {
  return r.map(p => `${p.kind} ${p.name}: 서는 동작 ${p.stand}개 몸 높이 ${p.height.stand.min}~${p.height.stand.max}(${p.height.stand.ratio}배) · 바닥 동작 ${p.ground}개 바닥선 ${p.floor.ground.min}~${p.floor.ground.max}점 · 색 ΔE 서는 동작 평균 ${p.color.standMeanDE} 최대 ${p.color.standMaxDE} / 모두 평균 ${p.color.meanDE} 최대 ${p.color.maxDE} · 잘림 ${p.cut}칸 · 되풀이 이음매(끝→첫 ÷ 이웃) 가운데 ${p.seam.median} 최대 ${p.seam.max}, 2 넘는 동작 ${p.seam.over2}/${p.seam.loops}, 가장 큰 이웃 차이보다 튀는 동작 ${p.seam.jumps}${p.seam.jumps ? '(' + p.seam.jumpIds.join('·') + ')' : ''} | 모든 동작 높이 ${p.height.all.min}~${p.height.all.max}(${p.height.all.ratio}배)`).join('\n');
}

main().catch(e => { console.error(e); process.exit(1); });
