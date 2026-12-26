#!/bin/bash
# 0.4.0·0.4.1 홈 배경(라이브 배경) 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15 = API 35, -no-window) 한 대 · 폴드 펼친 화면(1812×2176) → 접은 화면(904×2316). 망 끔, 끝나면 끔.
#
#   bash android/tools/wall_e2e.sh <결과 폴더> <0.4.0 apk>
#
# 장면: 새로 깔고 앱 열기(지금 배경 읽기 → 못 읽으면 사진 고르기) → [사진 바꾸기] 시스템 사진 고르기 → [홈 배경에 적용] 시스템 확인 →
#   홈: 사진 그대로·앱에 든 기본 펫 돌아다님 · 그리기 박자 · 누르기(감정 돌아가며·귀찮아함)·끌기·던지기 · 기울기 · 쪽 넘기기 ·
#   앱 열면 안 그림 · 떨림 · 말풍선(가운데·양 끝) · 기본 바닥 = 쪽 점 위(펼친·접은) · 다닐 자리 네모 · 접은 화면 크기 · 알람 · [펫 없이 이 사진만 걸기]
set -uo pipefail

OUTROOT=${1:?결과 폴더}
APK=${2:?0.4.0 apk}
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=35
PORT=5590
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r')
BIG=1812x2176
SMALL=904x2316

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
  adb logcat -d -v epoch > "$OUT/logcat.txt" 2>/dev/null || true
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 3
  if [ -n "${EMU:-}" ]; then pkill -9 -P "$EMU" 2>/dev/null || true; kill -9 "$EMU" 2>/dev/null || true; fi
  pkill -9 -f "emulator.*-avd w$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*w$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# ---- 시험 사진(가로 3000×2000, 세로 띠 여섯 — 자르기·흐르기가 눈에 보이게). 펫은 앱에 든 기본 펫(0.4.1)
