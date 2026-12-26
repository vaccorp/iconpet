#!/bin/bash
# 오래 쓰면 느려지는지 재기.
# 창 없는 헤드리스 에뮬레이터(Android 15 = API 35, -no-window) 한 대 · 폴드5 접은 화면(904×2316, 420dpi). 망 끔, 끝나면 down.
# 단계마다 따로 부름(한 단계가 끝날 때마다 표에 한 줄 — 다시 시작해도 적힌 단계는 다시 안 함).
#
#   export OUT=<결과 폴더>
#   longrun.sh up                      에뮬레이터 켜기
#   longrun.sh prep <이름> <apk>        새로 깔고 기본 펫 셋(루키·냥키·멍키)을 홈 배경에 걺. SIZE=250 이면 그 크기로
#   longrun.sh rest <이름>              장면 가: 홈 10분 → 다른 앱 → 화면 끔 → 다시 홈, 자리마다 메모리
#   longrun.sh loop <이름> <몇째 1..4>   장면 나의 1/4: 홈↔다른 앱 50 · 화면 끔·켬 25 · 앱 화면·펫 더하기 12~13 · 펫 더하고 빼기 5
#   longrun.sh mark <이름> <글>         같은 자리(쉬기 75초 붙잡은 홈)에서 메모리·창·스레드·파일·그리기·CPU 한 줄
#   longrun.sh beat <이름>              장면 다: 쉴 때·잘 때·걸을 때·자연스러울 때 초당 그리기와 CPU
#   longrun.sh roam <이름>              놓아두고 다니는 4분: 그림을 놓고 다시 풀기를 되풀이하는지(풀기 스레드 CPU)와 메모리
#   longrun.sh same <이름>              같은 동작 차례 51초: 그림을 놓고 다시 푸는 데 쓴 시간(판끼리 견줄 때는 roam 보다 이것)
#   longrun.sh back <이름>              되던 것: 그림을 놓은 뒤 돌아온 바로 뒤에 펫이 그려져 있나 · 화면을 껐다 켠 뒤 굳지 않나
#   longrun.sh down                    에뮬레이터 끄고 임시 폴더 지움
set -uo pipefail
CMD=${1:?up|prep|rest|loop|mark|beat|roam|same|back|down}
OUT=${OUT:?결과 폴더}
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk}
API=${API:-35}
PORT=${PORT:-5596}
SIZE_PX=${SIZE_PX:-904x2316}
NS=kr.co.vaccorp.mypet
PKG=$NS.mac
WORK=$OUT/.emu
AVD=lr$API
export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
export ANDROID_USER_HOME=$WORK/andhome ANDROID_EMULATOR_HOME=$WORK/andhome ANDROID_AVD_HOME=$WORK/andhome/avd
export PATH="$SDK/platform-tools:$SDK/emulator:$PATH"
export ANDROID_SERIAL=emulator-$PORT

sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
pid() { sh pidof $PKG; }
wake() { sh input keyevent KEYCODE_WAKEUP; sh wm dismiss-keyguard; }
ws() { adb logcat -c; sh am broadcast -a $NS.WALL_TEST -p $PKG "$@" > /dev/null; sleep 0.7; adb logcat -d -s mypet:* | grep "배경 상태" | tail -1 | sed 's/.*배경 상태 //'; }
jq1() { python3 -I -c 'import json,sys; d=json.loads(sys.argv[1]); print(eval(sys.argv[2]))' "$1" "$2" 2>/dev/null; }
dial() { sh am start -a android.intent.action.DIAL > /dev/null; }
home() { sh input keyevent KEYCODE_HOME; }
# 펫이 n 마리가 될 때까지 최대 6초 봄 — 맥이 바쁘면 앱 화면이 늦어 누르기가 헛나가므로 부르는 쪽이 다시 누름
pets_are() { local i; for i in 1 2 3 4 5 6; do [ "$(npets)" = "$1" ] && return 0; sleep 1; done; return 1; }
dump_ui() { sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; sh cat /sdcard/ui.xml; }
bounds() { dump_ui | tr '>' '\n' | grep -E "(text|content-desc)=\"[^\"]*($1)[^\"]*\"" | grep -o 'bounds="[^"]*"' | ${2:-head} -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/'; }
mid() { [ $# = 4 ] && echo "$(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 ))"; }
tap_text() { local b; b=$(bounds "$1" "${2:-head}"); [ -n "$b" ] || return 1; sh input tap $(mid $b); }
npets() { sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -oE '(&quot;|")pack(&quot;|")' | wc -l | tr -d ' '; }

T_HEAD="| 판 | 자리 | 전체 PSS | 그리기 캐시(gfxinfo) | 네이티브 | 자바 | 뷰 | 창(ViewRoot) | 앱 창 | 액티비티 | 바인더(안/밖) | 스레드 | 연 파일 | 받는 곳 |"
T_LINE="|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
# 지금 한 줄(메모리는 MB)
snap() { # 이름 · 자리 · 표
  local f p t n w r gp tab=$3
  [ -f "$tab" ] || { echo "$T_HEAD"; echo "$T_LINE"; } > "$tab"
  p=$(pid); f="$OUT/mem_$1_$(echo "$2" | tr ' /%' '___').txt"
  sh dumpsys meminfo $PKG > "$f"
  t=$(sh ls /proc/$p/task | wc -l | tr -d ' ')
  n=$(sh ls /proc/$p/fd | wc -l | tr -d ' ')
  w=$(sh dumpsys window windows | grep "Window #" | grep -c "$NS" || true)
  gp=$(sh dumpsys gfxinfo $PKG | awk '/Total GPU memory usage/{getline; print $1; exit}')
  r=$(sh dumpsys activity broadcasts | grep -c "^ *\* ReceiverList.*$PKG" || true) # 지금 등록된 것만(지난 알림 기록은 빼고)
  awk -v L="$1" -v S="$2" -v t="$t" -v n="$n" -v w="$w" -v r="$r" -v gp="${gp:-0}" '
    /^ *Java Heap:/{j=$3} /^ *Native Heap:/{if(!nh)nh=$3}  /TOTAL PSS:/{p=$3}
    / Views:/{v=$2; vr=$4} / Activities:/{for(i=1;i<=NF;i++) if($i=="Activities:") a=$(i+1)}
    /Local Binders:/{for(i=1;i<=NF;i++){ if($i=="Binders:"){ if(!lb) lb=$(i+1); else pb=$(i+1)} }}
    END{printf "| %s | %s | %.0f | %.0f | %.0f | %.0f | %s | %s | %s | %s | %s/%s | %s | %s | %s |\n", L, S, p/1024, gp/1048576, nh/1024, j/1024, v, vr, w, a, lb, pb, t, n, r}' "$f" | tee -a "$tab"
}
gc() { local p; p=$(pid); sh kill -10 $p; sleep 1; sh kill -10 $p; sleep 2; }
ticks() { sh cat /proc/$(pid)/stat | sed 's/.*) //' | awk '{print $12+$13}'; }
# 스레드마다 쓴 CPU 틱: 이름 틱
tticks() { sh "for t in /proc/$(pid)/task/*; do cat \$t/stat; done" 2>/dev/null | sed -E 's/^[0-9]+ \((.*)\) /\1|/' | awk -F'|' '{split($2,a," "); gsub(/ /,"_",$1); s[$1]+=a[12]+a[13]} END{for(k in s) print k, s[k]}'; }
B_HEAD="| 판 | 때 | 초 | 초당 그림 | CPU(코어 하나 대비 %) | 가운데 화면 스레드 | 그리기 스레드 | 그림 풀기 스레드 |"
now() { python3 -I -c 'import time;print(time.time())'; }
# secs 동안 초당 그리기·CPU
beat() { # 이름 · 때 · 초 · 표
  local d0 d1 c0 c1 t0 t1 g0 g1 tab=$4
  [ -f "$tab" ] || { echo "$B_HEAD"; echo "|---|---|---|---|---|---|---|---|"; } > "$tab"
  d0=$(jq1 "$(ws)" 'd["drawn"]'); g0=$(now); c0=$(ticks); tticks > "$OUT/.t0"; t0=$(now)
  sleep "$3"
  echo "$(date +%H:%M:%S) $1 $2 맥 부하 $(sysctl -n vm.loadavg)" >> "$OUT/load.txt" # 다른 작업이 많을 때 잰 CPU 값은 버리려고
  c1=$(ticks); tticks > "$OUT/.t1"; t1=$(now); d1=$(jq1 "$(ws)" 'd["drawn"]'); g1=$(now)
  awk -v L="$1" -v S="$2" -v d="$(( ${d1:-0} - ${d0:-0} ))" -v c="$(( ${c1:-0} - ${c0:-0} ))" -v s="$(awk "BEGIN{print $t1-$t0}")" -v g="$(awk "BEGIN{print $g1-$g0}")" '
    FNR==NR{a[$1]=$2; next} {x[$1]=$2-a[$1]}
    END{for(k in x){ if(k ~ /mypet/) m+=x[k]; if(k=="RenderThread") r+=x[k]; if(k=="pet-sprites") p+=x[k]}
      printf "| %s | %s | %.0f | %.1f | %.1f | %.1f | %.1f | %.1f |\n", L, S, s, d/g, c/s, m/s, r/s, p/s}' "$OUT/.t0" "$OUT/.t1" | tee -a "$tab"
}

case "$CMD" in
up)
  mkdir -p "$ANDROID_AVD_HOME/$AVD.avd"
  A=$ANDROID_AVD_HOME/$AVD.avd
  printf 'avd.ini.encoding=UTF-8\npath=%s\ntarget=android-%s\n' "$A" "$API" > "$ANDROID_AVD_HOME/$AVD.ini"
  cat > "$A/config.ini" <<EOF
AvdId=$AVD
avd.ini.displayname=$AVD
abi.type=arm64-v8a
hw.cpu.arch=arm64
hw.cpu.ncore=4
image.sysdir.1=system-images/android-$API/default/arm64-v8a/
tag.id=default
hw.lcd.width=${SIZE_PX%x*}
hw.lcd.height=${SIZE_PX#*x}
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
showDeviceFrame=no
EOF
  adb start-server < /dev/null > /dev/null 2>&1
  nohup emulator -avd $AVD -port $PORT -no-window -no-snapshot -gpu swiftshader_indirect -no-boot-anim -no-audio \
    -camera-back none -camera-front none < /dev/null > "$OUT/emulator.log" 2>&1 &
  echo $! > "$WORK/pid"
  for i in $(seq 1 100); do [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; sleep 3; done
  adb root > /dev/null; sleep 3; adb wait-for-device
  sh svc wifi disable; sh svc data disable
  sh settings put system screen_off_timeout 1800000
  sh settings put global window_animation_scale 0; sh settings put global transition_animation_scale 0; sh settings put global animator_duration_scale 0
  # 흔들리지 않게: 시스템이 뒤에서 앱을 최적화하는 일은 재는 동안 막음
  sh cmd package bg-dexopt-job --disable > /dev/null 2>&1 || true
  wake; sleep 10
  echo "켜짐 $(sh getprop ro.build.version.release) · $(sh wm size)"
  ;;
prep)
  L=${2:?이름}; APK=${3:?apk}
  adb uninstall $PKG > /dev/null 2>&1; sleep 2
  adb install -r -g "$APK" > /dev/null || { echo "설치 실패"; exit 1; }
  # 빠르기를 판마다 같게: 미리 다 컴파일해 둠
  sh cmd package compile -m speed -f $PKG > /dev/null
  adb logcat -c
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null
  for i in $(seq 1 30); do sleep 2; [ "$(sh ls /data/data/$PKG/files/packs 2>/dev/null | grep -c '^b-')" = 3 ] && break; done
  sleep 4; sh input keyevent KEYCODE_BACK; sleep 1; home; sleep 3
  # 펫 셋(서로 다른 펫) — 앱을 멈추고 설정 파일에 바로 적음
  sh kill -9 $(pid); sleep 1
  adb pull /data/data/$PKG/shared_prefs/pet.xml "$WORK/pet.xml" > /dev/null
  python3 -I - "$WORK/pet.xml" "${SIZE:-100}" <<'PY'
import sys, json, xml.etree.ElementTree as E
f, size = sys.argv[1], int(sys.argv[2])
t = E.parse(f); r = t.getroot()
pets = json.dumps([dict(id="p%d" % i, pack=p, mode="play", app="", appLabel="", hidden=False, size=size) for i, p in enumerate(["b-rooki", "b-nyangky", "b-mungky"], 1)])
for e in list(r):
    if e.get("name") in ("pets", "wallIntro"): r.remove(e)
e = E.SubElement(r, "string", name="pets"); e.text = pets
t.write(f, encoding="utf-8", xml_declaration=True)
PY
  U=$(sh stat -c %u /data/data/$PKG)
  adb push "$WORK/pet.xml" /data/local/tmp/pet.xml > /dev/null
  sh cp /data/local/tmp/pet.xml /data/data/$PKG/shared_prefs/pet.xml
  sh chown "$U:$U" /data/data/$PKG/shared_prefs/pet.xml; sh restorecon /data/data/$PKG/shared_prefs/pet.xml
  # 홈 배경으로 걸기(시스템 확인 화면)
  sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 4
  tap_text "홈 화면에 펫 걸기|Put pets on home screen" || echo "[홈 화면에 펫 걸기] 못 찾음"
  sleep 5; tap_text "Set wallpaper|SET WALLPAPER|배경화면 설정|Apply" || true
  sleep 3; tap_text 'Home screen"|홈 화면"' || true
  sleep 4; sh input keyevent KEYCODE_BACK; home; sleep 5
  S=$(ws --es do reload)
  # 앱 화면 흔적 없이 배경만 있는 깨끗한 프로세스에서 시작(죽은 지 10초 안에 또 죽으면 시스템이 배경을 뺌 → 한 번만)
  sleep 12; sh kill -9 $(pid); sleep 8; home; sleep 5
  S=$(ws)
  echo "$L: 배경 $(sh dumpsys wallpaper | grep -c "$NS.PetWall") · $(jq1 "$S" '[p["name"] for p in d["pets"]]') · 다닐 자리 $(jq1 "$S" 'd["room"]') · $(sh dumpsys package $PKG | grep -m1 versionName | tr -d ' ')" | tee -a "$OUT/prep.txt"
  adb exec-out screencap -p > "$OUT/home_$L.png"
  ;;
rest)
  L=${2:?이름}; T="$OUT/rest.md"; REST=${REST:-60 180 300 600}
  wake; home; sleep 2; ws --es do hold --es act none > /dev/null
  t=0
  for s in $REST; do sleep $(( s - t )); t=$s; snap "$L" "홈 $(( s / 60 ))분" "$T"; done
  dial; sleep 10; snap "$L" "다른 앱 10초" "$T"; sleep 80; snap "$L" "다른 앱 90초" "$T"
  sh input keyevent KEYCODE_SLEEP; sleep 10; snap "$L" "화면 끔 10초" "$T"; sleep 60; snap "$L" "화면 끔 70초" "$T"
  wake; home; sleep 10; snap "$L" "다시 홈 10초" "$T"
  ;;
mark)
  L=${2:?이름}; S=${3:?글}
  wake; home; sleep 1
  snap "$L" "$S 바로" "$OUT/loop_raw.md"
  ws --es do hold --es act IDLE > /dev/null; sleep 75; gc
  snap "$L" "$S" "$OUT/loop.md"
  beat "$L" "$S 쉬기" 12 "$OUT/loop_beat.md"
  ws --es do hold --es act WALK > /dev/null; sleep 3
  beat "$L" "$S 걷기" 12 "$OUT/loop_beat.md"
  ws --es do hold --es act none > /dev/null
  ;;
loop)
  L=${2:?이름}; Q=${3:?몇째}; N1=${N1:-50}; N2=${N2:-25}; N3=${N3:-$(( Q % 2 ? 13 : 12 ))}; N4=${N4:-5}
  LOG="$OUT/loop_steps.txt"; done_() { grep -qx "$L $Q $1" "$LOG" 2>/dev/null; }; did() { echo "$L $Q $1" >> "$LOG"; }
  wake; home; sleep 1
  P0=$(pid)
  if ! done_ apps; then
    sh "for i in \$(seq 1 $N1); do am start -a android.intent.action.DIAL > /dev/null; sleep 0.7; input keyevent KEYCODE_HOME; sleep 0.8; done"; did apps
  fi
  if ! done_ screen; then
    sh "for i in \$(seq 1 $N2); do input keyevent KEYCODE_SLEEP; sleep 0.7; input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard; sleep 0.9; done"; did screen
  fi
  if ! done_ front; then
    for i in $(seq 1 $N3); do
      sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
      sh am start -W -n $PKG/$NS.PetPickActivity > /dev/null; sleep 2
      sh input keyevent KEYCODE_BACK; sleep 1; sh input keyevent KEYCODE_BACK; sleep 1; home; sleep 0.5
    done; did front
  fi
  if ! done_ pets; then
    for i in $(seq 1 $N4); do
      adb wait-for-device; n0=$(npets); na=$n0
      # 더하기: 펫 더하기 → 멍키 → [키우기]
      for k in 2 4 6; do
        sh am start -W -n $PKG/$NS.PetPickActivity > /dev/null; sleep $k
        [ -s "$OUT/.xy_cell" ] || mid $(bounds "멍키") > "$OUT/.xy_cell"
        sh input tap $(cat "$OUT/.xy_cell"); sleep $k
        [ -s "$OUT/.xy_add" ] || mid $(bounds '키우기"|Adopt"') > "$OUT/.xy_add"
        sh input tap $(cat "$OUT/.xy_add"); pets_are $(( n0 + 1 )) && break
        sh input keyevent KEYCODE_BACK; home; sleep 1
      done
      na=$(npets); home; sleep 2
      # 빼기: 첫 화면 → 넷째 펫 → [지우기] → 확인
      for k in 2 4 6; do
        [ "$na" -gt 3 ] || break
        sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep $k
        [ -s "$OUT/.xy_pet" ] || mid $(bounds "멍키" tail) > "$OUT/.xy_pet"
        sh input tap $(cat "$OUT/.xy_pet"); sleep $k
        [ -s "$OUT/.xy_del" ] || mid $(bounds '지우기"|Remove"' tail) > "$OUT/.xy_del"
        sh input tap $(cat "$OUT/.xy_del"); sleep $k
        [ -s "$OUT/.xy_yes" ] || mid $(bounds '지우기"|지워요"|Remove"|REMOVE"' tail) > "$OUT/.xy_yes"
        sh input tap $(cat "$OUT/.xy_yes"); pets_are $(( na - 1 )) && break
        sh input keyevent KEYCODE_BACK; home; sleep 1
      done
      echo "$L $Q 펫 $n0 → $na → $(npets)" >> "$OUT/loop_pets.txt"
      sh input keyevent KEYCODE_BACK; sleep 0.6; home; sleep 1.5
    done; did pets
  fi
  P1=$(pid); [ "$P0" = "$P1" ] || echo "$L $Q: 프로세스가 바뀜 $P0 → $P1" | tee -a "$OUT/loop_pets.txt"
  echo "$L $Q 끝 $(date '+%H:%M:%S')"
  ;;
