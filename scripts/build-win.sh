#!/bin/bash
# 윈도우 x64 교차 빌드(이 맥에서) → dist/iconpet-win-x64.exe (받아서 켜면 스스로 깔리는 exe 하나 — 깔린 이름은 IconPet.exe, install.rs)
#   타깃 x86_64-pc-windows-gnullvm, 링커는 Rust 에 들어 있는 rust-lld, 링크용 mingw-w64 CRT·libunwind 는 MSYS2 clang64 꾸러미
#   (판·sha256 고정). 받아 둔 것은 ~/Library/Caches/mypet/msys2.
#   말로 부르기(transcribe.cpp, C++)도 교차 빌드: brew 의 cmake·llvm(clang) + MSYS2 머리글·libc++(정적 묶음).
#   CPU 는 AVX2·FMA 로 고정(교차 빌드라 이 맥 CPU 를 볼 수 없음) — 없는 PC 에선 말로 부르기만 못 쓴다고 알림(voice.rs).
#   웹뷰2 로더는 마이크로소프트 정적 로더를 exe 안에 묶음(build.rs · src/wv2loader.rs) — WebView2Loader.dll 따로 없음.
#   WebView2 런타임은 윈도우 11 에 들어 있음(윈도우 10 은 대부분 깔려 있음).
# 쓰는 법: scripts/build-win.sh [--clean] [--store] [--official]
#   --official: 공식 배포 판(스스로 업데이트가 켜짐, src/update.rs). 고쳐 만든 판에는 쓰지 않음 — 공식 판으로 덮임
#   --store: 마이크로소프트 스토어 판(기능 store — 스스로 업데이트·스스로 깔기 끔, src/store.rs) → dist/iconpet-win-x64-store.exe.
#            MSIX 로 묶는 법은 packaging/store/README.md. 사이트 판(옵션 없음)은 그대로
#   --clean: 다 만든 뒤 빌드 중간물(target/x86_64-pc-windows-gnullvm·풀어 둔 라이브러리) 지움 — 맥 디스크가 작음
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export CARGO_TARGET_DIR="$ROOT/target"
MSYS2_DL="${MYPET_MSYS2_CACHE:-$HOME/Library/Caches/mypet/msys2}"
CARGO="${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}"
RUSTUP="${RUSTUP:-$(command -v rustup || echo "$HOME/.cargo/bin/rustup")}"
RUSTC="${RUSTC:-$(command -v rustc || echo "$HOME/.cargo/bin/rustc")}"
clean=0
store=0
official=0
for a in "$@"; do
  case "$a" in
    --clean) clean=1 ;;
    --store) store=1 ;;
    --official) official=1 ;;
    *) echo "모르는 인자: $a (--clean --store --official)" >&2; exit 2 ;;
  esac
done

NAME=mypet
WIN_TARGET=x86_64-pc-windows-gnullvm
MSYS2_URL=https://repo.msys2.org/mingw/clang64
MSYS2_PKGS=(
  "mingw-w64-clang-x86_64-crt-git-13.0.0.r380.gb83511db8-1-any.pkg.tar.zst ec541c1087fb14b903053c8edf3eaa72f21f12be9cc15f0281a0df114f65e0d2"
  "mingw-w64-clang-x86_64-libunwind-23.1.6-2-any.pkg.tar.zst d505026a0cbc05a67d194b523bc109cfbc476c706b136329c6498a814843aeeb"
  "mingw-w64-clang-x86_64-headers-git-13.0.0.r380.gb83511db8-1-any.pkg.tar.zst 2a766b2bebae15a7fd392b252930174968fda63a873026f77fc05399ef553762"
  "mingw-w64-clang-x86_64-libc++-23.1.6-2-any.pkg.tar.zst bb963d6011a3e3c196206395d7be1820be14d6adf5f0f66426e502cd8425d66d"
  "mingw-w64-clang-x86_64-winpthreads-git-12.0.0.r747.g1a99f8514-1-any.pkg.tar.zst be28151c40a0a477f4e51a3e4a59c84516d0321ccf461a9e3286019ed6ed36a0"
)
LLVM_BIN="${MYPET_LLVM_BIN:-/opt/homebrew/opt/llvm/bin}"

