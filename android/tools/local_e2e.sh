#!/bin/bash
# 에뮬레이터 시험(emulator_e2e.sh)을 맥(arm64)에서 창 없이 돌림.
# 맥 빌드 side 판은 kr.co.vaccorp.mypet.mac('아이콘펫 M', 디버그 키) — 폰의 CI 판(시험판 키)과 나란히 깔리고, 맥 판끼리는 같은 키라 덮어 깔림.
# 쓰는 법(저장소 맨 위에서):
#   (cd android && gradle :app:assembleSideRelease)          # side apk 먼저
#   bash android/tools/local_e2e.sh <결과 폴더> 33 34          # API 하나씩 차례로, 결과는 <결과 폴더>/local<API>/
# - 에뮬레이터는 -no-window(화면 없음) · 904×2316 · 420dpi · 램 3GB, 망은 emulator_e2e.sh 가 켜자마자 끔. 끝나면 끔.
# - 처음엔 sdkmanager 로 emulator 와 system-images;android-<API>;default;arm64-v8a 를 받음(33 약 4.2GB · 34 약 1.6GB).
#   지우기: sdkmanager --sdk_root="$ANDROID_HOME" --uninstall emulator "system-images;android-33;default;arm64-v8a" "system-images;android-34;default;arm64-v8a"
#   AVD·시험 묶음은 <결과 폴더>/.work 에 — 끝나면 rm -rf "<결과 폴더>/.work"
set -u
OUTROOT=${1:?결과 폴더를 주세요}; shift
[ $# -gt 0 ] || set -- 33 34
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
APK=$REPO/android/app/build/outputs/apk/side/release/app-side-release.apk
[ -f "$APK" ] || { echo "side apk 없음: $APK"; exit 1; }
SDKM=$(command -v sdkmanager || ls "$SDK"/cmdline-tools/*/bin/sdkmanager 2>/dev/null | sort -V | tail -1)
[ -n "$SDKM" ] || { echo "sdkmanager 없음(brew install --cask android-commandlinetools)"; exit 1; }
mkdir -p "$OUTROOT"; OUTROOT=$(cd "$OUTROOT" && pwd)
WORK=$OUTROOT/.work
export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
export ANDROID_USER_HOME=$WORK/andhome ANDROID_EMULATOR_HOME=$WORK/andhome ANDROID_AVD_HOME=$WORK/andhome/avd
export PATH="$SDK/platform-tools:$SDK/emulator:$PATH"
mkdir -p "$ANDROID_AVD_HOME"

# 시험 묶음(CI 와 같음: 루키·냥키·멍키 → 규격 v1 zip, 판다·호랑이 3D 시험 묶음)
if [ ! -f "$WORK/packs/rooki.zip" ]; then
  mkdir -p "$WORK/packs"
  for c in rooki:루키 nyangky:냥키 mungky:멍키; do
    bash "$REPO/android/tools/make_test_pack.sh" "$REPO/assets/characters/${c%%:*}" "${c##*:}" "$WORK/packs/${c%%:*}.zip" > "$WORK/packs.log" 2>&1 || { echo "시험 묶음 실패(${c%%:*}) — $WORK/packs.log"; exit 1; }
  done
  cp "$REPO"/android/tools/testpacks/*.zip "$WORK/packs/"
fi
yes | "$SDKM" --sdk_root="$SDK" --licenses > /dev/null 2>&1 || true

rc_all=0
for API in "$@"; do
  OUT=$OUTROOT/local$API; rm -rf "$OUT"; mkdir -p "$OUT"
  echo "== API $API 시작 $(date '+%H:%M:%S')"
  "$SDKM" --sdk_root="$SDK" --install "emulator" "system-images;android-$API;default;arm64-v8a" > "$OUT/sdk_install.log" 2>&1
  A=$ANDROID_AVD_HOME/t$API.avd; rm -rf "$A"; mkdir -p "$A"
  printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/t$API.ini"
  cat > "$A/config.ini" <<EOF
AvdId=t$API
avd.ini.displayname=t$API
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
tag.display=Default Android System Image
hw.lcd.width=904
hw.lcd.height=2316
hw.lcd.density=420
hw.ramSize=3072
disk.dataPartition.size=4G
hw.keyboard=yes
hw.accelerometer=yes
hw.gyroscope=yes
hw.sensors.orientation=yes
hw.sensors.proximity=yes
hw.sensors.magnetic_field=yes
hw.battery=yes
hw.gpu.enabled=yes
hw.gpu.mode=swiftshader_indirect
hw.mainKeys=no
hw.initialOrientation=portrait
hw.camera.back=none
hw.camera.front=none
hw.audioInput=no
showDeviceFrame=no
EOF
  PORT=5580
  export ANDROID_SERIAL=emulator-$PORT
  adb start-server < /dev/null > /dev/null 2>&1
  nohup emulator -avd t$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
    -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
  timeout 600 adb wait-for-device
  for i in $(seq 1 200); do
    [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break
    sleep 3
  done
  adb shell wm size; adb shell wm density
  adb shell settings put global window_animation_scale 0
  adb shell settings put global transition_animation_scale 0
  adb shell settings put global animator_duration_scale 0
  sleep 20
  bash "$REPO/android/tools/emulator_e2e.sh" "$APK" "$WORK/packs" "$OUT" > "$OUT/run.log" 2>&1
  rc=$?; [ $rc -eq 0 ] || rc_all=$rc
  echo "API $API 끝 rc=$rc $(date '+%H:%M:%S') — 안 된 줄: $(cat "$OUT"/*.md 2>/dev/null | grep -c '안 됨')"
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 5
  pkill -9 -f "emulator.*-avd t$API" || true
  pkill -9 -f "qemu-system.*t$API" || true
done
adb kill-server < /dev/null > /dev/null 2>&1 || true
echo "모두 끝 $(date '+%H:%M:%S')"
exit $rc_all
