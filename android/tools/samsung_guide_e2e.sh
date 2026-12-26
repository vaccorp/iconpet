#!/bin/bash
# 0.4.8 삼성 설정 안내 띠 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) · 폴드5 접은 화면 크기. 에뮬레이터는 삼성이 아니라 제조사만 "samsung" 으로 바꾸고(앱 시험 값) 설정 값은 실제 설정 DB(adb settings put)로 켜고 끔.
#   bash android/tools/samsung_guide_e2e.sh <결과 폴더> <apk>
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
  echo "# 0.4.8 삼성 안내 띠 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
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

U=$(sh stat -c %u /data/data/$PKG/files)
setval() { sh am force-stop $PKG
  printf "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n%s</map>\n" "$1" > "$WORK/st.xml"
  adb push "$WORK/st.xml" /data/data/$PKG/shared_prefs/samsungtip.xml > /dev/null
  sh chown $U:$U /data/data/$PKG/shared_prefs/samsungtip.xml; sh chmod 660 /data/data/$PKG/shared_prefs/samsungtip.xml
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; bottom; }
band() { dump_ui | grep -cE "Tap 'Advanced features'|Tap 'Motions and gestures'|Turn off 'Double tap|유용한 기능'을 눌러요|모션 및 제스처'를 눌러요|화면 끄기'를 꺼요" || true; }
KEY=double_tab_to_sleep

# ---- A) 다른 앱 위 그리기 권한이 있을 때: 설정 위 안내 띠 → 값 끔 → 다 됐어요 → 앱으로 돌아옴
sh appops set $PKG SYSTEM_ALERT_WINDOW allow; note "다른 앱 위 그리기(appops)" "$(sh appops get $PKG SYSTEM_ALERT_WINDOW)"
sh settings put system $KEY 1
setval '    <string name="test">samsung:db</string>\n'
[ "$(tip)" -ge 1 ] && ok "켜짐 → 앱 카드 보임" "안내 글 있음" || no "켜짐 → 앱 카드" "없음"
dump_ui | grep -qE '바로 끄러 가기|Go turn it off' && ok "카드 단추 [바로 끄러 가기]" "있음" || no "카드 단추" "없음"
NOTE_RE="Tap 'Advanced features'|Tap 'Motions and gestures'|Turn off 'Double tap|유용한 기능'을 눌러요|모션 및 제스처'를 눌러요|화면 끄기'를 꺼요"
notes() { sh dumpsys notification --noredact | grep -cE "$NOTE_RE" || true; }
tap_exact "(바로 끄러 가기|Go turn it off)"; sleep 2
T=$(top); shot G1_band 0
[[ "$T" == *settings* || "$T" == *Settings* ]] && ok "설정 화면이 열림" "앞 화면 $T" || no "설정 화면이 열림" "앞 화면 $T"
[ "$(notes)" -ge 1 ] && ok "설정 위에 지금 할 한 단계 안내(알림)" "알림 글 $(notes)" || no "설정 위 안내" "알림 글 없음"
HID=$(sh dumpsys window windows | grep -c "mForceHideNonSystemOverlayWindow=true" || true)
note "다른 앱 위 띠 창" "띄움($(sh dumpsys window windows | grep -c 'ty=APPLICATION_OVERLAY')개) · 설정 앱이 가림($HID) — 앱 화면 위에선 보임"
# 30초 넘게 변화 없음 → 띠는 작게 접힘(로그)
sleep 31
adb logcat -d -s mypet:D < /dev/null | grep -q "설정 안내 접힘" && ok "30초 뒤 띠가 작게 접힘" "로그 '설정 안내 접힘'" || no "접힘" "로그 없음"
# 설정 값이 꺼짐 → 다 됐어요 ✓ → 띠 없어짐 · 앱으로 돌아옴
sh settings put system $KEY 0
sleep 1; shot G2_done 0
sleep 5
is_top "$NS.MainActivity" && ok "아이콘펫 앱으로 돌아옴" "앞 화면 $(top)" || no "앱으로 돌아옴" "앞 화면 $(top)"
adb logcat -d -s mypet:D < /dev/null | grep -q "설정 안내 끝: 꺼짐" && ok "값이 꺼지는 순간을 알아챔" "로그 '설정 안내 끝'" || no "꺼짐 알아챔" "로그 없음"
[ "$(notes)" = 0 ] && ! dump_ui | grep -qE '다 됐어요|All done' && ok "띠·알림이 없어짐" "알림 글 0" || no "띠·알림이 없어짐" "남음"
bottom; [ "$(tip)" = 0 ] && ok "설정이 꺼지니 앱 카드도 사라짐" "안내 0" || no "앱 카드 사라짐" "남음"

# ---- B) 알림 [닫기] → 안내(띠·알림·지켜보기) 거둠
sh settings put system $KEY 1
setval '    <string name="test">samsung:db</string>\n'
tap_exact "(바로 끄러 가기|Go turn it off)"; sleep 2
sh cmd statusbar expand-notifications; sleep 2
tap_exact "(닫기|Close)"; sleep 2
sh cmd statusbar collapse; sleep 1
[ "$(notes)" = 0 ] && ok "알림 [닫기] → 안내 거둠" "알림 글 0" || no "알림 [닫기]" "알림 글 $(notes)"
sh am force-stop com.android.settings

# ---- C) 다른 앱 위 그리기 권한이 없으면 같은 글을 알림으로
sh appops set $PKG SYSTEM_ALERT_WINDOW deny
sh settings put system $KEY 1
setval '    <string name="test">samsung:db</string>\n'
tap_exact "(바로 끄러 가기|Go turn it off)"; sleep 4
N=$(sh dumpsys notification --noredact | grep -cE "Tap 'Advanced features'|Tap 'Motions and gestures'|Turn off 'Double tap|유용한 기능'을 눌러요" || true)
[ "$N" -ge 1 ] && ok "권한 없으면 알림으로 안내" "알림 글 $N" || no "권한 없으면 알림" "알림 없음"
sh settings put system $KEY 0; sleep 4
N=$(sh dumpsys notification --noredact | grep -cE "Tap 'Advanced features'|Turn off 'Double tap|유용한 기능'을 눌러요" || true)
[ "$N" = 0 ] && ok "꺼지면 알림도 거둠" "알림 0" || no "꺼지면 알림도 거둠" "알림 $N"
sh settings delete system $KEY > /dev/null 2>&1 || true

say; say "$([ $fail = 0 ] && echo '모두 됨' || echo '안 된 것 있음')"
exit $fail