HOST="$("$RUSTC" -vV | sed -n 's/^host: //p')"
SYSROOT="$("$RUSTC" --print sysroot)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
FEATURES=()
SUFFIX=""
if [ $official = 1 ]; then FEATURES=(--features official); fi
if [ $store = 1 ]; then FEATURES=(--features store); SUFFIX="-store"; fi
echo "== 윈도우 x64 교차 빌드 판 $VERSION ($WIN_TARGET)${SUFFIX:+ — 스토어 판}"
"$RUSTUP" target list --installed | grep -qx "$WIN_TARGET" || "$RUSTUP" target add "$WIN_TARGET"
LLD="$SYSROOT/lib/rustlib/$HOST/bin/rust-lld"
[ -x "$LLD" ] || { echo "rust-lld 가 없습니다: $LLD" >&2; exit 1; }
command -v zstd >/dev/null || { echo "zstd 가 필요합니다(brew install zstd)" >&2; exit 1; }
command -v cmake >/dev/null || { echo "cmake 가 필요합니다(brew install cmake)" >&2; exit 1; }
[ -x "$LLVM_BIN/clang" ] || { echo "LLVM clang 이 필요합니다(brew install llvm): $LLVM_BIN/clang" >&2; exit 1; }

sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
sum=""
for p in "${MSYS2_PKGS[@]}"; do sum+="${p#* }"; done
LIB="$CARGO_TARGET_DIR/mingw-clang64-$(printf %s "$sum" | shasum -a 256 | cut -c1-12)"
if [ ! -f "$LIB/.ready" ]; then
  rm -rf "$LIB" && mkdir -p "$LIB" "$MSYS2_DL"
  for p in "${MSYS2_PKGS[@]}"; do
    f="${p% *}" want="${p#* }" dl="$MSYS2_DL/${p% *}"
    if [ ! -f "$dl" ] || [ "$(sha "$dl")" != "$want" ]; then
      echo "받기: $f"
      curl -fsSL -o "$dl.part" "$MSYS2_URL/${f//+/%2B}"
      got="$(sha "$dl.part")"
      [ "$got" = "$want" ] || { rm -f "$dl.part"; echo "sha256 가 다릅니다: $f ($got)" >&2; exit 1; }
      mv "$dl.part" "$dl"
    fi
    zstd -dcq "$dl" | tar -x -C "$LIB" -f - clang64
  done
  # libunwind·libc++·winpthread 는 정적으로(DLL 을 따로 들고 다니지 않게)
  rm -f "$LIB"/clang64/lib/{libunwind,libc++,libwinpthread,libpthread}.dll.a
  touch "$LIB/.ready"
fi

# C++(transcribe.cpp) 교차 컴파일러: clang 을 mingw 이름으로 감쌈(cmake-rs 가 gcc → windres 로 이름을 바꿔 찾음)
TC="$LIB/tc"
mkdir -p "$TC"
for t in gcc:clang g++:clang++; do
  printf '#!/bin/sh\nexec "%s/%s" --target=x86_64-w64-windows-gnu --sysroot="%s" -rtlib=compiler-rt -unwindlib=libunwind -stdlib=libc++ -fuse-ld=lld "$@"\n' \
    "$LLVM_BIN" "${t##*:}" "$LIB/clang64" > "$TC/x86_64-w64-mingw32-${t%%:*}"
