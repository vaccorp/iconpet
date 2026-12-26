#!/bin/bash
# 아이콘펫 안드로이드 홈 화면 위젯 시험(창 없는 헤드리스 에뮬레이터 -no-window).
# 확인하는 것:
#  1) 앱 설치·실행 전후로 사용자 배경화면이 그대로인지(dumpsys wallpaper + 배경 픽셀 비교, PetWall 비활성화)
#  2) 설정 화면에서 배경화면 바꾸기/걸기·홈 쪽 지정이 빠지고 [홈 화면 위젯]이 나오는지(다른 앱 위 방식은 예전 그대로 남음)
#  3) 홈 화면에 위젯을 올린 뒤 위젯 안에서 펫 동작이 실제로 돌아가는지(연속 사진 픽셀 변화 + 4초 짧은 영상 widget_move.mp4)
#  4) 위젯을 누르면 아이콘펫 앱이 열리는지
#  5) 앱 설정의 펫 크기(%)·펫 고르기가 위젯에 바로 반영되는지
#  6) 홈 화면에서 위젯 칸 크기 바꾸기(길게 눌러 테두리 끌기)가 되는지
#  7) 이미 이전 판 라이브 배경(PetWall)과 저장해 둔 배경 사진(wall_bg.jpg)을 쓰던 기기에서 저장된 사진으로 되돌리는지
# 쓰는 법: bash android/tools/widget_e2e.sh <결과 폴더>
set -uo pipefail

OUTROOT=${1:?결과 폴더를 주세요}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
APK=$REPO/android/app/build/outputs/apk/side/release/app-side-release.apk
[ -f "$APK" ] || { echo "side apk 없음: $APK"; exit 1; }

