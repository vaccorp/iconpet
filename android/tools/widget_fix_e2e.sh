#!/bin/bash
# 위젯 고침 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15 = API 35, -no-window) 한 대에서 폴드 펼친 화면(1812×2176)과 접은 화면(904×2316, wm size)을 둘 다 본다.
# 끝나면 에뮬레이터를 끈다.
#
#   bash android/tools/widget_fix_e2e.sh <결과 폴더> <고치기 전 apk> [고친 apk]
#
# 고치기 전(0.2.8) 장면: 예전 사용자처럼 '다른 앱 위' 권한이 있고 구역을 정해 둔 폰에 위젯을 올림 → 설정·위젯 확대·누르기
# 고친 판 장면(있으면): 같은 폰에 덮어 깔기(새 판 받기와 같음) → 위젯 방식으로 바뀜·구역 안 보임·겹침 펫 내려감 →
#   위젯 확대(전·후 비교)·누르면 반응(영상)·구석 단추로 앱·찌르기 말풍선·기울기·접은 화면·예전 구역 값 무관
set -uo pipefail

OUTROOT=${1:?결과 폴더}
APK_OLD=${2:?고치기 전 apk}
APK_NEW=${3:-}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=35
PORT=5586
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK_OLD" 2>/dev/null | tr -d '\r')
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
  adb logcat -d > "$OUT/logcat.txt" 2>/dev/null || true
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 3
  if [ -n "${EMU:-}" ]; then pkill -9 -P "$EMU" 2>/dev/null || true; kill -9 "$EMU" 2>/dev/null || true; fi
  pkill -9 -f "emulator.*-avd f$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*f$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# ---- 시험 펫 묶음: 공식 펫 셋(루키·냥키·멍키) + 사진으로 만든 펫 꼴(판다 — vscale 있는 공방 묶음)
mkdir -p "$WORK/packs"
for c in rooki:루키 nyangky:냥키 mungky:멍키; do
  bash "$REPO/android/tools/make_test_pack.sh" "$REPO/assets/characters/${c%%:*}" "${c##*:}" "$WORK/packs/${c%%:*}.zip" > "$WORK/packs.log" 2>&1 || { echo "묶음 실패 ${c%%:*}"; exit 1; }
done
cp "$REPO/android/tools/testpacks/panda_test.zip" "$WORK/packs/panda.zip"