beat)
  L=${2:?이름}; T="$OUT/beat.md"; SEC=${SEC:-20}
  wake; home; sleep 1
  ws --es do hold --es act IDLE > /dev/null; sleep 5; beat "$L" "쉴 때" "$SEC" "$T"
  # 자기: 잠 반응(2.5초)을 끊기지 않게 이어 붙임 — Zzz 되풀이까지 진짜 잠과 같은 길(motion = sleep)
  ( for i in $(seq 1 $(( SEC / 2 + 8 ))); do adb shell am broadcast -a $NS.WALL_TEST -p $PKG --es do react --es react sleep < /dev/null > /dev/null 2>&1; sleep 1.7; done ) &
  sleep 5; beat "$L" "잘 때" "$SEC" "$T"; [ "${SHOT:-0}" = 1 ] && adb exec-out screencap -p > "$OUT/sleep_$L.png"; wait
  ws --es do hold --es act WALK > /dev/null; sleep 5; beat "$L" "걸을 때" "$SEC" "$T"
  ws --es do hold --es act none > /dev/null; sleep 5; beat "$L" "자연스럽게" 60 "$T"
  dial; sleep 3; beat "$L" "다른 앱" 20 "$T"
  sh input keyevent KEYCODE_SLEEP; sleep 3; beat "$L" "화면 끔" 20 "$T"; wake; home
  ;;
