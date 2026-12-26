'use strict';
// ---- 재료 넓히기: 영상·GIF 는 장면을 뽑아 골라 씀 / 링크(유튜브·웹페이지)는 고른 AI 가 읽음(영상 파일은 받지 않음)
async function videoScenes(file, n) {
  const v = document.createElement('video'), url = URL.createObjectURL(file); v.muted = true; v.playsInline = true; v.preload = 'auto'; v.src = url;
  try {
    await new Promise((ok, no) => { v.onloadeddata = ok; v.onerror = () => no(new Error(tl('이 영상은 브라우저가 못 읽어요 — MP4(H.264)나 WebM 으로 넣어 주세요'))); });
    const dur = isFinite(v.duration) && v.duration > 0 ? v.duration : 0, out = [], k = Math.min(1, 1024 / Math.max(v.videoWidth, v.videoHeight));
    for (let i = 0; i < (dur ? n : 1); i++) {
      const t = dur ? dur * (i + 0.5) / n : 0;
      if (dur) await new Promise(ok => { v.onseeked = ok; v.currentTime = t; });
      const c = canvas(v.videoWidth * k, v.videoHeight * k); c.getContext('2d', { willReadFrequently: true }).drawImage(v, 0, 0, c.width, c.height); c.at = tl('{t}초', { t: t.toFixed(1) }); out.push(c);
    }
    return out;
  } finally { URL.revokeObjectURL(url); v.removeAttribute('src'); v.load(); }
}
async function gifScenes(file, n) {
  const d = new ImageDecoder({ data: await file.arrayBuffer(), type: 'image/gif' }); await d.tracks.ready;
  const total = d.tracks.selectedTrack.frameCount, m = Math.min(n, total), out = [];
  for (let i = 0; i < m; i++) {
    const idx = Math.min(total - 1, Math.floor(total * (i + 0.5) / m)), { image } = await d.decode({ frameIndex: idx });
    const k = Math.min(1, 1024 / Math.max(image.displayWidth, image.displayHeight)), c = canvas(image.displayWidth * k, image.displayHeight * k);
    c.getContext('2d', { willReadFrequently: true }).drawImage(image, 0, 0, c.width, c.height); image.close(); c.at = tl('{n}번째', { n: idx + 1 }); out.push(c);
  }
  d.close(); return out;
}
async function chFile(file, n = 8) {
  const video = /^video\//.test(file.type), gif = file.type === 'image/gif';
  if (!video && !gif) { ch.scenes = null; return chPhoto(file); }
  if (gif && !('ImageDecoder' in window)) { ch.scenes = null; await chPhoto(file); return chSay(tl('이 브라우저는 GIF 의 첫 장면만 읽어요 — 다른 장면이 필요하면 영상 파일로 넣어 주세요')); }
  chSay(tl('장면을 뽑는 중…'), 'busy');
  try {
    const list = video ? await videoScenes(file, n) : await gifScenes(file, n);
    if (!list.length) throw new Error(tl('장면을 못 뽑았어요'));
    ch.scenes = { list, on: new Set([Math.floor(list.length / 2)]), file, n, ver: (ch.scenes ? ch.scenes.ver : 0) + 1, more: list.length >= n };
    ch.tab = 'photo'; chSceneMain(); chSay(''); chRules();
  } catch (e) { ch.scenes = null; chSay(e.message || tl('장면을 못 뽑았어요'), 'bad'); }
  renderCh();
}
function chSceneMain() { const s = ch.scenes; if (!s) return; const first = [...s.on].sort((a, b) => a - b)[0]; ch.photo = s.list[first]; ch.photoKey++; fitDraw($('ch-photo'), ch.photo, 0); }
function renderScenes() {
  const box = $('ch-scenes'), s = ch.scenes; box.hidden = !s; if (!s) { box._ver = 0; return; }
  if (box._ver !== s.ver) {
    box._ver = s.ver; box.replaceChildren(el('span', 'mf-lab', tl('재료로 쓸 장면')));
    s.list.forEach((c, i) => { const b = el('button', 'scene'); b.type = 'button'; b.dataset.i = i; b.title = tl('{at} 장면', { at: c.at }); const t = canvas(96, 96 * c.height / c.width); t.getContext('2d').drawImage(c, 0, 0, t.width, t.height); b.append(t);
      b.onclick = () => { if (s.on.has(i)) { if (s.on.size > 1) s.on.delete(i); } else s.on.add(i); chSceneMain(); renderCh(); }; box.append(b); });
    if (s.more) { const m = el('button', 'btn sm ghost', tl('장면 더 뽑기')); m.type = 'button'; m.onclick = () => chFile(s.file, s.n * 2); box.append(m); }
  }
  for (const b of box.querySelectorAll('.scene')) b.setAttribute('aria-pressed', String(s.on.has(Number(b.dataset.i))));
}
// 이 펫의 규칙 한 줄을 모델 문장으로 — AI 가 적은 영어가 있으면 그것, 사람이 한국어로만 고쳤으면 그 글을 그대로 붙임
function planLine(p, k, label) { if (!p) return ''; const en = (p[k] || '').replace(/[.\s]+$/, ''), ko = p[k + 'Ko'] || ''; return en ? ` ${label}: ${en}.` : ko ? ` ${label} (the owner's rule, follow it): "${ko}".` : ''; }
function chPrompt(...a) { return chPrompt0(...a) + planLine(a[5], 'traits', 'Its real details (draw them exactly)') + planLine(a[5], 'views', 'Rules for the three views') + planLine(a[5], 'moves', 'How this character moves (show it in its design)'); }
// 옆모습은 꼭 90도 옆 — 확정 옆모습이 동작 영상의 시작 그림이 됨
const CH_SIDE90 = 'an exact 90-degree side profile view facing right (the camera is perpendicular to its body: a pure profile silhouette with only one eye visible, never a three-quarter or 45-degree view)';
function chPrompt0(kind, base, style, look, sp, plan) { // sp = 다른 종(영어) — 참고 그림은 그림체·비율만 따르고 생김새는 그 종으로(에이전트 새 펫)
  if (typeof base === 'string') base = { legs: base === 'two' ? 'two' : 'four', pose: 'stand', own: {} };
  const body = base.legs === 'two' ? 'two' : 'keep', sure = !!(base.own && base.own.legs) || !!baseGuessText(look);
  const sit = base.pose === 'sit', sty = style === 'same' ? 'the exact same art style as the reference picture' : chStyle(style)[2];
  const text = kind === 'text', shape = plan && plan.shape ? plan.shape.replace(/[.\s]+$/, '') : '';
  const from = sp ? `a new ${sp} character designed as a sibling of the character in the reference picture` : text ? `a new original character: ${look}` : kind === 'sketch' ? 'the animal in the rough drawing in the reference picture (use it as the design idea and clean it up)'
    : kind === 'gallery' ? 'the one in the reference picture' : 'the main subject (the pet) in the reference picture';
  const keep0 = text ? '' : 'Keep its shape, colors, patterns and details exactly as in the reference, with nothing added that is not in the reference.';
  const keep = text ? '' : sp ? `Use the reference only for the art style: keep the same rendering style, body proportions, head-to-body ratio, eye style, overall size and stance as the reference character, but make it clearly a ${sp}: its face shape, ears, fur colors, markings and tail are those of a ${sp}, not those of the reference. No clothes or accessories that are not in the reference.` : `Keep its face, ears, fur colors, markings, paws and tail exactly as in the reference, with no clothes or accessories that are not in the reference.`;
  let head;
  if (base.legs === 'wheel' || base.legs === 'wing' || base.legs === 'other') { // 동물이 아닌 것 — 자동차·비행기·그 밖의 무엇이든
    const thing = base.legs === 'wheel' ? 'a cute vehicle character that rests on its wheels' : base.legs === 'wing' ? 'a cute flying-machine character with wings' : 'a cute character';
    head = `Make a three-view character turnaround sheet of ${from}, as ${thing} in ${sty}. Exactly three full-body views of the same one side by side in one horizontal row, from left to right: front view facing the viewer, ${CH_SIDE90}, back view.${shape ? ` It is ${shape}.` : ''}${base.legs === 'other' ? '' : ' It has no legs, no feet, no arms and no hands: never add them.'} It may have a simple cute face (for a vehicle: friendly headlight eyes). ${sp ? keep : keep0}`;
  } else if (base.legs === 'none') {
    head = `Make a three-view character turnaround sheet of ${from}, as a cute living-object character in ${sty}. Exactly three full-body views of the same one side by side in one horizontal row, from left to right: front view facing the viewer, ${CH_SIDE90}, back view. It has no legs, no feet, no arms and no hands: it rests directly on the ground on its own base (like a potted plant, a stone or a small object) in every view, and it may have a simple cute face. Never add legs, feet, arms or hands. ${keep0}`;
  } else if (body === 'two') {
    head = `Make a three-view character turnaround sheet of ${from}, as a cute mascot character in ${sty}. Exactly three full-body views of the same character side by side in one horizontal row, from left to right: front view, ${CH_SIDE90}, back view. It stands upright on its two hind legs, with its front legs as small arms and its front paws as hands, while keeping its animal head. ${keep}`;
  } else if (kind === 'gallery' && !sure) {
    head = `Make a three-view reference sheet of ${from}, in ${sty}. Exactly three full-body views of the same one side by side in one horizontal row, from left to right: front view facing the viewer, ${CH_SIDE90}, back view. Keep its body type and stance exactly as in the reference: if it is a four-legged animal it stands on all four paws in every view with its body horizontal, never upright on its hind legs; if it already stands on two legs it stays that way. ${keep}`;
  } else {
    head = `Make a three-view reference sheet of ${from}, as a real four-legged animal in ${sty}. Exactly three full-body views of the same animal side by side in one horizontal row, from left to right:
1. front view: seen from the front like a real cat or dog standing on all fours, facing the viewer: you see its face and chest, not its belly; its two front legs go straight down so both front paws stand on the ground; its body and hind legs are behind it;
2. side view: ${CH_SIDE90}, standing on all four paws with all four legs on the ground, its body horizontal, its tail behind;
3. back view: seen from behind, standing on all four paws, its tail visible.
It is a real four-legged animal like a real cat or dog: never standing upright on its hind legs, no human pose, no arms, no hands. ${keep}`;
  }
  if (sit && base.legs === 'two') head += ' In every view it sits on the floor in the same relaxed sitting pose, its legs in front of it, instead of standing.';
  if (sit && base.legs === 'four') head = head.replace(/standing on all four paws/g, 'sitting on its haunches with both front paws on the ground').replace('standing on all fours', 'sitting on its haunches') + ' In every view it sits on its haunches like a sitting cat or dog, front paws on the ground; it does not stand.';
  return `${head}${look && !text ? ` Extra details: ${look}.` : ''} All three views have the same size and stand on the same ground line, evenly spaced with wide empty gaps between them, the whole body fully visible in each view, nothing overlapping or touching. The background is one solid flat bright green color (#00FF00) everywhere, like a green screen: no floor, no ground shadow, no gradient, no text, no labels, no lines, no frames, no other objects. Light it with neutral white light only, so there is no green tint and no green reflection on it.`;
}
function chHfParams() {
  return fieldParams(ch.hfInfo && ch.hfInfo.fields, { aspect_ratio: ['16:9', '21:9', '3:2', '4:3'], ...BEST_IMG });
}
// 만들 곳 아래 한 줄: 내 힉스필드 견적 — 힉스필드로 그리고 견적을 실제로 읽었을 때만 보임
function chCostLine() {
  const line = $('ch-cost'), n = clampInt($('ch-count').value, 1, 8);
  line.hidden = true;
  if (!imgHf() || !ch.hfInfo || ch.hfInfo.err) return;
  const params = chHfParams(), key = JSON.stringify([ch.hf, params]);
  if (ch.costKey !== key) {
    ch.costKey = key; ch.cost = undefined;
    hfCost('image', ch.hf, params).then(c => { if (ch.costKey === key) { ch.cost = c; renderCh(); } });
  }
  const c = ch.cost, res = params.resolution;
  if (typeof c !== 'number') return;
  line.hidden = false;
  line.textContent = tl('{label}: 한 벌 약 {one}크레딧{res} · {n}벌 약 {all}크레딧', { label: tl('내 힉스필드 견적'), one: fmtCr(c), res: res ? `(${res})` : '', n, all: fmtCr(c * n) });
}
function chCanGo() {
  if (!chSrc() && !(ch.what || '').trim()) return tl('무엇을 만들지 한 줄 적거나 재료(사진·영상·스케치)를 넣어 주세요');
  if (ch.guard && ch.guard.key === chMatKey() && !ch.guard.ok && !ch.guard.failed) return tl('안전 기준에 걸린 재료예요 — 재료나 글을 바꿔 주세요'); // 검사 실패는 막지 않음 — [만들기]를 누르면 다시 검사
  return chEngWhy(!!chSrc());
}
function chEngWhy(ref = true) { // 만들 곳이 준비됐는지(재료와는 따로 — 에이전트 새 펫도 씀)
  if (!ch.hfReady) return ch.hfWhy || tl('그림 AI 를 확인하는 중…');
  if (!ch.hf) return tl('그림을 그릴 AI 가 없어요 — 앱의 [AI 연결]에서 붙여 주세요');
  if (!ch.hfInfo) return tl('힉스필드 모델 칸을 읽는 중…');
  if (ch.hfInfo.err) return ch.hfInfo.err;
  if (ref && !ch.hfInfo.refs) return tl('이 모델은 재료 그림을 못 받아요 — 다른 모델을 골라 주세요');
  return '';
}
async function chGo() {
  if (ch.going || chCanGo()) return;
  if (!chJudged() && !(await chRules())) return; // 재료가 아직 판정 전(스케치·검사 실패 뒤)이면 여기서 먼저. 걸리면 멈춤 — 크레딧 안 씀
  const src = chSrc();
  if (ch.going || chCanGo()) return;
  const n = clampInt($('ch-count').value, 1, 8);
  const cb = chBase(), base0 = { legs: cb.legs, pose: cb.pose, view: cb.view }, body = cb.legs === 'two' ? 'two' : 'keep', style = ch.style, plan = planClean(ch.plan), kind = src ? src.kind : 'text';
  // 그림 모델엔 이름("테슬라 로드스터"처럼 브랜드·제품·작품 이름일 수 있음)을 보내지 않고 규칙의 영어 생김새로 — 이름이 들어가면 힉스필드가 상표로 보고 막음(ip_detected)
  const name = plan && plan.shape ? (kind === 'text' ? plan.shape : '') : (ch.what || '').trim();
  const look = [name, ch.look].filter(Boolean).join(', ');
  const lookKo = [(ch.what || '').trim(), ch.look].filter(Boolean).join(', '); // 일 목록에 보이는 한국어 이름표(그림 모델엔 안 감)
  ch.going = true; chSay(src ? tl('재료 올리는 중…') : tl('글로 만들기를 보내는 중…'), 'busy');
  try {
    const refs = src ? [await chRefOf(src)] : []; let one = '';
    // 영상·GIF 에서 고른 다른 장면도 재료로(그 모델이 여러 장을 받을 때만 — 못 받으면 첫 장면만 쓰고 그렇게 알림)
    const extra = src && ch.tab === 'photo' && ch.scenes ? [...ch.scenes.on].sort((a, b) => a - b).slice(1) : [];
    if (extra.length) {
      const many = ch.hfInfo && ch.hfInfo.refs && ch.hfInfo.refs.many, max = many && ch.hfInfo.refs.max > 0 ? ch.hfInfo.refs.max : Infinity;
      if (!many) one = tl(' · 이 모델은 그림 한 장만 받아 첫 장면만 썼어요');
      else for (const i of extra.slice(0, max - 1)) { const blob = await new Promise(ok => ch.scenes.list[i].toBlob(ok, 'image/jpeg', 0.92)); refs.push((await mfApi(`${MF}api/refs?name=${encodeURIComponent('펫 공방 펫 장면')}`, { body: blob })).id); }
    }
    const base = {
      kind: 'image', refine: false, keep_model: true, refs, refined: chPrompt(kind, cb, style, look, '', plan),
      prompt: `펫 공방 캐릭터 앞·옆·뒤 — ${chStyle(style)[1]} · ${chBodyKo(body)} · 기준 ${baseKoRaw(cb)}${lookKo ? ` · ${lookKo}` : ''}`,
    };
    { chSay(tl('안전 기준을 확인하는 중…'), 'busy'); const g = await guardText(base.refined); if (g) throw new Error(guardSay(g)); } // ② 보내기 전에 문장 판정
    for (let i = 0; i < n; i++) { // 한 벌에 한 일
      const p = { ...base, model: ch.hf, params: chHfParams(), external_ok: true };
      const r = await mfApi(`${MF}api/jobs`, { json: p });
      ch.jobs.unshift({ id: r.job.id, by: imgBy(), body, base: base0, style, busy: true, stage: r.job.stage || '차례 기다리는 중', t0: Date.now(), res: [], miss: 0, pet: chOwner(), plan });
      chSave();
    }
    chSay(tl('{n}벌 만드는 중이에요 — 다 되면 고르는 화면에 나와요{one}', { n, one })); ch.sent = true;
  } catch (e) { chSay(e.message || tl('만들기를 못 보냈어요'), 'bad'); }
  ch.going = false; renderCh();
  if (wizOn() && wiz.step === 1 && ch.sent) { ch.sent = false; wiz.reach = Math.max(wiz.reach, 2); wiz.step = 2; window.scrollTo(0, 0); refresh(); } // 전에 만든 후보가 남아 있어도([다시 만들기]로 돌아와 더 만들 때) 고르는 단계로 넘어감
  chPoll();
}
async function chPoll() {
  if (ch.polling) return;
  ch.polling = true;
  try {
    for (;;) {
      const busy = ch.jobs.filter(j => j.busy);
      if (!busy.length) break;
      for (const j of busy) {
        let v;
        try { v = (await mfApi(`${MF}api/jobs/${j.id}`)).job; j.miss = 0; }
        catch (e) {
          if (e.status === 404) { j.busy = false; j.err = tl('일 #{id} 을 못 찾아요(지웠어요?)', { id: j.id }); }
          else if (++j.miss > 6) { j.busy = false; j.err = e.message; }
          continue;
        }
        if (CH_BAD.includes(v.status)) { j.busy = false; j.err = v.error || tl('AI 가 만들지 못했어요'); }
        else if (v.status === 'done') { j.stage = '세 모습으로 나누는 중'; renderCh(); await chTake(j, v); j.busy = false; }
        else j.stage = v.stage || '만드는 중';
      }
      chSave(); renderCh();
      if (ch.jobs.some(j => j.busy)) await mfWait(4000);
    }
  } finally { ch.polling = false; }
  if (/만드는 중이에요|are being made/.test(ch.say)) ch.say = '';
  renderCh();
  chAutoConfirm();
}
// 다 된 일 → 그림마다 초록 빼고 세 모습으로
async function chTake(j, v) {
  const imgs = (v.files || []).filter(f => f.kind === 'image');
  j.res = [];
  if (!imgs.length) j.err = tl('다 됐다는데 그림이 없어요');
  else if (!j.thumb) j.thumb = imgs[0].url; // 임시 저장 카드 그림
  for (let i = 0; i < imgs.length; i++) {
    if (j.hide && j.hide.includes(i)) continue; // [✕ 치우기] 한 벌
    const r = { index: i, flip: false };
    try {
      { const g = await guardResult(j.id, i); if (g) { r.blocked = !g.failed; throw new Error(guardSay(g, '숨겼어요')); } } // ③ 다 만든 시안을 보이기 전에
      const resp = await fetch(MF + imgs[i].url, { credentials: 'same-origin', cache: 'no-store' });
      if (!resp.ok) throw new Error(tl('그림을 못 받았어요({status})', { status: resp.status }));
      const c = await imgCanvas(await resp.blob(), 2048);
      r.sheet = fitDraw(canvas(214, 214 * c.height / c.width), c, 0);
      const views = chSplit(chKey(c));
      if (views) r.views = views;
      else r.err = tl('세 모습으로 나누지 못했어요 — 붙어 나왔거나 셋이 아니에요');
    } catch (e) { r.err = e.message; }
    chThumbs(r);
    j.res.push(r);
  }
  // 새로 연 화면: 전에 확정한 그 그림이면 다시 확정
  const s = ch.restore;
  if (s && s.job === j.id) {
    ch.restore = null;
    const r = j.res.find(x => x.index === s.index && x.views);
    if (r) {
      if (s.flip) chFlip(r);
      await chConfirm(j, r, true);
      // 새로 연 화면: 적어 둔 이름을 되살리고, 동작이 비었으면 그 이름으로 전에 만든 동작을 저절로 불러옴
      let nm = chName(j.id);
      // 이름 기억이 없는 펫: 이 캐릭터 뒤에 만든 동작 영상 이름에서 찾아 기억
      if (!nm && mf.on && !($('pet-name').value || '').trim()) {
        try { nm = await mfGuessName(j.id); } catch (e) { nm = ''; }
        if (nm && ch.char && ch.char.job === j.id && !($('pet-name').value || '').trim()) { $('pet-name').value = nm; chNameSave(); refresh(); }
      }
      if (nm && !($('pet-name').value || '').trim()) { $('pet-name').value = nm; refresh(); }
      if (nm && !Object.keys(st.motions).some(k => !st.motions[k].ph) && mf.on && ch.char && ch.char.job === j.id) mfLoad();
    }
  }
  // 고른 시안이 없으면 처음 나온 한 벌을 골라 둠 — 줄을 먼저 눌러야 [이걸로 확정]이 켜지는 줄 몰라 확정이 안 됐음
  if (ch.pend && ch.pend.job === j.id) { const r = j.res.find(x => x.index === ch.pend.index && x.views); if (r) ch.pick = { j, r }; ch.pend = null; } // 임시 저장에서 고른 시안
  if (!ch.pick || !ch.pick.r.views) { const r = j.res.find(x => x.views); if (r) ch.pick = { j, r }; }
}
// 확정 안 한 채 남은 캐릭터인데 그 캐릭터로 만든 동작이 있으면
// 한 번만 저절로 확정하고 이름을 채워 그 동작을 불러옴 → 아이콘펫에도 감. 이 브라우저에 남은 시안이 딱 한 벌이고, 새로 만든 것이 없고, 내 펫을 고치는 중이 아닐 때만
const CH_AUTO = 'petStudio.autoChar';
function chAutoDone() {
  try { const v = JSON.parse(localStorage.getItem(CH_AUTO) || '[]'); return Array.isArray(v) ? v : []; } catch (e) { return []; }
}
function chAutoMark(id) {
  const v = chAutoDone();
  if (id && !v.includes(id)) try { localStorage.setItem(CH_AUTO, JSON.stringify([...v, id].slice(-20))); } catch (e) { /* 기억만 못 함 */ }
}
async function chAutoConfirm() {
  if (ch.auto || ch.char || ch.restore || st.mine || !mf.on || !ch.jobs.length || ch.jobs.some(j => !j.restored || j.busy)) return;
  const sets = ch.jobs.flatMap(j => j.res.filter(r => r.views).map(r => ({ j, r })));
  if (sets.length !== 1) return;
  const { j, r } = sets[0];
  if (chAutoDone().includes(j.id)) return; // 저절로 넣은 뒤나 일부러 내려놓은 뒤면 그대로 둠
  ch.auto = true;
  let g = '';
  try { g = await mfGuessName(j.id); } catch (e) { g = ''; }
  ch.auto = false;
  if (!g || ch.char || st.mine) return; // 이 캐릭터로 만든 동작이 없으면 그대로(사람이 [이걸로 확정])
  chAutoMark(j.id);
  await chConfirm(j, r, false); // 이름 채우기·만든 동작 불러오기는 chLoadMade 가
}
// 초록 빼기 — 바탕이 초록이 아니었으면(80% 넘게 남음) 가장자리 색으로 지우기
// 그림 모델에 따라 배경이 #00FF00 이 아니라 흐린 초록(약 105,180,105)이고, 위(벽)에서 아래(바닥)로 갈수록
// 옅어지며 그늘도 있음. 흰 턱·배에는 바닥 초록이 비침(127,167,108 쯤). 그래서:
//  ① 초록 진하기 = (g - max(r,b)) ÷ 밝기(어두운 털이 흔들리지 않게 밝기는 60 아래로 안 침)
//  ② 줄마다 왼쪽·오른쪽 끝에서 그 줄의 배경 진하기를 잼(벽과 바닥이 달라도 맞게)
//  ③ 가장자리와 이어지고 그 줄 배경의 7할 반 넘게 진한 곳만 배경(비친 턱·배는 6할쯤이라 남음). 둘레 2칸만 부드럽게
//  ④ 안에 갇힌 배경(꼬리와 몸 사이)은 배경과 색감까지 거의 같을 때만. 남은 초록 비침은 걷고 아주 진한 초록(초록 눈)만 남김
//  초록 배경이 아니면(스케치 같은 흰 바탕) 가장자리 색 지우기로
//  동작 영상 칸도 이것으로 뺌(초록을 흐린 초록 방(86,118,78)으로 바꾼 영상은 keyGreen 이 못 뺌)
function chKey(src) {
  const c = canvas(src.width, src.height); c.getContext('2d', { willReadFrequently: true }).drawImage(src, 0, 0);
  return keyBg(c);
}
function keyBg(c, inner, clean) { // clean = 캐릭터 그림에 초록이 거의 없음(keyClean) — 그늘·빛 섞임까지 뺌. 초록 캐릭터(개구리·화초)는 예전 그대로
  const w = c.width, h = c.height, g = c.getContext('2d', { willReadFrequently: true }), img = g.getImageData(0, 0, w, h), p = img.data;
  const orig = new Uint8ClampedArray(p);
  const edge = [];
  for (let x = 0; x < w; x += 4) edge.push(x, (h - 1) * w + x);
  for (let y = 0; y < h; y += 4) edge.push(y * w, y * w + w - 1);
  const mid = v => { v.sort((a, b) => a - b); return v[v.length >> 1]; };
  const kr = mid(edge.map(i => p[i * 4])), kg = mid(edge.map(i => p[i * 4 + 1])), kb = mid(edge.map(i => p[i * 4 + 2])), kn = kg - Math.max(kr, kb);
  if (kn < 25) {
    cutBg(c);
    // 가장자리가 초록이 아닌 영상(초록 네모가 그대로 남던 것): 1:1 을 못 만드는 모델(Veo 등)이 정사각 시작 그림 양옆에 검은 띠를 붙여 가로 영상으로 줌 —
    // 띠만 지워지고 초록 판이 통째로 남았음. 띠를 지우고 남은 네모의 가장자리가 초록이면 그 네모만 다시 초록 빼기
    if (!inner) {
      const d = g.getImageData(0, 0, w, h).data; let x0 = w, y0 = h, x1 = -1, y1 = -1;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > 40) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
      const bw = x1 - x0 + 1, bh = y1 - y0 + 1;
      if (x1 >= 0 && bw > 16 && bh > 16 && (bw < w - 4 || bh < h - 4)) {
        const eg = []; for (let x = x0 + 2; x < x1 - 1; x += 4) for (const y of [y0 + 2, y1 - 2]) { const i = (y * w + x) * 4; eg.push(d[i + 1] - Math.max(d[i], d[i + 2])); }
        eg.sort((a, b) => a - b);
        if (eg.length && eg[eg.length >> 1] >= 25) {
          const sub = typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(bw - 4, bh - 4) : Object.assign(document.createElement('canvas'), { width: bw - 4, height: bh - 4 }); // 띠와 맞닿은 2점은 색이 섞여 버림
          const sg = sub.getContext('2d', { willReadFrequently: true });
          sg.putImageData(new ImageData(orig, w, h), -(x0 + 2), -(y0 + 2));
          keyBg(sub, true, clean);
          g.clearRect(0, 0, w, h); g.drawImage(sub, x0 + 2, y0 + 2);
        }
      }
    }
    return c;
  }
  const kq = kn / Math.max(kg, 60), N = w * h;
  const gn = new Int16Array(N), q = new Float32Array(N);
  for (let i = 0; i < N; i++) { gn[i] = p[i * 4 + 1] - Math.max(p[i * 4], p[i * 4 + 2]); q[i] = gn[i] / Math.max(p[i * 4 + 1], 60); }
  // 줄마다 그 줄 배경(진하기·색)을 왼쪽·오른쪽 따로 잼: 끝 8칸의 진하기 가운데 것, 위아래 8줄의 가운데값. 끝에 펫이 닿은 쪽은 안 씀
  // (예: 조명이 한쪽에서 와 왼쪽 85,119,80 · 오른쪽 107,133,97 — 하나로 재면 오른쪽 배경이 남았음)
  const sides = [0, 1].map(right => {
    const sq = new Float32Array(h), sc = new Uint8Array(h * 3), rq = new Float32Array(h), rc = new Uint8Array(h * 3), ok = new Uint8Array(h);
    for (let y = 0; y < h; y++) {
      const v = []; for (let x = 0; x < 8; x++) v.push(y * w + (right ? w - 1 - x : x));
      v.sort((a, b) => q[a] - q[b]); const m = v[v.length >> 1];
      sq[y] = q[m]; sc[y * 3] = p[m * 4]; sc[y * 3 + 1] = p[m * 4 + 1]; sc[y * 3 + 2] = p[m * 4 + 2];
    }
    for (let y = 0; y < h; y++) {
      const ks = []; for (let k = Math.max(0, y - 8); k <= Math.min(h - 1, y + 8); k++) ks.push(k);
      const m = mid(ks.map(k => sq[k]));
      ok[y] = m >= kq * 0.5 ? 1 : 0; rq[y] = m;
      for (let c3 = 0; c3 < 3; c3++) rc[y * 3 + c3] = mid(ks.map(k => sc[k * 3 + c3]));
    }
    return { rq, rc, ok };
  });
  const rowQ = new Float32Array(h);
  for (let y = 0; y < h; y++) {
    const v = sides.filter(sd => sd.ok[y]).map(sd => sd.rq[y]);
    rowQ[y] = v.length ? Math.min(...v) : kq;                  // 그 줄 양쪽 끝에 다 펫이 닿아 있으면 전체 배경값
  }
  const near16 = (o, cr, cg, cb) => Math.abs(p[o] - cr) <= 16 && Math.abs(p[o + 1] - cg) <= 16 && Math.abs(p[o + 2] - cb) <= 16;
  // 바탕 빛깔(YCbCr 의 Cb·Cr 방향). 또렷한 초록 바탕(빛깔 크기 30 넘음 — 힉스필드·순수 초록)에서만 빛깔로도 가름: 흐린 초록 방(86,118,78 쯤)은 예전 그대로
  const CB = (r, g2, b2) => -0.169 * r - 0.331 * g2 + 0.5 * b2, CR = (r, g2, b2) => 0.5 * r - 0.419 * g2 - 0.081 * b2;
  const kcb = CB(kr, kg, kb), kcr = CR(kr, kg, kb), km = Math.hypot(kcb, kcr), strong = !!clean && km >= 30;
  // 그늘진 초록(차 둘레의 짙은 초록 덩어리가 몸의 41% 로 남거나 바닥 그늘이 남던 것): 빛깔이 바탕과 거의 같고(21° 안) 덜 진할 뿐인 곳도 바탕.
  // 캐릭터 그림에 초록이 없을 때만(clean) — 초록 캐릭터의 잎·몸은 바탕과 빛깔이 같아 함께 지워질 수 있음
  const hueBg = i => {
    const o = i * 4; if (q[i] <= rowQ[(i / w) | 0] * 0.35) return false;
    const cb = CB(p[o], p[o + 1], p[o + 2]), cr = CR(p[o], p[o + 1], p[o + 2]), m = Math.hypot(cb, cr);
    return m > 12 && (cb * kcb + cr * kcr) / (m * km) > 0.93;
  };
  // 배경: 그 줄 배경 진하기의 7할 반 넘게 진하거나, 바탕과 같은 빛깔의 그늘이거나, 그 줄 왼쪽·오른쪽 배경색(펫이 닿은 쪽 빼고, 둘 다 닿았으면 전체 배경색) 중 하나와 아주 가까운 곳
  const bgLike = i => {
    const y = (i / w) | 0, o = i * 4;
    if (q[i] > rowQ[y] * 0.75) return true;
    if (strong && hueBg(i)) return true;
    if (q[i] <= 0) return false;
    let any = false;
    for (const sd of sides) if (sd.ok[y]) { any = true; if (near16(o, sd.rc[y * 3], sd.rc[y * 3 + 1], sd.rc[y * 3 + 2])) return true; }
    return !any && near16(o, kr, kg, kb);
  };
  const bg = new Uint8Array(N), stack = [];
  for (let x = 0; x < w; x++) stack.push(x, (h - 1) * w + x);
  for (let y = 0; y < h; y++) stack.push(y * w, y * w + w - 1);
  while (stack.length) {
    const i = stack.pop();
    if (bg[i] || !bgLike(i)) continue;
    bg[i] = 1;
    const x = i % w;
    if (x > 0) stack.push(i - 1);
    if (x < w - 1) stack.push(i + 1);
    if (i >= w) stack.push(i - w);
    if (i < w * (h - 1)) stack.push(i + w);
  }
  for (let i = 0; i < N; i++) {
    if (bg[i] || q[i] <= rowQ[(i / w) | 0] * 0.9) continue;
    const o = i * 4, cb = -0.169 * p[o] - 0.331 * p[o + 1] + 0.5 * p[o + 2] - kcb, cr = 0.5 * p[o] - 0.419 * p[o + 1] - 0.081 * p[o + 2] - kcr;
    if (cb * cb + cr * cr < 64) bg[i] = 1;
  }
  // 몸에 둘러싸인 초록 구멍(노트북 앞발 사이, 걷는 다리 사이, 꼬리 옆 그늘): 끝에서 이어지지 않아 위에서 안 빠짐.
  // 또렷한 초록(G − max(R,B) > 36 이고 G 의 3할 넘음)이면 뺌. 그런 점이 남은 그림의 8% 를 넘으면 초록 캐릭터로 보고 손대지 않음(앱 TIDY 4 와 같은 기준)
  let greenBody = false;
  { let body = 0, hole = 0;
    for (let i = 0; i < N; i++) { if (bg[i]) continue; body++; if (gn[i] > 36 && gn[i] > p[i * 4 + 1] * 0.3) hole++; }
    greenBody = !strong && hole > body * 0.08; // 초록 없는 캐릭터면 몸 안 초록은 모두 바탕·빛 섞임(불꽃 둘레 고리가 8% 를 넘기도 함)
    if (hole && !greenBody) for (let i = 0; i < N; i++) if (!bg[i] && gn[i] > 36 && gn[i] > p[i * 4 + 1] * 0.3) bg[i] = 1; }
  // ③ 바탕에 섞인 빛·효과(파란 불꽃 둘레의 불투명한 청록 덩어리, 라이트 빛줄기): 바탕 빛깔이 섞인 만큼만 비치게(반투명)
  // 하고 바탕 몫을 빼서 제 색으로 되돌림(unmix). 바탕과 이어진, 바탕 빛깔이 1할 넘게 섞인 곳만 — 몸 안(유리창의 초록 비침 등)은 몸 테두리에 막혀 안 닿음.
  // 또렷한 초록 바탕이고 캐릭터에 초록이 없을 때만(흐린 초록 방은 빛깔이 약해 섞인 몫을 못 잼)
  const soft = new Float32Array(N); // 0 = 안 씀, 그 밖 = 바탕 빛깔이 섞인 몫(0.1~1)
  if (strong) {
    const mixOf = i => { const o = i * 4, cb = CB(p[o], p[o + 1], p[o + 2]) , cr = CR(p[o], p[o + 1], p[o + 2]); return (cb * kcb + cr * kcr) / (km * km); };
    const st2 = [];
    for (let i = 0; i < N; i++) {
      if (bg[i]) continue;
      const x = i % w;
      if ((x > 0 && bg[i - 1]) || (x < w - 1 && bg[i + 1]) || (i >= w && bg[i - w]) || (i < N - w && bg[i + w])) st2.push(i);
    }
    while (st2.length) {
      const i = st2.pop();
      if (soft[i] || bg[i]) continue;
      const m = mixOf(i); if (m <= 0.1) continue;
      soft[i] = Math.min(1, m);
      const x = i % w;
      if (x > 0) st2.push(i - 1);
      if (x < w - 1) st2.push(i + 1);
      if (i >= w) st2.push(i - w);
      if (i < N - w) st2.push(i + w);
    }
  }
  const row = new Uint8Array(N), near = new Uint8Array(N);   // 배경 둘레 2칸 — 털 끝과 배경이 섞인 곳(가로 → 세로로 넓힘)
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = y * w + x;
    if (bg[i]) for (let k = Math.max(0, x - 2); k <= Math.min(w - 1, x + 2); k++) row[y * w + k] = 1;
  }
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = y * w + x;
    if (row[i]) for (let k = Math.max(0, y - 2); k <= Math.min(h - 1, y + 2); k++) near[k * w + x] = 1;
  }
  for (let i = 0; i < N; i++) {
    const o = i * 4, n = gn[i], qi = q[i], k = rowQ[(i / w) | 0];
    if (soft[i] && !bg[i]) {
      const y = (i / w) | 0, sd = sides.find(sd => sd.ok[y]), br = sd ? sd.rc[y * 3] : kr, bgg = sd ? sd.rc[y * 3 + 1] : kg, bb = sd ? sd.rc[y * 3 + 2] : kb;
      const a = 1 - soft[i];
      if (a < 0.06) { p[o + 3] = 0; continue; }
      const un = (v, b0) => Math.max(0, Math.min(255, Math.round((v - (1 - a) * b0) / a)));
      const r2 = un(p[o], br), b2 = un(p[o + 2], bb), g2 = Math.min(un(p[o + 1], bgg), Math.max(r2, b2) + 8); // 남은 초록 기운은 걷음
      p[o] = r2; p[o + 1] = g2; p[o + 2] = b2; p[o + 3] = Math.round(a * 255);
      continue;
    }
    let a = 1;
    if (bg[i]) a = 0;
    else if (near[i]) { a = (k * 0.75 - qi) / (k * 0.4); a = a < 0 ? 0 : a > 1 ? 1 : a; }
    if (n > 0) {
      const m = Math.max(p[o], p[o + 2]);
      if (a < 1 || qi < k * 0.6) p[o + 1] = m;
      else if (qi < k * 0.9) p[o + 1] = Math.round(m + n * (qi - k * 0.6) / (k * 0.3));
    }
    p[o + 3] = a < 0.16 ? 0 : Math.round(a * 255);
  }
  // 떨어진 작은 티(배경 무늬·그늘 조각)는 지움 — 영상 칸이 넓어지고 깜박이지 않게. 하트처럼 14×14 쯤 넘는 조각은 남김
  const seen = new Uint8Array(N), minArea = Math.max(24, Math.round(N * 0.0005)), comp = [];
  for (let s0 = 0; s0 < N; s0++) {
    if (seen[s0] || p[s0 * 4 + 3] === 0) continue;
    comp.length = 0; stack.push(s0); seen[s0] = 1;
    while (stack.length) {
      const i = stack.pop(); comp.push(i);
      const x = i % w;
      if (x > 0 && !seen[i - 1] && p[(i - 1) * 4 + 3]) { seen[i - 1] = 1; stack.push(i - 1); }
      if (x < w - 1 && !seen[i + 1] && p[(i + 1) * 4 + 3]) { seen[i + 1] = 1; stack.push(i + 1); }
      if (i >= w && !seen[i - w] && p[(i - w) * 4 + 3]) { seen[i - w] = 1; stack.push(i - w); }
      if (i < N - w && !seen[i + w] && p[(i + w) * 4 + 3]) { seen[i + w] = 1; stack.push(i + w); }
    }
    if (comp.length < minArea) for (const i of comp) p[i * 4 + 3] = 0;
  }
  let on = 0, all = 0;
  for (let i = 3; i < p.length; i += 32) { all++; if (p[i] > 40) on++; }
  if (on / all >= 0.8) { p.set(orig); g.putImageData(img, 0, 0); cutBg(c); return c; } // 배경을 못 찾음 → 가장자리 색 지우기
  g.putImageData(img, 0, 0);
  return c;
}
// 빈 세로 줄로 나눔 → 작은 조각(먼지)은 버리고, 넷 이상이면 가장 가까운 것끼리 합쳐 셋. 셋이 아니면 null
function chSplit(c) {
  const w = c.width, h = c.height, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, w, h).data;
  const col = new Uint32Array(w);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (d[(y * w + x) * 4 + 3] > 60) col[x]++;
  const fill = Math.max(2, h * 0.004), gap = Math.max(3, Math.round(w * 0.012));
  let segs = [], s = -1, lastOn = -1;
  for (let x = 0; x <= w; x++) {
    const on = x < w && col[x] >= fill;
    if (on) { if (s < 0) s = x; else if (x - lastOn > gap) { segs.push([s, lastOn + 1]); s = x; } lastOn = x; }
  }
  if (s >= 0) segs.push([s, lastOn + 1]);
  const mass = ([a, b]) => { let m = 0; for (let x = a; x < b; x++) m += col[x]; return m; };
  const top = Math.max(0, ...segs.map(mass));
  segs = segs.filter(g => mass(g) >= top * 0.05);
  while (segs.length > 3) {
    let k = 0;
    for (let i = 1; i < segs.length - 1; i++) if (segs[i + 1][0] - segs[i][1] < segs[k + 1][0] - segs[k][1]) k = i;
    segs.splice(k, 2, [segs[k][0], segs[k + 1][1]]);
  }
  if (segs.length !== 3) return null;
  const out = {};
  segs.forEach(([a, b], i) => {
    let y0 = h, y1 = -1;
    for (let y = 0; y < h; y++) for (let x = a; x < b; x++) if (d[(y * w + x) * 4 + 3] > 60) { if (y < y0) y0 = y; y1 = y; break; }
    const p = canvas(b - a + 4, y1 - y0 + 5);
    p.getContext('2d').drawImage(c, a - 2, y0 - 2, b - a + 4, y1 - y0 + 5, 0, 0, b - a + 4, y1 - y0 + 5);
    out[CH_VIEWS[i][0]] = p;
  });
  // 키가 너무 다르면(한 조각이 가장 큰 것의 35% 아래) 나눈 게 틀림
  const hs = CH_VIEWS.map(([k]) => out[k].height);
  return Math.min(...hs) < Math.max(...hs) * 0.35 ? null : out;
}
function chThumbs(r) {
  r.thumbs = {};
  if (r.views) for (const [k] of CH_VIEWS) r.thumbs[k] = fitDraw(canvas(224, 224), r.views[k], 8);
}
// 옆모습이 왼쪽을 보고 나왔을 때 — 걷기·벽 타기는 오른쪽을 보는 모습에서 시작
function chFlip(r) {
  const s = r.views.side, f = canvas(s.width, s.height), g = f.getContext('2d');
  g.translate(s.width, 0); g.scale(-1, 1); g.drawImage(s, 0, 0);
  r.views.side = f; r.flip = !r.flip; chThumbs(r);
  if (ch.char && ch.char.res === r) { ch.char.side = f; chRemember(); renderMf(); }
}
// ---- 내 그림 넣기
// AI 로 그리지 않고 넣은 그림이 그대로 기준 그림(앞·옆·뒤)이 됨. 바탕이 있으면 먼저 빼고(초록 → 가장자리 색), 덩어리로 나눠 위아래로 붙은 것(모자·귀 조각)끼리 묶음.
// 차례: 한 장 시트는 왼쪽부터 앞·옆·뒤(넷 넘으면 남은 조각은 바꿔 끼울 거리로), 따로 된 여러 장은 파일 이름(front·side·back·정면·측면·후면) → 넣은 차례.
// 옆 자리 조각이 좌우 대칭이 가장 덜한지 보고, 모르겠으면 내 AI 가 그림을 보고 정함(검사 길 api/petguard — 규칙 칸 '앞·옆·뒤 모양'도 같이). 틀리면 칸을 눌러 바꿔 끼움
const chMineId = id => typeof id === 'string' && id.startsWith('mine-');
// 알림은 넣는 칸 안에 한 줄(왼쪽 아래 만들기 알림과 섞지 않음)
const mineSay = (text, kind = '') => { ch.mineSay = text; ch.mineKind = kind; ch.minePet = ($('pet-name').value || '').trim(); renderCh(); }; // 그 펫의 알림 — 다른 펫을 열면 안 보임
// 바탕 빼기: 투명이면 그대로, 초록 바탕은 초록 빼기, 그 밖(흰·단색)은 바탕 얼룩만큼만 좁게 지움 — 흰 몸이 흰 바탕에 닿아도 몸은 남게(팡키 흰 바탕 시험: 40 로 지우면 옆모습 얼굴이 먹힘). 둘레는 부드럽게
function mineCut(c) {
  if (transparent(c)) return c;
  const w = c.width, h = c.height, g = c.getContext('2d', { willReadFrequently: true }), img = g.getImageData(0, 0, w, h), p = img.data;
  const edge = [];
  for (let x = 0; x < w; x += 2) edge.push(x, (h - 1) * w + x);
  for (let y = 0; y < h; y += 2) edge.push(y * w, y * w + w - 1);
  const mid = k => { const v = edge.map(i => p[i * 4 + k]).sort((a, b) => a - b); return v[v.length >> 1]; }, bg = [mid(0), mid(1), mid(2)];
  if (bg[1] - Math.max(bg[0], bg[2]) >= 25) return chKey(c); // 초록 바탕
  const dist = i => Math.max(Math.abs(p[i * 4] - bg[0]), Math.abs(p[i * 4 + 1] - bg[1]), Math.abs(p[i * 4 + 2] - bg[2]));
  const ds = edge.map(dist).sort((a, b) => a - b), tol = Math.min(40, Math.max(6, ds[Math.floor(ds.length * 0.9)] + 4));
  const gone = new Uint8Array(w * h), stack = [...edge];
  while (stack.length) {
    const i = stack.pop();
    if (gone[i] || dist(i) > tol) continue;
    gone[i] = 1; p[i * 4 + 3] = 0;
    const x = i % w;
    if (x > 0) stack.push(i - 1); if (x < w - 1) stack.push(i + 1); if (i >= w) stack.push(i - w); if (i < w * (h - 1)) stack.push(i + w);
  }
  for (let i = 0; i < w * h; i++) {
    if (gone[i]) continue;
    const x = i % w;
    if ((x > 0 && gone[i - 1]) || (x < w - 1 && gone[i + 1]) || (i >= w && gone[i - w]) || (i < w * (h - 1) && gone[i + w])) p[i * 4 + 3] = Math.round(Math.min(1, Math.max(0.25, (dist(i) - tol) / (tol * 3 + 24))) * p[i * 4 + 3]);
  }
  g.putImageData(img, 0, 0);
  return c;
}
function minePieces(c) {
  const w = c.width, h = c.height, d = c.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, w, h).data, N = w * h;
  const lab = new Int32Array(N).fill(-1), blobs = [], stack = [], on = i => d[i * 4 + 3] > 60;
  for (let s = 0; s < N; s++) {
    if (lab[s] >= 0 || !on(s)) continue;
    const b = { id: blobs.length, n: 0, x0: w, y0: h, x1: -1, y1: -1 }; blobs.push(b);
    lab[s] = b.id; stack.push(s);
    while (stack.length) {
      const i = stack.pop(), x = i % w, y = (i - x) / w;
      b.n++; if (x < b.x0) b.x0 = x; if (x > b.x1) b.x1 = x; if (y < b.y0) b.y0 = y; if (y > b.y1) b.y1 = y;
      if (x > 0 && lab[i - 1] < 0 && on(i - 1)) { lab[i - 1] = b.id; stack.push(i - 1); }
      if (x < w - 1 && lab[i + 1] < 0 && on(i + 1)) { lab[i + 1] = b.id; stack.push(i + 1); }
      if (y > 0 && lab[i - w] < 0 && on(i - w)) { lab[i - w] = b.id; stack.push(i - w); }
      if (y < h - 1 && lab[i + w] < 0 && on(i + w)) { lab[i + w] = b.id; stack.push(i + w); }
    }
  }
  if (!blobs.length) return [];
  const top = Math.max(...blobs.map(b => b.n)), join = (f, b) => { f.ids.push(...b.ids); f.n += b.n; f.x0 = Math.min(f.x0, b.x0); f.y0 = Math.min(f.y0, b.y0); f.x1 = Math.max(f.x1, b.x1); f.y1 = Math.max(f.y1, b.y1); };
  let figs = blobs.filter(b => b.n >= top * 0.08).map(b => ({ ...b, ids: [b.id] }));
  for (let again = true; again;) { // 세로로 겹치고 위아래로 가까운 덩어리(떨어진 모자·귀)는 한 조각
    again = false;
    for (let i = 0; i < figs.length && !again; i++) for (let k = i + 1; k < figs.length && !again; k++) {
      const a = figs[i], b = figs[k], ov = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0) + 1, gap = Math.max(a.y0, b.y0) - Math.min(a.y1, b.y1);
      if (ov > Math.min(a.x1 - a.x0, b.x1 - b.x0) * 0.5 && gap < h * 0.06) { join(a, b); figs.splice(k, 1); again = true; }
    }
  }
  const near = (x, y) => figs.reduce((m, f) => { const dx = Math.max(f.x0 - x, 0, x - f.x1), dy = Math.max(f.y0 - y, 0, y - f.y1), v = dx * dx + dy * dy; return v < m[1] ? [f, v] : m; }, [null, Infinity])[0];
  const maxH = Math.max(...figs.map(f => f.y1 - f.y0));
  for (const f of figs.filter(f => f.n < top * 0.15 && f.y1 - f.y0 < maxH * 0.5)) { // 작고 낮은 조각(떨어진 꼬리·하트)은 가장 가까운 몸에
    figs = figs.filter(x => x !== f); const g = figs.length && near((f.x0 + f.x1) / 2, (f.y0 + f.y1) / 2); if (g) join(g, f); else figs.push(f);
  }
  for (const b of blobs) if (b.n < top * 0.08 && b.n >= 4) { const f = near((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2); if (f) join(f, { ...b, ids: [b.id] }); }
  figs.sort((a, b) => a.y0 - b.y0); // 위 줄부터, 줄 안에선 왼쪽부터
  const rows = [];
  for (const f of figs) { const row = rows.find(r => (f.y0 + f.y1) / 2 >= r.y0 && (f.y0 + f.y1) / 2 <= r.y1); if (row) row.list.push(f); else rows.push({ y0: f.y0, y1: f.y1, list: [f] }); }
  return rows.flatMap(r => r.list.sort((a, b) => a.x0 - b.x0)).map(f => {
    const ids = new Set(f.ids), x0 = Math.max(0, f.x0 - 2), y0 = Math.max(0, f.y0 - 2), x1 = Math.min(w - 1, f.x1 + 2), y1 = Math.min(h - 1, f.y1 + 2), pw = x1 - x0 + 1, ph = y1 - y0 + 1;
    const out = new ImageData(pw, ph), o = out.data;
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const i = y * w + x;
      if (d[i * 4 + 3] === 0 || (lab[i] >= 0 && !ids.has(lab[i]))) continue; // 옅은 둘레(라벨 없음)는 이 조각 칸 안이면 같이
      const q = ((y - y0) * pw + (x - x0)) * 4; o[q] = d[i * 4]; o[q + 1] = d[i * 4 + 1]; o[q + 2] = d[i * 4 + 2]; o[q + 3] = d[i * 4 + 3];
    }
    const p = canvas(pw, ph); p.getContext('2d').putImageData(out, 0, 0); return p;
  });
}
// 좌우 대칭 정도(0~1): 앞·뒤는 높고 옆모습은 낮음
function mineSym(c) {
  const W = 64, Hh = Math.max(8, Math.round(64 * c.height / c.width)), s = canvas(W, Hh), g = s.getContext('2d', { willReadFrequently: true });
  g.drawImage(c, 0, 0, W, Hh);
  const d = g.getImageData(0, 0, W, Hh).data; let both = 0, any = 0;
  for (let y = 0; y < Hh; y++) for (let x = 0; x < W / 2; x++) { const a = d[(y * W + x) * 4 + 3] > 60, b = d[(y * W + W - 1 - x) * 4 + 3] > 60; if (a || b) any++; if (a && b) both++; }
  return any ? both / any : 1;
}
const mineHint = n => { n = String(n || '').toLowerCase(); return /back|rear|후면|뒷|뒤/.test(n) ? 'back' : /side|left|right|profile|측면|옆/.test(n) ? 'side' : /front|정면|앞/.test(n) ? 'front' : ''; };
const mineName = n => String(n || '').replace(/\.[a-z0-9]+$/i, '').replace(/front|side|back|rear|left|right|profile|sheet|turn ?around|reference|ref|정면|측면|후면|앞|옆|뒤|시트|턴어라운드|기준|그림/gi, ' ').replace(/[_\-.()[\]0-9]+/g, ' ').replace(/\s+/g, ' ').trim();
// 조각 → 앞·옆·뒤 자리(조각 번호). sure = 옆 자리가 맞아 보임(이름표가 다 있거나, 옆 자리 조각이 다른 둘보다 확실히 덜 대칭)
function mineOrder(pool, hint) {
  const n = pool.length, pick = {}, used = new Set();
  if (n === 1) return { pick: { front: 0, side: 0, back: 0 }, sure: true };
  for (const [k] of CH_VIEWS) { const i = hint.findIndex((x, j) => x === k && !used.has(j)); if (i >= 0) { pick[k] = i; used.add(i); } }
  const named = Object.keys(pick).length;
  for (const [k] of CH_VIEWS) if (pick[k] === undefined) { const i = [...pool.keys()].find(j => !used.has(j)); if (i !== undefined) { pick[k] = i; used.add(i); } }
  const sym = pool.map(mineSym);
  if (n === 2) { // 둘: 덜 대칭인 쪽이 옆, 뒤는 앞 그림으로
    if (named < 2 && sym[pick.front] < sym[pick.side]) [pick.front, pick.side] = [pick.side, pick.front];
    pick.back = pick.front;
    return { pick, sure: named === 2 || Math.abs(sym[0] - sym[1]) > 0.06 };
  }
  return { pick, sure: named === 3 || sym[pick.side] < Math.min(sym[pick.front], sym[pick.back]) - 0.06 };
}
function mineViews(r) {
  for (const [k] of CH_VIEWS) r.views[k] = r.pool[r.pick[k]];
  r.flip = false; chThumbs(r);
  if (ch.char && ch.char.res === r) { for (const [k] of CH_VIEWS) ch.char[k] = r.views[k]; chFillPet(); chRemember(); renderMf(); refresh(); }
}
// 칸을 누르면 다음 조각으로 — 그 조각이 다른 칸에 있었으면 서로 바꿈
function mineSwap(r, k) {
  const n = r.pool.length; if (n < 2) return;
  const old = r.pick[k], nx = (old + 1) % n, other = CH_VIEWS.map(([x]) => x).find(x => x !== k && r.pick[x] === nx);
  r.pick[k] = nx; if (other) r.pick[other] = old;
  if (n === 2 && k !== 'back') r.pick.back = r.pick.front; // 두 조각(앞·옆)이면 뒤는 늘 앞 그림
  r.touched = true; mineViews(r);
  mineSay(other ? tl('{a} 칸을 바꿨어요 — {b} 칸과 서로 바꿈', { a: tl(CH_VIEWS.find(([x]) => x === k)[1]), b: tl(CH_VIEWS.find(([x]) => x === other)[1]) }) : tl('{a} 칸을 바꿨어요', { a: tl(CH_VIEWS.find(([x]) => x === k)[1]) }));
}
async function chMine(files) {
  files = [...(files || [])].filter(f => /^image\//.test(f.type) || /\.(png|jpe?g|webp|gif|bmp)$/i.test(f.name || ''));
  if (!files.length) return mineSay(tl('그림 파일(png·jpg·webp)을 넣어 주세요'), 'bad');
  if (ch.mineBusy) return;
  ch.mineBusy = true; mineSay(tl('넣은 그림을 앞·옆·뒤로 나누는 중…'), 'busy');
  try {
    const pool = [], hint = [];
    for (const f of files) {
      const c = mineCut(await imgCanvas(f, 2048)), ps = minePieces(c), hk = files.length > 1 && ps.length === 1 ? mineHint(f.name) : '';
      for (const p of ps) { pool.push(p); hint.push(hk); }
    }
    if (!pool.length) throw new Error(tl('그림에서 캐릭터를 찾지 못했어요 — 바탕만 있는 그림 같아요'));
    const o = mineOrder(pool, hint), name = ($('pet-name').value || '').trim() || mineName(files[0].name) || tl('내 캐릭터');
    const saved = baseClean(baseAll()[name]), base = saved.legs ? saved : baseClean(chBase());
    const cur = mfPlan() || planClean(ch.plan) || { acts: {}, use: {}, extra: [] };
    const plan = planClean({ ...cur, viewsKo: cur.viewsKo || '넣은 내 그림 그대로 — 앞·옆·뒤 모습을 바꾸지 않음', views: cur.viewsKo ? cur.views : "Keep exactly the owner's own front, side and back pictures: same design, colors and proportions." });
    const r = { index: 0, flip: false, mine: true, pool, pick: o.pick, views: {} }, j = { id: `mine-${Date.now().toString(36)}`, mine: true, by: '내 그림', body: base.legs === 'two' ? 'two' : 'keep', base, style: (ch.char && ch.char.style) || ch.style, busy: false, restored: true, t0: Date.now(), res: [r], miss: 0, pet: name, plan };
    mineViews(r);
    ch.jobs = ch.jobs.filter(x => !(x.mine && x.pet === name)); // 같은 펫에 전에 넣은 내 그림은 이것으로 바꿈
    ch.jobs.unshift(j); ch.pick = { j, r };
    if (wizOn()) wiz.reach = 3; // 확정해도 이 화면에 머묾(나눈 결과를 보고 바꿔 끼울 수 있게) — [모션 만들기로 →]로 넘어감
    $('pet-name').value = name;
    await chConfirm(j, r, false);
    $('pet-name').value = name; chNameSave();
    ch.plan = plan; planSave(plan);
    ch.mineBusy = false;
    const say = pool.length === 1 ? tl('정면 한 장이라 옆·뒤도 이 그림으로 써요') : tl('{n}조각으로 나눴어요 — 다르면 앞·옆·뒤 칸을 눌러 바꿔 끼워요', { n: pool.length });
    mineSay(tl('내 그림을 {name}의 기준 그림으로 넣었어요(AI 로 그리지 않음) · {say}', { name, say }));
    mineAsk(j, r, o.sure);
  } catch (e) { ch.mineBusy = false; mineSay(e.message || tl('그림을 넣지 못했어요'), 'bad'); }
}
// 내 AI 가 조각을 보고: 안전 기준 · 이 펫의 규칙(앞·옆·뒤 모양 등 빈 칸만 채움) · 차례(모르겠을 때만 바꿈, 사람이 바꿔 끼운 뒤면 그대로)
async function mineAsk(j, r, sure) {
  if (!mf.on) { if (!sure) mineSay(tl('앞·옆·뒤는 왼쪽부터 차례로 뒀어요 — 다르면 칸을 눌러 바꿔 끼워요')); return; }
  r.asking = true; renderCh();
  let g;
  try {
    const refs = [];
    for (const p of r.pool) refs.push((await mfApi(`${MF}api/refs?name=${encodeURIComponent('펫 공방 내 그림')}`, { body: await new Promise(ok => p.toBlob(ok, 'image/png')) })).id);
    g = await guardAsk('material', { text: `사람이 이미 그린 캐릭터 그림(${r.pool.length}조각) — AI 로 다시 그리지 않고 이대로 펫의 기준 그림으로 씀`, refs, plan: true, views: r.pool.length > 1, context: planSlotLines() });
  } catch (e) { g = { ok: false, failed: true, why: e.message || '' }; }
  r.asking = false;
  if (!ch.jobs.includes(j)) return;
  if (!g.ok && !g.failed) { // 안전 기준에 걸림 → 쓰지 않음
    if (ch.char && ch.char.res === r) chDrop();
    ch.jobs = ch.jobs.filter(x => x !== j); if (ch.pick && ch.pick.j === j) ch.pick = null;
    return mineSay(guardSay(g, '기준 그림으로 쓰지 않았어요'), 'bad');
  }
  const said = [];
  const v = g.ok && g.views, n = r.pool.length, ok1 = x => Number.isInteger(x) && x >= 1 && x <= n;
  if (v && !r.touched && !sure && ok1(v.front)) { // 옆이 없다면 지금 자리 그대로, 뒤가 없다면 앞 그림으로
    const pick = { front: v.front - 1, side: ok1(v.side) ? v.side - 1 : r.pick.side, back: ok1(v.back) ? v.back - 1 : v.front - 1 };
    if (CH_VIEWS.some(([k]) => pick[k] !== r.pick[k])) { r.pick = pick; mineViews(r); said.push(tl('내 AI 가 보고 앞·옆·뒤 차례를 맞췄어요')); }
    else said.push(tl('내 AI 도 이 차례가 맞대요'));
  }
  if (g.ok && g.plan) { // 빈 칸만 채움(사람이 적은 것·이미 정한 것은 그대로)
    const a = planClean({ ...g.plan, by: 'ai', v: 2 }), c = planClean(ch.plan) || { acts: {}, use: {}, extra: [] };
    if (a) {
      const m = { ...c, acts: { ...a.acts, ...c.acts }, use: { ...a.use, ...c.use }, extra: c.extra.length ? c.extra : a.extra };
      for (const k of ['what', 'shape', 'shapeKo', 'traits', 'traitsKo', 'moves', 'movesKo']) if (!m[k] && a[k]) m[k] = a[k];
      if (a.viewsKo && /^넣은 내 그림 그대로/.test(c.viewsKo || '')) { m.viewsKo = `넣은 내 그림 그대로 — ${a.viewsKo}`; m.views = a.views || c.views; }
      if (!m.body && a.body) m.body = a.body;
      if (a.body && !baseClean(ch.base).legs && !baseClean(baseAll()[j.pet]).legs && ch.char && ch.char.res === r) { // 사람이 몸 기준을 안 골랐으면 AI 가 본 몸으로(1단계 칩과 동작 문장이 같게)
        ch.char.base = j.base = { ...baseClean(ch.char.base), legs: a.body }; ch.char.body = j.body = a.body === 'two' ? 'two' : 'keep';
      }
      ch.plan = planClean(m); if (ch.char && ch.char.res === r) planSave(ch.plan);
      said.push(tl('규칙 칸(무엇·움직임·앞·옆·뒤 모양)을 채웠어요'));
    }
  }
  if (!g.ok && !sure) said.push(tl('내 AI 가 못 봐서 왼쪽부터 앞·옆·뒤로 뒀어요({why}) — 다르면 칸을 눌러 바꿔 끼워요', { why: String(g.why || tl('까닭 모름')).split(' — ')[0] }));
  if (said.length) mineSay([ch.mineSay, ...said].filter(Boolean).join(' · ')); else renderCh();
}
// 시안 일 기억 한 줄(이 브라우저 CH_JOBS · 임시 저장 둘 다 이 모양)
const chJobMem = j => ({ id: j.id, ...(j.by ? { by: j.by } : {}), body: j.body, base: j.base, style: j.style, t0: j.t0, pet: j.pet || '', ...(j.hide && j.hide.length ? { hide: j.hide } : {}), ...(j.thumb ? { thumb: j.thumb } : {}), ...(j.plan ? { plan: j.plan } : {}) });
const chJobFrom = s => ({ id: s.id, by: s.by || '', body: s.body === 'two' ? 'two' : 'keep', base: baseClean(s.base), style: s.style || '3d', busy: true, stage: '불러오는 중', t0: s.t0 || Date.now(), res: [], miss: 0, restored: true, pet: s.pet || chName(s.id) || '', plan: planClean(s.plan), hide: Array.isArray(s.hide) ? s.hide.filter(Number.isInteger) : [], thumb: typeof s.thumb === 'string' ? s.thumb : '' });
function chSave() {
  try {
    const keep = ch.jobs.filter(j => !j.mine && (j.busy || j.res.some(r => r.views))).slice(0, 10); // 내 그림은 AI 일이 아니라 기억하지 않음(펫 묶음에 실림)
    localStorage.setItem(CH_JOBS, JSON.stringify(keep.map(chJobMem)));
  } catch (e) { /* 개인 정보 보호 모드 등 — 기억만 못 함 */ }
}
// 확정한 캐릭터에 붙인 이름(새로 열어도 이어 가게)
const CH_NAME = 'petStudio.name';
function chName(job) {
  try { const v = JSON.parse(localStorage.getItem(CH_NAME) || 'null'); return v && v.job === job ? String(v.name || '') : ''; } catch (e) { return ''; }
}
function chNameSave() {
  const name = ($('pet-name').value || '').trim();
  try { if (ch.char && ch.char.job && name) localStorage.setItem(CH_NAME, JSON.stringify({ job: ch.char.job, name })); } catch (e) { /* 기억만 못 함 */ }
  // 이 시안이 어느 펫 것인지 — 다른 펫을 열면 안 보임
  const own = ch.char && ch.jobs.find(j => j.id === ch.char.job); if (own && name && own.pet !== name) { own.pet = name; chSave(); }
}
function chRemember() {
  try {
    if (ch.char && ch.char.job && !chMineId(ch.char.job)) localStorage.setItem(CH_CHAR, JSON.stringify({ job: ch.char.job, index: ch.char.index, flip: !!(ch.char.res && ch.char.res.flip), body: ch.char.body, base: ch.char.base, style: ch.char.style }));
    else localStorage.removeItem(CH_CHAR);
  } catch (e) { /* 기억만 못 함 */ }
}
function chRestore() {
  let list = [], c = null;
  try { list = JSON.parse(localStorage.getItem(CH_JOBS) || '[]'); c = JSON.parse(localStorage.getItem(CH_CHAR) || 'null'); } catch (e) { /* 깨진 기억은 버림 */ }
  if (!Array.isArray(list)) list = [];
  if (c && c.job && !list.some(s => s && s.id === c.job)) list.push({ id: c.job, body: c.body, base: c.base, style: c.style });
  { // 주인(이름) 없이 남은 시안 기억(예전 것·창이 갑자기 닫힌 것) → 임시 저장 하나로 옮김 — 떠다니는 기억을 두지 않음
    const loose = list.filter(x => x && x.id && !x.pet && !chName(x.id) && !ch.jobs.some(j => j.id === x.id));
    if (loose.length) {
      const plan = loose.map(x => planClean(x.plan)).find(Boolean), cl = c && loose.some(x => x.id === c.job) ? c : null, what = (plan && plan.what) || '';
      draftWrite(draftNewId(), { made: Math.min(...loose.map(x => x.t0 || Date.now())), word: what || '새 펫', jobs: loose.map(x => chJobMem(chJobFrom(x))), pick: cl ? { job: cl.job, index: cl.index || 0 } : null,
        mat: { tab: 'photo', what, look: '', ref: 0, kind: '' }, base: baseClean((cl || loose[0]).base), style: (cl || loose[0]).style || '', plan });
      list = list.filter(x => !loose.includes(x));
      try { localStorage.setItem(CH_JOBS, JSON.stringify(list)); if (cl) localStorage.removeItem(CH_CHAR); } catch (e) { /* 기억만 못 함 */ }
      if (cl) c = null;
      renderPets();
    }
  }
  for (const s of list) {
    if (!s || !s.id || ch.jobs.some(j => j.id === s.id)) continue;
    ch.jobs.push(chJobFrom(s));
  }
  if (c && c.job && !ch.char) ch.restore = c;
  renderCh();
  chPoll();
}

