#!/bin/bash
# 맥(이 맥 칩) 빌드 → dist/mypet.app · dist/iconpet-mac-<칩>.dmg · dist/iconpet-mac-<칩>.zip
#   받는 파일 이름은 iconpet-. 묶음 폴더·실행 파일은 mypet 그대로 — 깔린 판의 스스로 업데이트가
#   zip 안의 mypet.app/Contents/MacOS/mypet 을 찾음(update.rs). Finder·Dock 엔 아이콘펫(아래 InfoPlist.strings)
#   번들 ID kr.co.vaccorp.mypet, LSUIElement — Dock 없이 메뉴 막대 아이콘만.
#   서명은 이 맥에서만 도는 임시 서명(ad-hoc). 남에게 줄 때는 개발자 서명·공증이 필요.
# 쓰는 법: scripts/build-mac.sh [--no-dmg] [--official]
#   --official: 공식 배포 판(스스로 업데이트가 켜짐, src/update.rs). 고쳐 만든 판에는 쓰지 않음 — 공식 판으로 덮임
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export CARGO_TARGET_DIR="$ROOT/target"
CARGO="${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}"
DMG=1
FEATURES=()
for a in "$@"; do
  case "$a" in
    --no-dmg) DMG=0 ;;
    --official) FEATURES=(--features official) ;;
    *) echo "모르는 인자: $a (--no-dmg --official)" >&2; exit 2 ;;
  esac
done

NAME=mypet
BUNDLE_ID=kr.co.vaccorp.mypet
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
ARCH="$(uname -m)"; [ "$ARCH" = "x86_64" ] && ARCH=x64
echo "== 맥 빌드 판 $VERSION ($ARCH)"
# 오픈소스 라이선스 고지가 지금 의존성과 맞는지(다르면 node scripts/licenses.mjs 로 새로 만들어 커밋)
node "$ROOT/scripts/licenses.mjs" --check
# 만든 컴퓨터의 폴더 이름이 실행 파일에 남지 않게. 겹치면 뒤에 적은 것이 이김
# CFLAGS 는 띄어쓰기로 나뉘므로 띄어쓰기가 든 폴더만 빼고, Rust 쪽은 띄어쓰기를 받는 0x1f 나눔으로 넘김
MAP=""
for m in "$HOME=~" "$ROOT=."; do case "$m" in *" "*) ;; *) MAP="$MAP -ffile-prefix-map=$m" ;; esac; done
(cd "$ROOT" && \
  CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$ROOT=." CFLAGS="$MAP" CXXFLAGS="$MAP" OBJCFLAGS="$MAP" \
  "$CARGO" build --release --locked ${FEATURES[@]+"${FEATURES[@]}"})

DIST="$ROOT/dist"
APP="$DIST/$NAME.app"
mkdir -p "$DIST"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/$NAME-app.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME.app/Contents/MacOS" "$STAGE/$NAME.app/Contents/Resources"
cp "$CARGO_TARGET_DIR/release/$NAME" "$STAGE/$NAME.app/Contents/MacOS/$NAME"
# 앱 아이콘(assets/app-icon)을 맥 아이콘 묶음으로(sips·iconutil 은 맥에 들어 있음)
#   128 이상(독·응용 프로그램)은 아이콘 전체(mac-1024 — 맥 격자 1024 안 824), 32 이하(목록·작은 자리)는 글자 없는 루키(small-*)
ICONSET="$STAGE/$NAME.iconset"; mkdir -p "$ICONSET"
ICON="$ROOT/assets/app-icon"
for s in 128 256 512; do sips -z $s $s "$ICON/mac-1024.png" --out "$ICONSET/icon_${s}x${s}.png" >/dev/null; done
for s in 128 256; do d=$((s * 2)); sips -z $d $d "$ICON/mac-1024.png" --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null; done
cp "$ICON/mac-1024.png" "$ICONSET/icon_512x512@2x.png"
cp "$ICON/small-16.png" "$ICONSET/icon_16x16.png"; cp "$ICON/small-32.png" "$ICONSET/icon_16x16@2x.png"
cp "$ICON/small-32.png" "$ICONSET/icon_32x32.png"; cp "$ICON/small-64.png" "$ICONSET/icon_32x32@2x.png"
iconutil -c icns "$ICONSET" -o "$STAGE/$NAME.app/Contents/Resources/$NAME.icns"
cat > "$STAGE/$NAME.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>LSHasLocalizedDisplayName</key><true/>
  <key>CFBundleExecutable</key><string>$NAME</string>
  <key>CFBundleIconFile</key><string>$NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>LSMultipleInstancesProhibited</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© 2026 아이콘펫</string>
  <key>NSMicrophoneUsageDescription</key><string>말로 부르기: 펫 이름을 부르면 알아듣기 위해 마이크를 써요. 소리는 이 맥 안에서만 글로 바꿔요.</string>
</dict>
</plist>
PLIST
# 보이는 이름 아이콘펫 — 묶음 폴더는 mypet.app 그대로(새 판 받기가 이 이름을 찾음).
# 파인더는 Info.plist 이름이 폴더 이름과 같을 때만 아래 번역 이름(아이콘펫)을 보여 줌
for l in ko en Base; do
  mkdir -p "$STAGE/$NAME.app/Contents/Resources/$l.lproj"
  printf 'CFBundleDisplayName = "아이콘펫";\nCFBundleName = "아이콘펫";\n' > "$STAGE/$NAME.app/Contents/Resources/$l.lproj/InfoPlist.strings"
done
# 함께 쓴 오픈소스와 라이선스(scripts/licenses.mjs 가 만든 것 — 앱 안 설정 → 앱 → 오픈소스 라이선스와 같은 글)
cp "$ROOT/assets/THIRD-PARTY-NOTICES.txt" "$STAGE/$NAME.app/Contents/Resources/"
codesign --force --sign - --identifier "$BUNDLE_ID" "$STAGE/$NAME.app" >/dev/null
rm -rf "$APP.old"; [ -d "$APP" ] && mv "$APP" "$APP.old"
mv "$STAGE/$NAME.app" "$APP"
rm -rf "$APP.old"
echo "→ $APP ($(du -sk "$APP" | cut -f1) KB)"
# 스스로 새 판으로 바꿀 때 받는 zip(update.rs)
ZIP="$DIST/iconpet-mac-$ARCH.zip"
rm -f "$ZIP"; /usr/bin/ditto -c -k --keepParent "$APP" "$ZIP"
echo "→ $ZIP ($(wc -c < "$ZIP" | tr -d ' ') 바이트)"

OUT="$DIST/iconpet-mac-$ARCH.dmg"
rm -f "$OUT" # --no-dmg 여도 지움 — 예전 빌드의 dmg 가 새 판과 섞여 나가지 않게
if [ $DMG = 1 ]; then
  mkdir -p "$STAGE/dmg"
  cp -R "$APP" "$STAGE/dmg/"
  ln -s /Applications "$STAGE/dmg/응용 프로그램"
  hdiutil create -quiet -volname "아이콘펫 $VERSION" -srcfolder "$STAGE/dmg" -ov -format UDZO "$OUT"
  echo "→ $OUT ($(wc -c < "$OUT" | tr -d ' ') 바이트)"
fi
