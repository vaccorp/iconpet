#!/usr/bin/env bash
# 에뮬레이터 시험(맥에서 창 없이 local_e2e.sh)
#   깔기 → 권한(다른 앱 위에 표시) → 시험 묶음 셋 넣기 → 설정 앱 위에서 펫이 걷는 모습 찍기 → 펫 1·3마리 쉬기·걷기 CPU·메모리(PSS)
#   → 화면 끔·숨김일 때 CPU(0 이어야) → 앱 고르기·메뉴·설정 화면 찍기(밝게·어둡게)
#   → 알리미(0.2.0): 앱 알림 말풍선 · 일정 말풍선 · 깨우기 알람(잠금 화면 위 펫 3번 눌러 끔) · 펼친 폴드 두 단 → 죽은 적 없는지.
#   → 0.2.1: 3D 로 구운 묶음(판다·호랑이) 두 마리 CPU·메모리 · 전원 단추로 껐다 켠 뒤 칸이 넘어가는지(숫자) · 끄는 동안 그림.
#   → 0.2.2: 멈춤 시험(freeze_e2e.sh) — 벽·공중에 놓은 채 껐다 켬 · 끄는 중 꺼짐/다른 앱 · 앱 오가기 · 알림 · 오래 두기 4분.
#   → 0.2.3: 끌지 않고 끄고 켜기·지킴이(freeze_e2e.sh) · 던지기·두 손가락·다닐 곳·앱에 따라(play_e2e.sh).
#   → 0.2.4: 알람 진동 멈춤 · 덜덜거림·또렷한 기울기 · 키보드 피하기 · 홈 화면만 · 30분 숨기기 · 알림 [구역] · 제한된 설정 길(fix_e2e.sh).
#   → 0.2.5: 펫 메뉴 크기 [이 펫만 | 모든 펫] · 크기 뒤 자리 · (size_e2e.sh — 홈 배경은 0.2.7 에서 위젯으로 바뀜).
# 바깥 서버에 닿지 않게 와이파이·데이터를 끄고 돌림. 쓰는 법: emulator_e2e.sh <apk> <묶음 zip 폴더> <결과 폴더>
set -uo pipefail
APK=$1
PACKS=$2
OUT=$3
# 코드 이름(클래스·액션)은 판마다 같고, 깔리는 이름은 apk 에서 읽음 — 맥에서 만든 side 판은 kr.co.vaccorp.mypet.mac(0.2.3(8))
NS=kr.co.vaccorp.mypet
AAPT2=$(ls "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/build-tools/*/aapt2 2>/dev/null | sort -V | tail -1)
PKG=$([ -n "$AAPT2" ] && "$AAPT2" dump packagename "$APK" 2>/dev/null | tr -d '\r')
PKG=${PKG:-$NS}
echo "깔 앱 이름: $PKG"
mkdir -p "$OUT"
N="$OUT/numbers.md"
fail=0
sh() { adb shell "$@" < /dev/null | tr -d '\r'; }
shot() { sleep "${2:-2}"; adb exec-out screencap -p > "$OUT/$1.png"; echo "찍음 $1.png"; }
svc() { sh am start-foreground-service -n $PKG/$NS.PetService -a "$NS.$1" "${@:2}" > /dev/null; }

adb root > /dev/null; sleep 3; adb wait-for-device
sh svc wifi disable; sh svc data disable
adb install -r -g "$APK" || { echo "::error::설치 실패"; exit 1; }
sh appops set $PKG SYSTEM_ALERT_WINDOW allow
sh dumpsys package $PKG | grep -m3 -E "versionName|minSdk|targetSdk" | tee "$OUT/package.txt"
APP_UID=$(sh stat -c %u /data/data/$PKG)
NOW=$(date +%s)
Z=$(printf '0%.0s' $(seq 64))
# 잇기 페이지는 이미 연 것으로 적어 둠(시험에선 브라우저를 열지 않게)
printf '{"self":{"t":"%s","at":%s,"opened":%s}}' "$Z" "$NOW" "$NOW" > /tmp/sync.json
adb push /tmp/sync.json /data/local/tmp/sync.json > /dev/null
sh mkdir -p /data/data/$PKG/files/inbox
sh cp /data/local/tmp/sync.json /data/data/$PKG/files/sync.json
for z in "$PACKS"/*.zip; do
  adb push "$z" /data/local/tmp/ > /dev/null
  sh cp "/data/local/tmp/$(basename "$z")" /data/data/$PKG/files/inbox/
done
sh chown -R "$APP_UID:$APP_UID" /data/data/$PKG/files
sh restorecon -R /data/data/$PKG/files
adb logcat -c

# ---- 사람이 여는 길: 앱을 열면 서비스가 켜지고 묶음을 넣음
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main_first 10
sh input keyevent KEYCODE_HOME
sleep 2
# 설정 앱은 다른 앱 창을 가림(안드로이드 보안) → 전화 앱 위에서
sh am start -a android.intent.action.DIAL > /dev/null
sleep 5

# ---- 알리미를 켠 채로 잼: 일정 알림(캘린더 읽기는 설치 때 -g 로 줌, 1분 전) · 앱 알림(알림 읽기 켬, 시험은 셸 앱 알림)
# 앱에서 먼저 켜고(꺼진 채 붙으면 스스로 떨어짐) 알림 읽기를 켬. 거른 앱 이름만 보이게(내용은 안 남김)
svc TEST --ez cal true --ei lead 1 --es noti com.android.shell
sleep 2
sh setprop log.tag.mypet DEBUG
# 직접 까는 판(side)에는 알림 읽기가 없음(플레이 프로텍트) → 있을 때만 켜고 앱 알림 장면을 봄
HAS_NOTI=$(sh dumpsys package $PKG | grep -c "NotiListener" || true)
echo "알림 읽기 서비스: ${HAS_NOTI}줄" | tee -a "$OUT/package.txt"
[ "$HAS_NOTI" = "0" ] || sh cmd notification allow_listener $PKG/$NS.NotiListener
sleep 3

cpu() { local pid; pid=$(sh pidof $PKG); [ -z "$pid" ] && { echo 0; return; }; sh cat /proc/$pid/stat | awk '{print $14+$15}'; }
pss() { sh dumpsys meminfo $PKG | awk '/TOTAL PSS:/{print $3; exit}'; }
measure() {
  local label=$1 secs=$2 a b t0 t1 p
  a=$(cpu); t0=$(date +%s.%N)
  sleep "$secs"
  b=$(cpu); t1=$(date +%s.%N)
  p=$(pss)
  sh dumpsys meminfo $PKG > "$OUT/meminfo_$label.txt"
  # CLK_TCK=100 → 1초에 100틱 = 코어 하나 100%
  printf '| %s | %s | %s | %s |\n' "$label" "$(awk -v a="$a" -v b="$b" -v t0="$t0" -v t1="$t1" 'BEGIN{printf "%.2f", (b-a)/(t1-t0)}')" "$p" "$secs" >> "$N"
}
{
  echo "| 경우 | CPU(코어 하나 대비 %) | PSS(KB) | 잰 시간(초) |"
  echo "|---|---|---|---|"
} > "$N"

svc HOLD --es act idle --ei pets 1
sleep 20
measure "1마리_쉬기" 60
svc HOLD --es act walk
shot walk1_a 8
shot walk1_b 2
measure "1마리_걷기" 60
svc HOLD --es act idle --ei pets 3
sleep 20
measure "3마리_쉬기" 60
svc HOLD --es act walk
shot walk3_a 8
shot walk3_b 2
measure "3마리_걷기" 60
svc HOLD --es act none
sleep 25
shot play3 1

# ---- 3D 로 구운 묶음(판다·호랑이 시험, 0.2.1): 두 마리 CPU·메모리 · 걷기 사진(폴드 바깥 화면)
svc HOLD --es act idle --es packs 판다,호랑이
sleep 20
measure "3D_2마리_쉬기" 60
svc HOLD --es act walk
shot walk3d_a 8
shot walk3d_b 2
measure "3D_2마리_걷기" 60
svc STATS

# ---- 화면 끔 → 0 프레임(타이머 없음)
sh input keyevent KEYCODE_SLEEP
sleep 5
measure "화면_끔_3마리" 60
sh input keyevent KEYCODE_WAKEUP
sleep 1
sh wm dismiss-keyguard
sleep 3
# ---- 잠깐 숨기기 → 창·그림을 놓음
svc HIDE
sleep 5
shot hidden 1
measure "숨김_3마리" 45
svc SHOW
sleep 5
svc STATS

# ---- 크기 바꾸기(0.2.1): 50·150·250·100% — 발 줄이 바닥에 닿는지(뜨거나 잘리지 않음)·창 크기(그려지는 상자)
S3="$OUT/size.md"
{ echo; echo "| 크기 | 창(가로×세로) | 발 줄 · 바닥 | 판정 |"; echo "|---|---|---|---|"; } > "$S3"
svc HOLD --es act idle
for z in 50 150 250 100; do
  svc SIZE --ei size $z
  sleep 4
  svc STATS; sleep 1
  st=$(adb logcat -d -s mypet:* | grep "stats " | tail -1)
  feet=$(echo "$st" | grep -o 'feet=[^ ]*' | cut -d= -f2 | tr -d ',')
  floor=$(echo "$st" | grep -o 'floor=[0-9]*' | cut -d= -f2)
  wins=$(echo "$st" | sed -E 's/.* wins=(.*) sizes=.*/\1/')
  ok=됨
  for ft in $feet; do d=$(( ft - floor )); [ ${d#-} -le 2 ] || { ok="안 됨(발 $ft · 바닥 $floor)"; fail=1; echo "::error::크기 $z%: 발이 바닥에서 떨어짐"; }; done
  echo "| $z% | $wins | $feet · $floor | $ok |" | tee -a "$S3"
  [ "$z" = 250 ] && shot size250 0
  [ "$z" = 50 ] && shot size50 0
done

# ---- 전원 단추(keyevent 26)로 껐다 켠 뒤 칸이 다시 넘어가는지 — 숫자로
S2="$OUT/screen_onoff.md"
{ echo; echo "| 껐다 켬 | 켠 뒤 4초 동안 새로 그린 칸 | 판정 |"; echo "|---|---|---|"; } > "$S2"
drawn() { svc STATS; sleep 1; adb logcat -d -s mypet:* | grep "stats " | tail -1 | grep -o 'drawn=[0-9]*' | cut -d= -f2; }
moving() { # 이름 · 기대(돎|쉼)
  local a b d ok
  a=$(drawn); sleep 4; b=$(drawn); d=$(( ${b:-0} - ${a:-0} ))
  if [ "$2" = 돎 ]; then
    if [ "$d" -gt 0 ]; then ok=됨; else ok="안 됨(멈춤)"; fail=1; echo "::error::$1: 화면을 켰는데 칸이 안 넘어감"; fi
  else
    if [ "$d" -eq 0 ]; then ok="됨(잠금 화면 동안 쉼)"; else ok="잠금 화면 위에서도 돎"; fi
  fi
  echo "| $1 | $d | $ok |" | tee -a "$S2"
}
power() { sh input keyevent 26; sleep "${1:-3}"; }
svc HOLD --es act walk --es packs 판다,호랑이
sleep 8
moving "켠 채(기준)" 돎
sh locksettings set-disabled true; sleep 1
power 5; power 3
moving "잠금 없음: 끔 → 켬" 돎
sh locksettings set-disabled false; sleep 1
power 5; power 3
moving "밀어서 잠금: 켬(잠금 화면)" 쉼
sh wm dismiss-keyguard; sleep 3
moving "밀어서 잠금: 풀고 난 뒤" 돎
power 3; power 2; power 3; power 2
sh wm dismiss-keyguard; sleep 3
moving "잠금 화면에서 한 번 더 끔·켬 → 풂" 돎
sh locksettings set-pin 1111; sleep 1
power 5; power 3
sh wm dismiss-keyguard; sleep 2; sh input text 1111; sh input keyevent 66; sleep 3
moving "PIN 잠금: 풀고 난 뒤" 돎
sh locksettings clear --old 1111; sleep 1
power 2
sh dumpsys deviceidle force-idle > /dev/null
sleep 90
sh dumpsys deviceidle unforce > /dev/null
power 3
sh wm dismiss-keyguard; sleep 3
moving "오래 꺼 둠(90초, 깊은 잠) → 켬" 돎
adb logcat -d -s mypet:* | grep -E "화면 알림|멈춤|다시 돎" | tail -40 > "$OUT/screen_log.txt"

# ---- 화면들
PET=$(sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -o 'quot;id&quot;:&quot;p[a-z0-9]*' | head -1 | sed 's/.*;//')
echo "펫 번호: $PET"
sh am start -W -n $PKG/$NS.PickActivity --es mode app --es pet "$PET" > /dev/null
shot pick_app 4
sh input keyevent KEYCODE_BACK
sh am start -W -n $PKG/$NS.PickActivity --es mode pack --es pet "$PET" > /dev/null
shot pick_pack 3
sh input keyevent KEYCODE_BACK
sh am start -W -n $PKG/$NS.MenuActivity --es pet "$PET" > /dev/null
shot menu 3
# 크기 숫자 넣기(0.2.1-b): 가운데 숫자를 눌러 137 → 저장·반영, 999 → 250(가까운 끝)
S4="$OUT/size_input.md"
{ echo; echo "| 넣은 숫자 | 저장된 크기 | 판정 |"; echo "|---|---|---|"; } > "$S4"
typesize() { # 넣을 숫자 · 기대 크기
  sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1 || true
  adb pull /sdcard/ui.xml "$OUT/menu_ui.xml" > /dev/null 2>&1 || true
  local b got
  # 0.2.5 부터 숫자 칸 설명에 범위가 붙음("냥키 크기 숫자" · "모든 펫 크기 숫자") — 어느 쪽이든 이 펫 크기는 바뀜
  b=$(grep -o 'content-desc="[^"]*크기 숫자"[^>]*' "$OUT/menu_ui.xml" | sed -E 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/' | head -1)
  if [ -z "$b" ]; then echo "::error::크기 숫자 칸을 못 찾음"; fail=1; echo "| $1 | (칸 없음) | 안 됨 |" >> "$S4"; return; fi
  set -- "$1" "$2" $b
  sh input tap $(( ($3 + $5) / 2 )) $(( ($4 + $6) / 2 )); sleep 1
  sh input text "$1"; sleep 1
  [ "$1" = 137 ] && shot menu_size_typing 0
  sh input keyevent 66; sleep 2
  svc STATS; sleep 1
  got=$(adb logcat -d -s mypet:* | grep "stats " | tail -1 | grep -o "$PET:[0-9]*" | cut -d: -f2)
  if [ "$got" = "$2" ]; then echo "| $1 | $got% | 됨 |" | tee -a "$S4"; else echo "| $1 | ${got:-?}% | 안 됨(기대 $2) |" | tee -a "$S4"; fail=1; echo "::error::크기 숫자 $1 → $got (기대 $2)"; fi
}
typesize 137 137
shot menu_size_done 1
typesize 999 250
sh input keyevent KEYCODE_BACK
svc SIZE --ei size 100
sleep 2
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main 3
sh cmd uimode night yes
sleep 3
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main_dark 3
sh am start -W -n $PKG/$NS.PickActivity --es mode app --es pet "$PET" > /dev/null
shot pick_app_dark 4
sh cmd uimode night no

# ---- 실제 손가락: 펫 창 자리(창 목록) → 길게 누르면 메뉴, 끌어 올렸다 놓으면 떨어짐
sh input keyevent KEYCODE_HOME
svc HOLD --es act idle
sleep 4
sh dumpsys window windows > "$OUT/windows_all.txt"
XY=$(awk '/pet-p/{f=1} f&&/ frame=\[/{s=$0; sub(/.* frame=\[/,"",s); sub(/\] .*/,"",s); gsub(/\]\[/,",",s); split(s,a,","); print int((a[1]+a[3])/2), int(a[2]+(a[4]-a[2])*0.4); exit}' "$OUT/windows_all.txt")
echo "펫 창 가운데: $XY"
if [ -n "$XY" ]; then
  set -- $XY
  sh input swipe "$1" "$2" "$1" "$2" 1200
  shot longpress_menu 2
  sh input keyevent KEYCODE_BACK
  sleep 1
  # 끌기: 누른 채 위로 옮기고(손 안 뗌) 찍음 → 놓음 → 떨어짐 → 착지. 끄는 동안 그림 이름을 적음
  sh input motionevent DOWN "$1" "$2"
  for k in 1 2 3 4 5 6; do sh input motionevent MOVE "$1" $(( $2 - k * 150 )); done
  sleep 1
  svc STATS
  shot dragging 1
  adb logcat -d -s mypet:* | grep "stats " | tail -1 | sed -E 's/.*(acts=.*) feet=.*/\1/' | sed 's/^/끄는 중: /' | tee "$OUT/drag.txt"
  sh input motionevent UP "$1" $(( $2 - 900 ))
  shot drag_fall 0
  svc STATS
  sleep 1
  adb logcat -d -s mypet:* | grep "stats " | tail -1 | sed -E 's/.*(acts=.*) feet=.*/\1/' | sed 's/^/놓은 뒤: /' | tee -a "$OUT/drag.txt"
  sleep 2
  shot after_fall 1
else
  echo "::warning::펫 창 자리를 못 찾음"
fi
# ---- 알리미 장면 셋(0.2.0): 앱 알림 말풍선 · 일정 말풍선 · 깨우기 알람(잠금 화면 위 펫, 3번 눌러 끔)
waitlog() { # 글 · 초
  local i
  for i in $(seq 1 "$2"); do adb logcat -d -s mypet:* | grep -q "$1" && return 0; sleep 1; done
  echo "::warning::기다린 줄이 안 나옴: $1"; return 1
}
sh input keyevent KEYCODE_HOME
svc HOLD --es act idle
sleep 4
if [ "$HAS_NOTI" != "0" ]; then
  sh su 2000 cmd notification post -t 새영상 iconpet_test 루키가_새_영상을_올렸어요 > /dev/null
  waitlog "말풍선 보임(app)" 30 && shot noti_bubble 1
fi

# 시험 캘린더 하나 + 2분 30초 뒤 일정(1분 전 알림 → 약 1분 30초 뒤 말풍선)
sh "content insert --uri 'content://com.android.calendar/calendars?caller_is_syncadapter=true&account_name=t&account_type=LOCAL' --bind account_name:s:t --bind account_type:s:LOCAL --bind name:s:t --bind calendar_displayName:s:t --bind calendar_color:i:-9551392 --bind calendar_access_level:i:700 --bind ownerAccount:s:t --bind visible:i:1 --bind sync_events:i:1"
CID=$(sh content query --uri content://com.android.calendar/calendars --projection _id | grep -o '_id=[0-9]*' | tail -1 | cut -d= -f2)
echo "시험 캘린더: ${CID:-없음}"
if [ -n "$CID" ]; then
  S=$(( ($(date +%s) + 150) * 1000 )); E=$(( S + 1800000 ))
  sh "content insert --uri content://com.android.calendar/events --bind calendar_id:i:$CID --bind title:s:주간회의 --bind eventLocation:s:회의실 --bind dtstart:l:$S --bind dtend:l:$E --bind eventTimezone:s:UTC"
  waitlog "말풍선 보임(cal)" 150 && shot cal_bubble 1
  sh am start -W -n $PKG/$NS.TodayActivity > /dev/null
  shot today 3
  sh input keyevent KEYCODE_BACK
else
  echo "::warning::캘린더를 못 만듦(이 시스템 그림에 캘린더 제공자가 없을 수 있음)"
fi

# 깨우기 알람: 다음 분에 3번 눌러 끄는 알람 → 화면 끔 → 잠금 화면 위로 펫이 나오는지
sh am start -W -n $PKG/$NS.AlarmActivity > /dev/null
shot alarm_edit 3
# 자기 화면이 앞이면 펫 창 0개 · [저장] 단추가 화면 안에 다 들어오는지(아래 끝 ≤ 화면 높이)
savechk() { # 이름
  local pets b wh
  pets=$(sh dumpsys window windows | grep "Window #" | grep -c "pet-p" || true)
  local t
  for t in 1 2 3; do # 화면이 움직이는 중이면 [0,0][0,0] 이 나옴 → 잠깐 뒤 다시
    sleep 1
    sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
    b=$(sh cat /sdcard/ui.xml | grep -o 'text="저장"[^>]*bounds="[^"]*"' | grep -o 'bounds="[^"]*"' | head -1)
    case "$b" in *"[0,0][0,0]"*|"") ;; *) break ;; esac
  done
  wh=$(sh wm size | grep -o '[0-9]*x[0-9]*' | tail -1)
  echo "$1: 펫 창 ${pets}개 · 저장 $b · 화면 $wh" | tee -a "$OUT/screen_cover.txt"
  [ "$pets" = "0" ] || { echo "::error::$1: 자기 화면인데 펫 창이 남음"; fail=1; }
  local bot=${b##*,}; bot=${bot%%]*}
  case "$b" in
    *"[0,0][0,0]"*|"") echo "::warning::$1: 저장 단추 자리를 못 읽음(uiautomator) — 사진으로 봄" ;;
    *) [ "$bot" -le "${wh#*x}" ] || { echo "::error::$1: 저장 단추가 화면 밖"; fail=1; } ;;
  esac
}
savechk alarm_edit
sh input keyevent KEYCODE_BACK
# 새 알람은 설정 화면 위에 열림 → 뒤로 가면 설정(자기 화면)이라 펫은 그대로 숨음. 홈으로 나가야 돌아옴
sleep 1
pets=$(sh dumpsys window windows | grep "Window #" | grep -c "pet-p" || true)
echo "뒤로(설정 화면): 펫 창 ${pets}개" | tee -a "$OUT/screen_cover.txt"
sh input keyevent KEYCODE_HOME
for s in $(seq 1 10); do
  sleep 1
  pets=$(sh dumpsys window windows | grep "Window #" | grep -c "pet-p" || true)
  [ "$pets" = "0" ] || break
done
echo "나간 뒤 ${s}초: 펫 창 ${pets}개" | tee -a "$OUT/screen_cover.txt"
adb logcat -d -s mypet:* | grep -E "앞 화면|펫 치움|펫 다시" | tail -6 >> "$OUT/screen_cover.txt"
[ "$pets" != "0" ] || { echo "::error::자기 화면을 나갔는데 펫이 안 돌아옴"; fail=1; }
svc TEST --ei alarm 3
sleep 2
sh dumpsys alarm | grep -B2 -A6 "$PKG" | grep -E "type=|alarmClock|origWhen|$PKG" | head -12 > "$OUT/alarm_dumpsys.txt"
sh input keyevent KEYCODE_SLEEP
waitlog "알람 울림" 150
sleep 5
shot ring_lock 0
sh dumpsys window | grep -E "mCurrentFocus|mShowingLockscreen|isKeyguardShowing|mDreamingLockscreen" | head -5 | tee "$OUT/ring_focus.txt"
WH=$(sh wm size | grep -o '[0-9]*x[0-9]*' | tail -1)
W=${WH%x*}; H=${WH#*x}
sh input tap $((W / 2)) $((H / 2))
shot ring_tap1 1
sh input tap $((W / 2)) $((H / 2)); sleep 0.6
sh input tap $((W / 2)) $((H / 2))
waitlog "알람 끔" 10 && shot ring_done 2
sh input keyevent KEYCODE_WAKEUP; sh wm dismiss-keyguard; sleep 2
sh input keyevent KEYCODE_HOME; sleep 3
moving "알람 화면을 거친 뒤" 돎

# 설정 화면(알리미 구역) · 펼친 폴드 크기(1812×2176)에서 두 단
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main_alerts_top 3
sh input swipe $((W / 2)) $((H * 3 / 4)) $((W / 2)) $((H / 5)) 400
shot main_alerts 2
sh wm size 1812x2176
sleep 3
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main_wide 3
sh am start -W -n $PKG/$NS.TodayActivity > /dev/null
shot today_wide 3
sh am start -W -n $PKG/$NS.AlarmActivity > /dev/null
shot alarm_wide 3
savechk alarm_wide
sh input keyevent KEYCODE_BACK
sh input keyevent KEYCODE_HOME
svc HOLD --es act walk
shot wide_walk3d 8
svc HOLD --es act none
sh wm size reset
sleep 2
# 앱 아이콘(적응형 — 기본 로봇이 아닌지): 홈에서 위로 밀어 앱 서랍
sh input keyevent KEYCODE_HOME; sleep 2
sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 5)) 300
shot app_drawer 3
sh input keyevent KEYCODE_HOME

# ---- 멈춤 시험(0.2.2): freeze_e2e.sh
source "$(dirname "$0")/freeze_e2e.sh"
# ---- 놀기 시험(0.2.3): play_e2e.sh
source "$(dirname "$0")/play_e2e.sh"
# ---- 0.2.4 시험: fix_e2e.sh
source "$(dirname "$0")/fix_e2e.sh"
# ---- 0.2.5 시험: size_e2e.sh
source "$(dirname "$0")/size_e2e.sh"

adb logcat -d -s mypet:* AndroidRuntime:E ActivityManager:W > "$OUT/logcat.txt"
: > "$OUT/alerts.txt"
KEYS="말풍선 보임(cal)|알람 울림|알람 끔"; [ "$HAS_NOTI" = "0" ] || KEYS="말풍선 보임(app)|$KEYS"
IFS='|' read -r -a KA <<< "$KEYS"
for k in "${KA[@]}"; do
  if grep -q "$k" "$OUT/logcat.txt"; then echo "됨: $k" | tee -a "$OUT/alerts.txt"; else echo "::error::안 됨: $k" | tee -a "$OUT/alerts.txt"; fail=1; fi
done
grep -E "알림 읽기|알림 거름|말풍선 못" "$OUT/logcat.txt" | tee -a "$OUT/alerts.txt" || true
sh dumpsys window windows | grep -E "Window #|pet-p|mFrame=|mOwnerUid" | grep -A2 "pet-p" > "$OUT/windows.txt" || true
# 죽은 것은 우리 앱만 셈(에뮬레이터 기본 캘린더 위젯 같은 다른 앱이 죽은 것은 적어만 둠)
if grep -A1 "FATAL EXCEPTION" "$OUT/logcat.txt" | grep -q "Process: $PKG"; then
  echo "::error::앱이 죽음"; grep -A20 "FATAL EXCEPTION" "$OUT/logcat.txt" | head -40; fail=1
fi
grep -A1 "FATAL EXCEPTION" "$OUT/logcat.txt" | grep "Process:" | grep -v "$PKG" | sed 's/^.*Process: /다른 앱이 죽음(우리 앱 아님): /' || true
grep -q "묶음 넣음" "$OUT/logcat.txt" || { echo "::error::묶음을 못 넣음"; fail=1; }
grep -q "stats pets=3" "$OUT/logcat.txt" || { echo "::warning::stats 줄 없음"; }
cat "$S2" >> "$N"
cat "$S3" >> "$N"
cat "$S4" >> "$N"
cat "$FZ" >> "$N"
cat "$PL" >> "$N"
cat "$FX" >> "$N"
cat "$WL" >> "$N"
echo
cat "$N"
grep "stats " "$OUT/logcat.txt" | tail -1
exit $fail
