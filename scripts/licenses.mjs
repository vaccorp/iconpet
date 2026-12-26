// 오픈소스 라이선스 고지 만들기
// 손으로 쓰지 않음: cargo metadata 로 맥·윈도우 판에 실제로 실리는 크레이트만 골라(개발·시험용 빼고)
// 각 크레이트 폴더의 라이선스 원문(LICENSE·COPYING·NOTICE, 함께 묶은 C/C++ 부품 폴더까지)을 모으고,
// 크레이트가 아닌 것(공방 3D 모듈의 three.js, 3D 재료, 앱이 처음 쓸 때 받는 목소리·말 알아듣기 모델과 실행기)은 아래 EXTRA 에서.
// 그 원문은 scripts/licenses/ 에 받아 둔 것.
//   node scripts/licenses.mjs           → assets/THIRD-PARTY-NOTICES.txt · docs/오픈소스_라이선스_점검.md
//   node scripts/licenses.mjs --check   → 고지가 지금 의존성과 다르면 실패(build-mac.sh·build-win.sh 가 부름)
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'); // 폴더 이름에 띄어쓰기·한글이 있어도 되게
const LIC = path.join(ROOT, 'scripts/licenses');
const OUT = path.join(ROOT, 'assets/THIRD-PARTY-NOTICES.txt');
const DOC = path.join(ROOT, 'docs/오픈소스_라이선스_점검.md');
const TARGETS = [['aarch64-apple-darwin', '맥'], ['x86_64-pc-windows-gnullvm', '윈도우']];
const read = f => fs.readFileSync(path.join(LIC, f), 'utf8');

// 화면 아이콘: 꾸러미를 넣지 않고 모양을 따라 그렸지만, 모양의 주인이 있어 PC·안드로이드 고지에 함께 적음(Feather 에서 온 것은 MIT)
const LUCIDE = { name: 'Lucide 아이콘(Feather 포함)', version: '', license: 'ISC AND MIT', repo: 'https://github.com/lucide-icons/lucide', files: ['LICENSE-lucide.txt'] };

// 고지 맨 앞에 두는 말(PC·안드로이드 같음). 앱 화면(ui/app.html sheetLic)은 이 줄 대신 같은 글을 그 언어로 보여 줌
const TOP = `상업용으로 쓸 수 없습니다. 앱, 코드, 펫 그림을 팔거나 돈 받는 상품과 서비스에 넣을 수 없습니다.
되는 것: 개인이 쓰기 · 회사에서 자기 PC에 깔아 쓰기 · 돈을 받지 않고, 돈을 벌 목적 없이 나누기
Not for commercial use. You may not sell the app, the code or the pet art, or put them in any product or service you charge for.
Allowed: personal use · installing and using it on your company's own PCs · sharing it free of charge and for non-commercial purposes

`;

// 아이콘펫 자체의 조건 — 앱만 받은 사람도 앱 안에서 원문을 볼 수 있게 목록 맨 앞에
const OWN = [
  { name: '아이콘펫 코드', license: 'Sustainable Use License 1.0', repo: 'https://iconpet.co.kr', where: '이 앱 — 팔거나 돈 받는 상품과 서비스에 넣을 수 없음, 개인과 회사가 자기 일에 쓰는 것은 됨', files: ['LICENSE'] },
  { name: '아이콘펫 캐릭터 그림과 움직임', license: 'CC BY-NC 4.0', repo: 'https://iconpet.co.kr', where: '이 앱 — 돈을 벌 목적으로는 안 됨, 앱 안에서 쓰는 것은 회사도 됨', files: ['LICENSE-CHARACTERS.md', 'LICENSES/CC-BY-NC-4.0.txt'] },
];

