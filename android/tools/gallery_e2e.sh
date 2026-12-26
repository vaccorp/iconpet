#!/bin/bash
# 0.4.3 펫 더하기 "갤러리에서 받기" 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) 한 대 · 폴드5 접은 화면 크기(904×2316, 420dpi). 끝나면 끔.
# 이 시험만 망을 켬 — 실제 갤러리(iconpet.co.kr/app/gallery, 앱용 읽기 전용 길·로그인 없음)에서 판다를 받아 봄. 마지막 장면은 망을 끄고 안내 한 줄.
#
#   bash android/tools/gallery_e2e.sh <결과 폴더> <apk>
#
# 장면: 펫 더하기에 '폰에 있는 펫' 아래 '갤러리에서 받기'(판다·호랑이 — 이름·만든 이·출처·동작 수) · 판다를 누르면 받는 중 표시 →
#   packs/g<id> 에 넣고 펫으로 더함(첫 화면으로) · 다시 열면 판다 '✓ 폰에 있음' · 망을 끄면 그 칸에 안내 한 줄.
set -uo pipefail

OUTROOT=${1:?결과 폴더}
APK=${2:?apk}
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=35
PORT=5594
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r')
SIZE=904x2316
PANDA=upfdcf1cdv20

mkdir -p "$OUTROOT"
OUT=$(cd "$OUTROOT" && pwd)
WORK=$OUT/.work
rm -rf "$WORK"; mkdir -p "$WORK"
R=$OUT/result.md
fail=0

export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
export ANDROID_USER_HOME=$WORK/andhome ANDROID_EMULATOR_HOME=$WORK/andhome ANDROID_AVD_HOME=$WORK/andhome/avd
export PATH="$SDK/platform-tools:$SDK/emulator:$PATH"
export ANDROID_SERIAL=emulator-$PORT
mkdir -p "$ANDROID_AVD_HOME"

say() { echo "$*" | tee -a "$R"; }
ok() { say "| $1 | 됨 | $2 |"; }
no() { say "| $1 | **안 됨** | $2 |"; fail=1; }
note() { say "| $1 | 봄 | $2 |"; }

