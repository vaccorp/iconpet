# 놀기 시험(0.2.3).
# emulator_e2e.sh 가 freeze_e2e.sh 다음에 source 로 부름(sh · svc · shot · power · fz* · fail · OUT 을 같이 씀). 따로 돌리지 않음.
# 장면: 던지기(휙 밀어 놓음) · 두 손가락 벌리기(다중 터치 장치에 직접 sendevent) · 다닐 곳(위·왼쪽·오른쪽·직접 네모) ·
#       앱에 따라 숨기기(사용 정보 접근 — 전화 앱에서 숨김 / 전화 앱에서만 보임). 판정은 숫자·로그 줄로.

PL="$OUT/play.md"
{ echo; echo "### 놀기 시험 — 던지기 · 두 손가락 · 다닐 곳 · 앱에 따라"; echo "| 장면 | 본 것 | 판정 |"; echo "|---|---|---|"; } > "$PL"
plrow() { # 장면 · 본 것 · 판정
  echo "| $1 | $2 | $3 |" | tee -a "$PL"
  case "$3" in 됨*) ;; *) fail=1; echo "::error::놀기 시험 '$1': $3 ($2)";; esac
}
plwins() { sh dumpsys window windows | grep "Window #" | grep -c "pet-p" || true; }
plcount() { adb logcat -d -s mypet:* | grep -c "$1" || true; }
plget() { echo "$2" | grep -o "$1=[^ ]*" | head -1 | cut -d= -f2; }
WH=$(sh wm size | grep -o '[0-9]*x[0-9]*' | tail -1); W=${WH%x*}; H=${WH#*x}

awake; sh wm dismiss-keyguard
sh input keyevent KEYCODE_HOME; sleep 1
fzdial
svc HOLD --es act idle --es packs 루키
sleep 6

# ---- 1) 던지기: 펫을 잡아 오른쪽 위로 휙(0.08초) 밀고 놓음 → '던짐' 줄 · 놓은 자리보다 높이 날았다 바닥에 내려앉음 · 자리가 바뀜
n0=$(plcount "던짐")
st=$(fzstat); x0=$(fzxs "$st"); floor=$(fzfloor "$st")
xy=$(fzwin 1)
if [ -n "$xy" ]; then
  x=${xy% *}; y=${xy#* }
  sh input swipe "$x" "$y" $(( x + 220 )) $(( y - 450 )) 80
  top=99999; seen=""
  for k in $(seq 1 12); do
    st=$(fzstat); a=$(fzacts "$st"); seen="$seen $a"
    for ft in $(fzfeet "$st"); do [ "$ft" -lt "$top" ] && top=$ft; done
    echo "$a" | grep -qE "FALL|CLING" || break
  done
  shot throw_after 0
  fzsettle "던진 뒤 내려앉음" 15
  st=$(fzstat); x1=$(fzxs "$st")
  n1=$(plcount "던짐")
  line=$(adb logcat -d -s mypet:* | grep "던짐" | tail -1 | sed 's/.*던짐 /던짐 /')
  ok=됨
  [ "$n1" -gt "$n0" ] || ok="안 됨('던짐' 줄 없음 — 손가락만 따라감)"
  [ "$top" -lt $(( y - 300 )) ] || ok="$ok · 안 됨(높이 안 날았음: 가장 높은 발 $top)"
  [ "$x1" != "$x0" ] || ok="$ok · 안 됨(자리 그대로 $x0)"
  plrow "던지기(휙 밀어 놓음)" "$line · 가장 높은 발 $top · 바닥 $floor · 자리 $x0 → $x1 ·$(echo "$seen" | tr -s ' ' | cut -c1-60)" "$ok"
else
  plrow "던지기" "펫 창을 못 찾음" "안 됨"
fi

# ---- 2) 두 손가락 벌리기: 한 손가락은 펫 위, 다른 손가락은 펫 위쪽 → 벌림(간격 두 배) → 크기 200% 저장
# 에뮬레이터엔 화면마다 다중 터치 장치가 있음(어느 것이 첫 화면인지 번호로는 모름) → 이름이 _1 로 끝나는 것부터 차례로 해 보고
# 펫이 '두 번째 손가락'을 받은 장치에서 멈춤
sh getevent -pl 2>/dev/null > "$OUT/getevent.txt"
MTS=$(awk '/^add device/{d=$4} /name:/{n=$2} /ABS_MT_POSITION_X/{print (n ~ /_1"$/ ? 0 : 1), d}' "$OUT/getevent.txt" | sort -s -k1,1 | cut -d' ' -f2)
axmax() { awk -v dev="$1" -v k="$2" '/^add device/{on=($4==dev)} on && $0 ~ k {for(i=1;i<=NF;i++) if($i=="max"){v=$(i+1); gsub(",","",v); print v; exit}}' "$OUT/getevent.txt"; }
PET1=$(fzstat | grep -o 'sizes=[^ ]*' | cut -d= -f2 | cut -d: -f1)
MT=""
tried=""
for dev in $MTS; do
  xy=$(fzwin 1); [ -n "$xy" ] || break
  MX=$(axmax "$dev" ABS_MT_POSITION_X); MY=$(axmax "$dev" ABS_MT_POSITION_Y); MP=$(axmax "$dev" ABS_MT_PRESSURE)
  x=${xy% *}; y=${xy#* }
  P=$(( ${MP:-0} > 0 ? ${MP:-0} / 2 : 1 ))
  dx() { echo $(( $1 * (MX + 1) / W )); }
  dy() { echo $(( $1 * (MY + 1) / H )); }
  e() { echo "sendevent $dev $1 $2 $3"; }
  {
    e 3 47 0; e 3 57 100; e 3 53 "$(dx "$x")"; e 3 54 "$(dy "$y")"; e 3 58 "$P"; e 1 330 1; e 0 0 0
    e 3 47 1; e 3 57 101; e 3 53 "$(dx "$x")"; e 3 54 "$(dy $(( y - 200 )))"; e 3 58 "$P"; e 0 0 0
    # 자리는 그대로 누르는 힘만 바꾼 한 칸 → 첫 움직임(앱이 시작 사이를 재는 때)이 벌리기 전 200px 에서 옴
    echo "sleep 0.05"; e 3 47 1; e 3 58 $(( P + 1 )); e 0 0 0; echo "sleep 0.05"
    for k in 1 2 3 4 5 6 7 8; do e 3 47 1; e 3 54 "$(dy $(( y - 200 - k * 25 )))"; e 0 0 0; echo "sleep 0.03"; done
    echo "sleep 0.3"
    e 3 47 1; e 3 57 -1; e 0 0 0
    e 3 47 0; e 3 57 -1; e 1 330 0; e 0 0 0
  } > "$OUT/pinch.sh"
  c0=$(plcount "두 번째 손가락")
  adb push "$OUT/pinch.sh" /data/local/tmp/pinch.sh > /dev/null
  sh sh /data/local/tmp/pinch.sh
  sleep 2
  tried="$tried ${dev##*/}"
  if [ "$(plcount "두 번째 손가락")" -gt "$c0" ]; then MT=$dev; break; fi
done
if [ -n "$MT" ]; then
  sleep 1
  st=$(fzstat); got=$(echo "$st" | grep -o "$PET1:[0-9]*" | cut -d: -f2)
  line=$(adb logcat -d -s mypet:* | grep "두 손가락 크기" | tail -1 | sed 's/.*두 손가락/두 손가락/')
  gap=$(adb logcat -d -s mypet:* | grep "두 손가락 사이" | tail -1 | sed "s/.*두 손가락 사이/사이/")
  shot pinch_after 0
  if [ "$got" = 200 ]; then ok=됨; else ok="안 됨(크기 ${got:-?}% — 기대 200%)"; fi
  plrow "두 손가락 벌리기(장치 ${MT##*/}, 간격 200→400)" "${line:-로그 없음} · ${gap:-사이 ?} · 저장 ${got:-?}% · 창 $(plget wins "$st")" "$ok"
  fzsettle "두 손가락 크기 뒤 발이 바닥에" 10
  svc SIZE --ei size 100; sleep 3
else
  # 장치에 넣은 손가락이 펫에 안 닿음(에뮬레이터 입력 길 문제) — 앱 판정과 따로 적음. 크기 바꾸기 자체는 설정·메뉴 시험이 봄
  echo "::warning::다중 터치 장치로 넣은 두 손가락이 펫에 닿지 않음(해 본 장치:$tried)"
  echo "| 두 손가락 벌리기 | 해 본 장치:${tried:- 없음} · 펫이 두 번째 손가락을 못 받음 | 건너뜀(에뮬레이터 입력) |" | tee -a "$PL"
fi

# ---- 3) 다닐 곳: 위 · 왼쪽 · 오른쪽 띠 → 발이 그 구역 바닥 · 창 가운데가 구역 안
for z in top left right; do
  svc TEST --es zone $z
  sleep 2
  fzsettle "다닐 곳: $z — 발이 구역 바닥에" 20
  st=$(fzstat); room=$(plget room "$st"); ww=$(plget wins "$st"); ww=${ww%%x*}; xs=$(fzxs "$st")
  rl=$(echo "$room" | cut -d, -f1); rr=$(echo "$room" | cut -d, -f3); rb=$(echo "$room" | cut -d, -f4)
  c=$(( ${xs%%,*} + ww / 2 ))
  ok=됨
  [ "$(plget zone "$st")" = "$z" ] || ok="안 됨(구역 값 $(plget zone "$st"))"
  { [ "$c" -ge $(( rl - 2 )) ] && [ "$c" -le $(( rr + 2 )) ]; } || ok="안 됨(창 가운데 $c 가 구역 $rl~$rr 밖)"
  case $z in
    top) [ "$rb" -lt $(( H / 3 )) ] || ok="안 됨(위 띠 바닥 $rb 가 화면 1/3 아래)";;
    left) [ "$rr" -lt $(( W / 2 )) ] || ok="안 됨(왼쪽 띠 끝 $rr)";;
    right) [ "$rl" -gt $(( W / 2 )) ] || ok="안 됨(오른쪽 띠 시작 $rl)";;
  esac
  plrow "다닐 곳: $z" "구역 $room · 창 가운데 $c · 발 $(fzfeet "$st")" "$ok"
  shot zone_$z 0
