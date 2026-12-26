'use strict';
// 펫 공방 화면 시험용 가짜 앱 — 진짜 앱(src/media.rs·src/studio.rs)이 내주는 모양 그대로, AI·크레딧 없이.
// site/ 를 /studio/ 로, 앱 그림(assets/)을 /assets/ 로, 화면 글 언어를 /i18n.js 로(EN=1 이면 영어). /media/ 는 SCEN 에 따라:
//   hf(Claude+힉스필드·ChatGPT) · gpt(ChatGPT 만) · claude(Claude 만, 힉스필드 없음) · none(붙은 AI 없음)
// 만들기(api/jobs)는 MS(기본 1200) 뒤에 저절로 끝남: 그림 = 초록 바탕에 앞·옆·뒤 빨간 차, 영상 = VIDEO=<파일>(없으면 ffmpeg 로 하나 만듦).
//   HOLD=1 이면 /media/__done 을 부를 때까지 만드는 중. /media/__seen(받은 요청) · __reset · __jobs · __prefs
// 이 PC 의 펫 목록(api/localpets)은 CHARS=<characters 폴더>(기본: 깔린 앱의 펫 폴더, 읽기만)에서.
// 쓰는 법: SCEN=hf PORT=47995 node scripts/test/studio/fake-app.js  →  http://127.0.0.1:47995/studio/index.html
const http = require('node:http'), fs = require('node:fs'), os = require('node:os'), path = require('node:path'), zlib = require('node:zlib');
const { execFileSync } = require('node:child_process');
const ROOT = path.resolve(__dirname, '../../..'), SITE = process.env.SITE || path.join(ROOT, 'site'); // SITE=<예전 site 폴더>: 고치기 전과 견줄 때
const SCEN = process.env.SCEN || 'hf', PORT = +process.env.PORT || 47995, MS = +(process.env.MS || 1200), HOLD = process.env.HOLD === '1';
const DATA = process.platform === 'win32' ? process.env.LOCALAPPDATA || os.homedir() : path.join(os.homedir(), 'Library/Application Support');
const CHARS = process.env.CHARS || path.join(DATA, 'mypet/characters');
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.png': 'image/png', '.webp': 'image/webp', '.webm': 'video/webm', '.mp4': 'video/mp4', '.glb': 'model/gltf-binary', '.json': 'application/json' };
const send = (res, v, st = 200) => { res.writeHead(st, { 'content-type': 'application/json; charset=utf-8' }); res.end(JSON.stringify(v)); };
const bin = (res, b, mime) => { res.writeHead(200, { 'content-type': mime }); res.end(b); };
const raw = req => new Promise(r => { const a = []; req.on('data', c => a.push(c)); req.on('end', () => r(Buffer.concat(a))); });
const later = ms => new Promise(r => setTimeout(r, ms));
const HF = SCEN === 'hf', CL = SCEN === 'hf' || SCEN === 'claude', ANY = SCEN !== 'none' && SCEN !== 'claude';
const EN = process.env.EN === '1'; // 영어 화면
const DELAY = +process.env.DELAY || 0; // models·status 를 늦게 답함(읽는 중 화면 시험)
const painters = ANY ? ['ChatGPT'] : [];

