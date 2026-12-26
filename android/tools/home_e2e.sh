#!/bin/bash
# 0.3.0 홈 화면 펫 시험: 펫이 홈에서 움직이고 누르면 반응하는지, 다른 앱 위로는
# 절대 올라오지 않는지.
# 창 없는 헤드리스 에뮬레이터(Android 15 = API 35, -no-window) 한 대 · 폴드 펼친 화면 크기(1812×2176). 끝나면 끔.
#
#   bash android/tools/home_e2e.sh <결과 폴더> <0.2.9 apk> <0.3.0 apk>
#   ONLY=gate bash … — '앱 위에 절대 안 올라옴' 장면만(앱 열기·최근 앱·알림창·잠금·키보드, 0.2.9 단계 없이 새 판만 깔고)
#
# 장면: 0.2.9 위젯 방식 폰(다른 앱 위 권한 있음) → 0.3.0 덮어 깔기(새 판 받기와 같음) → 저절로 돌아다니는 펫으로 · 앱을 열면 사용 정보 화면이 바로 열림 →
#   켜고 홈 → 펫이 돌아다님 · 앱을 열 때마다 숨는 데 걸린 시간·앱 위 펫 창 수(여러 앱 두 번씩) · 최근 앱 · 알림창 · 잠금 · 키보드 →
#   누르기·찌르기·문지르기·끌기·던지기·길게 누르기 · 기울기 · 떨림(서 있을 때·기울기 잡음) 재기 · 접은 화면 · 점검표(권한 끄고 켜기)
set -uo pipefail

OUTROOT=${1:?결과 폴더}
APK_OLD=${2:?0.2.9 apk}
APK_NEW=${3:?0.3.0 apk}
ONLY=${ONLY:-}
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}  # 대본 사본을 돌릴 땐 REPO=<저장소> 로
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=35
PORT=5588
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK_NEW" 2>/dev/null | tr -d '\r')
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
  pkill -9 -f "emulator.*-avd h$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*h$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# ---- 시험 펫 묶음: 루키·냥키·멍키
mkdir -p "$WORK/packs"
for c in rooki:루키 nyangky:냥키 mungky:멍키; do
  bash "$REPO/android/tools/make_test_pack.sh" "$REPO/assets/characters/${c%%:*}" "${c##*:}" "$WORK/packs/${c%%:*}.zip" > "$WORK/packs.log" 2>&1 || { echo "묶음 실패 ${c%%:*}"; exit 1; }
done

# ---- 헤드리스 에뮬레이터(Android 15) — 폴드 펼친 화면 크기
A=$ANDROID_AVD_HOME/h$API.avd
mkdir -p "$A"
printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/h$API.ini"
cat > "$A/config.ini" <<EOF
AvdId=h$API
avd.ini.displayname=h$API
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
nohup emulator -avd h$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
  -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
EMU=$!
for i in $(seq 1 200); do
  [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ] && break
  sleep 3