roam)
  # 놓아두고 다닐 때: 그림을 놓고 다시 풀기를 되풀이하는지 = 그림 풀기 스레드가 쓴 CPU(표 roam.md)와 1분마다 메모리(roam_mem.md)
  L=${2:?이름}; wake; home; sleep 1; ws --es do hold --es act none > /dev/null; sleep 20
  for k in $(seq 1 ${MIN:-4}); do beat "$L" "${k}분째" 60 "$OUT/roam.md"; snap "$L" "${k}분째" "$OUT/roam_mem.md"; done
  ;;
same)
  # 똑같은 동작 차례(쉬기 바탕에 love·sad·cheer, 6초마다)를 시켜 한 바퀴 데운 뒤 세 바퀴 동안 그림 풀기에 쓴 시간 — 0 이면 되풀이 없음
  L=${2:?이름}; wake; home; sleep 1; ws --es do hold --es act IDLE > /dev/null; sleep 4
  round() { sh "for r in love sad cheer; do am broadcast -a $NS.WALL_TEST -p $PKG --es do react --es react \$r > /dev/null; sleep 5.6; done"; }
  dec() { tticks | awk '$1=="pet-sprites"{s=$2} END{print s+0}'; }
  round; d0=$(dec); t0=$(date +%s); round; round; round; d1=$(dec)
  echo "$L: $(( $(date +%s) - t0 ))초 동안 그림 풀기 $(( (d1 - d0) * 10 ))ms · 맥 부하 $(sysctl -n vm.loadavg)" | tee -a "$OUT/same.txt"
  ws --es do hold --es act none > /dev/null
  ;;
