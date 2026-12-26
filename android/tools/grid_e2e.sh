#!/bin/bash
# 0.4.4 펫 격자 시험.
# 창 없는 헤드리스 에뮬레이터(Android 15, -no-window) 한 대 · 폴드5 접은 화면(904×2316, 420dpi) → 펼친 화면(1812×2176). 끝나면 끔.
# 갤러리·공식 펫을 받아야 해서 망은 켬(에뮬레이터 와이파이 — 데이터 요금 없는 망).
#
#   bash android/tools/grid_e2e.sh <결과 폴더> <apk>
#
# 장면: 첫 화면(머리줄 앱 아이콘 · 펫 격자에 단추 없음 · 움직임) · 공식 펫 최신판 바꾸기(앱에 든 12동작 루키 → 전체 묶음,
#   예전 판이 받은 s101 '복댕이'(예전 그림) → 서버 복댕이) · 펫 큰 모습(크기 · 지우기 한 번 물음) · 펫 더하기 격자(공식 펫 맨 앞, 복댕이 먼저 → 갤러리)
#   · 갤러리 펫 큰 모습 [키우기] → 폰에 더함 · 펼친 화면 · 영어 폰.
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


# 서버 공식 펫 판(맥에서 읽음 — 에뮬레이터가 바꾼 판과 견줌)
VERS=$(curl -s -m 20 'https://iconpet.co.kr/app/gallery?offset=0' | python3 -I -c "
import json,sys
j=json.load(sys.stdin); print(' '.join(p['id']+'='+p.get('version','') for p in j['pets'] if p.get('official')))")
V_BOK=$(echo "$VERS" | tr ' ' '\n' | grep '^refbok=' | cut -d= -f2)
V_ROOKI=$(echo "$VERS" | tr ' ' '\n' | grep '^refrooki=' | cut -d= -f2)

{
  echo "# 0.4.4 펫 격자 시험 $(date '+%Y-%m-%d %H:%M') · ${APK##*/} · 화면 $SIZE"
  echo
  echo "서버 공식 펫 판: $VERS"
  echo
  echo "| 볼 것 | 결과 | 근거 |"
  echo "|---|---|---|"
} > "$R"

adb install -r -g "$APK" > /dev/null || { no "설치" "adb install 실패"; exit 1; }
sh cmd locale set-app-locales $PKG --locales ko-KR
adb push "$WORK/home_test.jpg" /sdcard/Pictures/home_test.jpg > /dev/null
sh am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/home_test.jpg > /dev/null
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 5
if ! is_top "$NS.MainActivity"; then
  b=$(find_bounds "home_test|Photo taken|Image|사진 촬영|이미지")
  if [ -n "$b" ]; then set -- $b; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); else sh input tap 200 600; fi
  sleep 5
fi
is_top "$NS.MainActivity" || { sh input keyevent KEYCODE_BACK; sleep 2; }
P=/data/data/$PKG/files/packs
for k in $(seq 1 40); do [ "$(sh ls $P 2>/dev/null | grep -c '^b-')" -ge 3 ] && break; sleep 1; done
motions() { sh cat "$P/$1/app.json" | python3 -I -c "import json,sys; d=json.load(sys.stdin); print(d['name'], len(d['motions']))" 2>/dev/null; }
over() { data shared_prefs/official.xml | grep -o "ver:$1\">[^<]*" | sed 's/.*">//'; }
note "앱에 든 기본 펫(12동작 lite)" "b-rooki: $(motions b-rooki) · 판 $(over b-rooki)"

# ---- 예전 그림 복댕이 흉내(예전 판이 받은 묶음 s101 — 냥키 그림에 이름만 복댕이) + 그 펫을 하나 키우는 중
sh am force-stop $PKG
sh cp -a $P/b-nyangky $P/s101
sh cat $P/s101/app.json > "$WORK/app.json"
python3 -I - "$WORK/app.json" <<'PY'
import json, sys
p = sys.argv[1]; d = json.load(open(p)); d["name"] = "복댕이"
json.dump(d, open(p, "w"), ensure_ascii=False)
PY
adb push "$WORK/app.json" $P/s101/app.json > /dev/null
U=$(sh stat -c %u $P/b-rooki); sh chown -R $U:$U $P/s101
data shared_prefs/pet.xml > "$WORK/pet.xml"
python3 -I - "$WORK/pet.xml" <<'PY'
import json, sys, xml.etree.ElementTree as ET
p = sys.argv[1]; t = ET.parse(p)
for e in t.getroot():
    if e.get("name") == "pets":
        a = json.loads(e.text); a.append({"id": "pbok", "pack": "s101", "mode": "play", "app": "", "appLabel": "", "hidden": False, "size": 100})
        e.text = json.dumps(a, ensure_ascii=False)
t.write(p, encoding="utf-8", xml_declaration=True)
PY
adb push "$WORK/pet.xml" /data/data/$PKG/shared_prefs/pet.xml > /dev/null
sh chown $U:$U /data/data/$PKG/shared_prefs/pet.xml
note "예전 판 흉내" "s101: $(motions s101) · 펫: $(data shared_prefs/pet.xml | grep -o 's101' | head -1)"

