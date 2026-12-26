#!/bin/bash
# 0.4.5 갤러리에서 가져오기 + 사이트 넘김(iconpet://pet/<id>) 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) 한 대 · 폴드5 접은 화면 크기(904×2316, 420dpi). 끝나면 끔.
# 이 시험만 망을 켬 — 실제 갤러리(iconpet.co.kr/app/gallery, 앱용 읽기 전용 길·로그인 없음)에서 판다를 받아 봄.
#
#   bash android/tools/link_e2e.sh <결과 폴더> <apk>
#
# 장면: 펫 더하기에 앱 안 갤러리 칸(판다·호랑이)이 없고 [갤러리에서 가져오기] 한 단추 · adb 로 iconpet://pet/<판다 id> 를 보내면 앱이 열려
#   받아서 packs/g<id> 에 넣고 펫으로 더함 + 큰 모습 시트 '✓ 폰에 있음' · 같은 주소를 또 보내면 펫이 둘이 되지 않음 · 모르는 id 는 한 줄 안내(앱 안 멈춤).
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
  echo "# 0.4.5 갤러리에서 가져오기·사이트 넘김 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
is_top "$NS.MainActivity" || { sh input keyevent KEYCODE_BACK; sleep 2; }
is_top "$NS.MainActivity" || { sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; }
for k in $(seq 1 20); do [ "$(sh ls /data/data/$PKG/files/packs 2>/dev/null | grep -c '^b-')" -ge 3 ] && break; sleep 1; done
P=/data/data/$PKG/files/packs
sh cmd locale set-app-locales $PKG --locales ko-KR; sleep 2
sh am force-stop $PKG; sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3

# ---- 펫 더하기: 갤러리 칸 없음 · [갤러리에서 가져오기] 한 단추
tap_exact "\+ 펫 더하기"
exact_bounds "복댕이" 30 > /dev/null
sleep 2
shot L1_add_pet 1
UI=$(dump_ui)
echo "$UI" | grep -q 'text="갤러리에서 가져오기"' && ok "[갤러리에서 가져오기] 단추" "펫 더하기 화면에 있음" || no "갤러리 단추" "없음"
if echo "$UI" | grep -q 'text="판다"\|text="호랑이"'; then no "앱 안 갤러리 칸 뺌" "판다·호랑이 칸이 아직 있음"; else ok "앱 안 갤러리 칸 뺌" "판다·호랑이 칸 없음"; fi
echo "$UI" | grep -q 'text="아이콘펫 공식 펫"' && ok "공식 펫 격자 그대로" "'아이콘펫 공식 펫' 제목 있음" || no "공식 펫 격자" "제목 없음"
# 단추를 누르면 우리 펫 페이지를 엶(에뮬레이터에 브라우저가 없으면 한 줄 안내 — 앱은 그대로)
tap_exact "갤러리에서 가져오기"; sleep 3
TOP=$(top)
if is_top "$NS.PetPickActivity"; then
  NB=$(dump_ui | grep -oE 'text="열 브라우저가 없어요"' | head -1)
  [ -n "$NB" ] && ok "단추 누름(브라우저 없는 에뮬레이터)" "$NB · 앱 안 멈춤" || no "단추 누름" "화면이 그대로인데 안내도 없음"
else ok "단추 누르면 브라우저로" "앞 화면 $TOP"; fi
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2

# ---- 사이트 넘김: adb 로 iconpet://pet/<판다> (인텐트 필터로 찾음 — 컴포넌트 이름 안 줌)
sh am start -W -a android.intent.action.VIEW -d "iconpet://pet/$PANDA" > "$WORK/start.txt" 2>&1
# 브라우저가 아닌 곳(adb)이 보낸 것이라 넣기 전에 물음
tap_exact "넣기" && ok "다른 앱이 보낸 펫은 물음" "[넣기]를 눌러야 받음" || no "다른 앱이 보낸 펫은 물음" "묻는 창 없음"
sleep 3; adb exec-out screencap -p > "$OUT/L2_downloading.png"
SEEN=""; T0=$(date +%s)
for k in $(seq 1 90); do
  PX=$(data shared_prefs/pet.xml)
  echo "$PX" | grep -q "g$PANDA" && break
  [ -z "$SEEN" ] && SEEN=$(dump_ui | grep -oE 'text="(받는 중|받기 시작|넣는 중)[^"]*"' | head -1)
  sleep 1
