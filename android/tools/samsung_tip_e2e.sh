#!/bin/bash
# 0.4.7 삼성 '두 번 눌러 화면 끄기' 안내 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) · 폴드5 접은 화면 크기. 에뮬레이터는 삼성이 아니라 시험용 값("samsung:1")을 앱 설정에 넣어 봄.
#   bash android/tools/samsung_tip_e2e.sh <결과 폴더> <apk>
set -uo pipefail

OUTROOT=${1:?결과 폴더}
APK=${2:?apk}
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=35
PORT=5592
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r')
SIZE=904x2316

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
  pkill -9 -f "emulator.*-avd f$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*f$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# 시험 사진(세로 띠 여섯)
python3 - "$WORK/photo.ppm" <<'EOF'
import sys
W, H = 1500, 1000
bands = [(46, 94, 170), (60, 140, 110), (220, 170, 60), (200, 90, 80), (120, 80, 160), (40, 150, 170)]
row = bytearray()
for x in range(W):
    row += bytes(bands[x * len(bands) // W])
with open(sys.argv[1], "wb") as f:
    f.write(b"P6 %d %d 255\n" % (W, H))
    for y in range(H):
        f.write(row)
EOF
sips -s format jpeg "$WORK/photo.ppm" --out "$WORK/home_test.jpg" > /dev/null 2>&1 || { echo "시험 사진 못 만듦"; exit 1; }

A=$ANDROID_AVD_HOME/f$API.avd
mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/f$API.ini"
cat > "$A/config.ini" <<EOF
AvdId=f$API
avd.ini.displayname=f$API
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
nohup emulator -avd f$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
  -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
EMU=$!
for i in $(seq 1 200); do
  [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break
  sleep 3
done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
sh svc wifi disable; sh svc data disable
sh settings put system screen_off_timeout 1800000
sh input keyevent KEYCODE_WAKEUP
sh wm dismiss-keyguard
sleep 6

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
# 앞 화면 이름 확인(pipefail 에서 '| grep -q' 는 앞 명령이 SIGPIPE 로 끝나 늘 실패로 나옴 — 글로 받아 견줌)
is_top() { local t; t=$(top); [[ "$t" == *"$1"* ]]; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
find_bounds() {
  dump_ui | tr '>' '\n' | grep -E "(text|content-desc)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'
}
tap_text() { local b; b=$(find_bounds "$1"); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
# 글자 그대로(안내 글 속 같은 말을 집지 않게) — 나올 때까지 몇 번 봄
exact_bounds() {
  local b k
  for k in 1 2 3 4 5 6; do
    b=$(dump_ui | tr '>' '\n' | grep -E "(text|content-desc)=\"$1\"" | grep -o 'bounds="[^"]*"' | head -1 \
      | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
    [ -n "$b" ] && { echo "$b"; return 0; }
    sleep 1
  done
  return 1
}
tap_exact() { local b; b=$(exact_bounds "$1") || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
data() { sh cat "/data/data/$PKG/$1" 2>/dev/null; }
ys() { dump_ui | tr '>' '\n' | grep -E "text=\"($1)\"" | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[[0-9]+,([0-9]+)\].*/\1/'; }

{
  echo "# 0.4.7 삼성 안내 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
adb push "$WORK/home_test.jpg" /sdcard/Pictures/home_test.jpg > /dev/null
sh am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/home_test.jpg > /dev/null
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
if ! is_top "$NS.MainActivity"; then
  b=$(find_bounds "home_test|Photo taken|Image|사진 촬영|이미지")
  if [ -n "$b" ]; then set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); else sh input tap 200 600; fi
  sleep 5
fi
is_top "$NS.MainActivity" || { sh input keyevent KEYCODE_BACK; sleep 2; }
for k in $(seq 1 20); do [ "$(sh ls /data/data/$PKG/files/packs 2>/dev/null | grep -c '^b-')" -ge 3 ] && break; sleep 1; done

tip() { dump_ui | grep -cE '두 번 눌러 화면 끄기|Double tap to turn off screen' || true; }
bottom() { for i in 1 2 3; do sh input swipe 450 1900 450 500 200; done; sleep 1; }

# 1) 설정 값이 없으면(에뮬레이터는 구글 폰) 안 보임
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; bottom
[ "$(tip)" = 0 ] && ok "삼성 아님·값 없음 → 안 보임" "안내 0" || no "삼성 아님·값 없음 → 안 보임" "안내 있음"

# 2) 삼성 + 켜짐(시험 값) → 보임
U=$(sh stat -c %u /data/data/$PKG/files)
setval() { sh am force-stop $PKG
  printf "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n%s</map>\n" "$1" > "$WORK/st.xml"
  adb push "$WORK/st.xml" /data/data/$PKG/shared_prefs/samsungtip.xml > /dev/null
  sh chown $U:$U /data/data/$PKG/shared_prefs/samsungtip.xml; sh chmod 660 /data/data/$PKG/shared_prefs/samsungtip.xml
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; bottom; }
setval '    <string name="test">samsung:,1,</string>\n'
[ "$(tip)" -ge 1 ] && ok "삼성 + 켜짐 → 안내 보임" "안내 글 있음" || no "삼성 + 켜짐 → 안내 보임" "안내 없음"
shot S1_card 1
YU=$(ys "업데이트|Update"); YC=$(dump_ui | tr '>' '\n' | grep -E 'text="(홈 화면에서 펫을|On the home screen)' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[[0-9]+,([0-9]+)\].*/\1/')
[ -n "$YU" ] && [ -n "$YC" ] && [ "$YC" -lt "$YU" ] && ok "안내는 업데이트 위(업데이트가 맨 아래)" "안내 $YC < 업데이트 $YU" || no "안내 자리" "안내 $YC · 업데이트 $YU"

# 3) 삼성 + 꺼짐 → 안 보임 / 읽기 실패(값 없음) → 안 보임
setval '    <string name="test">samsung:0,0,0</string>\n'
[ "$(tip)" = 0 ] && ok "삼성 + 꺼짐 → 안 보임" "안내 0" || no "삼성 + 꺼짐" "안내 있음"
setval '    <string name="test">samsung:,,</string>\n'
[ "$(tip)" = 0 ] && ok "삼성 + 읽기 실패 → 안 보임" "안내 0" || no "삼성 + 읽기 실패" "안내 있음"

# 4) [그 설정 열기] → 설정 앱이 열림
setval '    <string name="test">samsung:1,,</string>\n'
tap_exact "(바로 끄러 가기|Go turn it off)" ; sleep 3
T=$(top); shot S2_after_open 1
[[ "$T" == *settings* || "$T" == *Settings* ]] && ok "[그 설정 열기] → 설정 앱" "앞 화면 $T" || no "[그 설정 열기]" "앞 화면 $T"
sh input keyevent KEYCODE_BACK; sleep 2

# 5) [닫기] → 사라지고 다시 안 보임
is_top "$NS.MainActivity" || sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2; bottom
tap_exact "(닫기|Dismiss)"; sleep 2
[ "$(tip)" = 0 ] && ok "[닫기] → 사라짐" "안내 0" || no "[닫기]" "안내 남음"
sh am force-stop $PKG; sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; bottom
[ "$(tip)" = 0 ] && ok "다시 열어도 안 보임" "안내 0" || no "다시 열어도" "안내 보임"

say; say "$([ $fail = 0 ] && echo '모두 됨' || echo '안 된 것 있음')"
exit $fail