// 크레이트가 아닌 것 — 앱에 싣거나(공방 3D) 앱이 처음 쓸 때 받는 것(목소리·말로 부르기)
const EXTRA = [
  // 실행 파일 안에 함께 묶이는 것(크레이트 밖) — Rust 표준 라이브러리, 윈도우 교차 빌드가 정적으로 묶는 MSYS2 런타임(scripts/build-win.sh 꾸러미)·웹뷰2 정적 로더(build.rs)
  { name: 'Rust 표준 라이브러리', version: '', license: 'MIT OR Apache-2.0', repo: 'https://github.com/rust-lang/rust', where: '맥·윈도우 실행 파일', files: ['rust-MIT.txt', 'rust-Apache-2.0.txt'] },
  { name: 'mingw-w64 런타임(CRT)', version: '13.0.0', license: 'ZPL-2.1 (일부 공개 도메인·BSD·MIT)', repo: 'https://www.mingw-w64.org', where: '윈도우 실행 파일(정적으로 묶음)', files: ['mingw-w64-runtime.txt'] },
  { name: 'winpthreads', version: '12.0.0', license: 'MIT AND BSD-3-Clause', repo: 'https://www.mingw-w64.org', where: '윈도우 실행 파일(정적으로 묶음)', files: ['winpthreads.txt'] },
  { name: 'LLVM libc++', version: '23.1.6', license: 'Apache-2.0 WITH LLVM-exception', repo: 'https://github.com/llvm/llvm-project', where: '윈도우 실행 파일(말로 부르기 C++ 부품용, 정적으로 묶음)', files: ['llvm-libcxx.txt'] },
  { name: 'LLVM libunwind', version: '23.1.6', license: 'Apache-2.0 WITH LLVM-exception', repo: 'https://github.com/llvm/llvm-project', where: '윈도우 실행 파일(정적으로 묶음)', files: ['llvm-libunwind.txt'] },
  { name: 'Microsoft WebView2 정적 로더', version: '', license: 'BSD-3-Clause', repo: 'https://www.nuget.org/packages/Microsoft.Web.WebView2', where: '윈도우 실행 파일(WebView2LoaderStatic.lib, webview2-com-sys 안의 것을 묶음)', files: ['webview2-sdk.txt'] },
  { name: 'three.js', version: 'r182', license: 'MIT', repo: 'https://github.com/mrdoob/three.js', where: '펫 공방 3D 굽기(site/vendor/bake3d.js 에 묶음)', files: ['LICENSE-three.txt'] },
  { ...LUCIDE, where: '앱 화면의 선 아이콘 일부(모양을 따라 그림)' },
  { name: 'Universal Animation Library [Standard] 동작', version: '', license: 'CC0-1.0', repo: 'https://opengameart.org/content/universal-animation-library', where: '펫 공방 3D 동작 재료(site/vendor/ual-anims.glb, 만든 이 Quaternius)', files: ['LICENSE-CC0-1.0.txt'] },
  { name: 'Animal Pack Vol.2 Cat', version: '', license: 'CC0-1.0', repo: 'https://opengameart.org/content/animated-animales-low-poly', where: '펫 공방 3D 네 발 뼈대 재료(site/vendor/cat.glb, 만든 이 Quaternius)', files: ['LICENSE-CC0-1.0.txt'] },
  { name: 'Supertonic 3', version: '', license: 'OpenRAIL-M', repo: 'https://huggingface.co/Supertone/supertonic-3', where: '펫 목소리 모델 — 목소리를 처음 켤 때 받음(같은 폴더에 원문도 받음)', files: ['LICENSE-Supertonic3-OpenRAIL-M.txt'] },
  { name: 'ONNX Runtime', version: '', license: 'MIT', repo: 'https://github.com/microsoft/onnxruntime', where: '펫 목소리 실행기 — 목소리를 처음 켤 때 받음(ONNX Runtime 이 쓰는 남의 부품 고지 ThirdPartyNotices-onnxruntime-*.txt 도 같은 폴더에 받음)', files: ['LICENSE-onnxruntime.txt'] },
  { name: 'Microsoft Visual C++ 런타임', version: '14.52', license: 'Microsoft Visual C++ Redistributable', repo: 'https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist', where: '윈도우: 목소리 실행기가 쓰는 C++ 런타임(목소리를 처음 켤 때 받음)', files: ['LICENSE-vcruntime.txt'] },
  { name: 'Cohere Transcribe 2.0 nano (GGUF Q4_K_M)', version: '', license: 'Apache-2.0', repo: 'https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf', where: '말로 부르기 — 말을 글로 바꾸는 모델(처음 켤 때 받음, 원 모델 CohereLabs/cohere-transcribe-2.0-nano)', files: ['LICENSE-Apache-2.0.txt'] },
  { name: 'Silero VAD v6.2 (GGUF)', version: '', license: 'MIT', repo: 'https://huggingface.co/handy-computer/silero-vad-v6.2-gguf', where: '말로 부르기 — 말소리 찾기 모델(처음 켤 때 받음)', files: [], same: 'transcribe-cpp-sys/src/third_party/silero_vad/LICENSE' },
];

