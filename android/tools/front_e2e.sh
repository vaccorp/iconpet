#!/bin/bash
# 0.4.2 첫 화면 다시 짜기 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) 한 대 · 폴드5 접은 화면 크기(904×2316, 420dpi). 망 끔, 끝나면 끔.
#
#   bash android/tools/front_e2e.sh <결과 폴더> <apk>
#
# 장면: 첫 화면 차례(알람 → 펫 → 놀이터 → … → 업데이트 맨 아래, 큰 사진 편집기 없음) · 펫 더하기(같은 펫 한 번만 — 예전 판이 받은 묶음을 흉내 내
#   s101 '냥키' 13동작을 넣으면 앱에 든 냥키 12동작은 정리되고 그 펫은 새 판으로) · 이 펫 빼기는 한 번 물음 ·
#   다닐 자리: 네모 밖을 끌어도 그대로 · 네모를 끌어도 [저장] 전엔 저장 안 됨 · 저장 안 하고 나가면 그대로 · [저장]을 눌러야 바뀜.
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
  echo "# 0.4.2 첫 화면 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
adb push "$WORK/home_test.jpg" /sdcard/Pictures/home_test.jpg > /dev/null
sh am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/home_test.jpg > /dev/null
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
# 처음 열기: 지금 배경을 못 읽으면 시스템 사진 고르기 → 시험 사진 고름
if ! is_top "$NS.MainActivity"; then
  b=$(find_bounds "home_test|Photo taken|Image|사진 촬영|이미지")
  if [ -n "$b" ]; then set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); else sh input tap 200 600; fi
  sleep 5
fi
is_top "$NS.MainActivity" || { sh input keyevent KEYCODE_BACK; sleep 2; }

# ---- 펫 하나 더(냥키 — 앱에 든 것). 기본 펫 셋이 다 들어간 뒤에
for k in $(seq 1 20); do [ "$(sh ls /data/data/$PKG/files/packs 2>/dev/null | grep -c '^b-')" -ge 3 ] && break; sleep 1; done
tap_exact "\+ 펫 더하기" && tap_exact "냥키" && sleep 3
note "펫 더하기(앱에 든 냥키)" "pet.xml: $(data shared_prefs/pet.xml | grep -oE 'b-[a-z]+' | sort -u | tr '\n' ' ')"

# ---- 예전 판이 서버에서 받은 같은 펫 흉내: s101 '냥키' 13동작(새 판) → 다시 켜면 앱에 든 냥키(12) 정리, 펫은 s101 로
sh am force-stop $PKG
P=/data/data/$PKG/files/packs
sh cp -a $P/b-nyangky $P/s101
sh cat $P/s101/app.json > "$WORK/app.json"
python3 - "$WORK/app.json" <<'EOF'
import json, sys
p = sys.argv[1]; d = json.load(open(p))
d["motions"]["x-dup"] = dict(d["motions"]["idle"])
json.dump(d, open(p, "w"), ensure_ascii=False)
EOF
adb push "$WORK/app.json" $P/s101/app.json > /dev/null
U=$(sh stat -c %u $P/b-rooki); sh chown -R $U:$U $P/s101
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 6
PK=$(sh ls $P | tr '\n' ' ')
PX=$(data shared_prefs/pet.xml)
if ! echo "$PK" | grep -q b-nyangky && echo "$PK" | grep -q s101 && echo "$PX" | grep -q s101 && echo "$PX" | grep -q 'builtinOff'; then
  ok "같은 펫 정리" "묶음: $PK · 냥키 펫은 s101(새 판)로 · 앱에 든 냥키는 다시 안 넣게 적음"
else no "같은 펫 정리" "묶음: $PK · pet.xml: $(echo "$PX" | grep -oE 's101|b-[a-z]+|builtinOff' | tr '\n' ' ')"; fi

# ---- 첫 화면 차례
sh input swipe 450 600 450 1800 200; sleep 1
shot F1_first_top 1
UI=$(dump_ui)
Y1=$(ys "알람"); Y2=$(ys "펫 [0-9]+마리"); Y3=$(ys "놀이터")
[ -n "$Y1" ] && [ -n "$Y2" ] && [ -n "$Y3" ] && [ "$Y1" -lt "$Y2" ] && [ "$Y2" -lt "$Y3" ] \
  && ok "첫 화면 차례 알람 → 펫 → 놀이터" "제목 높이 $Y1 < $Y2 < $Y3" || no "첫 화면 차례" "알람 $Y1 · 펫 $Y2 · 놀이터 $Y3"
BIG=$(echo "$UI" | grep -cE 'content-desc="(펫이 다닐 자리|홈 배경 미리 보기)' || true)
[ "$BIG" = 0 ] && ok "첫 화면에 큰 사진 편집기 없음" "미리 보기 칸 0 · '다닐 자리 맞추기' 한 줄" || no "첫 화면에 큰 사진 편집기 없음" "미리 보기 $BIG"
echo "$UI" | grep -q 'text="다닐 자리 맞추기"' && ok "놀이터에 '다닐 자리 맞추기' 한 줄" "있음" || no "놀이터 한 줄" "없음"
for i in 1 2 3; do sh input swipe 450 1900 450 500 200; done; sleep 1
shot F2_first_bottom 1
UI=$(dump_ui)
YU=$(ys "업데이트"); YI=$(ys "정보")
LAST=$(echo "$UI" | tr '>' '\n' | grep -oE 'text="[^"]+"' | tail -3 | tr '\n' ' ')
[ -n "$YU" ] && [ -n "$YI" ] && [ "$YI" -lt "$YU" ] && ok "업데이트는 맨 아래" "정보 $YI < 업데이트 $YU · 마지막 글: $LAST" || no "업데이트 맨 아래" "정보 $YI · 업데이트 $YU · 마지막 글: $LAST"

