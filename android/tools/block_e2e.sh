#!/bin/bash
# 0.4.9 홈 배경 가상 블록 사진(창 없는 에뮬레이터).
# 0.4.10: 블록은 바닥에서 떠 있는 유리 상자, 가로 구역마다 하나. QUICK=1 이면 b1·b2·b3 만(2분 기다림·다닐 자리 화면 건너뜀).
# 쓰는 법: block_e2e.sh <side apk> <결과 폴더> [API=35]. 폰 화면 1080×2400. 망 끔, 끝나면 에뮬레이터를 끔(AVD 는 결과 폴더/.avd — 끝나면 지움).
# 장면: 블록 놓인 홈(b1) · 블록 위 펫(b2) · 부수는 순간(b3_*, 연달아 찍음) · 1~2분 뒤 다른 자리에 생김(b4) · 다닐 자리 화면 [블록 놓기](c1) · 끄면 블록 없음(c2)
set -u
APK=$1; OUT=$2; API=${3:-35}
NS=kr.co.vaccorp.mypet
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export ANDROID_USER_HOME=$OUT/.avd ANDROID_EMULATOR_HOME=$OUT/.avd ANDROID_AVD_HOME=$OUT/.avd/avd
export PATH="$SDK/platform-tools:$SDK/emulator:$PATH"
mkdir -p "$ANDROID_AVD_HOME"
A=$ANDROID_AVD_HOME/b$API.avd; mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/b$API.ini"
cat > "$A/config.ini" <<EOC
AvdId=b$API
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
hw.lcd.width=1080
hw.lcd.height=2400
hw.lcd.density=420
hw.ramSize=3072
disk.dataPartition.size=4G
hw.gpu.enabled=yes
hw.gpu.mode=swiftshader_indirect
hw.mainKeys=no
hw.initialOrientation=portrait
hw.camera.back=none
hw.camera.front=none
hw.audioInput=no
hw.accelerometer=yes
showDeviceFrame=no
EOC
PORT=5586
export ANDROID_SERIAL=emulator-$PORT
adb start-server < /dev/null > /dev/null 2>&1
nohup emulator -avd b$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
EMU=$!
cleanup() {
  adb emu kill < /dev/null > /dev/null 2>&1; sleep 4
  kill -9 "$EMU" 2>/dev/null; pkill -9 -f "qemu-system.*b$API" 2>/dev/null
  adb kill-server < /dev/null > /dev/null 2>&1
  rm -rf "$OUT/.avd"
}
trap cleanup EXIT
timeout 600 adb wait-for-device
for i in $(seq 1 200); do [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break; sleep 3; done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
shot() { adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r'); PKG=${PKG:-$NS}
sh svc wifi disable; sh svc data disable
sh settings put system screen_off_timeout 1800000
sh settings put global window_animation_scale 0; sh settings put global transition_animation_scale 0
sh input keyevent KEYCODE_WAKEUP; sh wm dismiss-keyguard
adb install -r -g "$APK" > /dev/null || { echo "설치 실패"; exit 1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
bounds() { dump_ui | tr '>' '\n' | grep -iE "$1" | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'; }
tap_text() { local b; b=$(bounds "(text|content-desc)=\"[^\"]*($1)[^\"]*\""); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
# 앱을 한 번 열어 앱에 든 기본 펫을 넣고, 라이브 배경으로 걸기
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 8
if ! sh dumpsys activity activities | grep -m1 topResumedActivity | grep -q "$NS.MainActivity"; then sh input keyevent KEYCODE_BACK; sleep 2; fi
sh cmd wallpaper set-wallpaper-component $PKG/$NS.PetWall > /dev/null 2>&1 || true
if [ "$(sh dumpsys wallpaper | grep -c "$NS.PetWall")" = 0 ]; then
  tap_text "홈 배경에 적용|Put pets on home screen" || echo "[홈 배경에 적용] 단추 못 찾음"
  sleep 5; tap_text "Set wallpaper|SET WALLPAPER|배경화면 설정|Apply" || true
  sleep 3; tap_text 'Home screen"|홈 화면"' || true; sleep 4
fi
sh input keyevent KEYCODE_HOME; sleep 4
ws() { adb logcat -c; sh am broadcast -a $NS.WALL_TEST -p $PKG "$@" > /dev/null; sleep 0.7; adb logcat -d -s mypet:* | grep "배경 상태" | tail -1 | sed 's/.*배경 상태 //'; }
jq1() { python3 -c 'import json,sys; d=json.loads(sys.argv[1]); print(eval(sys.argv[2]))' "$1" "$2" 2>/dev/null; }
R=$OUT/result.md
echo "# 블록 사진 $(date '+%Y-%m-%d %H:%M') · $(basename "$APK")" > "$R"

S=$(ws --es do reload); echo "$S" > "$OUT/state_b1.json"
echo "- 배경 걸림 $(sh dumpsys wallpaper | grep -c "$NS.PetWall") · 다닐 자리 $(jq1 "$S" 'd["room"]') · 블록(칸,왼,위,변) $(jq1 "$S" '[(b["lv"], b["l"], b["t"], b["s"]) for b in d["blocks"]]')" | tee -a "$R"
sleep 2; shot b1_blocks

# 블록 위 펫: 가장 높은 블록에 세움(쉬기만 붙잡아 둠)
ws --es do hold --es act IDLE > /dev/null
HI=$(jq1 "$S" 'max(range(len(d["blocks"])), key=lambda i: d["blocks"][i]["lv"])'); HI=${HI:-0}
S=$(ws --es do perch --ei pet 0 --ei block "$HI"); echo "$S" > "$OUT/state_b2.json"
echo "- 블록 위: perch $(jq1 "$S" 'd["pets"][0]["perch"]') · 펫 발 y $(jq1 "$S" 'd["pets"][0]["y"]') · 블록 위 끝 $(jq1 "$S" "d['blocks'][$HI]['t']")" | tee -a "$R"
sleep 1.5; shot b2_perch

# 부수는 순간: 바닥 칸 블록 옆에 세워 바로 부수기 → 연달아 찍음
S=$(ws --es do smash --ei pet 0 --ei block 0)
for k in 1 2 3 4 5 6 7 8; do shot b3_smash_$k; done
S=$(ws); echo "$S" > "$OUT/state_b3.json"
echo "- 부순 뒤: 살아 있는 블록 $(jq1 "$S" 'sum(1 for b in d["blocks"] if b["alive"])')/$(jq1 "$S" 'len(d["blocks"])')" | tee -a "$R"
ws --es do hold --es act none > /dev/null
if [ "${QUICK:-0}" = 1 ]; then adb logcat -d -v epoch > "$OUT/logcat.txt" 2>/dev/null; exit 0; fi

# 1~2분 뒤 다른 자리에 생김
sleep 125
S=$(ws); echo "$S" > "$OUT/state_b4.json"
echo "- 2분 뒤: 살아 있는 블록 $(jq1 "$S" 'sum(1 for b in d["blocks"] if b["alive"])')/$(jq1 "$S" 'len(d["blocks"])') · $(jq1 "$S" '[(b["lv"], b["l"], b["t"]) for b in d["blocks"]]')" | tee -a "$R"
shot b4_back

# 다닐 자리 화면 [블록 놓기] → 끄면 홈에 블록 없음 → 다시 켬
sh am start -W -n $PKG/$NS.AreaActivity > /dev/null; sleep 4
sh input swipe 540 1900 540 700 400; sleep 1.5
shot c1_area_switch
sw_bounds() { dump_ui | tr '>' '\n' | grep -E 'class="android.widget.Switch"' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'; }
SW=$(dump_ui | tr '>' '\n' | grep -E 'class="android.widget.Switch"' | grep -o 'checked="[a-z]*"' | head -1)
echo "- 다닐 자리 화면: 블록 놓기 글 $(dump_ui | grep -c '블록 놓기') · 스위치 $SW" | tee -a "$R"
B=$(sw_bounds)
if [ -n "$B" ]; then set -- $B; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); fi
sleep 2; sh input keyevent KEYCODE_HOME; sleep 3
S=$(ws); echo "- 끈 뒤 홈: blocksOn $(jq1 "$S" 'd["blocksOn"]') · 블록 $(jq1 "$S" 'len(d["blocks"])')" | tee -a "$R"
shot c2_off
sh am start -W -n $PKG/$NS.AreaActivity > /dev/null; sleep 3
sh input swipe 540 1900 540 700 400; sleep 1.5
B=$(sw_bounds)
if [ -n "$B" ]; then set -- $B; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); fi
sleep 2; sh input keyevent KEYCODE_HOME; sleep 3
S=$(ws); echo "- 다시 켠 뒤: blocksOn $(jq1 "$S" 'd["blocksOn"]') · 블록 $(jq1 "$S" 'len(d["blocks"])') · 그리기 $(jq1 "$S" 'd["fs"]["line"]')" | tee -a "$R"
adb logcat -d -v epoch > "$OUT/logcat.txt" 2>/dev/null
