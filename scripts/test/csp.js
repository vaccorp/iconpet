'use strict';
// 앱이 화면마다 붙이는 정책(src/assets.rs csp)을 시험에서도 똑같이 — 문장은 그 파일에서 읽고, 바로 적힌 스크립트 지문은 화면 파일로 셈.
// 쓰는 법: const { policy } = require('./csp'); policy('app.html', html) · policy('studio')
const fs = require('fs'), path = require('path'), crypto = require('crypto');
const RS = fs.readFileSync(path.resolve(__dirname, '../../src/assets.rs'), 'utf8');
const text = name => { const m = RS.match(new RegExp(`const ${name}: &str = "([^"]*)";`)); if (!m) throw new Error(`src/assets.rs 에 ${name} 가 없음`); return m[1]; };
const hashes = html => html.split('<script>').slice(1).map(r => ` 'sha256-${crypto.createHash('sha256').update(r.split('</script>')[0].replace(/\r\n/g, '\n')).digest('base64')}'`).join('');
exports.policy = (page, html = '') => page === 'studio'
  ? text('CSP').replace('{script}', text('CSP_STUDIO_SCRIPT')).replace('{connect}', text('CSP_STUDIO_CONNECT')).replace("form-action 'none'", "form-action 'self'")
  : text('CSP').replace('{script}', hashes(html)).replace('{connect}', '');