# ---- 다시 열기 → 와이파이에서 펫으로 쓰는 공식 펫을 서버 최신판으로(복댕이 → 루키 차례, 약 190MB)
T0=$(date +%s)
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
GOT_NOTE=""
for k in $(seq 1 200); do
  [ -z "$GOT_NOTE" ] && { L=$(dump_ui | tr '>' '\n' | grep -oE 'text="[^"]*새 판[^"]*"' | head -1); [ -n "$L" ] && { GOT_NOTE="$L"; shot G0_official_downloading 0; }; }
  [ "$(over s101)" = "$V_BOK" ] && [ "$(over b-rooki)" = "$V_ROOKI" ] && break
  sleep 3
done
[ -n "$GOT_NOTE" ] && ok "받는 중 한 줄(첫 화면 펫 칸 아래)" "$GOT_NOTE" || note "받는 중 한 줄" "못 잡음(너무 빨리 끝났거나 안 보임)"
if [ "$(over s101)" = "$V_BOK" ]; then ok "예전 복댕이 → 서버 최신판" "s101: $(motions s101) · 판 $(over s101) · $(( $(date +%s) - T0 ))초"; else no "예전 복댕이 → 서버 최신판" "s101: $(motions s101) · 판 '$(over s101)' (서버 $V_BOK)"; fi
if [ "$(over b-rooki)" = "$V_ROOKI" ]; then ok "앱에 든 루키(12동작) → 전체 묶음" "b-rooki: $(motions b-rooki) · 판 $(over b-rooki)"; else no "앱에 든 루키 → 전체 묶음" "b-rooki: $(motions b-rooki) · 판 '$(over b-rooki)' (서버 $V_ROOKI)"; fi
grep -E "공식 펫" <(adb logcat -d -s mypet:*) | tail -4 | sed 's/^/    /' >> "$R"

# ---- 첫 화면: 머리줄 앱 아이콘 · 펫 격자(단추·숫자 없음) · 움직임
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 6
sh input swipe 450 600 450 1800 200; sleep 2
shot G1_first_ko 1
UI=$(dump_ui)
Y1=$(ys "알람"); Y2=$(ys "펫 [0-9]+마리"); Y3=$(ys "놀이터")
[ -n "$Y1" ] && [ -n "$Y2" ] && [ -n "$Y3" ] && [ "$Y1" -lt "$Y2" ] && [ "$Y2" -lt "$Y3" ] && ok "차례 알람 → 펫 → 놀이터" "$Y1 < $Y2 < $Y3" || no "차례" "알람 $Y1 · 펫 $Y2 · 놀이터 $Y3"
BTN=$(echo "$UI" | grep -cE 'content-desc="(작게|크게|이 펫 빼기)"|text="크기 [0-9]+%"' || true)
[ "$BTN" = 0 ] && ok "펫 칸에 단추·숫자 없음" "−/+/휴지통·크기 % 0개" || no "펫 칸에 단추·숫자 없음" "$BTN 개"
b=$(exact_bounds "루키")
if [ -n "$b" ]; then
  set -- $b; W=$(( $3 - $1 )); H=$(( $4 - $2 ))
  adb exec-out screencap -p > "$WORK/m1.png"; sleep 0.4; adb exec-out screencap -p > "$WORK/m2.png"
  h1=$(ffmpeg -v error -i "$WORK/m1.png" -vf "crop=$W:$H:$1:$2" -f md5 - 2>/dev/null); h2=$(ffmpeg -v error -i "$WORK/m2.png" -vf "crop=$W:$H:$1:$2" -f md5 - 2>/dev/null)
  [ -n "$h1" ] && [ "$h1" != "$h2" ] && ok "칸 속 펫이 움직임" "0.4초 사이 칸 그림이 바뀜(${W}×${H})" || no "칸 속 펫이 움직임" "그림이 같음"
  CW=$W
fi
N=$(echo "$UI" | tr '>' '\n' | grep -E 'content-desc="(루키|복댕이|냥키|멍키)"' | grep -o 'bounds="\[[0-9]*,[0-9]*\]' | sed -E 's/.*,([0-9]+)\]/\1/' | sort -u | wc -l | tr -d ' ')
note "격자" "칸 폭 ${CW:-?}px · 펫 칸 줄 수 $N(같은 줄이면 1)"

