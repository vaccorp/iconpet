// 실시간 그리기 재기(덤, 2단계 판단용) — 같은 glb 를 펫 창 크기 캔버스에 실시간으로 그릴 때 드는 자원.
// 견줌: 구운 칸 그림을 같은 크기 2D 캔버스에 넘기는 것(지금 앱이 칸 그림을 넘기는 방식에 가까움).
//   mode '3d'     — three.js 로 매 칸 뼈대 자세 → 그리기(굽기와 같은 무대·같은 동작 표). 3초마다 다음 동작
//   mode 'sprite' — target/bake/<id>/ 의 칸 그림을 같은 차례로 넘김
// CPU·메모리는 run.mjs 가 크롬 묶음 전체(그림 처리 프로세스 포함)를 ps 로 잼. 여기서는 칸 수·칸마다 JS 시간·JS 힙·GPU 이름을 돌려줌
import { makeRig } from './rig.js';
import { ORDER } from './motions.js';
import { FxLayer } from './fx.js';
import { makeStage, poseAt, timing, tableOf, FPS } from './bake.js';

const heapMB = () => (performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1048576) : 0);
const SWITCH = 3; // 초마다 다음 동작

/** opt: { mode: '3d'|'sprite', fps(그리는 횟수 상한), size(창 한 변 CSS 점), dpr(화면 배율) } */
export async function run(asset, secs = 20, opt = {}) {
  const mode = opt.mode || '3d', fps = opt.fps || 60, size = opt.size || 300, dpr = opt.dpr || 1;
  const canvas = document.createElement('canvas');
  canvas.style.cssText = `width:${size}px;height:${size}px`;
  document.body.appendChild(canvas);
  const info = { asset: asset.id, mode, fps, size, dpr };
  let draw, done;

  if (mode === '3d') {
    const { renderer, scene, camera } = makeStage(canvas);
    renderer.setPixelRatio(dpr);
    renderer.setSize(size, size, false);
    const at = f => (f.startsWith('/') ? f : 'assets/' + f);
    const anims = await Promise.all((asset.anims || []).map(async f => (await fetch(at(f))).arrayBuffer()));
    const donor = asset.rigFrom ? await (await fetch(at(asset.rigFrom))).arrayBuffer() : null;
    const rig = await makeRig(await (await fetch(at(asset.file))).arrayBuffer(), asset, anims, donor);
    scene.add(rig.pivot);
    const fxl = new FxLayer(scene);
    // 키 1 = 창 높이의 약 0.4 (펫 창에서 보이는 크기와 비슷하게, 뛰기·효과까지 들어가게)
    Object.assign(camera, { left: -1.3, right: 1.3, bottom: -0.2, top: 2.4 });
    camera.updateProjectionMatrix();
    const table = tableOf(asset);
    const ids = ORDER.filter(id => table[id]);
    const tms = Object.fromEntries(ids.map(id => [id, timing(rig, table[id])]));
    const gl = renderer.getContext();
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    info.gpu = dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
    draw = t => {
      const id = ids[Math.floor(t / SWITCH) % ids.length], m = table[id], tm = tms[id];
      const f = (t % SWITCH) * FPS;
      poseAt(rig, fxl, m, m.loop ? f % tm.n : Math.min(f, tm.n - 1), tm);
      renderer.render(scene, camera);
    };
    draw(0);
    info.triangles = renderer.info.render.triangles;
    info.drawCalls = renderer.info.render.calls;
    done = () => { fxl.dispose?.(); renderer.dispose(); renderer.forceContextLoss(); };
  } else {
    const root = `/target/bake/${asset.id}/`;
    const pet = await (await fetch(root + 'pet.json')).json();
    const ids = ORDER.filter(id => pet.motions[id]);
    // 앱처럼 지금 동작 하나만 풀어 둠(바뀌면 앞의 것을 닫음). 다음 동작은 미리 받아 둠(바꿀 때 멈칫 없게)
    const blobs = {};
    for (const id of ids) blobs[id] = await (await fetch(root + pet.motions[id].file)).blob();
    let cur = null, curId = null, maxDecoded = 0;
    const load = async id => {
      const m = pet.motions[id];
      const bmp = await createImageBitmap(blobs[id]);
      cur?.bmp.close();
      cur = { m, bmp, fh: bmp.height / Math.ceil(m.frames / m.cols) };
      curId = id;
      maxDecoded = Math.max(maxDecoded, bmp.width * bmp.height * 4);
      info.decodedMB = +(maxDecoded / 1048576).toFixed(1);
    };
    await load(ids[0]);
    let pending = null;
    const sheets = { get(id) { if (id !== curId && !pending) pending = load(id).finally(() => { pending = null; }); return cur; } };
    canvas.width = canvas.height = size * dpr;
    const g = canvas.getContext('2d');
    draw = t => {
      const { m, bmp, fh } = sheets.get(ids[Math.floor(t / SWITCH) % ids.length]);
      const f = Math.floor((t % SWITCH) * (pet.fps || FPS));
      const i = m.loop ? f % m.frames : Math.min(f, m.frames - 1);
      const k = (canvas.height * 0.85) / fh;
      g.clearRect(0, 0, canvas.width, canvas.height);
      g.drawImage(bmp, (i % m.cols) * m.w, Math.floor(i / m.cols) * fh, m.w, fh, (canvas.width - m.w * k) / 2, canvas.height - fh * k, m.w * k, fh * k);
    };
    done = () => cur?.bmp.close();
  }

  const heap0 = heapMB();
  return new Promise((resolve, reject) => {
    const t0 = performance.now(), gap = 1000 / fps - 1;
    let last = -1e9, frames = 0, js = 0, worst = 0, heapPeak = heap0;
    const tick = now => { try { step(now); } catch (e) { done(); canvas.remove(); reject(e); } };
    const step = now => {
      if (now - t0 >= secs * 1000) {
        done();
        canvas.remove();
        resolve({ ...info, secs, frames, fpsGot: +(frames / secs).toFixed(1), jsMsPerFrame: +(js / Math.max(1, frames)).toFixed(2), jsMsWorst: +worst.toFixed(1), heapMB: heap0, heapPeakMB: heapPeak });
        return;
      }
      if (now - last >= gap) {
        last = now;
        const a = performance.now();
        draw(Math.max(0, now - t0) / 1000); // 첫 그림 시각이 t0 보다 조금 앞설 수 있음
        const d = performance.now() - a;
        js += d;
        if (d > worst) worst = d;
        frames++;
        if (frames % 30 === 0) heapPeak = Math.max(heapPeak, heapMB());
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}
