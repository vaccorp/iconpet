// 시험용 펫갤러리(127.0.0.1 만) — src/official.rs e2e_받기 가 띄움. 진짜 갤러리 서버의 두 길만 흉내:
//   /api/gallery                    → { pets: [], reference: [{ code, name, version, pack_size }] } (폴더의 ref-*.zip 마다)
//   /api/gallery/<code>/pack.zip    → 그 zip 그대로(Range 이어 받기 지원)
// 판(version)은 진짜 갤러리와 같은 셈: sha1("<파일 이름>:<크기>-<바뀐 때 ms>") 앞 10자 — 파일을 바꾸면 판이 바뀜.
// 쓰는 법: node scripts/test/gallery-server.mjs <폴더(ref-bok.zip·ref-rooki.zip …)> <포트>
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const [dir, port] = [path.resolve(process.argv[2] || '.'), Number(process.argv[3] || 18792)];
const NAMES = { 'ref-bok': '복댕이', 'ref-rooki': '루키', 'ref-nyangky': '냥키', 'ref-mungky': '멍키' };
const packs = () => fs.readdirSync(dir).filter(n => /^ref-[a-z]+\.zip$/.test(n) && NAMES[n.slice(0, -4)]).map(n => {
  const st = fs.statSync(path.join(dir, n));
  const v = crypto.createHash('sha1').update(`${n}:${st.size}-${Math.floor(st.mtimeMs)}`).digest('hex').slice(0, 10);
  return { code: n.slice(0, -4), name: NAMES[n.slice(0, -4)], version: v, pack_size: st.size, file: path.join(dir, n) };
});
http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  if (u.pathname === '/api/gallery') {
    const body = JSON.stringify({ pets: [], reference: packs().map(({ file, ...p }) => p) });
    res.writeHead(200, { 'Content-Type': 'application/json' });
    return res.end(body);
  }
  const m = /^\/api\/gallery\/(ref-[a-z]+)\/pack\.zip$/.exec(u.pathname);
  const p = m && packs().find(x => x.code === m[1]);
  if (!p) { res.writeHead(404); return res.end(); }
  const size = p.pack_size;
  const r = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range || '');
  if (r) {
    const a = Number(r[1]), b = r[2] ? Number(r[2]) : size - 1;
    if (a >= size) { res.writeHead(416, { 'Content-Range': `bytes */${size}` }); return res.end(); }
    res.writeHead(206, { 'Content-Range': `bytes ${a}-${b}/${size}`, 'Content-Length': b - a + 1, 'Accept-Ranges': 'bytes' });
    return fs.createReadStream(p.file, { start: a, end: b }).pipe(res);
  }
  res.writeHead(200, { 'Content-Length': size, 'Accept-Ranges': 'bytes' });
  fs.createReadStream(p.file).pipe(res);
}).listen(port, '127.0.0.1');