API=36
PORT=5584
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "$SDK"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$("$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r')
PKG=${PKG:-kr.co.vaccorp.mypet.mac}

mkdir -p "$OUTROOT"
OUT=$(cd "$OUTROOT" && pwd)
WORK=$OUT/.work
rm -rf "$WORK"
mkdir -p "$WORK"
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

cleanup() {
  adb logcat -d > "$OUT/logcat.txt" 2>/dev/null || true
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 3
  if [ -n "${EMU:-}" ]; then
    pkill -9 -P "$EMU" 2>/dev/null || true
    kill -9 "$EMU" 2>/dev/null || true
  fi
  pkill -9 -f "emulator.*-avd w$API" 2>/dev/null || true
  pkill -9 -f "qemu-system.*w$API" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

# ---- 1) 시험용 펫 묶음 준비(루키·냥키·멍키)
mkdir -p "$WORK/packs"
for c in rooki:루키 nyangky:냥키 mungky:멍키; do
  bash "$REPO/android/tools/make_test_pack.sh" "$REPO/assets/characters/${c%%:*}" "${c##*:}" "$WORK/packs/${c%%:*}.zip" > "$WORK/packs.log" 2>&1 || {
    echo "시험 묶음 만들기 실패: ${c%%:*}"; exit 1
  }
done

# ---- 2) 창 없는 헤드리스 에뮬레이터 켜기(-no-window)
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
tag.display=Default Android System Image
hw.lcd.width=904
hw.lcd.height=2316
hw.lcd.density=420
hw.ramSize=2048
disk.dataPartition.size=3G
hw.keyboard=yes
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
nohup emulator -avd w$API -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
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
sh input keyevent KEYCODE_WAKEUP
sh wm dismiss-keyguard
sleep 8

shot() { sleep "${2:-1}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
top() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
find_bounds() { # 정규식(대소문자 무시)으로 text 또는 content-desc 매칭해 "x0 y0 x1 y1"
  dump_ui | tr '>' '\n' | grep -iE "(text|content-desc)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'
}
tap_text() {
  local b
  b=$(find_bounds "$1")
  [ -n "$b" ] || return 1
  set -- $b
  sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 ))
}
# 두 프레임에서 실제로 움직인 펫의 중심 "cx cy" (없으면 빈 글)
anim_center() {
  local f1=$WORK/_a1.png f2=$WORK/_a2.png
  adb exec-out screencap -p > "$f1"
  sleep 0.25
  adb exec-out screencap -p > "$f2"
  python3 - "$f1" "$f2" <<'PY'
import sys, zlib, struct
def read_png(path):
    data = open(path, "rb").read()
    pos = 8; w = h = 0; idat = bytearray()
    while pos < len(data):
        ln = struct.unpack(">I", data[pos:pos+4])[0]
        tp = data[pos+4:pos+8]; chunk = data[pos+8:pos+8+ln]; pos += 12 + ln
        if tp == b"IHDR": w, h, bd, ct = struct.unpack(">IIBB", chunk[:10])
        elif tp == b"IDAT": idat.extend(chunk)
    raw = zlib.decompress(bytes(idat)); bpp = 4 if ct == 6 else 3; stride = w * bpp
    rows = []; prev = bytearray(stride); i = 0
    for _ in range(h):
        ft = raw[i]; i += 1; cur = bytearray(raw[i:i+stride]); i += stride
        if ft == 1:
            for x in range(bpp, stride): cur[x] = (cur[x] + cur[x-bpp]) & 0xff
        elif ft == 2:
            for x in range(stride): cur[x] = (cur[x] + prev[x]) & 0xff
        elif ft == 3:
            for x in range(stride): cur[x] = (cur[x] + (((cur[x-bpp] if x>=bpp else 0) + prev[x]) >> 1)) & 0xff
        elif ft == 4:
            for x in range(stride):
                a = cur[x-bpp] if x>=bpp else 0; b = prev[x]; c = prev[x-bpp] if x>=bpp else 0
                p = a + b - c; pa, pb, pc = abs(p-a), abs(p-b), abs(p-c)
                cur[x] = (cur[x] + (a if (pa<=pb and pa<=pc) else (b if pb<=pc else c))) & 0xff
        rows.append(bytes(cur)); prev = cur
    return w, h, bpp, rows
w, h, bpp, fa = read_png(sys.argv[1])
_, _, _, fb = read_png(sys.argv[2])
xs, ys = [], []
for y in range(120, h - 220, 3):
    ra, rb = fa[y], fb[y]
    for x in range(20, w - 20, 3):
        o = x * bpp
        if abs(ra[o]-rb[o]) + abs(ra[o+1]-rb[o+1]) + abs(ra[o+2]-rb[o+2]) > 20:
            xs.append(x); ys.append(y)
if len(xs) >= 15:
    print(f"{min(xs)} {min(ys)} {max(xs)} {max(ys)}")
PY
}

# Launcher3 뷰 트리에서 우리 위젯(app:id/widget_root 의 부모 AppWidgetHostView) 크기 "w h"
launcher_widget_wh() {
  sh dumpsys activity com.android.launcher3 | python3 -c '
import sys, re
lines = sys.stdin.read().splitlines()
rx = re.compile(r"(\s*)\S*AppWidgetHostView\{[^}]*\s(-?\d+),(-?\d+)-(-?\d+),(-?\d+)")
hosts = []
for i, l in enumerate(lines):
    m = rx.match(l)
    if m:
        ind = len(m.group(1))
        w = int(m.group(4)) - int(m.group(2))
        h = int(m.group(5)) - int(m.group(3))
        for j in range(i + 1, min(len(lines), i + 25)):
            if len(lines[j]) - len(lines[j].lstrip()) <= ind and lines[j].strip():
                break
            if "widget_root" in lines[j] or "slot_0" in lines[j]:
                hosts.append((w, h))
                break
if hosts:
    print(f"{hosts[-1][0]} {hosts[-1][1]}")
'
}

# Launcher3 길게 누른 뒤 뜨는 AppWidgetResizeFrame 의 절대 화면 좌표 "x0 y0 x1 y1"
resize_frame_box() {
  sh dumpsys activity com.android.launcher3 | python3 -c '
import sys, re
m = re.search(r"AppWidgetResizeFrame\{[^}]*\s(-?\d+),(-?\d+)-(-?\d+),(-?\d+)", sys.stdin.read())
if m:
    print(" ".join(m.groups()))
'
}

goto_widget() { # 홈 화면으로 나간 뒤 움직이는 위젯이 있는 쪽으로 넘겨 펫 바운딩 상자 "x0 y0 x1 y1" 반환
  local b
  sh input keyevent KEYCODE_HOME; sleep 1.8
  b=$(anim_center)
  if [ -n "$b" ]; then echo "$b"; return 0; fi
  for _ in 1 2 3; do
    sh input swipe 800 1100 120 1100 260; sleep 1.5
    b=$(anim_center)
    if [ -n "$b" ]; then echo "$b"; return 0; fi
  done
  return 1
}

{
  echo "# 홈 화면 위젯 시험 — API $API · 904×2316 · $(date '+%Y-%m-%d %H:%M')"
  echo
  echo "| 장면 | 결과 | 본 것 |"
  echo "|---|---|---|"
} > "$R"

wall_comp() { sh dumpsys wallpaper | grep -m1 "mWallpaperComponent=" | sed 's/.*mWallpaperComponent=//'; }

# ---- 장면 1: 앱 깔기 전 사용자 홈 배경화면 기록
sh input keyevent KEYCODE_HOME
sleep 3
# 혹시 런처 처음 안내 풍선이 있으면 닫음
tap_text "Got it|OK|확인" > /dev/null 2>&1 || true
sh input keyevent KEYCODE_HOME
shot 01_home_before 2
WALL_BEFORE=$(wall_comp)
echo "설치 전 배경: $WALL_BEFORE"

# ---- 장면 2: 앱 설치 + 묶음 넣기 + 설정 화면 점검
adb install -r -g "$APK" > /dev/null || { no "앱 설치" "adb install 실패"; exit 1; }
# 실제 새로 까는 폰은 '다른 앱 위에 표시'가 꺼져 있음(adb install -g 는 이것도 켜 버림) → 꺼서 새 사용자와 같게
sh appops set $PKG SYSTEM_ALERT_WINDOW deny
APP_UID=$(sh stat -c %u /data/data/$PKG)
NOW=$(date +%s); Z=$(printf '0%.0s' $(seq 64))
printf '{"self":{"t":"%s","at":%s,"opened":%s}}' "$Z" "$NOW" "$NOW" > "$WORK/sync.json"
adb push "$WORK/sync.json" /data/local/tmp/sync.json > /dev/null
sh mkdir -p /data/data/$PKG/files/inbox
sh cp /data/local/tmp/sync.json /data/data/$PKG/files/sync.json
for z in "$WORK/packs"/*.zip; do
  adb push "$z" /data/local/tmp/ > /dev/null
  sh cp "/data/local/tmp/$(basename "$z")" /data/data/$PKG/files/inbox/
done
sh chown -R "$APP_UID:$APP_UID" /data/data/$PKG/files
sh restorecon -R /data/data/$PKG/files
adb logcat -c

sh am start -W -n $PKG/$NS.MainActivity > /dev/null
sleep 6
shot 02_app_main 1
UI_MAIN=$(dump_ui)
BAD_WORDS=$(echo "$UI_MAIN" | tr '>' '\n' | grep -cE 'text="(배경화면 바꾸기|홈 화면 배경|홈 화면 배경으로 걸기|배경 사진 고르기|나올 쪽)"' || true)
HAS_WIDGET_BTN=$(echo "$UI_MAIN" | grep -c '홈 화면에 위젯 올리기' || true)
WALL_AFTER_APP=$(wall_comp)
WALL_COMP_STATE=$(sh pm get-component-enabled-setting $PKG/$NS.PetWall 2>/dev/null || true)

if [ "$BAD_WORDS" = "0" ] && [ "$HAS_WIDGET_BTN" -ge 1 ]; then
  ok "설정 화면 정리" "배경/오버레이 옛 항목 ${BAD_WORDS}개 · [홈 화면에 위젯 올리기] 있음"
else
  no "설정 화면 정리" "옛 항목 ${BAD_WORDS}개 · 위젯 단추 ${HAS_WIDGET_BTN}"
fi

# 어두운 모드 설정 화면도 찍기
sh cmd uimode night yes; sleep 2
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot 02b_app_main_dark 2
sh cmd uimode night no; sleep 2
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
sleep 2

# ---- 장면 3: 홈 화면에 위젯 올리기
tap_text "홈 화면에 위젯 올리기"
sleep 2
shot 03_widget_pin_sheet 1
PINNED=0
for label in "Add to Home screen" "Add automatically" "홈 화면에 추가" "추가"; do
  if tap_text "$label"; then PINNED=1; break; fi
done
sleep 3
# 먼저 홈 1페이지(설치 전과 같은 쪽)를 찍어 패럴랙스 없는 배경 픽셀도 그대로인지 확인한 뒤 위젯이 놓인 쪽으로 이동
sh input keyevent KEYCODE_HOME
sleep 1.8
shot 03b_home_page1_after 0
# 위젯이 새 쪽에 놓이면 런처가 배경을 옆으로 밀어(시차) 픽셀이 달라 보이므로, 옆 쪽도 찍어 설치 전과 같은 쪽의 배경으로 비교한다
sh input swipe 120 1100 800 1100 260; sleep 1.5
shot 03c_home_pageL_after 0
sh input swipe 120 1100 800 1100 260; sleep 1.5
shot 03d_home_pageLL_after 0
WBOX=$(goto_widget || true)
shot 04_home_widget_f1 0
sleep 0.25
shot 05_home_widget_f2 0
sleep 0.25
shot 06_home_widget_f3 0
sleep 0.25
shot 07_home_widget_f4 0

# 4초 짧은 영상 녹화(홈 화면에서 펫이 움직이는 모습)
adb shell screenrecord --size 720x1844 --bit-rate 2000000 --time-limit 4 /sdcard/widget_move.mp4 < /dev/null > /dev/null 2>&1 || true
adb pull /sdcard/widget_move.mp4 "$OUT/widget_move.mp4" > /dev/null 2>&1 || true
sh rm -f /sdcard/widget_move.mp4

WALL_AFTER_WIDGET=$(wall_comp)
WLOG=$(adb logcat -d -s mypet:* | grep "위젯 #" | tail -1)

# 파이썬으로: ① 배경화면 픽셀 유지(위젯 영역 밖 상단 띠 y=180..300 비교) ② 위젯 영역 안 프레임 애니메이션 픽셀 변화 검증
PY_CHECK=$(python3 - "$OUT" ${WBOX:-200 400 700 900} <<'PY'
import sys, zlib, struct

out_dir = sys.argv[1]
wx0, wy0, wx1, wy1 = map(int, sys.argv[2:6])

def read_png_rgba(path):
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos = 8
    w = h = 0
    idat = bytearray()
    while pos < len(data):
        ln = struct.unpack(">I", data[pos:pos+4])[0]
        tp = data[pos+4:pos+8]
        chunk = data[pos+8:pos+8+ln]
        pos += 12 + ln
        if tp == b"IHDR":
            w, h, bd, ct = struct.unpack(">IIBB", chunk[:10])
        elif tp == b"IDAT":
            idat.extend(chunk)
        elif tp == b"IEND":
            break
    raw = zlib.decompress(bytes(idat))
    bpp = 4 if ct == 6 else 3
    stride = w * bpp
    rows = []
    prev = bytearray(stride)
    i = 0
    for _ in range(h):
        ft = raw[i]; i += 1
        cur = bytearray(raw[i:i+stride]); i += stride
        if ft == 1:
            for x in range(bpp, stride): cur[x] = (cur[x] + cur[x-bpp]) & 0xff
        elif ft == 2:
            for x in range(stride): cur[x] = (cur[x] + prev[x]) & 0xff
        elif ft == 3:
            for x in range(stride):
                a = cur[x-bpp] if x >= bpp else 0
                cur[x] = (cur[x] + ((a + prev[x]) >> 1)) & 0xff
        elif ft == 4:
            for x in range(stride):
                a = cur[x-bpp] if x >= bpp else 0
                b = prev[x]
                c = prev[x-bpp] if x >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                cur[x] = (cur[x] + pr) & 0xff
        rows.append(bytes(cur))
        prev = cur
    return w, h, bpp, rows

w0, h0, bpp0, before = read_png_rgba(f"{out_dir}/01_home_before.png")
pages_after = [read_png_rgba(f"{out_dir}/{n}.png")[3] for n in ("03b_home_page1_after", "03c_home_pageL_after", "03d_home_pageLL_after")]
frames = [read_png_rgba(f"{out_dir}/{n}.png")[3] for n in ("04_home_widget_f1", "05_home_widget_f2", "06_home_widget_f3", "07_home_widget_f4")]

# 1) 같은 홈 1페이지의 배경화면 영역 비교(앱 설치·위젯 추가 전후로 배경 픽셀이 0.00 그대로인지)
def bg_page_avg(page):
    tot = 0
    cnt = 0
    for y in range(600, 1500, 10):
        r_before = before[y]
        r_after = page[y]
        for x in range(80, w0 - 80, 15):
            o = x * bpp0
            tot += abs(r_before[o] - r_after[o]) + abs(r_before[o+1] - r_after[o+1]) + abs(r_before[o+2] - r_after[o+2])
            cnt += 1
    return tot / max(1, cnt)
bg_avg = min(bg_page_avg(pg) for pg in pages_after)

# 2) 위젯 영역 안(여백 40px 포함) 연속 프레임 사이 실제로 움직인 점 수
anim_changed = 0
ay0 = max(100, wy0 - 40); ay1 = min(h0 - 200, wy1 + 40)
ax0 = max(20, wx0 - 40); ax1 = min(w0 - 20, wx1 + 40)
for k in range(len(frames) - 1):
    fa, fb = frames[k], frames[k + 1]
    diff_px = 0
    for y in range(ay0, ay1, 2):
        ra, rb = fa[y], fb[y]
        for x in range(ax0, ax1, 2):
            o = x * bpp0
            if abs(ra[o] - rb[o]) + abs(ra[o+1] - rb[o+1]) + abs(ra[o+2] - rb[o+2]) > 18:
                diff_px += 1
    anim_changed = max(anim_changed, diff_px)

print(f"bg_avg={bg_avg:.2f} anim_px={anim_changed}")
PY
)
echo "픽셀 검증: $PY_CHECK · 위젯 상자: ${WBOX:-없음} · 로그: ${WLOG:-없음}"
BG_AVG=$(echo "$PY_CHECK" | sed -n 's/.*bg_avg=\([0-9.]*\).*/\1/p')
ANIM_PX=$(echo "$PY_CHECK" | sed -n 's/.*anim_px=\([0-9]*\).*/\1/p')

if [ "$WALL_BEFORE" = "$WALL_AFTER_WIDGET" ] && echo "$WALL_AFTER_WIDGET" | grep -qv "PetWall" && awk "BEGIN{exit !(${BG_AVG:-99} < 2.0)}"; then
  ok "사용자 배경화면 그대로 유지" "배경=${WALL_AFTER_WIDGET} · 배경 색차=${BG_AVG} · PetWall 상태=${WALL_COMP_STATE##*: }"
else
  no "사용자 배경화면 그대로 유지" "전=${WALL_BEFORE} 후=${WALL_AFTER_WIDGET} 색차=${BG_AVG}"
fi

MP4_SIZE=$(wc -c < "$OUT/widget_move.mp4" 2>/dev/null | tr -d ' ' || echo 0)
if [ -n "$WLOG" ] && [ "${ANIM_PX:-0}" -ge 30 ] && [ "${MP4_SIZE:-0}" -gt 10000 ]; then
  ok "홈 위젯 펫 동작·영상" "${WLOG#*mypet: } · 연속 사진 변화 점=${ANIM_PX} · widget_move.mp4(${MP4_SIZE}B)"
else
  no "홈 위젯 펫 동작·영상" "로그=${WLOG:-없음} · 변화 점=${ANIM_PX:-0} · 영상=${MP4_SIZE}B"
fi

# ---- 장면 4: 위젯을 누르면 앱이 열리는지
if [ -n "$WBOX" ]; then
  set -- $WBOX
  WCX=$(( ($1 + $3) / 2 ))
  WCY=$(( ($2 + $4) / 2 ))
  sh input tap "$WCX" "$WCY"
  sleep 2
  shot 08_tap_opened_app 1
  TOP_NOW=$(top)
  if echo "$TOP_NOW" | grep -q "MainActivity"; then
    ok "위젯 누르면 앱 열기" "누른 자리 (${WCX},${WCY}) → 앞 화면 ${TOP_NOW}"
  else
    no "위젯 누르면 앱 열기" "앞 화면 ${TOP_NOW:-없음}"
  fi
else
  no "위젯 누르면 앱 열기" "홈 화면에서 위젯 상자를 못 찾음"
fi

# ---- 장면 5: 앱 설정에서 크기(150%)·펫 고르기(냥키 → 루키) 바꾸면 위젯에 반영되는지
PET_ID=$(sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -o 'quot;id&quot;:&quot;p[a-z0-9]*' | head -1 | sed 's/.*;//')
sh am start -W -n $PKG/$NS.MenuActivity --es pet "$PET_ID" --ez full true > /dev/null
sleep 1.5
shot 09_pet_menu 1
for _ in 1 2 3 4 5; do tap_text '\+|크기 크게' > /dev/null; sleep 0.25; done
sleep 1
tap_text "펫 고르기" > /dev/null
sleep 1.5
shot 09b_pick_pet 1
tap_text "루키" > /dev/null
sleep 2
sh input keyevent KEYCODE_HOME
sleep 1.5
WBOX1=$(goto_widget || true)
shot 10_home_widget_rooki_150 1
WLOG_150=$(adb logcat -d -s mypet:* | grep "위젯 #" | tail -1)
if echo "$WLOG_150" | grep -q "루키:150%"; then
  ok "앱 설정(펫 고르기·크기 150%) 위젯 반영" "${WLOG_150#*mypet: }"
else
  no "앱 설정(펫 고르기·크기 150%) 위젯 반영" "${WLOG_150:-로그 없음}"
fi

# ---- 장면 6: 홈 화면에서 위젯 칸 크기 바꾸기(길게 눌러 테두리 늘리기)
WH1=$(launcher_widget_wh)
if [ -n "$WBOX1" ] && [ -n "$WH1" ]; then
  set -- $WH1; BW1=$1; BH1=$2
  set -- $WBOX1
  CX=$(( ($1 + $3) / 2 )); CY=$(( ($2 + $4) / 2 ))
  # Launcher3: 길게 누른 채 조금만 기다렸다 손을 떼면 AppWidgetResizeFrame 테두리 핸들이 뜸
  sh input swipe "$CX" "$CY" "$CX" "$CY" 900
  sleep 1.2
  shot 11_widget_resize_handles 0
  RF=$(resize_frame_box)
  if [ -n "$RF" ]; then
    set -- $RF
    # 오른쪽 핸들($3 - 10, 가운데 y)을 화면 오른쪽(840)으로 끌기
    sh input swipe $(( $3 - 10 )) $(( ($2 + $4) / 2 )) 840 $(( ($2 + $4) / 2 )) 500
    sleep 1.2
  fi
  RF2=$(resize_frame_box)
  if [ -n "$RF2" ]; then
    set -- $RF2
    # 아래 핸들(가운데 x, $4 - 10)을 아래로 한 칸 더 끌기
    sh input swipe $(( ($1 + $3) / 2 )) $(( $4 - 10 )) $(( ($1 + $3) / 2 )) $(( ($4 + 340) < 1900 ? ($4 + 340) : 1900 )) 500
    sleep 1.2
  fi
  # 빈 곳을 눌러 크기 조절 마침
  sh input tap 60 150
  sleep 2
  shot 12_home_widget_resized 1
  WH2=$(launcher_widget_wh)
  set -- ${WH2:-0 0}; BW2=$1; BH2=$2
  WLOG_RESIZE=$(adb logcat -d -s mypet:* | grep "위젯 #" | tail -1)
  if [ "$BW2" -gt $(( BW1 + 40 )) ] || [ "$BH2" -gt $(( BH1 + 40 )) ]; then
    ok "위젯 칸 크기 바꾸기" "${BW1}×${BH1}px → ${BW2}×${BH2}px · ${WLOG_RESIZE#*mypet: }"
  else
    no "위젯 칸 크기 바꾸기" "${BW1}×${BH1}px → ${BW2}×${BH2}px(테두리=${RF:-없음}) · ${WLOG_RESIZE:-로그 없음}"
  fi
else
  no "위젯 칸 크기 바꾸기" "위젯 위치를 못 찾음(WBOX1=${WBOX1:-없음} WH1=${WH1:-없음})"
fi

# ---- 장면 7: 이전 라이브 배경(PetWall) + 저장해 둔 배경(wall_bg.jpg) 사용 기기 되돌리기 검증
python3 - "$WORK/saved_bg.png" <<'PY'
import zlib, struct, sys
w, h = 120, 240
raw = bytearray()
for y in range(h):
    raw.append(0)
    for x in range(w):
        raw.extend((38, 122, 92)) # 진한 초록 시험 배경
def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(raw))) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
PY
adb push "$WORK/saved_bg.png" /data/local/tmp/saved_bg.png > /dev/null
sh cp /data/local/tmp/saved_bg.png /data/data/$PKG/files/wall_bg.jpg
sh chown "$APP_UID:$APP_UID" /data/data/$PKG/files/wall_bg.jpg
sh restorecon /data/data/$PKG/files/wall_bg.jpg
sh pm enable $PKG/$NS.PetWall > /dev/null
sh cmd wallpaper set-wallpaper-component $PKG/$NS.PetWall > /dev/null 2>&1 || true
sleep 2
WALL_LEGACY=$(wall_comp)
if echo "$WALL_LEGACY" | grep -q "PetWall"; then
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null
  sleep 3
  sh input keyevent KEYCODE_HOME
  sleep 2
  shot 13_legacy_wall_restored 1
  WALL_MIGRATED=$(wall_comp)
  RESTORE_LOG=$(adb logcat -d -s mypet:* | grep "저장된 사진으로 되돌림" | tail -1)
  if echo "$WALL_MIGRATED" | grep -qv "PetWall" && [ -n "$RESTORE_LOG" ]; then
    ok "이전 라이브 배경 → 저장된 배경 되돌리기" "${WALL_LEGACY} → ${WALL_MIGRATED}"
  else
    no "이전 라이브 배경 → 저장된 배경 되돌리기" "후=${WALL_MIGRATED} · 로그=${RESTORE_LOG:-없음}"
  fi
