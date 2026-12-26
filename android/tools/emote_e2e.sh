#!/bin/bash
# 0.4.6 감정 기호 사진(창 없는 에뮬레이터): 하트(love) · Zzz(sleep) · 눈물(sad) · 놀람(surprised) · 음표(cheer) 한 장씩.
# 쓰는 법: emote_e2e.sh <side apk> <결과 폴더> [API=35]. 끝나면 에뮬레이터를 끔(AVD 는 결과 폴더/.avd — 지워도 됨).
set -u
APK=$1; OUT=$2; API=${3:-35}
NS=kr.co.vaccorp.mypet
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export ANDROID_USER_HOME=$OUT/.avd ANDROID_EMULATOR_HOME=$OUT/.avd ANDROID_AVD_HOME=$OUT/.avd/avd
export PATH="$SDK/platform-tools:$SDK/emulator:$PATH"
mkdir -p "$ANDROID_AVD_HOME"
A=$ANDROID_AVD_HOME/t$API.avd; mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/t$API.ini"
cat > "$A/config.ini" <<EOC
AvdId=t$API
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
hw.lcd.width=904
hw.lcd.height=2316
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
showDeviceFrame=no
EOC
PORT=5584
export ANDROID_SERIAL=emulator-$PORT
adb start-server < /dev/null > /dev/null 2>&1
nohup emulator -avd t$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
cleanup() { adb emu kill < /dev/null > /dev/null 2>&1; sleep 4; pkill -9 -f "qemu-system.*t$API" 2>/dev/null; adb kill-server < /dev/null > /dev/null 2>&1; }
trap cleanup EXIT
timeout 600 adb wait-for-device
for i in $(seq 1 200); do [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break; sleep 3; done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
shot() { adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r'); PKG=${PKG:-$NS}
svc() { sh am start-foreground-service -n $PKG/$NS.PetService -a "$NS.$1" "${@:2}" > /dev/null; }
sh svc wifi disable; sh svc data disable
sh settings put global animator_duration_scale 1; sh settings put global window_animation_scale 0; sh settings put global transition_animation_scale 0
sh input keyevent KEYCODE_WAKEUP; sh wm dismiss-keyguard
adb install -r -g "$APK" > /dev/null || { echo "설치 실패"; exit 1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
tap_text() {
  local b; b=$(dump_ui | tr '>' '\n' | grep -iE "(text|content-desc)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
  [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 ))
}
# 앱을 한 번 열어 앱에 든 기본 펫을 넣고, 라이브 배경으로 걸기(시스템 확인 화면에서 '홈 화면')
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 8
shot a1_app
# 처음 열 때 사진 고르기가 먼저 뜨면 닫고 앱 화면으로
if ! sh dumpsys activity activities | grep -m1 topResumedActivity | grep -q "$NS.MainActivity"; then sh input keyevent KEYCODE_BACK; sleep 2; fi
tap_text "홈 배경에 적용|Put pets on home screen" || echo "[홈 배경에 적용] 단추 못 찾음"
sleep 5; shot w1_preview
tap_text "Set wallpaper|SET WALLPAPER|배경화면 설정|Apply" || echo "[배경화면 설정] 단추 못 찾음"
sleep 3; tap_text 'Home screen"|홈 화면"' || true
sleep 4
sh input keyevent KEYCODE_HOME; sleep 3
ws() { sh am broadcast -a $NS.WALL_TEST -p $PKG "$@" > /dev/null; }
ws --es do hold --es act IDLE
ws --es do place --ei pet 0 --ef fx 0.5
sleep 2
for r in love sleep sad surprised cheer; do
  ws --es do react --es react $r
  sleep 0.7; shot emote_$r
  sleep 3
done
adb logcat -d -s mypet:* 2>/dev/null | grep '배경 상태' | tail -1 | cut -c1-300 > "$OUT/state.txt"
sh dumpsys wallpaper | grep -c "$NS.PetWall" > "$OUT/wall_count.txt"
echo "배경으로 걸림: $(cat "$OUT/wall_count.txt")"