# ---- 펫 큰 모습: 크기 · 지우기(한 번 물음)
tap_exact "복댕이"; sleep 3
shot G2_sheet_ko 1
UI=$(dump_ui)
echo "$UI" | grep -q 'text="크기"' && echo "$UI" | grep -q 'text="지우기"' && ok "큰 모습 시트" "크기 · 지우기" || no "큰 모습 시트" "크기·지우기 없음"
S0=$(data shared_prefs/pet.xml | grep -o 'pbok[^}]*' | grep -oE 'size&quot;:[0-9]+|size":[0-9]+' | grep -oE '[0-9]+$')
tap_exact "크게"; sleep 1
S1=$(data shared_prefs/pet.xml | grep -o 'pbok[^}]*' | grep -oE 'size&quot;:[0-9]+|size":[0-9]+' | grep -oE '[0-9]+$')
[ -n "$S1" ] && [ "${S1:-0}" -gt "${S0:-0}" ] && ok "큰 모습에서 크기" "$S0 → $S1" || no "큰 모습에서 크기" "$S0 → $S1"
tap_exact "지우기"; sleep 2
shot G3_remove_ask 1
dump_ui | grep -q '지울까요' && ok "지우기는 한 번 물음" "지울까요? 창" || no "지우기는 한 번 물음" "확인 창 없음"
tap_exact "그만두기"; sleep 1; sh input keyevent KEYCODE_BACK; sleep 2

# ---- 펫 더하기 격자: 공식 펫 맨 앞(복댕이 먼저) → 갤러리
sh input swipe 450 1600 450 900 200; sleep 1
tap_exact "\+ 펫 더하기"; sleep 10
shot G4_add_ko 1
UI=$(dump_ui)
Yo=$(ys "아이콘펫 공식 펫"); Yg=$(ys "갤러리"); Yb=$(ys "복댕이"); Yp=$(ys "판다")
[ -n "$Yo" ] && [ -n "$Yg" ] && [ "$Yo" -lt "$Yg" ] && [ -n "$Yb" ] && [ "$Yb" -lt "$Yg" ] && ok "펫 더하기 차례" "공식 펫 $Yo(복댕이 $Yb) < 갤러리 $Yg(판다 ${Yp:-아래})" || no "펫 더하기 차례" "공식 $Yo · 복댕이 $Yb · 갤러리 $Yg"
FIRST=$(echo "$UI" | tr '>' '\n' | grep -oE 'content-desc="[^"]+"' | grep -vE '"(\+|펫 더하기)' | head -2 | tr '\n' ' ')
note "격자 첫 칸" "$FIRST"
for i in 1 2; do sh input swipe 450 1800 450 700 300; done; sleep 4
shot G5_add_gallery_ko 1
tap_exact "판다"; sleep 4
shot G6_add_sheet_ko 2
dump_ui | grep -q 'text="키우기"' && ok "갤러리 펫 큰 모습" "[키우기]" || no "갤러리 펫 큰 모습" "키우기 없음"
tap_exact "키우기"
for k in $(seq 1 120); do is_top "$NS.MainActivity" && break; sleep 2; done
data shared_prefs/pet.xml | grep -q 'gupfdcf1cdv20' && ok "[키우기] → 폰에 더함" "판다 $(motions gupfdcf1cdv20)" || no "[키우기]" "펫에 판다 없음"

# ---- 펼친 화면(1812×2176)
sh wm size 1812x2176; sleep 4
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 4
sh input swipe 900 600 900 1800 200; sleep 2
shot G7_first_unfolded_ko 1
tap_exact "\+ 펫 더하기"; sleep 8
shot G8_add_unfolded_ko 1
sh input keyevent KEYCODE_BACK; sleep 1
sh wm size reset; sleep 3

# ---- 영어 폰(앱 언어 en-US)
sh cmd locale set-app-locales $PKG --locales en-US; sleep 2
sh am force-stop $PKG; sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 6
sh input swipe 450 600 450 1800 200; sleep 2
shot G9_first_en 1
UI=$(dump_ui)
echo "$UI" | grep -q 'text="Alarms"' && echo "$UI" | grep -qE 'text="Pets · [0-9]+"' && echo "$UI" | grep -q 'text="+ Add pet"' && ok "영어 폰 첫 화면" "Alarms · Pets · + Add pet" || no "영어 폰 첫 화면" "$(echo "$UI" | tr '>' '\n' | grep -oE 'text="[^"]+"' | head -8 | tr '\n' ' ')"
KO=$(echo "$UI" | tr '>' '\n' | grep -oE 'text="[^"]*[가-힣][^"]*"' | grep -vE '"(루키|냥키|멍키|복댕이|판다|호랑이|깨우기)"' | head -5 | tr '\n' ' ')
[ -z "$KO" ] && ok "영어 화면에 한국어 글 없음(펫 이름 빼고)" "없음" || no "영어 화면에 한국어 글" "$KO"
tap_exact "루키"; sleep 3
shot G10_sheet_en 1
sh input keyevent KEYCODE_BACK; sleep 1
tap_exact "\+ Add pet"; sleep 8
shot G11_add_en 1
dump_ui | grep -q 'text="Official IconPet pets"' && ok "영어 펫 더하기" "Official IconPet pets" || no "영어 펫 더하기" "제목 없음"

echo >> "$R"
[ $fail = 0 ] && say "**모두 됨**" || say "**안 된 것 있음**"
exit $fail