// ---------------------------------------------------------------- 시험 재료
const T = []; for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; T[n] = c >>> 0; }
const crc = b => { let c = 0xffffffff; for (const x of b) c = T[(c ^ x) & 0xff] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
function png(w, h, px) {
  const rows = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) rows.set(px(x, y), y * (w * 3 + 1) + 1 + x * 3);
  const chunk = (t, d) => { const b = Buffer.alloc(12 + d.length); b.writeUInt32BE(d.length, 0); b.write(t, 4, 'latin1'); d.copy(b, 8); b.writeUInt32BE(crc(Buffer.concat([Buffer.from(t, 'latin1'), d])), 8 + d.length); return b; };
  const ih = Buffer.alloc(13); ih.writeUInt32BE(w, 0); ih.writeUInt32BE(h, 4); ih[8] = 8; ih[9] = 2;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', ih), chunk('IDAT', zlib.deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}
const SHEET = png(960, 400, (x, y) => { // 시안 한 장: 초록 바탕에 앞·옆·뒤 빨간 차 셋
  const cx = [160, 480, 800].find(c => Math.abs(x - c) < 130); if (cx === undefined) return [0, 255, 0];
  const bx = (x - cx) / 130, by = y / 400; let c = [0, 255, 0];
  if (by > 0.40 && by < 0.70 && Math.abs(bx) < 0.92) c = [200, 30, 40]; if (by > 0.28 && by < 0.42 && Math.abs(bx) < 0.5) c = [150, 22, 30];
  for (const wx of [-0.55, 0.55]) if ((bx - wx) ** 2 + ((by - 0.72) * 3) ** 2 < 0.05) c = [30, 30, 34];
  return c;
});
let clip = null;
function video() { // 초록 바탕에서 빨간 상자가 위아래로 들썩이는 4초
  if (clip) return clip;
  if (process.env.VIDEO) return (clip = fs.readFileSync(process.env.VIDEO));
  const f = path.join(os.tmpdir(), `fake-app-${process.pid}.mp4`);
  try {
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'lavfi', '-i', 'color=c=0x00FF00:s=720x720:r=24:d=4', '-f', 'lavfi', '-i', 'color=c=0xC81E28:s=300x380:r=24:d=4',
      '-filter_complex', "[0][1]overlay=x=210:y='250-24*(1-cos(2*PI*t/2))'", '-pix_fmt', 'yuv420p', '-c:v', 'libx264', '-movflags', '+faststart', f]);
    clip = fs.readFileSync(f);
  } catch { clip = null; } finally { fs.rmSync(f, { force: true }); }
  return clip;
}

// ---------------------------------------------------------------- 앱이 내주는 답
const models = () => ({
  state: ANY ? 'ready' : 'none', message: ANY ? '' : '그림을 그릴 AI 가 연결돼 있지 않아요 — Claude 에 힉스필드를 붙이거나 ChatGPT·Gemini 를 [AI 연결]에서 붙여 주세요',
  image: [...(HF ? [{ id: 'seedream_5_5', name: 'Seedream 5.5 (내 Claude 의 힉스필드)', kind: 'image' }] : []), ...(painters.length ? [{ id: 'my_ai_image', name: `내 AI 그림(${painters.join('·')})`, kind: 'image' }] : [])],
  video: HF ? [{ id: 'seedance_2_5', name: 'Seedance 2.5 (내 Claude 의 힉스필드)', kind: 'video' }] : [],
  default: { image: HF ? 'seedream_5_5' : 'my_ai_image', video: 'seedance_2_5' }, draw: { hf: HF, painters, ais: [...(CL ? ['Claude'] : []), ...painters] },
});
const FIELDS = {
  seedance_2_5: [{ name: 'duration', kind: 'number', default: 5, min: 4, max: 30 }, { name: 'resolution', kind: 'enum', values: ['480p', '720p'], default: '720p' }],
  my_ai_image: [{ name: 'aspect_ratio', kind: 'enum', values: ['16:9'], default: '16:9' }],
  seedream_5_5: [{ name: 'resolution', kind: 'enum', values: ['1k', '2k'], default: '2k' }],
};
const info = id => ({ id, fields: FIELDS[id], refs: { name: 'image_references', many: id !== 'my_ai_image', max: 10 }, prompt: { required: true }, start: id === 'seedance_2_5' });
const agentOpts = () => {
  const ais = [];
  if (CL) ais.push({ id: 'claude', label: 'Claude', default_model: 'default', models: [{ id: 'default', label: '기본 모델', efforts: ['low', 'medium', 'high'], default_effort: 'medium' }, { id: 'sonnet', label: 'Sonnet 5.5', efforts: ['low', 'high'], default_effort: 'high' }] });
  if (painters.length) ais.push({ id: 'codex', label: 'ChatGPT', default_model: 'default', models: [{ id: 'default', label: '기본 모델', efforts: [], default_effort: '' }] });
  return { ais, default_ai: ais.length ? ais[0].id : null };
};
const pets = () => {
  const out = [];
  for (const id of fs.existsSync(CHARS) ? fs.readdirSync(CHARS) : []) {
    const dir = path.join(CHARS, id); let j; try { j = JSON.parse(fs.readFileSync(path.join(dir, 'char.json'), 'utf8')); } catch { continue; }
    if (j.over) continue;
    const moves = fs.readdirSync(dir).filter(f => /^(move|still)-.+\.png$/.test(f)).map(f => f.replace(/^(move|still)-|\.png$/g, ''));
    out.push({ id, name: j.name, from: j.from || '', ver: j.ver || 1, tidy: j.tidy || 0, moves: [...new Set(moves)].sort(), face: fs.existsSync(path.join(dir, 'face.png')), labels: j.labels || {}, once: j.once || [] });
  }
  return { pets: out };
};
const PLAN = { ok: true, plan: { what: '빨간 오픈카', body: 'wheel', shape_ko: '낮고 납작한 빨간 2인승 오픈카', shape: 'a low red two-seat roadster with four wheels', moves_ko: '바퀴로 굴러다니고, 벽엔 바퀴를 붙여 달려요', views_ko: '앞은 둥근 헤드라이트, 옆은 낮은 실루엣, 뒤는 가로 미등',
  acts: { walk: { ko: '바퀴 굴러가기', en: 'It drives.' }, sleep: { ko: '시동 끄고 라이트 꺼짐', en: 'It sleeps.' }, cheer: { ko: '라이트 깜빡이며 들썩', en: 'It cheers.' } }, use: { shy: 'look' } } };

