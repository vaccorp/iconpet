'use strict';
// 내 그림 넣기 시험(가진 앞·옆·뒤 그림을 그대로 씀) — 화면 없는 크롬.
// 진짜 앱 코드로 답하는 시험 공방을 먼저 띄움(빈 자료 폴더):
//   MYPET_DATA_DIR=$(mktemp -d) cargo test studio_serve -- --ignored --nocapture > /tmp/mine-serve.log 2>&1 &
//   PANGKY=<풀어 둔 펫 묶음 폴더> OUT=<사진 폴더> node scripts/test/studio/mine-check.js
// 그림 재료: 팡키 꾸러미 동작 그림의 첫 칸(쉬기 = 앞, 걷기 = 옆, 셋째는 뒤 대신 슬픔 첫 칸 — 꾸러미에 뒷모습 그림이 없음)
// ① 새 펫 → 투명 시트 한 장 끌어 놓기 → 3조각·차례 · 옆 칸 눌러 바꿔 끼우기 · [모션 만들기로 →] ② 초록 바탕 시트(배경 빼기) ③ 흰 바탕 시트
// ④ 따로 3장(이름 앞·옆·뒤, 섞인 차례) ⑤ 정면 한 장 ⑥ 팡키 묶음을 연 화면에서 시트 넣기
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const U = 'http://127.0.0.1:8767', PK = process.env.PANGKY, OUT = path.resolve(process.env.OUT || 'target/mine-check');
const W = +process.env.W || 1920, H = +process.env.H || 1080;
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
  await ctx.route(u => !u.href.startsWith(U) && /^https?:/.test(u.href), r => r.abort());
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  const until = async (fn, ms, what, arg) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn, arg).catch(() => false)) return; if (Date.now() - t > ms) throw new Error(`${what} 안 됨`); await pg.waitForTimeout(250); } };
  const shot = async n => { await pg.waitForTimeout(500); const f = path.join(OUT, `${n}.png`); await pg.screenshot({ path: f }); return f; };
  await pg.goto(`${U}/studio/index.html?app=1`);
  await until(() => typeof wiz !== 'undefined' && Array.isArray(wiz.localPets) && !st.busy && drawInfo.known, 90000, '공방 준비');
  // 재료 그림 만들기(페이지 안 캔버스) → 파일로도 남김
  const b64 = f => fs.readFileSync(path.join(PK, 'motions', f)).toString('base64');
  const fx = await pg.evaluate(async src => {
    const cell = async (b64, i = 0) => { const im = new Image(); im.src = `data:image/png;base64,${b64}`; await im.decode(); const c = document.createElement('canvas'); c.width = 216; c.height = 256; c.getContext('2d').drawImage(im, i * 216, 0, 216, 256, 0, 0, 216, 256); return c; };
    const v = [await cell(src.idle), await cell(src.walk), await cell(src.sad)];
    const sheet = bg => { const c = document.createElement('canvas'); c.width = 216 * 3 + 80; c.height = 300; const g = c.getContext('2d'); if (bg) { g.fillStyle = bg; g.fillRect(0, 0, c.width, c.height); } v.forEach((x, i) => g.drawImage(x, 20 + i * 236, 22)); return c.toDataURL('image/png').split(',')[1]; };
    const odd = () => { const c = document.createElement('canvas'); c.width = 216 * 3 + 80; c.height = 300; const g = c.getContext('2d'); [v[1], v[0], v[2]].forEach((x, i) => g.drawImage(x, 20 + i * 236, 22)); return c.toDataURL('image/png').split(',')[1]; };
    return { odd: odd(), clear: sheet(''), green: sheet('#00ff00'), white: sheet('#ffffff'), front: v[0].toDataURL('image/png').split(',')[1], side: v[1].toDataURL('image/png').split(',')[1], back: v[2].toDataURL('image/png').split(',')[1] };
  }, { idle: b64('idle.png'), walk: b64('walk.png'), sad: b64('sad.png') });
  const file = (name, k) => { const buf = Buffer.from(fx[k], 'base64'); fs.writeFileSync(path.join(OUT, `재료-${name}`), buf); return { name, mimeType: 'image/png', buffer: buf }; };
  const newPet = async () => {
    await pg.evaluate(() => { if (!wiz.home) $('wiz-home').click(); });
    await until(() => wiz.home, 10000, '내 펫');
    await pg.evaluate(() => petNew());
    await until(() => !wiz.home && wiz.step === 1 && !ch.char, 20000, '새 펫 1단계');
  };
  const state = () => pg.evaluate(() => { const r = ch.char && ch.char.res; return r && r.mine ? { 이름: $('pet-name').value, 조각: r.pool.length, 앞: r.pick.front + 1, 옆: r.pick.side + 1, 뒤: r.pick.back + 1, 단계: wiz.step, 단추: $('ch-ok').textContent, 알림: $('ch-mine-note').textContent, 규칙: (planClean(ch.plan) || {}).viewsKo || '' } : null; });
  const putFiles = async files => { await pg.locator('#ch-mine-file').setInputFiles(files); };
  const dropFiles = async files => pg.evaluate(fs0 => { const dt = new DataTransfer(); for (const f of fs0) dt.items.add(new File([Uint8Array.from(atob(f.b), c => c.charCodeAt(0))], f.name, { type: 'image/png' })); const z = document.querySelector('.ch-res'); for (const k of ['dragenter', 'dragover', 'drop']) z.dispatchEvent(new DragEvent(k, { dataTransfer: dt, bubbles: true, cancelable: true })); }, files.map(f => ({ name: f.name, b: f.buffer.toString('base64') })));
  const done = () => until(() => ch.char && ch.char.res && ch.char.res.mine && !ch.mineBusy && !ch.char.res.asking, 120000, '넣기');
  const rows = [];
  // ① 새 펫 · 투명 시트 끌어 놓기
  await newPet(); rows.push({ 시험: '0 새 펫 빈 화면', 사진: await shot('0-새펫-빈화면') });
  await dropFiles([file('팡키 시트.png', 'clear')]); await done();
  rows.push({ 시험: '1 투명 시트(끌어 놓기)', ...(await state()), 사진: await shot('1-투명시트') });
  await pg.locator('#ch-cands .cand .v.swap').nth(1).click(); // 옆 칸 바꿔 끼우기
  rows.push({ 시험: '1b 옆 칸 누름', ...(await state()), 사진: await shot('1b-옆칸바꿈') });
  await pg.locator('#ch-cands .cand .v.swap').nth(2).click(); // 뒤 칸 한 번 → 처음 차례로
  await pg.locator('#ch-ok').click(); await until(() => wiz.step === 3, 10000, '모션 단계');
  rows.push({ 시험: '1c [모션 만들기로 →]', 단계: await pg.evaluate(() => wiz.step), 임시칸: await pg.evaluate(() => Object.values(st.motions).filter(m => m && m.ph).length), 사진: await shot('1c-모션단계') });
  // ② 초록 바탕 · ③ 흰 바탕
  for (const [k, n] of [['green', '초록바탕'], ['white', '흰바탕']]) { await newPet(); await putFiles([file(`팡키 ${n}.png`, k)]); await done(); rows.push({ 시험: `${k === 'green' ? 2 : 3} ${n} 시트`, ...(await state()), 사진: await shot(`${k === 'green' ? 2 : 3}-${n}`) }); }
  // ④ 따로 3장(섞인 차례, 이름표)
  await newPet(); await putFiles([file('판다_뒤.png', 'back'), file('판다_앞.png', 'front'), file('판다_옆.png', 'side')]); await done();
  rows.push({ 시험: '4 따로 3장(뒤·앞·옆 차례로 넣음)', ...(await state()), 사진: await shot('4-따로3장') });
  // ⑤ 정면 한 장
  await newPet(); await putFiles([file('단짝.png', 'front')]); await done();
  rows.push({ 시험: '5 정면 한 장', ...(await state()), 사진: await shot('5-정면한장') });
  // ⑥ 팡키 묶음을 연 화면에서
  const zip = fs.readFileSync(path.join(path.dirname(PK), 'pangky.zip')).toString('base64');
  await newPet(); // 앞 시험의 팡키를 내려놓고 묶음으로 엶(묶음으로 받은 펫 — 기준 그림 = 쉬기 그림)
  await pg.evaluate(async z => { await openPack(new Blob([Uint8Array.from(atob(z), c => c.charCodeAt(0))], { type: 'application/zip' })); await chFromPet('팡키'); }, zip);
  await until(() => !st.busy && $('pet-name').value === '팡키' && ch.char && ch.char.from === 'pet', 60000, '팡키 열기');
  await pg.evaluate(() => { wiz.home = false; wizGo(1); }); await pg.waitForTimeout(800);
  rows.push({ 시험: '6a 팡키 1단계(넣기 전)', 사진: await shot('6a-팡키-넣기전') });
  await putFiles([file('팡키 시트.png', 'clear')]); await done();
  rows.push({ 시험: '6b 팡키 시트 넣음', ...(await state()), 사진: await shot('6b-팡키-넣은뒤') });
  // ⑦ 옆·앞·뒤 차례로 그린 시트(왼쪽부터 앞이 아님) — AI 없이: 왼쪽부터 두고 알림 · AI 연결(이 컴퓨터의 Claude 로그인): AI 가 차례를 맞추나
  const ai = list => fetch(`${U}/test/ai`, { method: 'POST', body: JSON.stringify(list) });
  for (const who of process.env.NO_AI ? [[]] : [[], ['claude']]) {
    await ai(who); await pg.evaluate(() => window.appAiChanged && window.appAiChanged()); await pg.waitForTimeout(1500);
    await newPet(); await putFiles([file(`옆앞뒤 시트${who.length ? ' AI' : ''}.png`, 'odd')]); await done();
    rows.push({ 시험: `7 옆·앞·뒤 시트 · AI ${who.length ? '연결' : '없음'}`, ...(await state()), 사진: await shot(`7-옆앞뒤-${who.length ? 'AI' : 'AI없음'}`) });
  }
  await ai([]);
  console.table(rows.map(({ 사진, ...r }) => r));
  console.log('사진:', OUT, '\n오류:', errs.length ? errs : '없음');
  await b.close();
})().catch(e => { console.error(e); process.exit(1); });