done
adb root > /dev/null; sleep 3; adb wait-for-device
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
# 앱 여는 움직임(전환 애니메이션)은 그대로 둠 — '앱 여는 중'에 펫이 비치는지가 시험 거리
sh svc wifi disable; sh svc data disable
sh settings put system screen_off_timeout 1800000
sh input keyevent KEYCODE_WAKEUP
sh wm dismiss-keyguard
sleep 8

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
find_bounds() {
  dump_ui | tr '>' '\n' | grep -iE "(text|content-desc|resource-id)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'
}
tap_text() { local b; b=$(find_bounds "$1"); [ -n "$b" ] || return 1; set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); }
count_text() { dump_ui | tr '>' '\n' | grep -cE "(text|content-desc)=\"[^\"]*($1)" || true; }
home() { sh input keyevent KEYCODE_HOME; sleep "${1:-2}"; }
svc() { sh am start-foreground-service -n $PKG/$NS.PetService -a "$NS.$1" "${@:2}" > /dev/null 2>&1; }
stats() { adb logcat -c; svc STATS; sleep 0.6; adb logcat -d -s mypet:* | grep "stats pets" | tail -1 | sed 's/.*mypet *: //'; }
field() { echo "$1" | tr ' ' '\n' | grep "^$2=" | head -1 | cut -d= -f2-; }
mlog() { adb logcat -d -s mypet:* | grep "$1" | tail -"${2:-1}" | sed 's/.*mypet *: //' | tr '\n' ' '; }
# 이 앱의 '다른 앱 위' 창(펫·말풍선 — 폭 1점짜리 키보드 보기 창은 뺌) 수와 첫 펫 창 상자 "x y w h"
petwins() {
  sh dumpsys window windows | python3 -c '
import sys, re
pkg = sys.argv[1]; n = 0; boxes = []; blk = []
def done(b):
    global n
    t = "\n".join(b)
    if ("package=" + pkg) not in t or "APPLICATION_OVERLAY" not in t: return
    m = re.search(r"mAttrs=\{\((-?\d+),(-?\d+)\)\((\w+)x(\w+)\)", t)
    if m and m.group(3) == "1": return
    n += 1
    if m and m.group(3).isdigit() and m.group(4).isdigit(): boxes.append(" ".join(m.groups()))
for l in sys.stdin.read().splitlines():
    if l.strip().startswith("Window #"):
        done(blk); blk = []
    blk.append(l)
done(blk)
print(n, boxes[0] if boxes else "")' "$PKG"
}
npets() { petwins | cut -d' ' -f1; }
pet_service() { sh dumpsys activity services "$PKG" | grep -c "ServiceRecord.*PetService" || true; }
wait_pets() { # 펫 창이 보일 때까지(최대 $1초)
  for _ in $(seq 1 "${1:-8}"); do [ "$(npets)" -gt 0 ] && return 0; sleep 1; done; return 1
}
# 폰 안에서 촘촘히 이 앱의 창 수(펫·말풍선·키보드 보기 창 모두 — 앱 위에서는 0 이어야 함)를 셈: "<uptime> <창 수>" 줄들.
# 명령 하나를 같이 돌려 같은 시계로 잼(T0 = 그 명령을 낸 때)
sample_after() { # $1 = 폰에서 돌릴 명령, $2 = 셀 번수
  adb shell "t0=\$(cut -d' ' -f1 /proc/uptime); ($1) > /dev/null 2>&1 & for i in \$(seq 1 $2); do echo \"\$(cut -d' ' -f1 /proc/uptime) \$(dumpsys window windows | grep -c 'package=$PKG appop=SYSTEM_ALERT_WINDOW')\"; done; echo T0 \$t0" < /dev/null | tr -d '\r'
}
first_zero() { # sample_after 결과 → "처음 0 이 된 때(ms, T0 부터) · 그 뒤 다시 보인 번수 · 처음 센 수 · 센 번수"
  python3 -c '
import sys
rows = [l.split() for l in sys.stdin.read().splitlines() if l.strip()]
t0 = float([r for r in rows if r[0] == "T0"][0][1]); s = [(float(a), int(b)) for a, b in (r for r in rows if r[0] != "T0")]
z = next((t for t, c in s if c == 0), None)
back = sum(1 for t, c in s if z is not None and t > z and c > 0)
first = s[0][1] if s else -1
print(f"{int((z - t0) * 1000) if z is not None else -1} {back} {first} {len(s)}")'
}
# logcat(-v epoch) → "앱을 연 때(ActivityTaskManager START)부터 펫을 치운 때까지 ms · 그 숨김이 사용 정보 이벤트보다 늦은 ms · 연 앱"
# (펫 숨김 = 홈 판단, 펫 치움 = 아이콘펫 자기 화면 — 둘 가운데 먼저. 같은 폰 시계라 셈 간격이 안 들어감)
gate_ms() {
  python3 -c '
import sys, re
st = None; app = "?"; hide = None; lag = "?"
for l in sys.stdin:
    p = l.split()
    try: t = float(p[0])
    except Exception: continue
    if st is None and "START u0" in l and "category.HOME" not in l:
        st = t; m = re.search(r"cmp=([^/ ]+)", l); app = m.group(1) if m else "?"
    if hide is None and ("펫 숨김" in l or "펫 치움(앞 화면)" in l):
        hide = t; m = re.search(r"이벤트 뒤 (\d+)ms", l); lag = m.group(1) if m else "-"
print(int(round((hide - st) * 1000)) if st is not None and hide is not None else -1, lag, app)'
}
is_home() { echo "$1" | grep -qi "launcher"; }
# 앱 첫 화면을 엶 → 앱이 바로 연 권한 화면·잇기 페이지(브라우저)가 앞이면 뒤로 — "처음 앞 화면" 을 돌려줌
app_front() {
  local first t
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
  first=$(top); t=$first
  for _ in 1 2 3; do echo "$t" | grep -q "$NS" && break; sh input keyevent KEYCODE_BACK; sleep 2; t=$(top); done
  echo "$first"
}

# 상자 안 펫의 몸 테두리(배경 사진과 다른 점의 범위): "아래 위 왼 오"
body_box() { # $1 = 사진, $2 = 배경 사진, $3 = "x y w h"
  local x y w h; read -r x y w h <<< "$3"
  ffmpeg -v error -i "$1" -vf "crop=$w:$h:$x:$y,format=gray" -f rawvideo "$WORK/_a.raw" -y
  ffmpeg -v error -i "$2" -vf "crop=$w:$h:$x:$y,format=gray" -f rawvideo "$WORK/_b.raw" -y
  python3 -c '
import sys
w, h = int(sys.argv[1]), int(sys.argv[2]); a = open(sys.argv[3], "rb").read(); b = open(sys.argv[4], "rb").read()
ys = []; xs = []
for y in range(h):
    o = y * w
    for x in range(w):
        if abs(a[o + x] - b[o + x]) > 28: ys.append(y); xs.append(x)
print(f"{max(ys)} {min(ys)} {min(xs)} {max(xs)}" if len(ys) > 30 else "")' "$w" "$h" "$WORK/_a.raw" "$WORK/_b.raw"
}

