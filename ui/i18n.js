// 화면 글자 언어 — 운영체제 언어를 따라감.
// 앱이 이 파일을 내줄 때 아래 사전 자리(그 줄 하나)에 지금 말(__L: 'ko' | 'en')과 문구 모음(ui/i18n.json — 한국어 원문 → 영어)을 채움
// (src/lang.rs ui_js). 앱 언어가 한국어면 사전이 비고, 그 밖의 말이면 영어.
//  · tl('원문', { 자리: 값 }) — 원문이 사전에 있으면 영어, 없으면 원문 그대로. 자리표시는 {이름}, 한국어 조사만 담는 자리는 {j_…}(영어엔 없음).
//    영어 복수는 {n:s}(n 이 1 이 아니면 s) — "{n} frame{n:s}".
//    같은 한국어가 곳에 따라 영어가 다르면(요일 '일' ↔ 일하기 '일') 키 앞에 '문맥::' — tl('요일::일'). 한국어 화면엔 '::' 뒤만 보임.
//  · tlDom(뿌리) — 화면 HTML 에 바로 적힌 글자(글 마디·title·placeholder·aria-label·alt)를 한 번 바꿈.
// 펫 이름·사람이 쓴 글은 tl 로 감싸지 않음(번역하지 않음).
/*I18N*/
(function () {
  'use strict';
  const has = Object.prototype.hasOwnProperty;
  const L = window.__L || 'ko', T = window.__T || {};
  const fill = (s, v) => s
    .replace(/\{([A-Za-z0-9_]+):s\}/g, (m, k) => (v && has.call(v, k)) ? (Number(v[k]) === 1 ? '' : 's') : m) // 영어 복수: {n:s}
    .replace(/\{([A-Za-z0-9_]+)\}/g, (m, k) => (v && has.call(v, k)) ? String(v[k]) : (k.startsWith('j_') ? '' : m));
  window.tlLang = L;
  window.tl = function (s, v) {
    const r = (L !== 'ko' && has.call(T, s)) ? T[s] : (s.indexOf('::') > 0 ? s.slice(s.indexOf('::') + 2) : s);
    return (v || r.indexOf('{j_') >= 0) ? fill(r, v) : r;
  };
  // 앱이 한국어로 저장하는 대화 꼬리표(main.rs Ask::tag — "예약 · 제목" · "회고" · "루키가 보냄")를 보일 때만 화면 말로
  window.tlTag = function (tag) {
    if (L === 'ko' || !tag) return tag;
    if (tag === '회고') return window.tl('회고');
    let m = /^예약 · ([\s\S]*)$/.exec(tag);
    if (m) return window.tl('예약 · {title}', { title: m[1] });
    m = /^([\s\S]+?)[이가] 보냄$/.exec(tag);
    if (m) return window.tl('{name}{j_i} 보냄', { name: m[1] });
    return tag;
  };
  const ATTRS = ['title', 'placeholder', 'aria-label', 'alt'];
  window.tlDom = function (root) {
    if (L === 'ko' || !root) return;
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const p = n.parentNode && n.parentNode.nodeName;
      if (p === 'SCRIPT' || p === 'STYLE') continue;
      const s = n.data.trim();
      if (s && has.call(T, s)) n.data = n.data.replace(s, T[s]);
    }
    const all = root.querySelectorAll ? root.querySelectorAll(ATTRS.map(a => '[' + a + ']').join(',')) : [];
    for (const e of all) for (const a of ATTRS) {
      const s = (e.getAttribute(a) || '').trim();
      if (s && has.call(T, s)) e.setAttribute(a, T[s]);
    }
    if (root === document.documentElement || root === document.body) document.documentElement.lang = L;
  };
})();