const seen = [], jobs = new Map(), refs = new Map(), prefs = {}; let seq = 0;
const reset = () => { seen.length = 0; jobs.clear(); refs.clear(); for (const k of Object.keys(prefs)) delete prefs[k]; };
const finish = j => { j.status = 'done'; j.stage = '다 됐어요'; const name = j.kind === 'video' ? 'out.mp4' : 'out.png'; j.files = [{ kind: j.kind, url: `api/files/${j.id}/${name}`, path: name }]; };

async function media(req, res, a) {
  const b = req.method === 'POST' ? await raw(req) : null, js = () => { try { return JSON.parse(b.toString() || '{}'); } catch { return {}; } };
  if (a === '__seen') return send(res, seen);
  if (a === '__jobs') return send(res, [...jobs.values()]);
  if (a === '__prefs') return send(res, prefs);
  if (a === '__reset') { reset(); return send(res, { ok: true }); }
  if (a === '__done') { for (const j of jobs.values()) if (j.status === 'running') finish(j); return send(res, { ok: true }); }
  seen.push(`${req.method} ${a}${b && b.length < 3000 ? ' ' + b.toString().slice(0, 300) : ''}`);
  if (DELAY && (a === 'api/status' || a === 'api/models')) await later(DELAY);
  let m;
  if (a === 'api/me') return send(res, { ok: true, app: 'iconpet' });
  if (a === 'api/status') return send(res, { hf: HF ? { state: 'ready', credits: 655, message: '' } : { state: 'none', credits: null, message: 'Claude 에 힉스필드 커넥터가 없어요' } });
  if (a === 'api/models') return send(res, models());
  if ((m = /^api\/models\/(.+)$/.exec(a)) && FIELDS[m[1]]) return send(res, info(m[1]));
  if (a === 'api/cost') { const x = js(); return send(res, { credits: x.model === 'my_ai_image' ? 0 : x.kind === 'video' ? 12 : 1.5 }); }
  if (a === 'api/prefs') { if (b) { const x = js(); prefs[x.key] = x.value; return send(res, { ok: true }); } return send(res, { prefs }); }
  if (a === 'api/refs') { const id = ++seq; refs.set(id, b); return send(res, { id }); }
  if ((m = /^api\/refs\/(\d+)$/.exec(a)) && refs.has(+m[1])) return bin(res, refs.get(+m[1]), 'image/png');
  if (a === 'api/refs/from-job') { const j = jobs.get(js().job_id); if (!j || j.status !== 'done') return send(res, { error: '그 일의 그림을 찾지 못했어요' }, 404); const id = ++seq; refs.set(id, SHEET); return send(res, { id }); }
  if (a === 'api/jobs' && b) {
    const x = js(), id = ++seq, j = { id, kind: x.kind, model: x.model, prompt: x.prompt, status: 'running', stage: '내 AI 에 맡기는 중', error: '', files: [], created: Math.floor(Date.now() / 1000) };
    jobs.set(id, j); if (!HOLD) setTimeout(() => finish(j), MS);
    return send(res, { job: j });
  }
  if (a === 'api/jobs') return send(res, { jobs: [...jobs.values()].reverse(), more: false });
  if ((m = /^api\/jobs\/(\d+)$/.exec(a)) && jobs.has(+m[1])) return send(res, { job: jobs.get(+m[1]) });
  if ((m = /^api\/files\/(\d+)\/out\.(png|mp4)$/.exec(a)) && jobs.has(+m[1])) { const f = m[2] === 'png' ? SHEET : video(); return f ? bin(res, f, MIME['.' + m[2]]) : send(res, { error: '파일이 없어요' }, 404); }
  if (a === 'api/petguard') return send(res, PLAN);
  if (a === 'api/petagent/options') return send(res, agentOpts());
  if (a === 'api/petagent') return send(res, CL || ANY ? { reply: '(시험) 알겠어요', actions: [], ai: { label: CL ? 'Claude' : 'ChatGPT' } } : { error: '연결된 AI 가 없어요 — 앱의 [AI 연결]에서 Claude·ChatGPT·Gemini·OpenCode 중 하나를 붙여 주세요' }, CL || ANY ? 200 : 409);
  if (a === 'api/localpets') return send(res, pets());
  if ((m = /^api\/localpets\/([ue0-9a-f]+)\/((?:face|move-[a-z0-9-]+|still-[a-z0-9-]+)\.png)$/.exec(a))) { const f = path.join(CHARS, m[1], m[2]); return fs.existsSync(f) ? bin(res, fs.readFileSync(f), 'image/png') : send(res, { error: '그림이 없어요' }, 404); }
  return send(res, { error: '앱 안 공방에는 없는 기능이에요' }, 404);
}
http.createServer((req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (p.startsWith('/media/')) return void media(req, res, p.slice(7));
  if (p === '/i18n.js') return bin(res, fs.readFileSync(path.join(ROOT, 'ui/i18n.js'), 'utf8').replace('/*I18N*/', () => (EN ? `window.__L = 'en'; window.__T = ${fs.readFileSync(path.join(ROOT, 'ui/i18n.json'), 'utf8')};` : "window.__L = 'ko'; window.__T = {};")), MIME['.js']); // src/lang.rs ui_js 와 같게
  const [root, rel] = p.startsWith('/studio/') ? [SITE, p.slice(8) || 'index.html'] : p.startsWith('/assets/') ? [path.join(ROOT, 'assets'), p.slice(8)] : ['', ''];
  const f = root && path.join(root, rel);
  if (f && f.startsWith(root + path.sep) && fs.existsSync(f) && fs.statSync(f).isFile()) { res.writeHead(200, { ...(f.endsWith('.html') && { 'content-security-policy': require('../csp').policy('studio') }), 'content-type': MIME[path.extname(f)] || 'application/octet-stream', 'cache-control': 'no-store' }); return res.end(fs.readFileSync(f)); }
  seen.push(`404 ${p}`); res.writeHead(404); res.end('없음');
}).listen(PORT, '127.0.0.1', () => console.log(`가짜 앱 ${SCEN} http://127.0.0.1:${PORT}/studio/index.html`));