{
  echo "# 0.3.0 홈 화면 펫 시험 — Android 15(API $API) 헤드리스 · 펼친 $BIG · $(date '+%Y-%m-%d %H:%M')"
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

home 3; tap_text "Got it|OK" > /dev/null 2>&1 || true
if [ "$ONLY" = gate ]; then
  adb install -r -g "$APK_NEW" > /dev/null || { no "0.3.0 설치" "adb install 실패"; exit 1; }
  sh appops set $PKG SYSTEM_ALERT_WINDOW allow; sh appops set $PKG GET_USAGE_STATS allow
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
  sh am force-stop $PKG
  push_packs
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 4
  sh am start-foreground-service -n $PKG/$NS.PetService > /dev/null 2>&1
  home 3
  wait_pets 15 > /dev/null && note "펫 켬" "새 판만 깔고 홈 화면에 펫 창 $(npets)개" || { no "펫 켬" "펫 창이 안 나옴 · $(stats | cut -c1-200)"; exit 1; }
else
# ================= 0.2.9: 사람이 쓰던 폰 상태(위젯 방식 · 다른 앱 위 권한 있음 · 사용 정보 접근 없음) =================
adb install -r -g "$APK_OLD" > /dev/null || { no "0.2.9 설치" "adb install 실패"; exit 1; }
sh appops set $PKG SYSTEM_ALERT_WINDOW allow
sh pm revoke $PKG android.permission.PACKAGE_USAGE_STATS > /dev/null 2>&1; sh appops set $PKG GET_USAGE_STATS default
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
sh am force-stop $PKG
push_packs
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 6
tap_text "홈 화면 위젯" > /dev/null 2>&1 || true; sleep 2
tap_text "홈 화면에 위젯 올리기" > /dev/null; sleep 2
for label in "Add to Home screen" "Add automatically" "홈 화면에 추가" "추가"; do tap_text "$label" && break; done
sleep 4
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
shot A1_029_settings 1
OLD_W=$(count_text "위젯 [0-9]+개")
home 3; shot A2_029_home 1
OLD_SVC=$(pet_service); OLD_WINS=$(npets); OLD_USAGE=$(sh appops get $PKG GET_USAGE_STATS | tr -d '\n')
note "0.2.9 재현" "위젯 방식(첫 화면 '위젯 N개' 글 ${OLD_W}개) · 겹침 서비스 ${OLD_SVC}개 · 펫 창 ${OLD_WINS}개 · 사용 정보 ${OLD_USAGE:-?}(A1·A2)"

# ================= 0.3.0 덮어 깔기(새 판 받기와 같음) → 저절로 돌아다니는 펫으로 =================
adb logcat -c
adb install -r "$APK_NEW" > /dev/null || { no "0.3.0 덮어 깔기" "adb install -r 실패(서명 다름?)"; exit 1; }
sleep 12
home 3
NEW_SVC=$(pet_service)
MIG=$(mlog "0.3.0" 1)
WTXT=$(adb logcat -d -s mypet:* | grep -c "돌아다니는 펫 칸")
NOTE_TXT=$(sh dumpsys notification --noredact | grep -o "사용 정보 접근'을 켜면[^\"]*" | head -1)
shot B1_030_home_no_usage 1
NOW_WINS=$(npets)
if [ "$NEW_SVC" -ge 1 ] && [ "$WTXT" -ge 1 ] && [ "$NOW_WINS" = 0 ]; then
  ok "0.2.9 → 0.3.0 저절로 전환" "새 판 깐 뒤 앱을 안 열어도 펫 서비스 ${NEW_SVC}개 · 위젯은 '돌아다니는 펫' 칸으로 바뀜(기록 ${WTXT}번) · 사용 정보 접근이 없어 펫 창 ${NOW_WINS}개(숨김) · 알림 '${NOTE_TXT:-없음}' · ${MIG:-전환 로그 없음}(B1)"
else
  no "0.2.9 → 0.3.0 저절로 전환" "서비스 ${NEW_SVC} · 위젯 칸 글 ${WTXT} · 펫 창 ${NOW_WINS} · ${MIG:-로그 없음}"
fi
# 앱을 열면(알림을 누른 것과 같음) 사용 정보 접근 화면이 바로 열림
sh am start -n $PKG/$NS.MainActivity --ez fix true > /dev/null; sleep 4
T_FIX=$(top); shot B2_030_open_usage 0
if echo "$T_FIX" | grep -qi "settings"; then ok "권한 화면 바로 열기" "앱 열자 → ${T_FIX}(B2) — 단계 안내 글 없이 화면만"; else no "권한 화면 바로 열기" "앞 화면 ${T_FIX}"; fi
sh appops set $PKG GET_USAGE_STATS allow
sh input keyevent KEYCODE_BACK; sleep 3
T_BACK=$(top)
# 서버와 안 이어진 시험 폰이라 앱이 잇기 페이지(브라우저)를 엶 → 뒤로
if ! echo "$T_BACK" | grep -q "$NS"; then sh input keyevent KEYCODE_BACK; sleep 2; T_BACK="$(top) (먼저 ${T_BACK%%/*} → 뒤로)"; fi
shot B3_030_settings_checks 1
CHK=$(count_text "다른 앱 위 표시|홈 화면 알기|접근성|알림|배터리|펫 서비스|기울기 센서|화면 바뀜|폰 다시 켤 때|새 판 스스로 받기")
BADN=$(count_text "막힘")
if echo "$T_BACK" | grep -q "$NS"; then ok "점검표" "돌아오면 앱 첫 화면 · 칸 이름 ${CHK}개 · '막힘' 글 ${BADN}개(B3)"; else no "점검표" "돌아온 화면 ${T_BACK}"; fi
sh input swipe 900 1700 900 500 300; sleep 1; shot B4_030_settings_scroll 0

# ================= 홈에서 펫이 돌아다님 =================
home 3
if wait_pets 10; then
  S1=$(stats); sleep 4; S2=$(stats)
  shot C1_home_pets 0
  X1=$(field "$S1" xs); X2=$(field "$S2" xs)
  if [ "$X1" != "$X2" ]; then ok "홈 화면에서 돌아다님" "펫 창 $(npets)개 · 4초 사이 가로 자리 ${X1} → ${X2}(C1)"; else no "홈 화면에서 돌아다님" "자리 그대로 ${X1}"; fi
else
  no "홈 화면에서 돌아다님" "펫 창이 안 나옴 · $(stats)"
fi
adb shell screenrecord --size 906x1088 --bit-rate 3000000 --time-limit 6 /sdcard/roam.mp4 < /dev/null > /dev/null 2>&1
adb pull /sdcard/roam.mp4 "$OUT/C_roam.mp4" > /dev/null 2>&1; sh rm -f /sdcard/roam.mp4
fi

# ================= 앱 위에 절대 안 올라옴: 여러 앱 두 번씩 + 홈 아이콘을 손가락으로 =================
comp() { sh cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$1" | tail -1; }
APPS=""
for p in com.android.settings com.android.contacts com.android.deskclock com.android.documentsui com.android.camera2 $PKG; do
  c=$(comp "$p"); echo "$c" | grep -q "/" && APPS="$APPS $c"
done
# 홈 화면(바닥 줄·바탕) 아이콘 자리: "가운데x 가운데y 이름" 줄들
icons() {
  dump_ui | tr '>' '\n' | grep 'package="com.android.launcher3"' | grep 'clickable="true"' | grep -v 'content-desc=""' \
    | grep -E 'class="android.widget.TextView"' | sed -E 's/.*content-desc="([^"]*)".*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\2 \3 \4 \5 \1/' \
    | awk '{printf "%d %d %s\n", ($1+$3)/2, ($2+$4)/2, $5}'
}
say ""; say "앱 열기 기록(폰 시계 — 앱을 연 때(START)부터 펫을 치운 때까지 · 그 숨김이 사용 정보 이벤트보다 늦은 때 · 폰 안에서 이 앱의 창 수를 거듭 셈):"; say ""
LEAK=0; WORST=0; RUNS=0; k=0; SLOW=0
launch_once() { # $1 = 이름표, $2 = 폰에서 돌릴 명령(앱 열기)
  k=$((k + 1))
  home 2; wait_pets 8 > /dev/null || true
  local pre z back first n ms lag app after T2 tag
  pre=$(npets)
  adb logcat -c
  adb shell screenrecord --size 906x1088 --bit-rate 3000000 --time-limit 3 /sdcard/leak.mp4 < /dev/null > /dev/null 2>&1 &
  local REC=$!; sleep 0.7
  S=$(sample_after "$2" 10)
  wait $REC 2>/dev/null
  adb pull /sdcard/leak.mp4 "$WORK/leak_$k.mp4" > /dev/null 2>&1; sh rm -f /sdcard/leak.mp4
  read -r z back first n <<< "$(echo "$S" | first_zero)"
  adb logcat -d -v epoch -s ActivityTaskManager:I mypet:I > "$WORK/launch.log"
  read -r ms lag app <<< "$(gate_ms < "$WORK/launch.log")"
  { echo "## $k $1"; grep -E "START u0|펫 숨김|펫 치움|펫 보임|Displayed" "$WORK/launch.log" | cut -c1-260; } >> "$OUT/launch_log.txt"
  after=$(npets); T2=$(top)
  RUNS=$((RUNS + 1))
  tag="$1"
  if is_home "$T2"; then
    # 앱이 바로 닫혀 홈으로 돌아옴(카메라 없는 에뮬레이터의 카메라 등) — 홈이라 펫이 다시 보이는 게 맞음
    say "- ${tag}: 숨는 데 ${ms}ms(이벤트 뒤 ${lag}ms) · 셈 ${first}개 → 0개 ${z}ms · 2초 뒤 앞 화면이 홈(앱이 바로 닫힘) · 펫 창 ${after}개"
    [ "$ms" -lt 0 ] && LEAK=$((LEAK + 1))
  else
    say "- ${tag}: 숨는 데 ${ms}ms(이벤트 뒤 ${lag}ms) · 셈 ${first}개 → 0개 ${z}ms · 그 뒤 다시 보임 ${back}번 · 2초 뒤 ${after}개(앞 ${T2%%/*})"
    if [ "$ms" -lt 0 ] || [ "$back" -gt 0 ] || [ "$after" -gt 0 ]; then LEAK=$((LEAK + 1)); fi
  fi
  [ "$ms" -gt "$WORST" ] && WORST=$ms
  [ "$ms" -gt 300 ] && SLOW=$((SLOW + 1))
  # 연 뒤 0~1.5초를 0.1초마다 한 장 → 한 장으로 모음(눈으로 확인)
  ffmpeg -v error -y -ss 0.6 -t 1.5 -i "$WORK/leak_$k.mp4" -vf "fps=10,scale=302:-1,tile=5x3" -frames:v 1 "$OUT/L$(printf %02d $k)_${tag// /_}.png" 2>/dev/null || true
}
for round in 1 2; do
  for c in $APPS; do launch_once "${c%%/*}" "am start -n $c"; done
done
# 사람처럼: 홈 화면 아이콘을 손가락으로 누름(누르는 순간 펫 창 밖 누름 → 촘촘히 봄)
home 2
ICONS=$(icons | head -4)
echo "$ICONS" > "$WORK/icons.txt"
while read -r ix iy iname; do
  [ -n "${ix:-}" ] || continue
  for round in 1 2; do launch_once "아이콘 ${iname}" "input tap $ix $iy"; done
done <<< "$ICONS"
say ""
if [ "$LEAK" = 0 ] && [ "$SLOW" = 0 ]; then ok "앱 위에 펫 0장" "${RUNS}번 열어 모두 숨김 · 가장 늦은 숨김 ${WORST}ms(앱을 연 때부터, 폰 시계) · 연속 사진 L01~L$(printf %02d $k)"
else no "앱 위에 펫 0장" "${RUNS}번 가운데 남음 ${LEAK}번 · 300ms 넘김 ${SLOW}번 · 가장 늦은 숨김 ${WORST}ms"; fi
home 2

# ================= 최근 앱 =================
wait_pets 8 > /dev/null || true
adb logcat -c
S=$(sample_after "input keyevent KEYCODE_APP_SWITCH" 30); read -r z back first n <<< "$(echo "$S" | first_zero)"
shot D1_recents_from_home 0; RC=$(mlog "시스템 창 닫기" 2)
# 폰 시계(부팅 뒤 초)로: 최근 앱 키를 낸 때 → 알림을 받은 때 · 펫을 치운 때
T0=$(echo "$S" | awk '$1 == "T0" {print $2}')
RT=$(adb logcat -d -v monotonic -s mypet:I | python3 -c '
import sys
t0 = float(sys.argv[1]); got = hid = None
for l in sys.stdin:
    p = l.split()
    try: t = float(p[0])
    except Exception: continue
    if got is None and "recentapps" in l: got = t
    if hid is None and "펫 숨김" in l: hid = t
f = lambda t: str(int(round((t - t0) * 1000))) if t is not None else "-1"
print(f(got), f(hid))' "${T0:-0}")
read -r rgot rhid <<< "$RT"
if [ "$rhid" -ge 0 ] && [ "$rhid" -le 300 ] && [ "$back" = 0 ]; then ok "홈에서 연 최근 앱" "키 낸 뒤 알림 ${rgot}ms · 펫 숨김 ${rhid}ms · 셈 0개 ${z}ms(D1)"
else no "홈에서 연 최근 앱" "키 낸 뒤 알림 ${rgot}ms · 펫 숨김 ${rhid}ms · 셈 0개 ${z}ms · 다시 보임 ${back} · ${RC:-알림 로그 없음}"; fi
home 3; wait_pets 8 > /dev/null; BACKN=$(npets)
[ "$BACKN" -gt 0 ] && ok "최근 앱 → 홈 키" "다시 펫 창 ${BACKN}개" || no "최근 앱 → 홈 키" "펫이 안 돌아옴 · $(stats | cut -c1-200)"
# 최근 앱 → 뒤로(앱을 고르지 않고 홈으로) — 런처가 알림을 안 보냄. 숨긴 채 있다가 6초(OVERVIEW_MAX) 뒤 다시 나와야 함
adb logcat -c
sh input keyevent KEYCODE_APP_SWITCH; sleep 1.5; RB0=$(sh cat /proc/uptime | cut -d' ' -f1); sh input keyevent KEYCODE_BACK; sleep 2
MIDN=$(npets); MIDTOP=$(top); shot D1b_recents_back 0
wait_pets 12 > /dev/null; LATEN=$(npets); RB1=$(sh cat /proc/uptime | cut -d' ' -f1)
RBL=$(mlog "시스템 창 닫기\|최근 앱\|펫 보임" 6)
if [ "$LATEN" -gt 0 ]; then ok "최근 앱 → 뒤로(앱 안 고름)" "뒤로 2초 뒤 펫 창 ${MIDN}개(앞 ${MIDTOP}) · 다시 나옴 펫 창 ${LATEN}개(뒤로 뒤 약 $(python3 -c "print(round(${RB1}-${RB0},1))")초 안) · ${RBL}"
else no "최근 앱 → 뒤로(앱 안 고름)" "펫이 안 돌아옴 · ${RBL}"; fi
home 3
sh am start -n "$(echo $APPS | cut -d' ' -f1)" > /dev/null; sleep 3
S=$(sample_after "input keyevent KEYCODE_APP_SWITCH" 10); read -r z back first n <<< "$(echo "$S" | first_zero)"
shot D2_recents_from_app 0
if [ "$first" = 0 ] && [ "$back" = 0 ]; then ok "앱에서 연 최근 앱" "처음부터 끝까지 0개(D2)"; else no "앱에서 연 최근 앱" "처음 ${first}개 · 다시 보임 ${back}번 · 0개가 된 때 ${z}"; fi
home 3

# ================= 알림창 · 잠금 · 키보드 =================
wait_pets 8 > /dev/null
sh cmd statusbar expand-notifications; sleep 2; shot D3_shade 0; SH_N=$(npets)
note "알림창 내림" "알림창이 펫 창보다 위라 펫을 덮음(D3) · 그 동안 펫 창 ${SH_N}개(알림창 아래에 깔림 — 알림창이 내려온 것은 사용 정보로 알 수 없음)"
sh cmd statusbar collapse; sleep 2
# 잠금: 시험 동안만 PIN(1111)을 걸어 잠금 화면이 실제로 뜨게(에뮬레이터 기본은 잠금 없음) — 끝나면 풂
sh locksettings set-pin 1111 > /dev/null 2>&1
sh input keyevent KEYCODE_SLEEP; sleep 7; sh input keyevent KEYCODE_WAKEUP; sleep 3
KG=$( (sh dumpsys activity activities; sh dumpsys window) | grep -m1 -o "mKeyguardShowing=[a-z]*")
LK=$(npets); shot D4_lock 0
if echo "$KG" | grep -q true; then
  [ "$LK" = 0 ] && ok "잠금 화면" "${KG} · 펫 창 0개(D4)" || no "잠금 화면" "${KG} · 펫 창 ${LK}개"
else
  note "잠금 화면" "잠금 화면이 안 뜸(${KG:-?}) — 못 봄(D4)"
fi
sh wm dismiss-keyguard; sleep 2; sh input text 1111; sh input keyevent KEYCODE_ENTER; sleep 3
sh locksettings clear --old 1111 > /dev/null 2>&1
home 3
wait_pets 8 > /dev/null; UL=$(npets)
[ "$UL" -gt 0 ] && ok "잠금 풂 → 홈" "다시 펫 창 ${UL}개" || no "잠금 풂 → 홈" "펫이 안 돌아옴"
# 홈 화면 검색(앱 서랍 검색창)에 키보드
W=${BIG%x*}; H=${BIG#*x}
sh input swipe $((W / 2)) $((H * 85 / 100)) $((W / 2)) $((H * 20 / 100)) 300; sleep 2
# 앱 서랍 위 '앱 검색' 칸(런처 안 — 다른 앱이 아님). 아이콘 이름 'Search'(검색 앱)는 누르지 않음
adb logcat -c
tap_text "Search apps|앱 검색" > /dev/null 2>&1; sleep 3
IME=$(sh dumpsys input_method | grep -m1 "mInputShown=" | grep -o "mInputShown=[a-z]*")
KB=$(npets); KT=$(top); KL=$(mlog "키보드" 1); shot D5_keyboard 0
if echo "$IME" | grep -q true && is_home "$KT"; then
  [ "$KB" = 0 ] && ok "키보드 뜸(홈 화면 앱 검색)" "앞 화면 런처 그대로 · ${IME} · 펫 창 0개 · ${KL:-키보드 기록 없음}(D5)" || no "키보드 뜸(홈 화면 앱 검색)" "${IME} · 펫 창 ${KB}개 · ${KL}"
elif echo "$IME" | grep -q true; then
  note "키보드 뜸" "키보드는 떴지만 앞 화면이 ${KT%%/*}(런처 아님) — 다른 앱이라 펫 창 ${KB}개(D5)"
else
  note "키보드 뜸(홈 검색)" "키보드를 못 띄움(${IME:-?}) — 이 장면은 못 봄(D5)"
fi
sh input keyevent KEYCODE_BACK; sleep 1; sh input keyevent KEYCODE_BACK; sleep 1; home 3

# ================= 앱 아이콘 · 알림 작은 아이콘 =================
WH=$(sh wm size | grep -o '[0-9]*x[0-9]*' | tail -1); SW=${WH%x*}; SHH=${WH#*x}
sh input swipe $((SW / 2)) $((SHH * 9 / 10)) $((SW / 2)) $((SHH / 5)) 300; sleep 2
IB=$(find_bounds "아이콘펫"); shot I1_app_icon 0
if [ -n "$IB" ]; then
  read -r ix1 iy1 ix2 iy2 <<< "$IB"
  sips -c $(( iy2 - iy1 )) $(( ix2 - ix1 )) --cropOffset $iy1 $ix1 "$OUT/I1_app_icon.png" --out "$OUT/I1b_app_icon_crop.png" > /dev/null 2>&1
  ok "앱 아이콘" "모든 앱 목록의 '아이콘펫' 칸 [$ix1,$iy1][$ix2,$iy2](I1 · 확대 I1b)"
else no "앱 아이콘" "모든 앱 목록에서 '아이콘펫' 칸을 못 찾음(I1)"; fi
home 2
sh cmd statusbar expand-notifications; sleep 2; shot I2_notification_icon 0; sh cmd statusbar collapse; sleep 1
note "알림 작은 아이콘" "알림창을 내린 사진(I2) — 펫 알림 머리의 흰 루키 모양"
home 2

if [ "$ONLY" = gate ]; then echo "== 끝 (fail=$fail)"; cat "$R"; exit $fail; fi

# ================= 만지기: 누르기 · 찌르기 · 문지르기 · 끌기 · 던지기 · 길게 누르기 =================
svc HOLD --es act idle --es packs 루키; sleep 2; home 2; wait_pets 8 > /dev/null
read -r n px py pw ph <<< "$(petwins)"
CX=$((px + pw / 2)); CY=$((py + ph * 6 / 10))
adb logcat -c
sh input tap $CX $CY; sleep 1.2; shot E1_tap 0
T=$(top); TAP=$(mlog "누름" 1)
if ! echo "$T" | grep -q "$NS" && [ -n "$TAP" ]; then ok "누르면 반응(설정 안 감)" "앞 화면 ${T} 그대로 · ${TAP}(E1)"; else no "누르면 반응(설정 안 감)" "앞 화면 ${T} · ${TAP:-누름 로그 없음}"; fi
sleep 3
for _ in 1 2 3 4 5; do sh input tap $CX $CY; sleep 0.25; done
sleep 0.4; shot E2_poke 0; POKE=$(mlog "누름" 5)
echo "$POKE" | grep -q "FLEE" && ok "빨리 찌르기 → 아야·도망" "${POKE}(E2)" || no "빨리 찌르기 → 아야·도망" "${POKE}"
sleep 4; svc HOLD --es act idle; sleep 1
read -r n px py pw ph <<< "$(petwins)"; CX=$((px + pw / 2)); CY=$((py + ph * 6 / 10))
adb logcat -c
sh input motionevent DOWN $CX $CY
for i in 1 2 3 4 5 6 7 8; do sh input motionevent MOVE $((CX + (i % 2 == 0 ? -40 : 40))) $((CY + (i % 3) * 3)); sleep 0.05; done
sh input motionevent UP $CX $CY
sleep 0.8; shot E3_rub 0; RUB=$(mlog "문지름" 2)
[ -n "$RUB" ] && ok "문지르기 → 좋아함" "${RUB}(E3)" || no "문지르기 → 좋아함" "문지름 로그 없음"
sleep 3
read -r n px py pw ph <<< "$(petwins)"; CX=$((px + pw / 2)); CY=$((py + ph * 6 / 10))
sh input motionevent DOWN $CX $CY
for i in $(seq 1 12); do sh input motionevent MOVE $((CX - i * 30)) $((CY - i * 50)); sleep 0.04; done
sleep 0.3; shot E4_drag 0
read -r n dx dy dw dh <<< "$(petwins)"
sh input motionevent UP $((CX - 360)) $((CY - 600))
if [ $((py - dy)) -gt 300 ]; then ok "끌기" "펫 창 위 ${py} → 끄는 중 ${dy}(E4)"; else no "끌기" "펫 창 위 ${py} → ${dy}"; fi
sleep 3
read -r n px py pw ph <<< "$(petwins)"; CX=$((px + pw / 2)); CY=$((py + ph * 6 / 10))
sh input swipe $CX $CY $((CX + 500)) $((CY - 700)) 60; sleep 0.25
read -r n tx ty tw th <<< "$(petwins)"; shot E5_throw 0
if [ "$ty" -lt "$py" ] || [ $((tx - px)) -gt 150 ]; then ok "던지기" "놓은 뒤 0.25초 창 자리 (${px},${py}) → (${tx},${ty})(E5)"; else no "던지기" "(${px},${py}) → (${tx},${ty})"; fi
sleep 5
read -r n px py pw ph <<< "$(petwins)"; CX=$((px + pw / 2)); CY=$((py + ph * 6 / 10))
sh input swipe $CX $CY $CX $CY 1200; sleep 2
T=$(top); shot E6_longpress_menu 0
echo "$T" | grep -q "MenuActivity" && ok "길게 누르면 펫 메뉴" "${T}(E6)" || no "길게 누르면 펫 메뉴" "앞 화면 ${T}"
sh input keyevent KEYCODE_BACK; sleep 1; home 3

# ================= 기울기(에뮬레이터 센서 값) · 떨림 재기 =================
svc HOLD --es act idle; sleep 1; wait_pets 8 > /dev/null
adb emu sensor set acceleration 0:9.8:0 > /dev/null; sleep 2
S0=$(stats); X0=$(field "$S0" xs)
adb emu sensor set acceleration 8.5:4.9:0 > /dev/null; sleep 6
S1=$(stats); X1=$(field "$S1" xs); shot F1_tilt_left 0
adb emu sensor set acceleration -8.5:4.9:0 > /dev/null; sleep 6
S2=$(stats); X2=$(field "$S2" xs); shot F2_tilt_right 0
adb emu sensor set acceleration 0:9.8:0 > /dev/null; sleep 2
if [ "${X1%%,*}" -lt "${X0%%,*}" ] && [ "${X2%%,*}" -gt $(( ${X1%%,*} + 300 )) ]; then ok "기울이면 미끄러짐" "가로 자리 ${X0} → 왼쪽 기울임 ${X1} → 오른쪽 ${X2} · g=$(field "$S1" g)/$(field "$S2" g)(F1·F2)"
elif [ "${X2%%,*}" -gt $(( ${X1%%,*} + 300 )) ]; then ok "기울이면 미끄러짐" "왼쪽 기울임 ${X1}(이미 왼쪽 끝 ${X0}) → 오른쪽 ${X2} · g=$(field "$S2" g)(F1·F2)"
else no "기울이면 미끄러짐" "${X0} → 왼쪽 ${X1} → 오른쪽 ${X2} · g=$(field "$S1" g)/$(field "$S2" g)"; fi
# 떨림: 서 있는 펫 + 책상 위 잡음 · 손에 든 떨림(30° ± 4°) — 15번 바꾸며 자리·각도
jitter() {
  local xs="" ys="" ds="" s
  for k in $(seq 1 15); do
    for v in "$@"; do adb emu sensor set acceleration "$v" > /dev/null; done
    s=$(stats); xs="$xs $(field "$s" xs)"; ys="$ys $(field "$s" ys)"; ds="$ds $(field "$s" degs)"
  done
  python3 -c '
import sys
def sp(v):
    a = [float(x.split(",")[0]) for x in v.split()]
    return max(a) - min(a)
print(f"{sp(sys.argv[1]):.0f} {sp(sys.argv[2]):.0f} {sp(sys.argv[3]):.1f}")' "$xs" "$ys" "$ds"
}
adb emu sensor set acceleration 0:9.8:0 > /dev/null; sleep 3
read -r jx jy jd <<< "$(jitter 0.25:9.79:0.1 -0.25:9.8:-0.1 0.1:9.78:0.2)"
if [ "$jx" = 0 ] && [ "$jy" = 0 ] && [ "$jd" = "0.0" ]; then ok "떨림: 서 있을 때 + 센서 잡음" "가로 ${jx}px · 세로 ${jy}px · 몸 각도 ${jd}° 흔들림"; else no "떨림: 서 있을 때 + 센서 잡음" "가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°"; fi
read -r jx jy jd <<< "$(jitter -4.3:8.4:0.5 -5.5:7.8:0.5 -4.9:8.6:0.3)"
if [ "$jx" = 0 ] && [ "$jy" = 0 ] && [ "$jd" = "0.0" ]; then ok "떨림: 손에 든 30° ± 4°" "가로 ${jx}px · 세로 ${jy}px · 몸 각도 ${jd}°"; else no "떨림: 손에 든 30° ± 4°" "가로 ${jx}px · 세로 ${jy}px · 각도 ${jd}°"; fi
adb emu sensor set acceleration 0:9.8:0 > /dev/null; sleep 2
# 칸마다 몸 크기·자리: 서 있는 펫을 3초 찍어 칸마다 몸 테두리(발끝·머리)를 잼(배경 = 펫을 숨긴 사진)
svc HOLD --es act idle; sleep 2
svc HIDE; sleep 2; adb exec-out screencap -p > "$WORK/bg.png"; svc SHOW; sleep 3
read -r n qx qy qw qh <<< "$(petwins)"
adb shell screenrecord --bit-rate 8000000 --time-limit 3 /sdcard/idle.mp4 < /dev/null > /dev/null 2>&1
adb pull /sdcard/idle.mp4 "$WORK/idle.mp4" > /dev/null 2>&1; sh rm -f /sdcard/idle.mp4
read -r n rx ry rw rh <<< "$(petwins)"
mkdir -p "$WORK/idle"; ffmpeg -v error -i "$WORK/idle.mp4" -vf fps=10 "$WORK/idle/%03d.png"
if [ "$qx $qy" = "$rx $ry" ] && [ -n "$qw" ]; then
  for f in "$WORK"/idle/*.png; do body_box "$f" "$WORK/bg.png" "$qx $qy $qw $qh"; done > "$WORK/idle_boxes.txt"
  read -r fb fh fn <<< "$(python3 -c '
import sys
r = [list(map(int, l.split())) for l in open(sys.argv[1]) if l.strip()]
if not r: print("-1 -1 0"); sys.exit()
b = [x[0] for x in r]; h = [x[0] - x[1] for x in r]
print(max(b) - min(b), max(h) - min(h), len(r))' "$WORK/idle_boxes.txt")"
  cp "$WORK/idle_boxes.txt" "$OUT/G_idle_boxes.txt"
  if [ "$fn" -gt 10 ] && [ "$fb" -le 2 ]; then ok "칸마다 발끝 자리" "서 있는 펫 ${fn}칸 · 발끝 높이 흔들림 ${fb}px · 키 차이 ${fh}px(쉬는 동작의 숨쉬기 포함, G_idle_boxes.txt)"; else no "칸마다 발끝 자리" "칸 ${fn} · 발끝 흔들림 ${fb}px · 키 차이 ${fh}px"; fi
else
  note "칸마다 발끝 자리" "찍는 사이 펫 창이 움직여(${qx},${qy} → ${rx},${ry}) 못 잼"
fi
svc HOLD; sleep 1

# ================= 접은 화면(폴드 바뀜) · 점검표 =================
sh wm size $SMALL; sleep 6; home 3
wait_pets 10 > /dev/null; FN=$(npets); shot H1_folded 0
[ "$FN" -gt 0 ] && ok "접은 화면에서도 돎" "펫 창 ${FN}개(H1)" || no "접은 화면에서도 돎" "펫 창 0"
sh wm size reset; sleep 6; home 3
# 권한을 끄면 점검표 칸이 빨갛게 · 펫 숨김 → 켜면 됨
sh am force-stop org.chromium.webview_shell > /dev/null 2>&1
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2; sh input keyevent KEYCODE_BACK; sleep 2; home 2
sh appops set $PKG GET_USAGE_STATS ignore; sleep 4
OFF_N=$(npets)
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 3
T=$(top); shot H2_checks_usage_off 0
# 권한 화면에서 뒤로 → 앱 첫 화면(뒤로는 한 번만 — 더 누르면 앱을 나가 홈)
sh input keyevent KEYCODE_BACK; sleep 3
top | grep -q "$NS" || sleep 2
B1N=$(count_text "막힘"); B1T=$(top); shot H2b_checks_usage_off_back 0
sh input keyevent KEYCODE_BACK; sleep 2
sh appops set $PKG GET_USAGE_STATS allow; home 3; wait_pets 8 > /dev/null; ON_N=$(npets)
app_front > /dev/null; shot H3_checks_usage_on 0
B2N=$(count_text "막힘")
if [ "$OFF_N" = 0 ] && [ "$ON_N" -gt 0 ] && [ "$B1N" -gt "$B2N" ]; then ok "점검표: 권한 끄고 켜기" "사용 정보 끔 → 펫 창 0개 · 앱을 열자 ${T%%/*} 권한 화면(H2) · 뒤로 오면 '막힘' 글 ${B1N}개(머리·칸·까닭 합, H2b) → 켬 → 펫 창 ${ON_N}개 · '막힘' 글 ${B2N}개(H3)"; else no "점검표: 권한 끄고 켜기" "끔: 펫 창 ${OFF_N}·막힘 ${B1N}·앞 ${T} → ${B1T} · 켬: 펫 창 ${ON_N}·막힘 ${B2N}"; fi
# 점검표 칸 수(마지막 줄 칸이 사라지지 않는지): 칸 이름 10개가 모두 화면 나무에 있어야 함(펼친 상태, 위에서부터)
NAMES="다른 앱 위 표시|홈 화면 알기|접근성|알림|배터리|펫 서비스|기울기 센서|화면 바뀜|폰 다시 켤 때|새 판 스스로 받기"
TILES=$(dump_ui | tr '>' '\n' | grep -oE "text=\"($NAMES)[^\"]*\"" | sort -u | wc -l | tr -d ' ')
INSTALL_H=$(dump_ui | tr '>' '\n' | grep 'text="새 판 스스로 받기"' | grep -o 'bounds="[^"]*"' | head -1)
[ "$TILES" -ge 10 ] && ok "점검표 칸 모두 보임" "칸 이름 ${TILES}개 · 마지막 칸 '새 판 스스로 받기' ${INSTALL_H:-자리 없음}(H3)" || no "점검표 칸 모두 보임" "칸 이름 ${TILES}개 · 새 판 칸 ${INSTALL_H:-없음}"
home 2
# 앱이 죽었다 다시 켜짐(앞 서비스가 START_STICKY)
sh kill -9 "$(sh pidof $PKG)" 2>/dev/null; sleep 12; home 3
wait_pets 15 > /dev/null; RN=$(npets); RS=$(pet_service)
[ "$RN" -gt 0 ] && ok "앱이 죽은 뒤 다시 켜짐" "서비스 ${RS}개 · 펫 창 ${RN}개" || note "앱이 죽은 뒤 다시 켜짐" "27초 안에 안 돌아옴(서비스 ${RS}) — 안드로이드가 다시 켜는 때는 기기마다 다름"

echo "== 끝 (fail=$fail)"
cat "$R"
exit $fail