cleanup() {
  adb logcat -d -v epoch -s mypet:* > "$OUT/logcat.txt" 2>/dev/null || true
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 3
  if [ -n "${EMU:-}" ]; then pkill -9 -P "$EMU" 2>/dev/null || true; kill -9 "$EMU" 2>/dev/null || true; fi
  pkill -9 -f "emulator.*-avd g$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*g$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

A=$ANDROID_AVD_HOME/g$API.avd
mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/g$API.ini"
cat > "$A/config.ini" <<EOF
AvdId=g$API
avd.ini.displayname=g$API
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
hw.lcd.width=${SIZE%x*}
hw.lcd.height=${SIZE#*x}
hw.lcd.density=420
hw.ramSize=3072
disk.dataPartition.size=3G
hw.keyboard=no
hw.gpu.enabled=yes
hw.gpu.mode=swiftshader_indirect
hw.mainKeys=no
hw.initialOrientation=portrait
hw.camera.back=none
hw.camera.front=none
hw.audioInput=no
showDeviceFrame=no
EOF
echo "== 헤드리스 에뮬레이터 켜기 (-no-window) $(date '+%H:%M:%S')"
adb start-server < /dev/null > /dev/null 2>&1
nohup emulator -avd g$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
  -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
EMU=$!
for i in $(seq 1 200); do
  [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break
  sleep 3
done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
sh settings put system screen_off_timeout 1800000
sh input keyevent KEYCODE_WAKEUP
sh wm dismiss-keyguard
sleep 6

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
is_top() { local t; t=$(top); [[ "$t" == *"$1"* ]]; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
exact_bounds() {
  local b k
  for k in $(seq 1 "${2:-6}"); do
    b=$(dump_ui | tr '>' '\n' | grep -E "(text|content-desc)=\"$1\"" | grep -o 'bounds="[^"]*"' | tail -1 \
      | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
    [ -n "$b" ] && { echo "$b"; return 0; }
    sleep 1
  done
  return 1
}
tap_exact() { local b; b=$(exact_bounds "$1" "${2:-6}") || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
data() { sh cat "/data/data/$PKG/$1" 2>/dev/null; }
ys() { dump_ui | tr '>' '\n' | grep -E "text=\"($1)\"" | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[[0-9]+,([0-9]+)\].*/\1/'; }

{
  echo "# 0.4.3 갤러리에서 받기 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
# 처음 열기: 지금 배경을 못 읽으면 시스템 사진 고르기가 뜸 → 그만두고 첫 화면
is_top "$NS.MainActivity" || { sh input keyevent KEYCODE_BACK; sleep 2; }
is_top "$NS.MainActivity" || { sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; }
for k in $(seq 1 20); do [ "$(sh ls /data/data/$PKG/files/packs 2>/dev/null | grep -c '^b-')" -ge 3 ] && break; sleep 1; done
P=/data/data/$PKG/files/packs

# ---- 펫 더하기: 폰에 있는 펫 아래 갤러리에서 받기
tap_exact "\+ 펫 더하기"
exact_bounds "판다" 30 > /dev/null
shot G1_pick_gallery 2
UI=$(dump_ui)
YP=$(ys "폰에 있는 펫"); YG=$(ys "갤러리에서 받기"); YPA=$(ys "판다")
SUBS=$(echo "$UI" | tr '>' '\n' | grep -oE 'text="[^"]*동작 [0-9]+개"' | tr '\n' ' ')
[ -n "$YP" ] && [ -n "$YG" ] && [ -n "$YPA" ] && [ "$YP" -lt "$YG" ] && [ "$YG" -lt "$YPA" ] \
  && ok "'폰에 있는 펫' 아래 '갤러리에서 받기'" "제목 높이 $YP < $YG < 판다 $YPA" || no "갤러리 칸 자리" "폰 $YP · 갤러리 $YG · 판다 $YPA"
echo "$UI" | grep -q 'text="호랑이"' && echo "$SUBS" | grep -q '아이콘펫 · AI 생성으로 만들었어요 · 동작 28개' \
  && ok "갤러리 펫 이름·만든 이·출처·동작 수" "$SUBS" || no "갤러리 줄 글" "$SUBS"

# ---- 판다 받기: 받는 중 표시 → 넣고 더함
tap_exact "판다"
SEEN=""; T0=$(date +%s)
# 받는 동안 글이 자주 바뀌어 uiautomator 가 오래 기다릴 수 있음 — 사진을 먼저(3초 뒤) 찍고 글은 그다음
sleep 3; adb exec-out screencap -p > "$OUT/G2_downloading.png"
for k in $(seq 1 60); do
  is_top "$NS.MainActivity" && break
  [ -z "$SEEN" ] && SEEN=$(dump_ui | grep -oE 'text="(받는 중|받기 시작|넣는 중)[^"]*"' | head -1)
  sleep 1
done
T1=$(date +%s)
APPJ=$(sh cat $P/g$PANDA/app.json 2>/dev/null)
NM=$(echo "$APPJ" | grep -o '"file"' | wc -l | tr -d ' ')
PX=$(data shared_prefs/pet.xml)
if is_top "$NS.MainActivity" && echo "$APPJ" | grep -q '"name":"판다"' && echo "$PX" | grep -q "g$PANDA"; then
  ok "판다를 갤러리에서 받아 더함" "$((T1 - T0))초 · packs/g$PANDA 동작 ${NM}개 · 펫 칸에 g$PANDA · 첫 화면으로 돌아옴"
else no "판다 받아 더하기" "앞 화면 $(top) · app.json $(echo "$APPJ" | head -c 80) · pet.xml $(echo "$PX" | grep -oE 'g[a-z0-9]+|b-[a-z]+' | tr '\n' ' ')"; fi
[ -n "$SEEN" ] && ok "받는 중 표시" "$SEEN (G2_downloading.png)" || note "받는 중 표시" "글을 못 잡음(빨리 끝났거나 화면 갱신 중) — G2_downloading.png 로 봄"
sh ls /data/data/$PKG/cache | grep -q '^gallery-' && no "받은 zip 지움" "cache 에 남음" || ok "받은 zip 지움" "cache 에 gallery-*.zip 없음"
shot G3_first_after 1

# ---- 다시 열면 '✓ 폰에 있음' · 폰에 있는 펫에 '갤러리에서 받은 펫'
tap_exact "\+ 펫 더하기"
exact_bounds "호랑이" 30 > /dev/null
sleep 2
UI=$(dump_ui)
HAVE=$(echo "$UI" | grep -oE 'text="✓ 폰에 있음[^"]*"' | head -1)
SRC=$(echo "$UI" | grep -oE 'text="갤러리에서 받은 펫[^"]*"' | head -1)
[ -n "$HAVE" ] && [ -n "$SRC" ] && ok "다시 열면 '있음'" "$HAVE · 폰 목록 $SRC" || no "다시 열면 있음" "'$HAVE' · '$SRC'"
shot G4_pick_have 1
sh input keyevent KEYCODE_BACK; sleep 2

# ---- 망 끄면 그 칸에 안내 한 줄
sh svc wifi disable; sh svc data disable; sleep 4
tap_exact "\+ 펫 더하기"
MSG=""
for k in $(seq 1 25); do MSG=$(dump_ui | grep -oE 'text="갤러리를 못 불러왔어요[^"]*"' | head -1); [ -n "$MSG" ] && break; sleep 1; done
shot G5_offline 1
[ -n "$MSG" ] && ok "인터넷 없으면 안내 한 줄" "$MSG" || no "인터넷 없을 때 안내" "안내 없음"

say ""
[ $fail = 0 ] && say "**모두 됨**" || say "**안 된 것 있음**"
exit $fail
