'use strict';
// 펫 바꾸기·값 저장 시험 — 화면 없는 크롬.
// 진짜 앱 코드로 답하는 시험 공방(media.rs studio_serve — 넣기 포트는 28741, 이 PC 의 진짜 앱 39741 과 안 섞임)을 먼저 띄움:
//   cp -R "$HOME/Library/Application Support/mypet/characters" /tmp/mypet-sw/ ;
//   MYPET_DATA_DIR=/tmp/mypet-sw cargo test studio_serve -- --ignored --nocapture > /tmp/sw-serve.log 2>&1 &
//   LOG=/tmp/sw-serve.log CHARS=/tmp/mypet-sw/펫/캐릭터 node scripts/test/studio/switch-check.js 판다 루키 호랑이 판다
// ① 내 펫 → A 열기(카드 누름) → 크기 + 두 번 → 바로 [← 내 펫] → B … 를 새로 고침 없이 이어서. 열릴 때까지 걸린 시간
// ② 앱에 들어간 묶음마다 이름 = 그 번호의 원래 펫인지(0.9.65: 판다가 호랑이 번호로 들어가 호랑이를 덮었음) · 고친 펫이 하나도 빠지지 않고 들어갔는지
// ③ 첫 펫의 idle 을 크기 1.2·좌우 +20·높이 +8·빠르기 14 로 고쳐 앱에 보낸 뒤: 다시 열기 · 새로 고침 · 브라우저 기억 지움(다른 PC·받은 펫) 셋 다 같은 값인지(좌우가 두 번 들어가지 않는지)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const U = 'http://127.0.0.1:8767', IMPORT = 'http://127.0.0.1:28741/', LOG = process.env.LOG || '/tmp/sw-serve.log', CHARS = process.env.CHARS;
const names = process.argv.slice(2).length ? process.argv.slice(2) : ['판다', '루키', '호랑이', '판다'];
const idOf = {}; // 이름 → 번호(시작할 때 char.json 에서)
// 0.9.66 부터 캐릭터 폴더 이름 = 캐릭터 이름(번호는 char.json "id"), 예전 꼴은 폴더 이름 = 번호
for (const d of fs.readdirSync(CHARS)) {
  try {
    const j = JSON.parse(fs.readFileSync(path.join(CHARS, d, 'char.json'), 'utf8'));
    const id = j.id || (/^u[0-9a-f]{10}$/.test(d) ? d : '');
    if (id) idOf[id] = j.name;
  } catch (e) { /* 건너뜀 */ }
}
const imports = () => (fs.readFileSync(LOG, 'utf8').match(/펫 묶음 넣음: (\S+) \((u[0-9a-f]{10})/g) || []).map(l => l.match(/넣음: (\S+) \((u[0-9a-f]{10})/).slice(1));
(async () => {
  const before = imports().length;
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: 1920, height: 1300 } });
  await ctx.route(u => !u.href.startsWith(U) && !u.href.startsWith(IMPORT) && /^https?:/.test(u.href), r => r.abort());
  let pg = await ctx.newPage(); const errs = []; pg.on('pageerror', e => errs.push(e.message));
  const until = async (fn, ms, what, arg) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn, arg).catch(() => false)) return Date.now() - t; if (Date.now() - t > ms) throw new Error(`${what} 안 됨`); await pg.waitForTimeout(250); } };
  const boot = async () => { await pg.goto(`${U}/studio/index.html?app=1`); await until(() => typeof wiz !== 'undefined' && Array.isArray(wiz.localPets) && !st.busy && app.port, 90000, '공방 준비'); };
  await boot(); await pg.evaluate(() => { if (!wiz.home) $('wiz-home').click(); });
  const rows = [];
  for (const name of names) { // ① 카드로 열고 고치고 바로 다음
    await pg.locator('#home-grid .pet').filter({ has: pg.locator('.pet-top b', { hasText: new RegExp(`^${name}$`) }) }).first().click({ timeout: 10000 });
    let ms; try { ms = await until(n => !st.busy && wiz.step === 3 && !wiz.home && $('pet-name').value === n && Object.values(st.motions).some(m => m && !m.ph), 90000, `${name} 열기`, name); }
    catch (e) { rows.push({ 펫: name, 열림: '아니오' }); continue; }
    await pg.locator('[data-pc="sz"] .mkchip').click(); await pg.waitForTimeout(200);
    const sz0 = await pg.evaluate(() => $('sz-n').value); await pg.locator('#sz-up').click(); await pg.locator('#sz-up').click();
    rows.push({ 펫: name, 열림: '예', 초: (ms / 1000).toFixed(1), 크기: `${sz0} → ${await pg.evaluate(() => $('sz-n').value)}` });
    await pg.keyboard.press('Escape'); await pg.locator('#wiz-home').click(); await until(() => wiz.home, 10000, '내 펫으로');
  }
  await pg.evaluate(() => app.chain);
  for (let i = 0; i < 60 && imports().length - before < names.length - 1; i++) await pg.waitForTimeout(5000); // 앱 다듬기를 기다림(디버그 빌드는 한 마리 30초쯤)
  const got = imports().slice(before).map(([n, id]) => ({ 넣은이름: n, 번호: id, 그번호의펫: idOf[id] || '(새 번호)', 맞음: (idOf[id] || n) === n ? '예' : '아니오' }));
  // 고친 펫이 모두 앱에 들어갔는가(마지막 펫은 ③에서 열 때 보냄) — 예전엔 열자마자 고친 호랑이 크기가 '보낸 것'으로 적혀 안 들어갔음
  const left = got.map(g => g.넣은이름), lost = names.slice(0, -1).filter(n => { const i = left.indexOf(n); if (i < 0) return true; left.splice(i, 1); return false; });
  // ③ 값 저장
  const vals = () => pg.evaluate(() => { const m = st.motions.idle, f = m.frames[0], c = f.getContext('2d').getImageData(0, 0, f.width, f.height).data; let x0 = f.width, x1 = 0; for (let y = 0; y < f.height; y++) for (let x = 0; x < f.width; x++) if (c[(y * f.width + x) * 4 + 3] > 40) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); } return { 크기: m.scale || 1, 좌우: m.dx || 0, 높이: m.up || 0, 빠르기: m.fps, 몸가운데: Math.round((x0 + x1) / 2 - f.width / 2) }; });
  const open = async n => { await pg.evaluate(x => petOpenLocal(wiz.localPets.find(p => p.name === x)), n); await until(x => !st.busy && wiz.step === 3 && $('pet-name').value === x, 90000, '열기', n); await pg.waitForTimeout(400); };
  const P = names[0], vs = {};
  await open(P); const c0 = (await vals()).몸가운데;
  await pg.evaluate(() => { sizeSet('idle', 1.2, 20, 8); st.motions.idle.fps = 14; st.rev++; refresh(); });
  vs['고친 뒤'] = await vals();
  await until(() => !app.busy && app.sent === appSig(), 180000, '앱에 보냄');
  await pg.evaluate(() => $('wiz-home').click()); await pg.waitForTimeout(600); await open(P); vs['다시 열기'] = await vals();
  await boot(); await open(P); vs['새로 고침 뒤'] = await vals();
  await pg.evaluate(() => localStorage.clear()); await boot(); await open(P); vs['브라우저 기억 없음'] = await vals();
  await b.close();
  console.table(rows); console.table(got); console.table(vs);
  const want = JSON.stringify({ ...vs['고친 뒤'] }), badVals = Object.entries(vs).filter(([, v]) => JSON.stringify(v) !== want).map(([k]) => k);
  const bad = rows.filter(r => r.열림 !== '예').length + got.filter(g => g.맞음 !== '예').length + lost.length + badVals.length + errs.length;
  console.log(bad ? `| 실패: 안 열림 ${rows.filter(r => r.열림 !== '예').length} · 번호 섞임 ${got.filter(g => g.맞음 !== '예').length} · 고쳤는데 안 들어감 ${lost.join(',') || 0} · 값 다름 ${badVals.join(',') || 0} · 페이지 오류 ${errs.join(' / ') || 0}` : `| 모두 통과 — 열기 ${rows.length}번 · 넣은 묶음 ${got.length}개 번호 맞음·빠짐 없음 · 값 네 번 같음(좌우 +20 → 몸가운데 ${c0} → ${vs['고친 뒤'].몸가운데})`);
  process.exit(bad ? 1 : 0);
})().catch(e => { console.error(e); process.exit(2); });