# ---- 헤드리스 에뮬레이터(Android 15) — 폴드 펼친 화면 크기로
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
hw.lcd.width=${BIG%x*}
hw.lcd.height=${BIG#*x}
hw.lcd.density=420
hw.ramSize=2560
disk.dataPartition.size=3G
hw.keyboard=yes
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
nohup emulator -avd f$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
  -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
EMU=$!
for i in $(seq 1 200); do
  [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break
  sleep 3
done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
sh settings put global window_animation_scale 0
sh settings put global transition_animation_scale 0
sh settings put global animator_duration_scale 0
sh svc wifi disable; sh svc data disable
sh settings put system screen_off_timeout 1800000
sh input keyevent KEYCODE_WAKEUP
sh wm dismiss-keyguard
sleep 8

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
find_bounds() { # text·content-desc·resource-id 정규식 → "x0 y0 x1 y1"
  dump_ui | tr '>' '\n' | grep -iE "(text|content-desc|resource-id)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'
}
tap_text() { local b; b=$(find_bounds "$1"); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
count_text() { dump_ui | tr '>' '\n' | grep -cE "text=\"[^\"]*($1)" || true; }
# 설정 화면 끝까지 내리며 센다(아래쪽 칸이 첫 화면 밖에 있음)
count_text_all() {
  local n=0 k
  for _ in 1 2 3 4 5; do k=$(count_text "$1"); n=$((n + k)); sh input swipe 900 1700 900 500 300; sleep 0.8; done
  echo "$n"
}
# 이 앱이 띄운 '다른 앱 위' 창 수(창 제목이 비어 있어 package= 와 창 종류로 셈)
overlay_wins() {
  sh dumpsys window windows | python3 -c '
import sys
pkg = sys.argv[1]; n = 0; blk = []
def done(b):
    t = "\n".join(b)
    return 1 if ("package=" + pkg) in t and "APPLICATION_OVERLAY" in t else 0
for l in sys.stdin.read().splitlines():
    if l.strip().startswith("Window #"):
        n += done(blk); blk = []
    blk.append(l)
n += done(blk)
print(n)' "$PKG"
}
pet_service() { sh dumpsys activity services "$PKG" | grep -c "ServiceRecord.*PetService" || true; }
wlog() { adb logcat -d -s mypet:* | grep "위젯 #" | tail -1 | sed 's/.*mypet *: //'; }
mlog() { adb logcat -d -s mypet:* | grep "$1" | tail -"${2:-1}" | sed 's/.*mypet *: //' | tr '\n' ' '; }
# 런처 뷰 트리에서 우리 위젯 뷰(id)의 화면 상자 "x0 y0 x1 y1 V|G|I" — 움직이는 위젯이라 uiautomator 는 쉬는 때를 못 잡음
view_box() {
  local W; W=$(sh wm size | tail -1 | grep -o '[0-9]*x' | tr -d x)
  sh dumpsys activity com.android.launcher3 | python3 -c '
import sys, re
vid, W = sys.argv[1], int(sys.argv[2])
rx = re.compile(r"^(\s*)([\w.$]+)\{[0-9a-f]+ (\S+) (\S+) (-?\d+),(-?\d+)-(-?\d+),(-?\d+)(.*)\}")
stack = []; first_cell = None; out = None
for l in sys.stdin.read().splitlines():
    m = rx.match(l)
    if not m: continue
    ind = len(m.group(1)); cls = m.group(2); vis = m.group(3)[0]
    L, T, R, B = map(int, m.group(5, 6, 7, 8)); rest = m.group(9)
    while stack and stack[-1]["ind"] >= ind: stack.pop()
    px, py = (stack[-1]["x"], stack[-1]["y"]) if stack else (0, 0)
    node = {"ind": ind, "cls": cls, "x": px + L, "y": py + T, "L": L}
    if cls.endswith("CellLayout") and stack and stack[-1]["cls"].endswith("Workspace") and first_cell is None:
        first_cell = L
    stack.append(node)
    if out is None and re.search(r"id/" + vid + r"\b", rest):
        x = node["x"]
        cell = next((s for s in reversed(stack[:-1]) if s["cls"].endswith("CellLayout")), None)
        ws = next((s for s in reversed(stack[:-1]) if s["cls"].endswith("Workspace")), None)
        if cell and ws and first_cell is not None:
            x = x - cell["x"] + ws["x"] + first_cell
        else:
            x = x % W
        y = node["y"]
        out = f"{x} {y} {x + R - L} {y + B - T} {vis}"
if out: print(out)
' "$1" "$W"
}
# 위젯 펫 칸(slot_N) 자리 "x0 y0 x1 y1"
slot_box() { view_box "slot_${1:-0}" | cut -d' ' -f1-4; }
tap_slot() { local b; b=$(slot_box "${1:-0}"); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( $2 + ($4 - $2) * 7 / 10 )); }
bubble_vis() { view_box "bubble_${1:-0}" | awk '{print $5}'; }
# 상자 "x0 y0 x1 y1" 안에서 0.3초 사이 바뀐 점 수(위젯 펫이 이 화면에 보이며 움직이는지)
moving_in() {
  local x0 y0 x1 y1; read -r x0 y0 x1 y1 <<< "$1"
  [ -n "$x1" ] || { echo 0; return; }
  adb exec-out screencap -p > "$WORK/_m1.png"; sleep 0.3; adb exec-out screencap -p > "$WORK/_m2.png"
  for k in 1 2; do ffmpeg -v error -y -i "$WORK/_m$k.png" -vf "crop=$((x1-x0)):$((y1-y0)):$x0:$y0,format=gray" -f rawvideo "$WORK/_m$k.raw"; done
  python3 -c '
import sys
a = open(sys.argv[1], "rb").read(); b = open(sys.argv[2], "rb").read()
print(sum(1 for i in range(0, min(len(a), len(b)), 2) if abs(a[i] - b[i]) > 12))' "$WORK/_m1.raw" "$WORK/_m2.raw"
}
# 홈으로 나간 뒤 위젯이 있는 쪽까지 넘김(런처는 홈 단추를 두 번 누르면 첫 쪽으로 감)
goto_widget() {
  local W H b n
  W=$(sh wm size | tail -1 | grep -o '[0-9]*x[0-9]*' | cut -dx -f1); H=$(sh wm size | tail -1 | grep -o '[0-9]*x[0-9]*' | cut -dx -f2)
  home 2
  for _ in 1 2 3 4 5; do
    b=$(slot_box 0); n=$(moving_in "$b")
    [ "${n:-0}" -ge 40 ] && return 0
    sh input swipe $((W * 85 / 100)) $((H / 2)) $((W * 15 / 100)) $((H / 2)) 250; sleep 2
  done
  echo "위젯 쪽을 못 찾음" >&2; return 1
}
zoom() { # 사진 $1 의 상자 "x0 y0 x1 y1"($3)을 잘라 3배(점 그대로) 확대 → $2
  local x0 y0 x1 y1; read -r x0 y0 x1 y1 <<< "$3"
  ffmpeg -v error -y -i "$OUT/$1.png" -vf "crop=$((x1-x0)):$((y1-y0)):$x0:$y0,scale=iw*3:ih*3:flags=neighbor" "$OUT/$2.png"
}
# 선명도: 상자 안 회색 밝기의 이웃 차이 평균(클수록 또렷) · 센 가장자리 점 수
sharp() {
  local x0 y0 x1 y1; read -r x0 y0 x1 y1 <<< "$2"
  ffmpeg -v error -i "$OUT/$1.png" -vf "crop=$((x1-x0)):$((y1-y0)):$x0:$y0,format=gray" -f rawvideo - 2>/dev/null | python3 -c '
import sys
w, h = int(sys.argv[1]), int(sys.argv[2]); b = sys.stdin.buffer.read()
tot = 0; n = 0; edge = 0
for y in range(1, h - 1):
    o = y * w
    for x in range(1, w - 1):
        g = abs(b[o + x + 1] - b[o + x - 1]) + abs(b[o + x + w] - b[o + x - w])
        if g > 8: tot += g; n += 1
        if g > 60: edge += 1
print(f"경사 {tot / max(1, n):.1f} · 가장자리 {edge}")' $((x1-x0)) $((y1-y0))
}
home() { sh input keyevent KEYCODE_HOME; sleep "${1:-2}"; }
size_to() { sh wm size "$1"; sleep 5; home 3; }
side_by_side() { # 전·후 확대를 같은 높이로 나란히
  [ -f "$OUT/$1.png" ] && [ -f "$OUT/$2.png" ] || return 0
  ffmpeg -v error -y -i "$OUT/$1.png" -i "$OUT/$2.png" -filter_complex "[0]scale=-2:720:flags=neighbor[a];[1]scale=-2:720:flags=neighbor[b];[a][b]hstack" "$OUT/$3.png" || true
}

{
  echo "# 위젯 고침 시험 — Android 15(API $API) 헤드리스 · 펼친 $BIG / 접은 $SMALL · $(date '+%Y-%m-%d %H:%M')"
  echo; echo "| 장면 | 결과 | 본 것 |"; echo "|---|---|---|"
} > "$R"

push_packs() {
  local uid now z
  uid=$(sh stat -c %u /data/data/$PKG); now=$(date +%s); z=$(printf '0%.0s' $(seq 64))
  printf '{"self":{"t":"%s","at":%s,"opened":%s}}' "$z" "$now" "$now" > "$WORK/sync.json"
  adb push "$WORK/sync.json" /data/local/tmp/sync.json > /dev/null
  sh mkdir -p /data/data/$PKG/files/inbox
  sh cp /data/local/tmp/sync.json /data/data/$PKG/files/sync.json
  for z in "$WORK/packs"/*.zip; do adb push "$z" /data/local/tmp/ > /dev/null; sh cp "/data/local/tmp/$(basename "$z")" /data/data/$PKG/files/inbox/; done
  sh chown -R "$uid:$uid" /data/data/$PKG/files; sh restorecon -R /data/data/$PKG/files
}

# ================= 고치기 전(0.2.8): 사람이 쓰던 폰 상태 만들기 =================
home 3; tap_text "Got it|OK" > /dev/null 2>&1 || true
adb install -r -g "$APK_OLD" > /dev/null || { no "0.2.8 설치" "adb install 실패"; exit 1; }
# 예전 판부터 쓰던 폰: '다른 앱 위에 표시'가 켜져 있음(그래서 0.2.7·0.2.8 이 '다른 앱 위' 방식을 그대로 둠)
sh appops set $PKG SYSTEM_ALERT_WINDOW allow
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
sh am force-stop $PKG
push_packs
adb logcat -c
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 6
# 예전에 정해 둔 구역: 직접(왼쪽 아래 네모) — 겹침 방식에서 사람이 정해 둔 것처럼
sh am start-foreground-service -n $PKG/$NS.PetService -a $NS.TEST --es zone custom --es zoneRect "0.04,0.55,0.55,0.93" > /dev/null 2>&1
sleep 2
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
shot A1_before_settings 1
# 위젯을 올림(이 판에선 위젯 칩 → 올리기 → 다시 '다른 앱 위' — 결과 상태는 홈에서 직접 올린 것과 같음: 다른 앱 위 방식 + 위젯 1개)
tap_text "홈 화면 위젯" > /dev/null; sleep 2
tap_text "홈 화면에 위젯 올리기" > /dev/null; sleep 2
for label in "Add to Home screen" "Add automatically" "홈 화면에 추가" "추가"; do tap_text "$label" && break; done
sleep 3
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
tap_text "다른 앱 위" > /dev/null; sleep 3
shot A2_before_settings_overlay 1
ZONE_TXT_OLD=$(count_text_all "다닐 구역|보일 곳")
goto_widget
SB=$(slot_box 0)
shot A3_before_home_big 1
OV_OLD=$(overlay_wins); PS_OLD=$(pet_service)
WLOG_OLD_BIG=$(wlog)
WID=$(echo "$WLOG_OLD_BIG" | grep -o '#[0-9]*' | head -1 | tr -d '#')
if [ -n "$SB" ]; then zoom A3_before_home_big Z1_before_big_zoom "$SB"; SH_OLD_BIG=$(sharp A3_before_home_big "$SB"); fi
note "0.2.8 재현: 방식·구역" "'다른 앱 위' 권한이 있던 폰 → 위젯을 올려도 설정에 '다닐 구역·보일 곳' ${ZONE_TXT_OLD}개 · 홈에 겹침 펫 창 ${OV_OLD}개·겹침 서비스 ${PS_OLD}개가 위젯과 같이 돎(A2·A3)"
note "0.2.8 재현: 펼친 화면 위젯 화질" "${WLOG_OLD_BIG:-로그 없음} · 칸 ${SB:-?} · ${SH_OLD_BIG:-?}"
if [ -n "$SB" ]; then
  tap_slot 0
  sleep 2; shot A4_before_tap 0
  T_OLD=$(top)
  note "0.2.8 재현: 펫 누르기" "앞 화면 → ${T_OLD:-없음}(A4)"
  home 2
fi
size_to $SMALL; goto_widget
SB_S=$(slot_box 0); shot A5_before_home_small 1
WLOG_OLD_SMALL=$(wlog)
if [ -n "$SB_S" ]; then zoom A5_before_home_small Z2_before_small_zoom "$SB_S"; SH_OLD_SMALL=$(sharp A5_before_home_small "$SB_S"); fi
note "0.2.8 재현: 접은 화면 위젯 화질" "${WLOG_OLD_SMALL:-로그 없음} · 칸 ${SB_S:-?} · ${SH_OLD_SMALL:-?}"
sh wm size reset; sleep 5; home 2

if [ -z "$APK_NEW" ]; then
  echo "== 고치기 전 장면만 (fail=$fail)"; cat "$R"; exit $fail
fi

# ================= 고친 판: 같은 폰에 덮어 깔기(새 판 받기와 같음) =================
adb logcat -c
adb install -r "$APK_NEW" > /dev/null || { no "새 판 덮어 깔기" "adb install -r 실패(서명 다름?)"; exit 1; }
sleep 10
home 3
OV_NEW=$(overlay_wins); PS_NEW=$(pet_service)
MODE_LOG=$(mlog "위젯 방식으로")
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
shot B2_after_settings 1
ZONE_TXT_NEW=$(count_text_all "다닐 구역|보일 곳|화면 위에서 고르기")
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
if [ "$OV_NEW" = "0" ] && [ "$PS_NEW" = "0" ] && [ "$ZONE_TXT_NEW" = "0" ]; then
  ok "구역: 위젯 방식으로 바뀌고 예전 구역이 안 끼어듦" "새 판 깐 뒤 겹침 펫 창 ${OV_OLD}→${OV_NEW}개 · 겹침 서비스 ${PS_OLD}→${PS_NEW}개 · 설정의 구역·보일 곳 칸 ${ZONE_TXT_OLD}→${ZONE_TXT_NEW}개 · ${MODE_LOG:-전환 로그 없음}(B2)"
else
  no "구역: 위젯 방식으로 바뀌고 예전 구역이 안 끼어듦" "겹침 창 ${OV_NEW}개 · 겹침 서비스 ${PS_NEW}개 · 구역 칸 ${ZONE_TXT_NEW}개 · ${MODE_LOG:-전환 로그 없음}"
fi
goto_widget
SB2=$(slot_box 0); shot B3_after_home_big 1
WLOG_NEW_BIG=$(wlog)
if [ -n "$SB2" ]; then zoom B3_after_home_big Z3_after_big_zoom "$SB2"; SH_NEW_BIG=$(sharp B3_after_home_big "$SB2"); fi
note "화질: 펼친 화면 전·후" "전 ${WLOG_OLD_BIG} · ${SH_OLD_BIG:-?} → 후 ${WLOG_NEW_BIG} · ${SH_NEW_BIG:-?}(C1)"
side_by_side Z1_before_big_zoom Z3_after_big_zoom C1_big_before_after

# ---- 누르면 반응: 영상 5초 + 연속 사진, 앞 화면은 런처 그대로
if [ -n "$SB2" ]; then
  adb shell screenrecord --size 906x1088 --bit-rate 3000000 --time-limit 5 /sdcard/tap.mp4 < /dev/null > /dev/null 2>&1 &
  REC=$!
  sleep 0.8
  tap_slot 0
  sleep 0.5; shot D1_tap_react_1 0
  sleep 0.5; shot D2_tap_react_2 0
  wait $REC 2>/dev/null
  adb pull /sdcard/tap.mp4 "$OUT/D_tap_react.mp4" > /dev/null 2>&1; sh rm -f /sdcard/tap.mp4
  T_NEW=$(top)
  REACT_LOG=$(mlog "위젯 반응")
  if [ -n "$REACT_LOG" ] && ! echo "$T_NEW" | grep -q "$NS"; then
    ok "펫 누르면 반응(설정으로 안 감)" "앞 화면 ${T_NEW} 그대로 · ${REACT_LOG}· 영상 D_tap_react.mp4"
  else
    no "펫 누르면 반응(설정으로 안 감)" "앞 화면 ${T_NEW} · ${REACT_LOG:-반응 로그 없음}"
  fi
  sleep 4
  # 찌르기: 빨리 다섯 번 → (좋아함) → 놀람 → 아야(말풍선) → 아야 → 그만 찔러요·도망
  # (누를 자리는 한 번만 구함 — 뷰 트리 읽기가 1초 넘게 걸려 사이가 찌르기 간격(1.3초)을 넘지 않게)
  set -- $SB2; PX=$(( ($1 + $3) / 2 )); PY=$(( $2 + ($4 - $2) * 7 / 10 ))
  # (다섯 번을 쉬지 않고 — 중간에 사진·뷰 트리를 읽으면 사이가 1.3초를 넘어 찌르기가 끊김)
  for _ in 1 2 3 4 5; do sh input tap $PX $PY; sleep 0.15; done
  sleep 0.6; shot D4_poke_flee 0; BV2=$(bubble_vis 0)
  BV1=$BV2
  sleep 0.6; shot D4b_poke_flee_2 0
  POKE_LOG=$(mlog "위젯 반응" 5)
  if echo "$POKE_LOG" | grep -q "OUCH" && echo "$POKE_LOG" | grep -q "FLEE" && [ "$BV1" = "V" ] && [ "$BV2" = "V" ]; then
    ok "찌르기 연달아(말풍선·도망)" "${POKE_LOG}· 말풍선 보임 ${BV1}/${BV2}(D3·D4)"
  else
    no "찌르기 연달아(말풍선·도망)" "${POKE_LOG}· 말풍선 ${BV1:-?}/${BV2:-?}"
  fi
  sleep 21
  # 한참 뒤 누름(반가움) → 천천히 다시(쓰다듬기 대신: 좋아함) → 또(부끄럼·말풍선)
  sh input tap $PX $PY; sleep 3.5; sh input tap $PX $PY; sleep 0.8; shot D6_pet_again 0
  sleep 2.5; sh input tap $PX $PY; sleep 0.8; BV3=$(bubble_vis 0); shot D7_pet_shy 0
  PET_LOG=$(mlog "위젯 반응" 3)
  if echo "$PET_LOG" | grep -q "HELLO" && echo "$PET_LOG" | grep -q "LOVE" && echo "$PET_LOG" | grep -q "SHY"; then ok "다시 누르기(쓰다듬기 대신)" "${PET_LOG}· 말풍선 ${BV3}(D6·D7)"; else no "다시 누르기(쓰다듬기 대신)" "${PET_LOG}"; fi
  sleep 3
  # 아야 말풍선 사진: 빨리 세 번(좋아함 → 놀람 → 아야) 뒤 바로 찍음
  for _ in 1 2 3; do sh input tap $PX $PY; sleep 0.15; done
  sleep 0.5; shot D3_poke_ouch 0; BV1=$(bubble_vis 0)
  OUCH_LOG=$(mlog "위젯 반응" 1)
  echo "$OUCH_LOG" | grep -q "OUCH" && [ "$BV1" = "V" ] && ok "아야 말풍선" "${OUCH_LOG}· 말풍선 ${BV1}(D3)" || no "아야 말풍선" "${OUCH_LOG}· 말풍선 ${BV1:-?}"
  sleep 3
fi
# ---- 구석 작은 단추 → 앱
goto_widget
OB=$(view_box widget_open | cut -d' ' -f1-4)
if [ -n "$OB" ]; then
  set -- $OB; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); sleep 2.5
  shot D5_open_button 0; T_OPEN=$(top)
  echo "$T_OPEN" | grep -q "MainActivity" && ok "구석 단추로 앱 열기" "단추 ${OB} → ${T_OPEN}(D5)" || no "구석 단추로 앱 열기" "단추 ${OB} · 앞 화면 ${T_OPEN:-없음}"
  goto_widget
else
  no "구석 단추로 앱 열기" "단추를 못 찾음"
fi

# ---- 기울기: 펫을 누른 뒤 폰을 오른쪽·왼쪽으로 기울이면 칸 안에서 그쪽 끝으로
adb emu sensor set acceleration 0:9.8:0 > /dev/null 2>&1
goto_widget; SB2=$(slot_box 0)
if [ -n "$SB2" ]; then
  tap_slot 0; sleep 3
  shot E0_tilt_flat 0
  NOTI=$(sh dumpsys notification --noredact | grep -c "위젯 펫이 기울기" || true)
  adb emu sensor set acceleration -6.5:7.3:0 > /dev/null; sleep 4
  shot E1_tilt_right 0
  adb emu sensor set acceleration 6.5:7.3:0 > /dev/null; sleep 4
  shot E2_tilt_left 0
  adb emu sensor set acceleration 0:9.8:0 > /dev/null; sleep 1
  TILT_LOG=$(mlog "위젯 기울기" 5)
  if echo "$TILT_LOG" | grep -q "기울기 오른쪽" && echo "$TILT_LOG" | grep -q "기울기 왼쪽"; then ok "기울기(위젯)" "${TILT_LOG}(E0·E1·E2)"; else no "기울기(위젯)" "${TILT_LOG:-기울기 로그 없음}"; fi
  note "기울기 듣는 동안 알림" "${NOTI}개(안드로이드가 뒤에서 센서를 쓰려면 알림이 있어야 함)"
fi

# ---- 접은 화면
size_to $SMALL; goto_widget
SB3=$(slot_box 0); shot B4_after_home_small 1
WLOG_NEW_SMALL=$(wlog)
if [ -n "$SB3" ]; then zoom B4_after_home_small Z4_after_small_zoom "$SB3"; SH_NEW_SMALL=$(sharp B4_after_home_small "$SB3"); fi
note "화질: 접은 화면 전·후" "전 ${WLOG_OLD_SMALL} · ${SH_OLD_SMALL:-?} → 후 ${WLOG_NEW_SMALL} · ${SH_NEW_SMALL:-?}(C2)"
side_by_side Z2_before_small_zoom Z4_after_small_zoom C2_small_before_after
sh wm size reset; sleep 5; home 2

# ---- 남은 예전 구역 값이 위젯 크기·자리에 안 끼어드는지: 같은 칸에서 구역을 지우기 전·후로 다시 그려 같은 줄인지
adb logcat -c
sh am broadcast -a android.appwidget.action.APPWIDGET_UPDATE -n $PKG/$NS.PetWidget --eia appWidgetIds "$WID" > /dev/null; sleep 6
L_WITH=$(wlog)
ZK=$(sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -c 'name="zone' || true)
sh am force-stop $PKG
sh "sed -i -e '/name=\"zone/d' /data/data/$PKG/shared_prefs/pet.xml"
adb logcat -c
sh am broadcast -a android.appwidget.action.APPWIDGET_UPDATE -n $PKG/$NS.PetWidget --eia appWidgetIds "$WID" > /dev/null; sleep 6
L_WITHOUT=$(wlog)
if [ -n "$L_WITHOUT" ] && [ "$ZK" -ge 1 ] && [ "${L_WITH#*: }" = "${L_WITHOUT#*: }" ]; then
  ok "예전 구역 값 무관" "구역 값 ${ZK}줄 남은 때와 지운 뒤 위젯 크기·배치가 같음: ${L_WITHOUT}"
else
  no "예전 구역 값 무관" "구역 값 ${ZK}줄 · 있을 때 ${L_WITH:-없음} / 지운 뒤 ${L_WITHOUT:-없음}"
fi

set_pets() { # "묶음id:크기[:h] …"(:h 면 숨김) → 그 펫들만(앱 멈추고 설정 파일 고침)
  sh am force-stop $PKG
  adb pull /data/data/$PKG/shared_prefs/pet.xml "$WORK/pet.xml" > /dev/null
  python3 - "$WORK/pet.xml" "$@" <<'PY'
import sys, json, re, html
p = sys.argv[1]; want = sys.argv[2:]
s = open(p, encoding="utf-8").read()
pets = [{"id": f"t{i}", "pack": w.split(":")[0], "mode": "play", "app": "", "appLabel": "", "hidden": w.count(":") > 1, "size": int(w.split(":")[1])} for i, w in enumerate(want)]
v = html.escape(json.dumps(pets, ensure_ascii=False), quote=True)
if re.search(r'<string name="pets">.*?</string>', s, re.S):
    s = re.sub(r'<string name="pets">.*?</string>', lambda m: f'<string name="pets">{v}</string>', s, flags=re.S)
else:
    s = s.replace("</map>", f'    <string name="pets">{v}</string>\n</map>')
open(p, "w", encoding="utf-8").write(s)
PY
  local uid; uid=$(sh stat -c %u /data/data/$PKG)
  adb push "$WORK/pet.xml" /data/local/tmp/pet.xml > /dev/null
  sh cp /data/local/tmp/pet.xml /data/data/$PKG/shared_prefs/pet.xml
  sh chown "$uid:$uid" /data/data/$PKG/shared_prefs/pet.xml; sh restorecon /data/data/$PKG/shared_prefs/pet.xml
  adb logcat -c
  sh am broadcast -a android.appwidget.action.APPWIDGET_UPDATE -n $PKG/$NS.PetWidget --eia appWidgetIds "$WID" > /dev/null; sleep 9
}
PACK_IDS=$(sh ls /data/data/$PKG/files/packs | tr -d '\r' | tr '\n' ' ')
P1=$(echo $PACK_IDS | cut -d' ' -f1)
# ---- 빈 상태(펫을 모두 숨김): 위젯은 "눌러서 펫 보이기" · 누르면 앱 · 다시 보이면 누르기가 반응으로 돌아옴
set_pets "$P1:100"; goto_widget
set_pets "$P1:100:h"; sleep 2
EB=$(view_box widget_empty); EL=$(mlog "빈 상태")
shot F1_empty 0
if [ "$(echo "$EB" | awk '{print $5}')" = "V" ]; then
  set -- $EB; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); sleep 3; ET=$(top); shot F2_empty_tap 0
  case "$ET" in *MainActivity*) ok "빈 상태: 누르면 앱" "${EL} · 누르면 → ${ET}(F1·F2)";; *) no "빈 상태: 누르면 앱" "${EL} · 누르면 → ${ET:-?}";; esac
else
  no "빈 상태: 누르면 앱" "빈 칸이 안 보임(${EB:-없음}) · ${EL:-로그 없음}"
fi
home 2
set_pets "$P1:100"; goto_widget
tap_slot 0; sleep 1.5; RT=$(top); RL=$(mlog "위젯 반응")
case "$RT" in *MainActivity*) no "빈 상태 → 펫 보임: 누르면 반응" "앞 화면 ${RT}(빈 상태의 '누르면 앱'이 남음)";;
  *) [ -n "$RL" ] && ok "빈 상태 → 펫 보임: 누르면 반응" "앞 화면 ${RT} 그대로 · ${RL}" || no "빈 상태 → 펫 보임: 누르면 반응" "반응 로그 없음";; esac
shot F3_back_to_pet 0

if [ -n "${SKIP_MATRIX:-}" ]; then echo "== 전수표 건너뜀(SKIP_MATRIX) (fail=$fail)"; cat "$R"; exit $fail; fi
# ---- 전수: 공식 펫 셋 + 사진으로 만든 펫(판다) × 펫 크기 50·100·250% × 펼친·접은 화면 — 화질 숫자·누르면 반응
say ""; say "### 전수 확인표(고친 판)"; say ""; say "| 화면 | 펫 | 크기 | 위젯 로그(칸 → 그림 점) | 선명도 | 누르면 |"; say "|---|---|---|---|---|---|"
for scr in big small; do
  [ "$scr" = small ] && size_to $SMALL || { sh wm size reset; sleep 4; home 3; }
  for pid in $PACK_IDS; do
    for sz in 50 100 250; do
      [ "$sz" != 100 ] && [ "$pid" != "$(echo $PACK_IDS | cut -d' ' -f1)" ] && continue  # 크기 50·250 은 첫 펫만(나머지는 100)
      set_pets "$pid:$sz"; goto_widget
      b=$(slot_box 0); tag="M_${scr}_${pid}_${sz}"
      shot "$tag" 0
      L=$(wlog); SHP=""
      [ -n "$b" ] && { zoom "$tag" "${tag}_zoom" "$b"; SHP=$(sharp "$tag" "$b"); rm -f "$OUT/$tag.png"; }
      tap_slot 0; sleep 1.2; RL=$(mlog "위젯 반응")
      NM=$(echo "$L" | grep -o '· [^ ]*:[0-9]*%' | head -1)
      say "| $scr | ${pid} ${NM} | ${sz}% | ${L#*: } | ${SHP:-?} | ${RL:-반응 없음} |"
      [ -n "$RL" ] || fail=1
      sleep 2
    done
  done
  # 여럿(네 마리 → 칸 폭만큼)
  set_pets $(for pid in $PACK_IDS; do printf '%s:100 ' "$pid"; done); goto_widget
  shot "M_${scr}_all" 0; L=$(wlog)
  say "| $scr | 모두(칸 폭만큼) | 100% | ${L#*: } | — | — |"
done
sh wm size reset; sleep 4; home 2

echo "== 시험 끝 (fail=$fail) $(date '+%H:%M:%S')"
cat "$R"
exit $fail