# ---- 펫 더하기 목록(같은 펫 한 번만 · 어디서 온 펫인지)
sh input swipe 450 600 450 1800 200; sleep 1
tap_exact "\+ 펫 더하기"; exact_bounds "냥키" > /dev/null
shot P1_pick 1
UI=$(dump_ui)
NN=$(echo "$UI" | grep -o 'text="냥키"' | wc -l | tr -d ' ')
SRC=$(echo "$UI" | grep -oE 'text="[^"]*(펫 · 동작)[^"]*"' | tr '\n' ' ')
[ "$NN" = 1 ] && ok "펫 더하기에 냥키 한 번만" "냥키 ${NN}개 · $SRC" || no "펫 더하기에 냥키 한 번만" "냥키 ${NN}개 · $SRC"
echo "$UI" | grep -q 'text="폰에 있는 펫"' && ok "어디서 오는 펫인지" "'폰에 있는 펫' 제목 · 부제에 출처" || no "어디서 오는 펫인지" "제목 없음"
sh input keyevent KEYCODE_BACK; sleep 2

# ---- 이 펫 빼기: 한 번 물음 → [그만두기]면 그대로
N0=$(data shared_prefs/pet.xml | grep -o 'pack' | wc -l | tr -d ' ')
tap_exact "이 펫 빼기"; sleep 2
shot F3_remove_confirm 1
Q=$(dump_ui | grep -oE 'text="[^"]*뺄까요\?"' | head -1)
tap_exact "그만두기"; sleep 2
N1=$(data shared_prefs/pet.xml | grep -o 'pack' | wc -l | tr -d ' ')
[ -n "$Q" ] && [ "$N0" = "$N1" ] && ok "이 펫 빼기는 한 번 물음" "$Q · [그만두기] 뒤 펫 칸 그대로($N0 → $N1)" || no "이 펫 빼기 확인" "물음 '$Q' · $N0 → $N1"

# ---- 다닐 자리: 밖 끌기·저장 없이 나가기는 그대로, [저장]만 바꿈
areas() { data shared_prefs/wall.xml | grep -oE 'name="a[ltrb]_[nwl]" value="[^"]*"' | tr '\n' ' '; }
W0=$(areas)
tap_exact "다닐 자리 맞추기"; sleep 3
shot D1_area 1
# 미리 보기 칸(content-desc 가 "펫이 다닐 자리. …"로 시작) — 안내 글이 아니라 그 칸
b=$(dump_ui | tr '>' '\n' | grep -E 'content-desc="펫이 다닐 자리\.' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
set -- $b; X1=$1; Y1=$2; X2=$3; Y2=$4
CX=$(( (X1 + X2) / 2 )); CY=$(( (Y1 + Y2) / 2 ))
# 네모 밖(바닥 아래 어두운 띠 — 독·쪽 점 자리)을 누르고 끔
sh input tap $CX $(( Y2 - 8 )); sh input swipe $(( CX - 120 )) $(( Y2 - 8 )) $(( CX + 120 )) $(( Y2 - 10 )) 300; sleep 1
Wa=$(areas)
[ "$Wa" = "$W0" ] && ok "네모 밖을 누르고 끌어도 그대로" "자리 값 바뀜 없음('$W0')" || no "네모 밖 끌기" "'$W0' → '$Wa'"
# 네모 안을 아래로 끔 → 저장 전엔 그대로
sh input swipe $CX $CY $CX $(( CY + 90 )) 600; sleep 1
shot D2_area_dragged 1
Wb=$(areas)
SAVE_ON=$(dump_ui | tr '>' '\n' | grep -E 'text="저장"' | grep -o 'enabled="[a-z]*"' | head -1)
[ "$Wb" = "$W0" ] && [ "$SAVE_ON" = 'enabled="true"' ] && ok "끌면 [저장]이 켜지고, 누르기 전엔 저장 안 됨" "자리 값 그대로 · [저장] $SAVE_ON" || no "저장 전 저장 안 됨" "'$W0' → '$Wb' · [저장] $SAVE_ON"
sh input keyevent KEYCODE_BACK; sleep 2
Wc=$(areas)
[ "$Wc" = "$W0" ] && is_top MainActivity && ok "저장 안 하고 나가면 그대로" "뒤로 → 첫 화면, 자리 값 그대로" || no "저장 안 하고 나가기" "'$W0' → '$Wc' · 앞 화면 $(top)"
tap_exact "다닐 자리 맞추기"; sleep 3
sh input swipe $CX $CY $CX $(( CY + 90 )) 600; sleep 1
tap_exact "저장"; sleep 2
Wd=$(areas)
[ -n "$Wd" ] && [ "$Wd" != "$W0" ] && is_top MainActivity && ok "[저장]을 눌러야 바뀜" "$Wd · 첫 화면으로 돌아옴" || no "[저장]" "'$W0' → '$Wd' · 앞 화면 $(top)"
shot F4_first_after_save 1

say ""
[ $fail = 0 ] && say "**모두 됨**" || say "**안 된 것 있음**"
exit $fail