else
  # cmd wallpaper set-wallpaper-component 가 없는 빌드면 선택 화면으로 걸어 확인
  sh am start -a android.service.wallpaper.CHANGE_LIVE_WALLPAPER --ecn android.service.wallpaper.extra.LIVE_WALLPAPER_COMPONENT "$PKG/$NS.PetWall" > /dev/null
  sleep 3
  for t in "Set wallpaper" "SET WALLPAPER" "배경화면 설정" "Apply"; do tap_text "$t" && break; done
  sleep 1.5
  for t in "Home screen" "Home and lock screens" "홈 화면"; do tap_text "$t" && break; done
  sleep 2
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null
  sleep 3
  sh input keyevent KEYCODE_HOME
  sleep 2
  shot 13_legacy_wall_restored 1
  WALL_MIGRATED=$(wall_comp)
  RESTORE_LOG=$(adb logcat -d -s mypet:* | grep "저장된 사진으로 되돌림" | tail -1)
  if echo "$WALL_MIGRATED" | grep -qv "PetWall" && [ -n "$RESTORE_LOG" ]; then
    ok "이전 라이브 배경 → 저장된 배경 되돌리기" "PetWall → ${WALL_MIGRATED}"
  else
    no "이전 라이브 배경 → 저장된 배경 되돌리기" "후=${WALL_MIGRATED} · 로그=${RESTORE_LOG:-없음}"
  fi
fi

echo "== 시험 완료 (fail=$fail) $(date '+%H:%M:%S')"
cat "$R"
exit $fail
