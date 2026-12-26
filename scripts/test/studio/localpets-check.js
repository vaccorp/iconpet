'use strict';
// 받아 둔 펫이 공방에 다 나오나 + AI 연결 전/후/끊은 뒤 — 화면 없는 크롬.
// 진짜 앱 코드로 답하는 시험 공방(media.rs studio_serve)을 먼저 띄움:
//   cp -R "$HOME/Library/Application Support/mypet/characters" /tmp/mypet-st/ ;
//   MYPET_DATA_DIR=/tmp/mypet-st [MYPET_TEST_ANIM=webm] cargo test studio_serve -- --ignored --nocapture &
//   CHARS=/tmp/mypet-st/characters OUT=<사진 폴더> TAG=mac|win node scripts/test/studio/localpets-check.js
// 하는 일: ① 앱 펫이 쓰는 동작을 파일에서 셈(앱 캐릭터 목록 규칙: 기본 펫 자리 = 동작을 더한 묶음(over) 또는 실행 파일 안 그림,
//   동작 = char.json moves(앱 펫 화면 st.moves) + 정지 그림 still-*, 돌아서기 반쪽 turnin·turnout = 돌아서기) ② 공방에서 그 펫을 열어
//   실제로 칸이 들어온 동작을 셈 ③ 둘이 같은지 표로 ④ AI 연결 전/후/끊은 뒤 머리 줄·에이전트 칸 사진.
//   BUILTIN_ONLY=1: 묶음 없이 실행 파일 안 그림만 있는 기본 펫으로(공개 앱을 처음 깐 사람)
const fs = require('fs'), path = require('path');
const { chromium } = require(process.env.PW || 'playwright');
const U = `http://127.0.0.1:${+process.env.PORT || 8767}`, CHARS = process.env.CHARS, OUT = path.resolve(process.env.OUT || 'target/localpets'), TAG = process.env.TAG || 'mac';
const W = +process.env.W || 1920, H = +process.env.H || 1400, REPO = path.resolve(__dirname, '../../..');
const BUILTIN = [['rooki', '루키'], ['nyangky', '냥키'], ['mungky', '멍키']];
const norm = l => [...new Set(l.map(m => (m === 'turnin' || m === 'turnout' ? 'turn' : m)))].sort();
const stills = dir => fs.readdirSync(dir).filter(f => /^still-.+\.png$/.test(f)).map(f => f.slice(6, -4));
function appPets() { // 앱 펫 화면이 쓰는 그대로(main.rs characters_json·pet_init 와 같은 규칙) — 파일에서 따로 셈
  const custom = fs.readdirSync(CHARS).filter(id => /^u[0-9a-f]{10}$/.test(id) && fs.existsSync(path.join(CHARS, id, 'char.json')))
    .map(id => ({ id, ...JSON.parse(fs.readFileSync(path.join(CHARS, id, 'char.json'), 'utf8')) }));
  const out = BUILTIN.map(([id, name]) => {
    const c = custom.find(x => x.over === id);
    if (c) return { name: c.name, id: c.id, kind: `동작 더한 묶음(${id})`, moves: norm([...(c.moves || []), ...stills(path.join(CHARS, c.id))]) };
    const dir = path.join(REPO, 'assets/characters', id), ext = TAG === 'win' ? '.webm' : '.png'; // 윈도우 실행 파일엔 move-*.webm 만, 맥은 move-*.png 만(build.rs)
    const mv = fs.readdirSync(dir).filter(f => f.startsWith('move-') && f.endsWith(ext)).map(f => f.slice(5, -ext.length));
    return { name, id, kind: '실행 파일 안 그림', moves: norm([...mv, ...stills(dir)]) };
  });
  for (const c of custom.filter(x => !x.over)) out.push({ name: c.name, id: c.id, kind: '넣은 펫', moves: norm([...(c.moves || []), ...stills(path.join(CHARS, c.id))]) });
  return out;
}
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const ai = list => fetch(`${U}/test/ai`, { method: 'POST', body: JSON.stringify(list) });
  await ai([]); // 처음: 이 PC 에 로그인만 돼 있고 앱에서 연결한 AI 없음
  const b = await chromium.launch({ channel: 'chrome', headless: true });
  const ctx = await b.newContext({ viewport: { width: W, height: H }, colorScheme: 'dark', deviceScaleFactor: 1 });
  await ctx.route(u => !u.href.startsWith(U) && /^https?:/.test(u.href), r => r.abort());
  const pg = await ctx.newPage(), errs = [];
  pg.on('pageerror', e => errs.push(e.message));
  const until = async (fn, ms, what) => { const t = Date.now(); for (;;) { if (await pg.evaluate(fn).catch(() => false)) return; if (Date.now() - t > ms) throw new Error(`${what} 안 됨`); await pg.waitForTimeout(300); } };
  const shot = async n => { await pg.waitForTimeout(600); const f = path.join(OUT, `${TAG}-${n}.png`); await pg.screenshot({ path: f }); return f; };
  await pg.goto(`${U}/studio/index.html?app=1`);
  await until(() => typeof wiz !== 'undefined' && Array.isArray(wiz.localPets) && !st.busy && drawInfo.known, 90000, '공방 준비');
  await pg.evaluate(() => { wiz.home = true; refresh(); });
  const shots = [await shot('1-내펫')];
  const rows = [];
  for (const a of appPets()) {
    const t0 = Date.now();
    await pg.evaluate(id => petOpenLocal(wiz.localPets.find(x => x.id === id)), a.id);
    await until(() => !st.busy && wiz.step === 3, 300000, `${a.name} 열기`);
    const got = await pg.evaluate(() => Object.keys(st.motions).filter(k => st.motions[k] && !st.motions[k].ph).sort());
    const head = await pg.evaluate(() => [$('wiz3-n1').textContent, $('wiz3-n2').textContent, $('wiz-all').textContent]);
    const miss = a.moves.filter(m => !got.includes(m)), extra = got.filter(m => !a.moves.includes(m));
    rows.push({ 펫: a.name, 자료: a.kind, 앱: a.moves.length, 공방: got.length, 같음: !miss.length && !extra.length ? '예' : '아니오', 빠짐: miss.join(',') || '-', 머리줄: `꼭 ${head[0]} · 모든 ${head[1]} · [${head[2]}]`, 초: Math.round((Date.now() - t0) / 1000) });
    if (BUILTIN.some(([, n]) => n === a.name)) shots.push(await shot(`2-${a.name}`));
    await pg.evaluate(() => { wiz.home = true; refresh(); });
  }
  // AI 연결 전/후/끊은 뒤 — 루키를 연 채 머리 줄·크레딧 칩·에이전트 칸
  await pg.evaluate(id => petOpenLocal(wiz.localPets.find(x => x.id === id)), appPets()[0].id);
  await until(() => !st.busy, 300000, '루키 다시 열기');
  const state = async () => pg.evaluate(() => ({ 머리줄: $('ai-now').hidden ? '(숨김)' : $('ai-now').textContent, 크레딧: $('hf-left').hidden ? '(숨김)' : $('hf-left').textContent, 에이전트: $('ag-ai-sel').selectedOptions[0] ? $('ag-ai-sel').selectedOptions[0].textContent : '' }));
  const ais = {}, who = process.env.CONNECT || 'opencode';
  await pg.evaluate(() => window.appAiChanged()); await pg.waitForTimeout(1500);
  ais['연결 전'] = await state(); shots.push(await shot('3-연결전'));
  await ai([who]); await pg.evaluate(() => window.appAiChanged()); await pg.waitForTimeout(3000);
  ais[`연결 후(${who})`] = await state(); shots.push(await shot('4-연결후'));
  await ai([]); await pg.evaluate(() => window.appAiChanged()); await pg.waitForTimeout(1500);
  ais['끊은 뒤'] = await state(); shots.push(await shot('5-끊은뒤'));
  await b.close();
  console.table(rows); console.table(ais);
  fs.writeFileSync(path.join(OUT, `${TAG}-결과.json`), JSON.stringify({ rows, ais, errs, shots }, null, 2));
  const bad = rows.filter(r => r.같음 !== '예');
  console.log(`사진 ${shots.length}장: ${OUT}`);
  console.log(bad.length || errs.length ? `| 실패: 동작 다른 펫 ${bad.length} · 페이지 오류 ${errs.length} ${errs.join(' / ')}` : '| 오류 없음 — 모든 펫의 앱 동작 = 공방 동작');
  process.exit(bad.length || errs.length ? 1 : 0);
})().catch(e => { console.error(e); process.exit(2); });