back)
  L=${2:?이름}; T="$OUT/back.md"; AWAY=${AWAY:-9}
  [ -f "$T" ] || { echo "| 판 | 장면 | 돌아온 뒤(ms) | 그려진 펫 | 그 뒤 3초 새 장면 | 판정 |"; echo "|---|---|---|---|---|---|"; } > "$T"
  # 나갔다가(그림을 놓을 만큼) 돌아온 바로 뒤의 배경 상태 한 줄 — hit 가 비지 않은 펫 = 그림이 그려진 펫
  one() { # 장면 · 나가기 · 돌아오기 · 사진 이름
    local a z ms s n d0 d1 v
    wake; home; sleep 4; sh "$2"; sleep "$AWAY"; adb logcat -c
    a=$(sh "date +%s%N; $3; cmd activity broadcast -a $NS.WALL_TEST -p $PKG > /dev/null; screencap -p /sdcard/back.png" | head -1)
    adb logcat -d -v epoch -s mypet:* | grep "배경 상태" | tail -1 > "$OUT/.back"
    z=$(awk '{print $1}' "$OUT/.back"); ms=$(awk -v a="$a" -v z="$z" 'BEGIN{printf "%d", z*1000-a/1000000}')
    s=$(sed 's/.*배경 상태 //' "$OUT/.back"); n=$(jq1 "$s" 'sum(1 for p in d["pets"] if p["hit"][2]>p["hit"][0])')
    adb pull /sdcard/back.png "$OUT/back_${L}_$4.png" > /dev/null 2>&1
    d0=$(jq1 "$(ws)" 'd["drawn"]'); sleep 3; d1=$(jq1 "$(ws)" 'd["drawn"]')
    v=됨; [ "${n:-0}" = 3 ] && [ $(( ${d1:-0} - ${d0:-0} )) -ge 10 ] || v="**안 됨**"
    echo "| $L | $1 | $ms | ${n:-0}/3 | $(( ${d1:-0} - ${d0:-0} )) | $v |" | tee -a "$T"
  }
  for k in 1 2 3; do one "다른 앱 ${AWAY}초 → 홈" "am start -a android.intent.action.DIAL > /dev/null" "input keyevent KEYCODE_HOME" "app$k"; done
  for k in 1 2 3; do one "화면 끔 ${AWAY}초 → 켬·풂" "input keyevent KEYCODE_SLEEP" "input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard" "off$k"; done
  ;;
down)
  adb emu kill < /dev/null > /dev/null 2>&1 || true
  sleep 4
  [ -f "$WORK/pid" ] && { pkill -9 -P "$(cat "$WORK/pid")" 2>/dev/null; kill -9 "$(cat "$WORK/pid")" 2>/dev/null; }
  pkill -9 -f "qemu-system.*$AVD" 2>/dev/null || true
  [ "$(adb devices 2>/dev/null | grep -c 'device$' || true)" = 0 ] && adb kill-server < /dev/null > /dev/null 2>&1 || true
  rm -rf "$WORK"; echo "꺼짐"
  ;;
esac