// 라이선스 원문 파일 이름
const LIC_RE = /^(licen[cs]e|copying|notice|unlicense|copyright|third-party-licenses)([-._ ].*)?$/i;
// 크레이트 안에 함께 묶은 C/C++ 부품 폴더(…-sys 크레이트) — 그 안의 원문도
const SUB_RE = /^(ggml|third_party|vendor|deps|external|src)$/;
function licFiles(dir, depth = 0) {
  let out = [];
  let list = [];
  try { list = fs.readdirSync(dir, { withFileTypes: true }); } catch { return out; }
  for (const e of list) {
    const p = path.join(dir, e.name);
    if (e.isFile() && LIC_RE.test(e.name) && !/\.(rs|toml|json|sh|py)$/i.test(e.name)) out.push(p);
    else if (e.isDirectory() && depth < 3 && (depth > 0 || SUB_RE.test(e.name))) out = out.concat(licFiles(p, depth + 1));
  }
  return out.sort();
}

function cratesFor(target) {
  const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--filter-platform', target], { cwd: ROOT, maxBuffer: 1 << 28 }).toString());
  const byId = new Map(meta.packages.map(p => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map(n => [n.id, n]));
  const root = meta.resolve.root, seen = new Set(), todo = [root];
  while (todo.length) { // 실행 파일에 들어가는 것만: 보통 의존성(빌드·시험용 빼고)
    const id = todo.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const d of (nodes.get(id) || { deps: [] }).deps) if (d.dep_kinds.some(k => k.kind === null)) todo.push(d.pkg);
  }
  seen.delete(root);
  return [...seen].map(id => byId.get(id));
}