done
printf '#!/bin/sh\nexec "%s/llvm-windres" --target=pe-x86-64 "$@"\n' "$LLVM_BIN" > "$TC/x86_64-w64-mingw32-windres"
chmod +x "$TC"/x86_64-w64-mingw32-*
{
  echo 'set(CMAKE_SYSTEM_NAME Windows)'
  echo 'set(CMAKE_SYSTEM_PROCESSOR AMD64)'
  echo "set(CMAKE_C_COMPILER \"$TC/x86_64-w64-mingw32-gcc\")"
  echo "set(CMAKE_CXX_COMPILER \"$TC/x86_64-w64-mingw32-g++\")"
  echo "set(CMAKE_AR \"$LLVM_BIN/llvm-ar\")"
  echo "set(CMAKE_RANLIB \"$LLVM_BIN/llvm-ranlib\")"
  echo "set(CMAKE_FIND_ROOT_PATH \"$LIB/clang64\")"
  echo 'set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)'
  echo 'set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)'
  echo 'set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)'
  echo 'set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)'
} > "$TC/toolchain.cmake"
# ggml 은 윈도우에서 정적 라이브러리 이름 앞의 lib 를 뺌(ggml.a) — rustc 는 libggml.a 를 찾으므로 되돌림
cp "$ROOT/scripts/ggml-prefix.cmake" "$TC/ggml-prefix.cmake"

# 오픈소스 라이선스 고지가 지금 의존성과 맞는지(다르면 node scripts/licenses.mjs 로 새로 만들어 커밋)
node "$ROOT/scripts/licenses.mjs" --check
# 만든 컴퓨터의 폴더 이름이 실행 파일에 남지 않게
MAP="-ffile-prefix-map=$HOME=~ -ffile-prefix-map=$ROOT=."
# --dependent-load-flag=0x800: 켤 때 필요한 윈도우 DLL 은 System32 에서만 찾음(exe 옆에 놓인 같은 이름의 파일을 올리지 않음)
(cd "$ROOT" && \
  PATH="$TC:$PATH" \
  CFLAGS_x86_64_pc_windows_gnullvm="$MAP" CXXFLAGS_x86_64_pc_windows_gnullvm="$MAP" \
  CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_gnullvm="$TC/toolchain.cmake" \
  CC_x86_64_pc_windows_gnullvm="$TC/x86_64-w64-mingw32-gcc" \
  CXX_x86_64_pc_windows_gnullvm="$TC/x86_64-w64-mingw32-g++" \
  AR_x86_64_pc_windows_gnullvm="$LLVM_BIN/llvm-ar" \
  TRANSCRIBE_CMAKE_ARGS="-DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_AVX2=ON -DGGML_FMA=ON -DGGML_F16C=ON -DGGML_BMI2=ON -DCMAKE_PROJECT_INCLUDE=$TC/ggml-prefix.cmake" \
  CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$LLD" \
  CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$ROOT=. -L native=$LIB/clang64/lib -C link-self-contained=yes -C link-arg=-lc++ -C link-arg=-lc++abi -C link-arg=--dependent-load-flag=0x800" \
  "$CARGO" build --release --locked --target "$WIN_TARGET" ${FEATURES[@]+"${FEATURES[@]}"})

mkdir -p "$ROOT/dist"
EXE="$ROOT/dist/iconpet-win-x64$SUFFIX.exe"
cp "$CARGO_TARGET_DIR/$WIN_TARGET/release/$NAME.exe" "$EXE.tmp.$$"
mv -f "$EXE.tmp.$$" "$EXE"
echo "→ $EXE ($(wc -c < "$EXE" | tr -d ' ') 바이트) sha256 $(sha "$EXE")"

# 정적 확인: 가져오는 DLL 목록 — WebView2Loader.dll 이 없어야 함
if xcrun -f llvm-objdump >/dev/null 2>&1; then
  dlls="$(xcrun llvm-objdump -p "$EXE" | sed -n 's/^ *DLL Name: //p' | sort -u | tr '\n' ' ')"
  echo "가져오는 DLL: $dlls"
  case "$dlls" in *WebView2Loader*) echo "WebView2Loader.dll 을 가져옵니다 — 정적 로더 묶기 실패" >&2; exit 1 ;; esac
fi

if [ $clean = 1 ]; then
  rm -rf "$CARGO_TARGET_DIR/$WIN_TARGET" "$LIB"
  echo "빌드 중간물 지움"
fi