done
T1=$(date +%s)
sleep 3
shot L3_landed 1
APPJ=$(sh cat $P/g$PANDA/app.json 2>/dev/null)
NM=$(echo "$APPJ" | grep -o '"file"' | wc -l | tr -d ' ')
PX=$(data shared_prefs/pet.xml)
if echo "$APPJ" | grep -q '"name":"판다"' && echo "$PX" | grep -q "g$PANDA"; then
  ok "iconpet://pet/$PANDA 로 판다가 들어옴" "$((T1 - T0))초 · packs/g$PANDA 동작 ${NM}개 · 펫 칸에 g$PANDA"
else no "넘김으로 판다 받기" "app.json $(echo "$APPJ" | head -c 80) · pet.xml $(echo "$PX" | grep -oE 'g[a-z0-9]+|b-[a-z]+' | tr '\n' ' ')"; fi
[ -n "$SEEN" ] && ok "받는 중 표시" "$SEEN (L2_downloading.png)" || note "받는 중 표시" "글을 못 잡음 — L2_downloading.png 로 봄"
UI=$(dump_ui)
HAVE=$(echo "$UI" | grep -oE 'text="✓ 폰에 있음[^"]*"' | head -1)
echo "$UI" | grep -q 'text="판다"' && [ -n "$HAVE" ] && ok "큰 모습 시트" "판다 · $HAVE" || no "큰 모습 시트" "'$HAVE'"
sh ls /data/data/$PKG/cache | grep -q '^gallery-' && no "받은 zip 지움" "cache 에 남음" || ok "받은 zip 지움" "cache 에 gallery-*.zip 없음"
tap_exact "확인"; sleep 2

# ---- 같은 주소를 또 보냄: 펫이 둘이 되지 않음 · 받지 않음
C1=$(echo "$(data shared_prefs/pet.xml)" | grep -o "g$PANDA" | wc -l | tr -d ' ')
sh am start -W -a android.intent.action.VIEW -d "iconpet://pet/$PANDA" > /dev/null 2>&1; tap_exact "넣기"
sleep 6
shot L4_again 1
C2=$(echo "$(data shared_prefs/pet.xml)" | grep -o "g$PANDA" | wc -l | tr -d ' ')
UI=$(dump_ui)
HAVE=$(echo "$UI" | grep -oE 'text="✓ 폰에 있음[^"]*"' | head -1)
[ "$C1" = "$C2" ] && [ -n "$HAVE" ] && ok "또 보내면 '폰에 있음'(펫 안 늘어남)" "pet.xml 의 g$PANDA $C1 → $C2 · $HAVE" || no "또 보냄" "$C1 → $C2 · '$HAVE'"
sh input keyevent KEYCODE_BACK; sleep 1

# ---- 모르는 id · 이상한 주소: 한 줄 안내, 앱 안 멈춤
sh am start -W -a android.intent.action.VIEW -d "iconpet://pet/nopetnope999" > /dev/null 2>&1; tap_exact "넣기"
MSG=""
for k in $(seq 1 20); do MSG=$(dump_ui | grep -oE 'text="갤러리에 없는 펫이에요[^"]*"' | head -1); [ -n "$MSG" ] && break; sleep 1; done
shot L5_unknown 1
is_top "$NS.PetPickActivity" && [ -n "$MSG" ] && ok "모르는 id 는 한 줄 안내" "$MSG · 앱 그대로" || no "모르는 id" "'$MSG' · 앞 화면 $(top)"
sh input keyevent KEYCODE_BACK; sleep 1
sh am start -W -a android.intent.action.VIEW -d "iconpet://pet/..%2Fetc" > /dev/null 2>&1; sleep 3
is_top "$NS.PetPickActivity" && ok "이상한 주소도 안 멈춤" "앞 화면 $(top)" || note "이상한 주소" "앞 화면 $(top)"
ADD=$(adb logcat -d -s AndroidRuntime:E < /dev/null | grep -c "kr.co.vaccorp.mypet" || true)
[ "$ADD" = 0 ] && ok "앱 오류 없음" "AndroidRuntime 오류 0" || no "앱 오류" "$ADD 줄"

say ""
[ $fail = 0 ] && say "**모두 됨**" || say "**안 된 것 있음**"
exit $fail