python3 - "$WORK/photo.ppm" <<'EOF'
import sys
W, H = 3000, 2000
bands = [(46, 94, 170), (60, 140, 110), (220, 170, 60), (200, 90, 80), (120, 80, 160), (40, 150, 170)]
row = bytearray()
for x in range(W):
    r, g, b = bands[x * len(bands) // W]
    row += bytes((r, g, b))
with open(sys.argv[1], "wb") as f:
    f.write(b"P6 %d %d 255\n" % (W, H))
    for y in range(H):
        f.write(row)
EOF
sips -s format jpeg "$WORK/photo.ppm" --out "$WORK/home_test.jpg" > /dev/null 2>&1 || { echo "시험 사진 못 만듦"; exit 1; }

# ---- 헤드리스 에뮬레이터
A=$ANDROID_AVD_HOME/w$API.avd
mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/w$API.ini"
cat > "$A/config.ini" <<EOF
AvdId=w$API
avd.ini.displayname=w$API
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
hw.lcd.width=${BIG%x*}
hw.lcd.height=${BIG#*x}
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
hw.accelerometer=yes
hw.sensors.orientation=yes
showDeviceFrame=no
EOF
echo "== 헤드리스 에뮬레이터 켜기 (-no-window) $(date '+%H:%M:%S')"
adb start-server < /dev/null > /dev/null 2>&1
nohup emulator -avd w$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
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
sleep 8

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
find_bounds() {
  dump_ui | tr '>' '\n' | grep -iE "(text|content-desc)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'
}
tap_text() { local b; b=$(find_bounds "$1"); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
home() { sh input keyevent KEYCODE_HOME; sleep "${1:-2}"; }
# 배경 엔진 상태(JSON 한 줄) — 시험 알림(adb root 만)
ws() { adb logcat -c; sh am broadcast -a $NS.WALL_TEST -p $PKG "$@" > /dev/null; sleep 0.7; adb logcat -d -s mypet:* | grep "배경 상태" | tail -1 | sed 's/.*배경 상태 //'; }
jq1() { python3 -c 'import json,sys; d=json.loads(sys.argv[1]); print(eval(sys.argv[2]))' "$1" "$2" 2>/dev/null; }
ourwall() { sh dumpsys wallpaper | grep -c "$NS.PetWall" || true; }

{
  echo "# 0.4.0 홈 배경 시험 $(date '+%Y-%m-%d %H:%M') · $APK"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

home 3
adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
adb push "$WORK/home_test.jpg" /sdcard/Pictures/home_test.jpg > /dev/null
sh am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/home_test.jpg > /dev/null
# ================= 앱 처음 열기 → 사진 고르기 → 적용 =================
adb logcat -c
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
shot A1_first_open 0
FIRST=$(top)
note "앱 처음 열기" "앞 화면 $FIRST (지금 배경을 읽었으면 앱 화면, 못 읽었으면 시스템 사진 고르기)"
if ! echo "$FIRST" | grep -q "$NS.MainActivity"; then sh input keyevent KEYCODE_BACK; sleep 2; fi
tap_text "사진 바꾸기|사진 고르기" || true
sleep 4; shot A2_photo_picker 0
PICK=$(top)
b=$(find_bounds "home_test|Photo taken|Image|사진 촬영|이미지")
if [ -n "$b" ]; then set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); else
  # 사진 칸 이름을 못 찾으면 첫 칸 자리(사진 목록 왼쪽 위)
  sh input tap 200 600; fi
sleep 5; shot A3_after_pick 0
if sh ls -l /data/data/$PKG/files/home_photo.jpg 2>/dev/null | grep -q home_photo; then ok "사진 고르기(시스템, 권한 없음)" "고르는 화면 $PICK → 앱 안 사진 파일 생김"; else no "사진 고르기" "home_photo.jpg 없음(고르는 화면 $PICK)"; fi
# 서버 잇기 흔적 없음(0.4.1) · 앱에 든 기본 펫
UI=$(dump_ui)
W=$(echo "$UI" | grep -oE "(text|content-desc)=\"[^\"]*(받은 펫|다시 열기|브라우저)[^\"]*\"" | head -3 | tr '\n' ' ')
[ -z "$W" ] && ok "앱 화면에 서버 잇기 없음" "받은 펫·다시 열기·브라우저 글 0" || no "앱 화면에 서버 잇기 없음" "$W"
sh ls /data/data/$PKG/files/packs > "$WORK/packs.txt" 2>/dev/null
grep -q b-rooki "$WORK/packs.txt" && grep -q b-nyangky "$WORK/packs.txt" && grep -q b-mungky "$WORK/packs.txt" \
  && ok "앱에 든 기본 펫 셋" "$(tr '\n' ' ' < "$WORK/packs.txt")(받기 없이 첫 실행에 넣음)" || no "앱에 든 기본 펫 셋" "묶음 폴더: $(tr '\n' ' ' < "$WORK/packs.txt")"
tap_text "홈 배경에 적용" || no "[홈 배경에 적용]" "단추 못 찾음"
sleep 5; shot A4_system_preview 0
note "적용 → 시스템 확인 화면" "$(top)"
tap_text "Set wallpaper|SET WALLPAPER|배경화면 설정|Apply" || true
sleep 3; shot A5_where 0
# '홈 화면'만(잠금 화면은 건드리지 않음) — 글이 정확히 "Home screen" 인 칸
tap_text 'Home screen"|홈 화면"' || true
sleep 4
if [ "$(ourwall)" -gt 0 ]; then ok "홈 배경으로 걸림" "dumpsys wallpaper 에 PetWall"; else no "홈 배경으로 걸림" "dumpsys wallpaper 에 PetWall 없음"; fi
sh dumpsys wallpaper | grep -iE "component|which" | head -6 > "$OUT/wallpaper_dumpsys.txt"

# ================= 홈: 사진·펫 =================
home 4
S=$(ws --es do reload); echo "$S" > "$OUT/state_home.json"
shot B1_home_big 0
ON=$(jq1 "$S" 'd["on"]')
note "걸린 곳" "시스템 창에서 '홈 화면'을 고름 → $ON (lock 이 붙으면 이 폰은 잠금 화면이 홈 배경을 같이 씀 — 잠금 화면엔 사진만, 펫 없음)"
BG=$(jq1 "$S" 'd["bg"]'); NP=$(jq1 "$S" 'len([p for p in d["pets"] if not p["hidden"]])'); VIS=$(jq1 "$S" 'd["vis"]')
[ "$BG" = photo ] && ok "바탕 = 고른 사진" "bg=$BG · 바탕 ${OUT##*/}/B1_home_big.png" || no "바탕 = 고른 사진" "bg=$BG"
[ "${NP:-0}" -ge 1 ] && ok "펫이 홈에(처음엔 한 마리 — 루키)" "펫 $NP $(jq1 "$S" '[p["name"] for p in d["pets"]]') · 보임 $VIS · 다닐 곳 $(jq1 "$S" 'd["room"]')" || no "펫이 홈에" "펫 ${NP:-?}"
# 쉬기·잠(20~50초)도 펫의 행동 — 60초 안에 자리를 옮기는지
X1=$(jq1 "$S" '[p["x"] for p in d["pets"]]'); X2=$X1; waited=0
while [ "$X1" = "$X2" ] && [ $waited -lt 60 ]; do sleep 3; waited=$((waited + 3)); S2=$(ws); X2=$(jq1 "$S2" '[p["x"] for p in d["pets"]]'); done
[ "$X1" != "$X2" ] && ok "돌아다님" "${waited}초 사이 x $X1 → $X2" || no "돌아다님" "60초 x 그대로 $X1"
shot B2_home_walk 0

# ---- 기본 바닥 = 홈 쪽 번호 점·독 바로 위: 홈 앱의 독·점 자리와 견줌
floorchk() {
  local S U hs pi fl
  S=$(ws); U=$(dump_ui)
  hs=$(echo "$U" | tr '>' '\n' | grep -E 'resource-id="[^"]*:id/hotseat"' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[[0-9]+,([0-9]+)\].*/\1/')
  pi=$(echo "$U" | tr '>' '\n' | grep -E 'resource-id="[^"]*:id/page_indicator' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[[0-9]+,([0-9]+)\].*/\1/')
  fl=$(jq1 "$S" 'd["room"][3]')
  echo "$fl ${hs:-?} ${pi:-?} $(jq1 "$S" 'max(p["hit"][3] for p in d["pets"])')"
}
read -r FL HS PI FEET <<< "$(floorchk)"
shot B2b_floor_big 0
if [ "$HS" != "?" ] && [ "$FL" -lt "$HS" ] && { [ "$PI" = "?" ] || [ "$FL" -le "$PI" ]; }; then ok "기본 바닥 = 독·쪽 점 위(펼친 화면)" "펫 발 줄 y=$FL · 발끝 $FEET · 쪽 점 위 끝 $PI · 독 위 끝 $HS · 사진 ${OUT##*/}/B2b_floor_big.png"
else note "기본 바닥(펼친 화면)" "펫 발 줄 y=$FL · 발끝 $FEET · 쪽 점 $PI · 독 $HS(홈 앱이 알려 준 자리 — 사진 ${OUT##*/}/B2b_floor_big.png 로 볼 것)"; fi

# ---- 그리기 박자(0.4.1): 걷기·쉬기를 10초씩 붙잡고 장면 간격·그리기 시간·그림 칸 바뀜을 잼
perf() {
  ws --es do hold --es act "$1" > /dev/null; sleep 2
  ws --es do stats > /dev/null; sleep 10
  local P; P=$(ws); echo "$P" > "$OUT/perf_$1.json"
  note "박자: $2" "$(jq1 "$P" 'd["fs"]["line"]')"
}
perf WALK "걷기 10초"
perf IDLE "쉬기 10초"
ws --es do hold --es act NONE > /dev/null
if [ "${PERF_ONLY:-0}" = 1 ]; then say; say "PERF_ONLY — 박자만 잼"; exit 0; fi

# ---- 누르기·끌기·던지기
ws --es do hold --es act IDLE > /dev/null
S=$(ws --es do place --ei pet 0 --ef fx 0.5)
read -r hx hy <<< "$(jq1 "$S" '"%d %d" % ((d["pets"][0]["hit"][0]+d["pets"][0]["hit"][2])//2, (d["pets"][0]["hit"][1]+d["pets"][0]["hit"][3])//2)')"
# (ws 가 기록을 지우므로 누름 기록은 누를 때마다 따로 모음)
: > "$WORK/taps.txt"
for i in 1 2 3; do
  adb logcat -c; sh input tap "$hx" "$hy"; sleep 0.5
  adb logcat -d -s mypet:* | grep "배경 누름" >> "$WORK/taps.txt"
  [ $i = 1 ] && { M=$(ws); shot B3_tap 0; }
  sleep 2.6
done
cp "$WORK/taps.txt" "$OUT/taps.txt"
T=$(grep -v "겹침" "$WORK/taps.txt" | sed 's/.*배경 누름(\([^)]*\)) [^:]*: /\1 /' | tr '\n' '/')
NT=$(grep -v "겹침" "$WORK/taps.txt" | wc -l | tr -d ' ')
[ "$NT" = 3 ] && [ "$(grep -v "겹침" "$WORK/taps.txt" | sed 's/.*: //;s/(.*//' | sort -u | wc -l | tr -d ' ')" = 3 ] || NT=0
DUP=$(grep -c "겹침" "$WORK/taps.txt" || true)
[ "$NT" = 3 ] && ok "누를 때마다 다른 감정(3초마다 세 번)" "$T(두 길로 온 같은 누름 ${DUP}번은 한 번으로) · 머리 위 표시 '$(jq1 "$M" 'd["pets"][0]["mark"]')' · 앞 화면 $(top)" || no "누를 때마다 다른 감정" "${T:-로그 없음} · 앞 화면 $(top)"
adb logcat -c
for i in 1 2 3 4 5; do sh input tap "$hx" "$hy"; sleep 0.7; done
A=$(adb logcat -d -s mypet:* | grep "배경 누름" | tail -1 | sed 's/.*mypet *: //')
shot B3b_annoyed 0
echo "$A" | grep -q "귀찮아함" && ok "연달아 많이 누르면 귀찮아함" "$A" || no "연달아 많이 누르면 귀찮아함" "${A:-로그 없음}"
if [ "${STOP_AFTER:-}" = tap ]; then say; say "STOP_AFTER=tap — 누르기까지만"; exit $fail; fi
ws --es do hold --es act NONE > /dev/null
S=$(ws --es do place --ei pet 0 --ef fx 0.3)
read -r hx hy <<< "$(jq1 "$S" '"%d %d" % ((d["pets"][0]["hit"][0]+d["pets"][0]["hit"][2])//2, (d["pets"][0]["hit"][1]+d["pets"][0]["hit"][3])//2)')"
adb logcat -c; sh input swipe "$hx" "$hy" $((hx + 500)) $((hy - 700)) 1500; sleep 0.3
D=$(adb logcat -d -s mypet:* | grep -E "배경: 끌기|배경: 놓음|배경: 던짐" | sed 's/.*mypet *: //' | tr '\n' ' ')
S=$(ws); DX=$(jq1 "$S" 'd["pets"][0]["x"]')
echo "$D" | grep -q "끌기" && ok "끌기" "$D → x $hx → $DX" || no "끌기" "로그: ${D:-없음}"
shot B4_drag 0
sleep 2; S=$(ws --es do place --ei pet 0 --ef fx 0.5)
read -r hx hy <<< "$(jq1 "$S" '"%d %d" % ((d["pets"][0]["hit"][0]+d["pets"][0]["hit"][2])//2, (d["pets"][0]["hit"][1]+d["pets"][0]["hit"][3])//2)')"
adb logcat -c
sh "input motionevent DOWN $hx $hy; sleep 0.3; input motionevent MOVE $((hx + 60)) $((hy - 90)); input motionevent MOVE $((hx + 200)) $((hy - 300)); input motionevent UP $((hx + 200)) $((hy - 300))"
sleep 0.4
TH=$(adb logcat -d -s mypet:* | grep -E "배경: 던짐|배경: 놓음" | tail -1 | sed 's/.*mypet *: //')
shot B5_throw 0
echo "$TH" | grep -q "던짐" && ok "던지기" "$TH" || note "던지기" "${TH:-로그 없음} (adb 손가락이 느리면 놓음으로 셈 — 폰에서 다시 볼 것)"
note "누르는 동안 홈 앱" "앞 화면 $(top) (홈 앱이 손가락을 같이 받아 앱 목록이 열리는지)"
home 2

# ---- 기울기(센서 흉내)
B=$(ws); XB=$(jq1 "$B" 'sum(p["x"] for p in d["pets"])//len(d["pets"])')
sleep 2; B=$(ws); XB=$(jq1 "$B" 'sum(p["x"] for p in d["pets"])//len(d["pets"])')
adb emu sensor set acceleration 8.5:4.9:0 > /dev/null; sleep 6
S=$(ws); XA=$(jq1 "$S" 'sum(p["x"] for p in d["pets"])//len(d["pets"])')
shot B6_tilt 0
TA=$(jq1 "$S" 'd["tilt"]')
[ "$XA" != "$XB" ] && ok "기울이면 미끄러짐" "펫 x 평균 $XB → $XA · $TA" || no "기울이면 미끄러짐" "x 평균 그대로 $XB · $TA"
adb emu sensor set acceleration 0:9.81:0 > /dev/null; sleep 1

# ---- 쪽 넘기기(홈 앱이 알려 주는 값 흉내): 펫은 화면 자리에 그대로
P1=$(ws --es do hold --es act IDLE); XP1=$(jq1 "$P1" '[p["x"] for p in d["pets"]]')
P2=$(ws --es do x --ef x 1.0 --ef step 0.25); XP2=$(jq1 "$P2" '[p["x"] for p in d["pets"]]')
shot B7_page_last 0
[ "$XP1" = "$XP2" ] && ok "홈 쪽 넘길 때" "쪽 $(jq1 "$P2" 'd["pages"]')개 · 펫 자리 그대로 · 사진 네모 $(jq1 "$P2" 'd["bgSrc"]')" || no "홈 쪽 넘길 때" "펫 자리 $XP1 → $XP2"
ws --es do x --ef x 0.5 --ef step 0.25 > /dev/null

# ---- 앱을 열면 안 그림(라이브 배경은 앱 뒤에 가려짐 — 엔진도 멈춤)
sh am start -W -a android.settings.SETTINGS > /dev/null; sleep 3
S=$(ws); shot C1_app_open 0
[ "$(jq1 "$S" 'd["vis"]')" = False ] && ok "앱 열면 안 보임·멈춤" "vis=False · 앞 화면 $(top)" || no "앱 열면 안 보임" "vis=$(jq1 "$S" 'd["vis"]')"
home 3

# ---- 떨림(서 있을 때 + 센서 잡음): 같은 칸이면 그린 자리·각도가 한 점도 안 바뀌어야
jit() {
  local f="$WORK/jit.txt"; : > "$f"
  for n in 1 2 3 4 5 6 7 8 9 10 11 12; do
    case $((n % 3)) in 0) adb emu sensor set acceleration 0.25:9.79:0.1 > /dev/null ;; 1) adb emu sensor set acceleration -0.25:9.8:-0.1 > /dev/null ;; *) adb emu sensor set acceleration 0.1:9.78:0.2 > /dev/null ;; esac
    ws | python3 -c 'import json,sys; d=json.loads(sys.stdin.read()); p=d["pets"][0]; print(p["dx"], p["dy"], p["deg"])' >> "$f"
    sleep 0.25
  done
  python3 -c '
import sys
r=[l.split() for l in open(sys.argv[1]) if l.strip()]
xs=[int(a[0]) for a in r]; ys=[int(a[1]) for a in r]; ds=[float(a[2]) for a in r]
print(max(xs)-min(xs), max(ys)-min(ys), round(max(ds)-min(ds),1), len(r))' "$f"
}
ws --es do hold --es act IDLE > /dev/null; ws --es do place --ei pet 0 --ef fx 0.5 > /dev/null; sleep 0.5
read -r jx jy jd jn <<< "$(jit)"
[ "$jx" = 0 ] && [ "$jy" = 0 ] && [ "$jd" = "0.0" ] && ok "떨림 0(펼친 화면)" "${jn}번 재서 가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°" || no "떨림 0(펼친 화면)" "가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°"
adb emu sensor set acceleration 0:9.81:0 > /dev/null

# ---- 말풍선: 가운데·왼쪽 끝·오른쪽 끝 — 머리 위, 화면 안
bub() {
  local fx=$1 name=$2 S
  ws --es do place --ei pet 0 --ef fx "$fx" > /dev/null; sleep 0.3
  S=$(ws --es do say --es text "'오늘도 같이 놀아요! 말풍선은 머리 위에 붙어 다녀요'" --el ms 6000)
  shot "$name" 0 >&2
  jq1 "$S" '(lambda b,s,w: "%s %s" % ("ok" if b[0]>=0 and b[2]<=w and (b[3]<=s[1] or b[1]>=s[3]) and b[0]<=(s[0]+s[2])/2<=b[2] else "no", "말풍선 %s · 펫 %s · 화면 폭 %d" % (b, s, w)))(d["bubble"]["box"], d["pets"][0]["span"], d["w"])'
}
for spot in "0.5:D1_bubble_mid:가운데" "0.0:D2_bubble_left:왼쪽 끝" "1.0:D3_bubble_right:오른쪽 끝"; do
  IFS=: read -r fx nm lb <<< "$spot"
  read -r r why <<< "$(bub "$fx" "$nm")"
  [ "$r" = ok ] && ok "말풍선 $lb(펼친 화면)" "$why" || no "말풍선 $lb(펼친 화면)" "${why:-상태 없음}"
done

# ================= 다닐 자리(앱에서 네모로 정함) =================
ws --es do hold --es act NONE > /dev/null
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
b=$(find_bounds "펫이 다닐 자리")
if [ -z "$b" ]; then sh input swipe 900 1800 900 900 400; sleep 1; b=$(find_bounds "펫이 다닐 자리"); fi
shot H1_area_app 0
if [ -n "$b" ]; then
  set -- $b; vx1=$1; vy1=$2; vx2=$3; vy2=$4
  S0=$(ws); SW=$(jq1 "$S0" 'd["w"]'); SH=$(jq1 "$S0" 'd["h"]'); IT=$(jq1 "$S0" 'd["ins"][1]')
  read -r BL BW K <<< "$(python3 -c "vw=$vx2-$vx1; vh=$vy2-$vy1; bw=min(vw, vh*$SW/$SH); print(int($vx1+(vw-bw)/2), int(bw), bw/$SW)")"
  # 왼쪽 위 손잡이를 끌어 안쪽으로(왼 25% · 위 45%)
  read -r X0 Y0 X1 Y1 <<< "$(python3 -c "print(int($BL+3), int($vy1+$IT*$K+3), int($BL+$BW*0.25), int($vy1+($vy2-$vy1)*0.45))")"
  sh input swipe "$X0" "$Y0" "$X1" "$Y1" 900; sleep 1.5
  shot H2_area_set 0
  home 3
  S=$(ws --es do reload); sleep 1; S=$(ws)
  RM=$(jq1 "$S" 'd["room"]')
  OKR=$(jq1 "$S" '"ok" if abs(d["room"][0]/d["w"]-0.25)<0.04 and abs(d["room"][1]/d["h"]-0.45)<0.04 else "no"')
  [ "$OKR" = ok ] && ok "다닐 자리: 네모 모서리를 끌어 정함" "엔진 다닐 곳 $RM(왼·위·오른·바닥 점) · 앱 ${OUT##*/}/H2_area_set.png" || no "다닐 자리: 네모 모서리" "엔진 다닐 곳 $RM(바란 것 왼 25%·위 45%)"
  sleep 4; S=$(ws); shot H3_area_home 0
  IN=$(jq1 "$S" '"ok" if all(d["room"][0]-2<=p["x"]<=d["room"][2]+2 and d["room"][1]-2<=p["y"]<=d["room"][3]+2 for p in d["pets"]) else "no"')
  [ "$IN" = ok ] && ok "펫이 그 안에서만" "펫 $(jq1 "$S" '[(p["x"],p["y"]) for p in d["pets"]]') · 다닐 곳 $RM" || no "펫이 그 안에서만" "펫 $(jq1 "$S" '[(p["x"],p["y"]) for p in d["pets"]]') · 다닐 곳 $RM"
  # 그 안에서 위로 던져도 그 안에서 멈춤
  S=$(ws --es do place --ei pet 0 --ef fx 0.5)
  read -r hx hy <<< "$(jq1 "$S" '"%d %d" % ((d["pets"][0]["hit"][0]+d["pets"][0]["hit"][2])//2, (d["pets"][0]["hit"][1]+d["pets"][0]["hit"][3])//2)')"
  sh "input motionevent DOWN $hx $hy; sleep 0.3; input motionevent MOVE $((hx + 60)) $((hy - 90)); input motionevent MOVE $((hx + 250)) $((hy - 600)); input motionevent UP $((hx + 250)) $((hy - 600))"
  sleep 4; S=$(ws)
  IN=$(jq1 "$S" '"ok" if d["room"][0]-2<=d["pets"][0]["x"]<=d["room"][2]+2 and d["room"][1]-2<=d["pets"][0]["y"]<=d["room"][3]+2 else "no"')
  [ "$IN" = ok ] && ok "던져도 그 안에서 멈춤" "펫 $(jq1 "$S" '(d["pets"][0]["x"],d["pets"][0]["y"],d["pets"][0]["act"])') · 다닐 곳 $RM" || no "던져도 그 안에서 멈춤" "펫 $(jq1 "$S" '(d["pets"][0]["x"],d["pets"][0]["y"],d["pets"][0]["act"])') · 다닐 곳 $RM"
  # [처음 자리로] → 기본(쪽 점 위)
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
  b2=$(find_bounds "펫이 다닐 자리"); set -- $b2
  # 다닐 자리 [처음 자리로] = 화면에 보이는 '처음 자리로' 가운데 다닐 자리 미리 보기 바로 밑(같은 기둥) 것
  rb=$(dump_ui | tr '>' '\n' | grep 'text="처음 자리로"' | grep -o 'bounds="[^"]*"' | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/' | awk -v y="$4" -v x1="$1" -v x2="$3" '$2 >= y && $1 < x2 && $3 > x1 {print; exit}')
  [ -n "$rb" ] || note "[처음 자리로] 찾기" "미리 보기 $b2 밑에서 못 찾음"
  if [ -n "$rb" ]; then set -- $rb; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); fi
  sleep 1; home 3; S=$(ws)
  [ "$(jq1 "$S" 'd["room"][1]')" = "$IT" ] && ok "[처음 자리로]" "다닐 곳 $(jq1 "$S" 'd["room"]')(위 = 상태 줄 아래, 바닥 = 쪽 점 위)" || no "[처음 자리로]" "다닐 곳 $(jq1 "$S" 'd["room"]')"
else
  no "다닐 자리 미리 보기" "앱에서 못 찾음"
fi

# ================= 접은 화면 크기 =================
sh wm size $SMALL; sleep 5; home 3
S=$(ws --es do reload); sleep 2; S=$(ws)
shot E1_home_small 0
read -r FL HS PI FEET <<< "$(floorchk)"
if [ "$HS" != "?" ] && [ "$FL" -lt "$HS" ] && { [ "$PI" = "?" ] || [ "$FL" -le "$PI" ]; }; then ok "기본 바닥 = 독·쪽 점 위(접은 화면)" "펫 발 줄 y=$FL · 발끝 $FEET · 쪽 점 위 끝 $PI · 독 위 끝 $HS · 사진 ${OUT##*/}/E1_home_small.png"
else note "기본 바닥(접은 화면)" "펫 발 줄 y=$FL · 발끝 $FEET · 쪽 점 $PI · 독 $HS(사진 ${OUT##*/}/E1_home_small.png 로 볼 것)"; fi
[ "$(jq1 "$S" 'd["kind"]')" = n ] && [ "$(jq1 "$S" 'd["bg"]')" = photo ] && ok "접은 화면(904×2316)" "크기 $(jq1 "$S" 'd["w"]')×$(jq1 "$S" 'd["h"]') · 갈래 n · 사진 네모 $(jq1 "$S" 'd["bgSrc"]')" || no "접은 화면" "$(jq1 "$S" '(d["w"],d["h"],d["kind"],d["bg"])')"
ws --es do hold --es act IDLE > /dev/null; ws --es do place --ei pet 0 --ef fx 0.5 > /dev/null; sleep 0.5
read -r jx jy jd jn <<< "$(jit)"
[ "$jx" = 0 ] && [ "$jy" = 0 ] && [ "$jd" = "0.0" ] && ok "떨림 0(접은 화면)" "${jn}번 재서 가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°" || no "떨림 0(접은 화면)" "가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°"
adb emu sensor set acceleration 0:9.81:0 > /dev/null
read -r r why <<< "$(bub 1.0 E2_bubble_right_small)"
[ "$r" = ok ] && ok "말풍선 오른쪽 끝(접은 화면)" "$why" || no "말풍선 오른쪽 끝(접은 화면)" "${why:-상태 없음}"
ws --es do hold --es act NONE > /dev/null
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3; shot E3_app_small 0
home 2
sh wm size reset; sleep 5; home 3

# ================= 알람(홈 배경 방식 — 펫 서비스 없이) =================
adb logcat -c
ws --es do alarm > /dev/null
AT=$(adb logcat -d -s mypet:* | grep "배경 시험: 알람" | tail -1 | sed 's/.*알람 //')
sh input keyevent KEYCODE_SLEEP
rang=""
for i in $(seq 1 150); do
  if adb logcat -d -s mypet:* | grep -q "알람 울림"; then rang=1; break; fi
  sleep 1
done
sleep 4; shot F1_ring 0
if [ -n "$rang" ]; then ok "알람 울림(홈 배경 걸린 채)" "맞춘 때 $AT · $(adb logcat -d -s mypet:* | grep "알람 울림" | tail -1 | sed 's/.*mypet *: //') · 앞 화면 $(top)"; else no "알람 울림" "150초 안에 안 울림(맞춘 때 $AT)"; fi
sh input keyevent KEYCODE_WAKEUP; sleep 1
tap_text "끄기|그만|일어났어요" || true
sleep 2; sh wm dismiss-keyguard; home 2

# ================= 펫 없이 사진만 걸기(되돌리기) =================
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
shot G0_app_applied 0
sh input swipe 900 1700 900 300 300; sleep 1
tap_text "펫 없이 이 사진만 걸기" || no "[펫 없이 이 사진만 걸기]" "단추 못 찾음"
sleep 4; home 3; shot G1_restored 0
[ "$(ourwall)" = 0 ] && ok "펫 없이 사진만 걸기" "dumpsys wallpaper 에 PetWall 없음 · ${OUT##*/}/G1_restored.png" || no "펫 없이 사진만 걸기" "아직 PetWall"

echo
say ""
say "결과: $([ $fail = 0 ] && echo '모두 됨' || echo '안 된 칸 있음')"
exit $fail