const pkgs = new Map(); // name@version → { …, on: Set(맥·윈도우) }
for (const [t, label] of TARGETS) {
  for (const p of cratesFor(t)) {
    const key = `${p.name}@${p.version}`;
    if (!pkgs.has(key)) pkgs.set(key, { name: p.name, version: p.version, license: (p.license || (p.license_file ? '파일 참고' : '적혀 있지 않음')).replace(/\//g, ' OR '), repo: p.repository || p.homepage || `https://crates.io/crates/${p.name}`, dir: path.dirname(p.manifest_path), on: new Set() });
    pkgs.get(key).on.add(label);
  }
}

// 원문 모음 — 같은 글은 한 번만([원문 n])
const texts = new Map(); // hash → { n, text, users: [] }
const norm = s => s.replace(/\r\n/g, '\n').replace(/[ \t]+$/gm, '').trim();
function addText(text, user) {
  const t = norm(text);
  const h = crypto.createHash('sha256').update(t).digest('hex');
  if (!texts.has(h)) texts.set(h, { n: texts.size + 1, text: t, users: [] });
  const e = texts.get(h);
  if (!e.users.includes(user)) e.users.push(user);
  return e.n;
}
// 원문 파일이 없는 크레이트: 적힌 라이선스의 표준 글
const MIT_STD = 'Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.';

const rows = [];
const noFile = [];
for (const p of [...pkgs.values()].sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))) {
  const user = `${p.name} ${p.version}`;
  const ns = licFiles(p.dir).map(f => addText(fs.readFileSync(f, 'utf8'), user));
  if (!ns.length) {
    noFile.push(user);
    if (/Apache-2\.0/.test(p.license)) ns.push(addText(read('LICENSE-Apache-2.0.txt'), user));
    if (/\bMIT\b/.test(p.license)) ns.push(addText('MIT License\n\nCopyright (c) the authors of this crate\n\n' + MIT_STD, user));
  }
  rows.push({ ...p, on: [...p.on].join('·'), ns, where: '' });
}
for (const x of EXTRA) {
  const user = `${x.name}${x.version ? ' ' + x.version : ''}`;
  const ns = x.files.map(f => addText(read(f), user));
  if (x.same) {
    const [crate, ...rest] = x.same.split('/');
    const p = [...pkgs.values()].find(q => q.name === crate);
    if (p) ns.push(addText(fs.readFileSync(path.join(p.dir, ...rest), 'utf8'), user));
  }
  rows.push({ name: x.name, version: x.version, license: x.license, repo: x.repo, on: '맥·윈도우', ns, where: x.where, extra: true });
}
const own = OWN.map(x => ({ ...x, ns: x.files.map(f => addText(fs.readFileSync(path.join(ROOT, f), 'utf8'), x.name)) }));

// 조건이 붙는 라이선스(남에게 나눌 때 소스를 함께 줘야 하는 것 등)
const COPYLEFT = /\b(A?GPL|LGPL|MPL|EPL|CDDL|EUPL|OSL|CC-BY-SA|SSPL)/i;
const onlyCopyleft = l => l.split(/\s+OR\s+/i).every(part => COPYLEFT.test(part)); // "MIT OR LGPL" 은 MIT 로 고르면 됨

const crates = rows.filter(r => !r.extra);
let txt = TOP + `아이콘펫 — 함께 쓴 오픈소스와 라이선스(THIRD-PARTY NOTICES)\n`;
txt += `아이콘펫은 아래 오픈소스와 재료를 써서 만들었어요. 모두 각자의 라이선스를 따르며, 이 글은 빌드할 때 저절로 만들어져요.\n`;
txt += `아이콘펫 자체의 조건(코드·캐릭터)은 목록 맨 앞에 있어요.\n`;
txt += `Rust 크레이트 ${crates.length}개 · 그 밖의 부품·재료 ${rows.length - crates.length}개 · 라이선스 원문 ${texts.size}가지\n\n`;
txt += `==== 목록 ====\n이름 | 판 | 라이선스 | 쓰는 곳 | 원문 번호 | 출처\n`;
for (const r of [...own, ...rows]) txt += `${r.name} | ${r.version || '-'} | ${r.license} | ${r.where || r.on} | ${r.ns.map(n => '[' + n + ']').join(' ') || '-'} | ${r.repo}\n`;
txt += `\n==== 라이선스 원문 ====\n`;
for (const t of [...texts.values()].sort((a, b) => a.n - b.n)) {
  txt += `\n---- [${t.n}] ${t.users.length > 6 ? t.users.slice(0, 6).join(', ') + ` 외 ${t.users.length - 6}개` : t.users.join(', ')} ----\n${t.text}\n`;
}

// 점검 표(docs)
const byLic = new Map();
for (const r of rows) byLic.set(r.license, (byLic.get(r.license) || []).concat(`${r.name}${r.version ? ' ' + r.version : ''}`));
const risky = rows.filter(r => COPYLEFT.test(r.license));
let md = `# 오픈소스 라이선스 점검(저절로 만듦 — scripts/licenses.mjs)\n\n`;
md += `PC 앱(맥·윈도우)에 실리는 것만 셈(개발·시험용 크레이트 빼고).\n`;
md += `앱 안: 설정 → 정보 → [오픈소스 라이선스]. 파일: 아이콘펫 폴더/앱 자료/THIRD-PARTY-NOTICES.txt(앱이 켤 때 씀), 맥 앱 묶음 Contents/Resources 에도.\n\n`;
md += `- Rust 크레이트 ${crates.length}개, 그 밖의 부품·재료 ${rows.length - crates.length}개, 원문 ${texts.size}가지\n`;
md += `- 원문 파일이 없어 표준 글로 넣은 크레이트 ${noFile.length}개${noFile.length ? ': ' + noFile.join(', ') : ''}\n\n`;
md += `## 조건이 붙는 라이선스(GPL·LGPL·AGPL·MPL 등)\n\n`;
if (!risky.length) md += `없음.\n\n`;
else {
  md += `| 이름 | 라이선스 | 고를 수 있는 다른 라이선스 | 판단 |\n|---|---|---|---|\n`;
  for (const r of risky) {
    const alt = r.license.split(/\s+OR\s+/i).filter(x => !COPYLEFT.test(x)).join(' OR ');
    md += `| ${r.name} ${r.version} | ${r.license} | ${alt || '없음'} | ${onlyCopyleft(r.license) ? '**살펴볼 것**' : `${alt} 로 씀(조건 없음)`} |\n`;
  }
  md += `\n`;
}
md += `## 조건별 판단\n\n`;
md += `| 무엇 | 조건 | 우리가 하는 것 | 지킴 |\n|---|---|---|---|\n`;
md += `| GPL·LGPL·AGPL | 소스 공개·동적 링크 등 | 실리는 것 중 없음. 여럿 중 고르는 라이선스는 MIT·Apache 쪽으로 씀 | 해당 없음 |\n`;
md += `| ffmpeg | LGPL/GPL | 앱은 ffmpeg 를 싣거나 받지 않음(공방 영상 처리는 브라우저·Rust 코드). 시험 스크립트(scripts/test)만 개발 맥의 ffmpeg 를 씀 — 배포물 아님 | 해당 없음 |\n`;
md += `| MPL-2.0 (option-ext — dirs → tray-icon·wry 가 씀) | 파일 단위: 그 파일을 고치면 고친 소스 공개, 실행 파일로 나눌 때 소스 받는 곳 안내 | 고치지 않고 그대로 씀. 고지 목록에 소스 받는 곳(crates.io·저장소 주소)과 원문을 적음 | 지킴 |\n`;
md += `| Apache-2.0 | 원문·NOTICE 파일을 함께 | 크레이트 안 LICENSE·NOTICE 를 모두 모아 넣음 | 지킴 |\n`;
md += `| MIT·BSD·ISC·Zlib·Unicode-3.0 | 저작권 줄과 원문을 함께 | 크레이트 안 원문을 넣음. 원문 파일이 없는 크레이트는 표준 글(위 목록) | 지킴 |\n`;
md += `| OpenRAIL-M (Supertonic 3 목소리) | 쓰임 제한(남을 해치는 일 등)을 받는 사람에게도 전할 것 | 모델을 받을 때 원문도 같은 폴더에 받고, 고지에도 원문을 넣음. 펫 대답 읽기는 제한된 쓰임이 아님 | 지킴 |\n`;
md += `| Microsoft Visual C++ 런타임(윈도우) | 재배포 가능한 파일만, 원문과 함께 | 재배포 허락된 vcruntime140·msvcp140 만 받음, 원문도 받음 | 지킴 |\n`;
md += `| mingw-w64 런타임(윈도우 exe 에 정적으로 묶음) | ZPL-2.1·BSD·공개 도메인. 안내문의 LGPL 부분은 Wine 에서 가져온 머리글 파일뿐(머리글을 쓴다고 LGPL 이 우리 코드에 걸리지 않는다고 안내문에 적힘), GPL 부분(GCC·binutils·프로파일링 코드)은 exe 에 들어가지 않음 | 원문 전부를 고지에 넣음 | 지킴 |\n`;
md += `| LLVM libc++·libunwind | Apache-2.0 WITH LLVM-exception — 실행 파일로 나눌 땐 고지 의무도 없음 | 원문을 넣음 | 지킴 |\n`;
md += `| CC0-1.0 (3D 재료) | 조건 없음 | 출처만 적음 | 해당 없음 |\n\n`;
md += `## 라이선스별\n\n| 라이선스 | 수 | 이름 |\n|---|---|---|\n`;
for (const [l, names] of [...byLic.entries()].sort((a, b) => b[1].length - a[1].length)) md += `| ${l} | ${names.length} | ${names.length > 12 ? names.slice(0, 12).join(', ') + ' …' : names.join(', ')} |\n`;

// 안드로이드 판(android/) — AndroidX·라이브러리를 쓰지 않아 APK 에 실리는 남의 코드는 Kotlin 표준 라이브러리뿐이고(시험용 junit·org.json 은 안 실림), 화면 아이콘 모양은 Lucide.
// 판은 android/build.gradle.kts 의 kotlin 플러그인 판. 메뉴(첫 화면 '정보' → 오픈소스 라이선스)가 assets 의 이 파일을 보여 줌
const AND_OUT = path.join(ROOT, 'android/app/src/main/assets/THIRD-PARTY-NOTICES.txt');
const kver = (fs.readFileSync(path.join(ROOT, 'android/build.gradle.kts'), 'utf8').match(/kotlin\.android"\)\s*version\s*"([^"]+)"/) || [])[1] || '';
const andTxt = TOP + `아이콘펫(안드로이드) — 함께 쓴 오픈소스와 라이선스(THIRD-PARTY NOTICES)\n이 글은 빌드할 때 저절로 만들어져요(scripts/licenses.mjs).\n\n==== 목록 ====\nKotlin 표준 라이브러리 | ${kver} | Apache-2.0 | https://github.com/JetBrains/kotlin\n${LUCIDE.name} | - | ${LUCIDE.license} | ${LUCIDE.repo}\n\n==== 라이선스 원문 ====\n\n---- Apache-2.0 ----\n${norm(read('LICENSE-Apache-2.0.txt'))}\n\n---- ${LUCIDE.name} ----\n${norm(read(LUCIDE.files[0]))}\n`;

const old = fs.existsSync(OUT) ? fs.readFileSync(OUT, 'utf8') : '';
const andOld = fs.existsSync(AND_OUT) ? fs.readFileSync(AND_OUT, 'utf8') : '';
if (process.argv.includes('--check')) {
  if (old !== txt || andOld !== andTxt) { console.error('THIRD-PARTY-NOTICES.txt 가 지금 의존성과 달라요 — node scripts/licenses.mjs 로 새로 만들어 커밋하세요'); process.exit(1); }
  console.log('라이선스 고지 맞음');
} else {
  fs.mkdirSync(path.dirname(AND_OUT), { recursive: true });
  fs.writeFileSync(AND_OUT, andTxt);
  fs.writeFileSync(OUT, txt);
  fs.writeFileSync(DOC, md);
  console.log(`크레이트 ${crates.length} · 그 밖 ${rows.length - crates.length} · 원문 ${texts.size} · ${Math.round(txt.length / 1024)}KB · 조건 붙는 것 ${risky.length}(${risky.map(r => r.name + ' ' + r.license).join(', ')})`);
}