done

# 직접 정하기: 편집 화면(펫 창 0개) → 왼쪽 위 귀를 화면 30%·40% 로 끎 → [저장] → 구역이 그 네모
svc TEST --es zone bottom; sleep 2
st=$(fzstat); sr=$(plget room "$st")
sh am start -W -n $PKG/$NS.ZoneActivity > /dev/null
sleep 2
shot zone_edit 0
pets=$(plwins)
# 0.2.4: 편집 화면은 지금 구역(아래 띠)으로 열림 → [직접] 칸을 눌러 직접 네모로(저장된 직접 네모가 없으면 아래 절반)
sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
cb=$(sh cat /sdcard/ui.xml | grep -o 'text="직접"[^>]*bounds="[^"]*"' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
if [ -n "$cb" ]; then set -- $cb; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); sleep 1; fi
# 처음 네모 = 쓸 수 있는 화면의 아래 절반 → 왼쪽 위 귀 = (왼쪽 끝, 위 끝과 바닥의 가운데)
cy=$(( $(echo "$sr" | cut -d, -f2) + ( $(echo "$sr" | cut -d, -f4) - $(echo "$sr" | cut -d, -f2) ) / 2 ))
sh input swipe 6 "$cy" $(( W * 3 / 10 )) $(( H * 4 / 10 )) 600
sleep 1
shot zone_edit_moved 0
sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
sb=$(sh cat /sdcard/ui.xml | grep -o 'text="저장"[^>]*bounds="[^"]*"' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/')
if [ -n "$sb" ]; then set -- $sb; sh input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 )); fi
sleep 2
# 편집 화면은 설정 화면 위에서 열림 → 저장하면 설정 화면(자기 화면 — 펫이 숨음)으로 돌아감. 다른 앱 위로 나가서 봄
sh input keyevent KEYCODE_HOME; sleep 1
fzdial
fzsettle "다닐 곳: 직접 — 발이 구역 바닥에" 20
st=$(fzstat); room=$(plget room "$st"); rl=$(echo "$room" | cut -d, -f1); rt=$(echo "$room" | cut -d, -f2)
ok=됨
[ "$pets" = 0 ] || ok="안 됨(편집 화면인데 펫 창 ${pets}개)"
[ "$(plget zone "$st")" = custom ] || ok="안 됨(구역 값 $(plget zone "$st") — 저장 단추 ${sb:-못 찾음})"
d=$(( rl - W * 3 / 10 )); [ ${d#-} -le 40 ] || ok="$ok · 안 됨(왼쪽 끝 $rl, 기대 $(( W * 3 / 10 )))"
d=$(( rt - H * 4 / 10 )); [ ${d#-} -le 60 ] || ok="$ok · 안 됨(위 끝 $rt, 기대 약 $(( H * 4 / 10 )))"
plrow "다닐 곳: 직접 네모(편집 화면에서 귀를 끌고 저장)" "편집 중 펫 창 ${pets}개 · 저장 뒤 구역 $room" "$ok"
shot zone_custom 0
svc TEST --es zone bottom; sleep 3

# ---- 4) 앱에 따라: 사용 정보 접근이 없으면 설정 화면이 까닭을 말함 → 켬 → 전화 앱에서 숨김 / 전화 앱에서만 보임
DIALER=$(sh cmd package resolve-activity --brief -a android.intent.action.DIAL | tail -1 | cut -d/ -f1)
echo "전화 앱: $DIALER" | tee -a "$OUT/package.txt"
sh appops set $PKG GET_USAGE_STATS deny
svc TEST --es appRule hide --es apps "$DIALER"
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
sleep 2
sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 5)) 400
sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 3)) 400
shot main_apps_warn 2
sh appops set $PKG GET_USAGE_STATS allow
sh am start -W -n $PKG/$NS.PickActivity --es mode rule > /dev/null
shot pick_rule 4
sh input keyevent KEYCODE_BACK
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
sleep 2
sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 5)) 400
sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 3)) 400
shot main_apps 2
sh input keyevent KEYCODE_HOME; sleep 2
svc TEST --es appRule hide --es apps "$DIALER"
appchk() { # 장면 · 기대 펫 창(0|있음)
  local n st k ok
  for k in $(seq 1 8); do
    sleep 1
    n=$(plwins)
    if [ "$2" = 0 ]; then [ "$n" = 0 ] && break; else [ "$n" != 0 ] && break; fi
  done
  st=$(fzstat)
  if [ "$2" = 0 ]; then
    if [ "$n" = 0 ]; then ok="됨(${k}초)"; else ok="안 됨(펫 창 ${n}개 남음)"; fi
  else
    if [ "$n" != 0 ]; then ok="됨(${k}초)"; else ok="안 됨(펫이 안 돌아옴)"; fi
  fi
  plrow "$1" "펫 창 ${n}개 · 앞 앱 $(plget fg "$st") · 숨김 $(plget appHidden "$st")" "$ok"
}
fzdial; appchk "고른 앱(전화)에서 숨김: 전화 앱" 0
shot app_rule_dialer 0
sh input keyevent KEYCODE_HOME; appchk "고른 앱(전화)에서 숨김: 홈" 있음
svc TEST --es appRule only --es apps "$DIALER"; appchk "고른 앱(전화)에서만 보임: 홈" 0
fzdial; appchk "고른 앱(전화)에서만 보임: 전화 앱" 있음
fzmoving "앱에 따라 숨겼다 다시 보인 뒤"
svc TEST --es appRule off
sleep 2

# 펼친 폴드(1812×2176): 설정 화면 두 단 — 오른쪽 단 맨 위 '앱에 따라' · 구역 편집 화면
svc TEST --es appRule hide --es apps "$DIALER"
sh wm size 1812x2176; sleep 3
sh am start -W -n $PKG/$NS.MainActivity > /dev/null
shot main_wide_apps 3
sh am start -W -n $PKG/$NS.ZoneActivity > /dev/null
shot zone_edit_wide 3
sh input keyevent KEYCODE_BACK
sh input keyevent KEYCODE_HOME
sh wm size reset; sleep 2
svc TEST --es appRule off
adb logcat -d -s mypet:* | grep -E "던짐|두 손가락|구역|펫 숨김|펫 다시 보임|박자|그리기를 멈춤|다시 돎|멈춤" | tail -80 > "$OUT/play_log.txt"
