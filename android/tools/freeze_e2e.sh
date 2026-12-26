# 멈춤 시험: 다른 앱 위에서 공중에 놓은 펫이 그 자리에 굳거나, 벽에 붙은 채
#   화면을 껐다 켠 뒤 굳던 것(0.2.1).
# emulator_e2e.sh 가 source 로 부름(sh · svc · shot · power · fail · OUT 을 같이 씀). 따로 돌리지 않음.
# 장면(0.2.3 더함): 끌지 않고 끔·켬(잠금 없음·밀어서·빠르게·꺼진 동안 크기) / 멈춤만 남음 → 누름·1분 확인 / 지킴이(박자·그리기).
# 장면: 공중에 놓고 바로 끔·켬 / 벽에 놓아 매달린 채 끔·켬 / 끄는 중 화면 꺼짐 / 끄는 중 다른 앱으로 /
#       다른 앱 오가기 / 다른 앱 알림 들어옴 / 오래 두기(4분, 사람 손 없이 자연 동작, 말풍선 한 번).
# 판정은 숫자로: 새로 그린 칸(drawn) · 동작(acts) · 발 줄과 바닥(feet · floor) · 창 가로 자리(xs).

FZ="$OUT/freeze.md"
{ echo; echo "### 멈춤 시험 — 펫 둘(루키·냥키), 다른 앱(전화) 위"; echo "| 장면 | 새로 그린 칸 | 동작 | 발 · 바닥 | 판정 |"; echo "|---|---|---|---|---|"; } > "$FZ"

fzstat() { svc STATS; sleep 1; adb logcat -d -s mypet:* | grep "stats " | tail -1; }
fzdrawn() { echo "$1" | grep -o 'drawn=[0-9]*' | cut -d= -f2; }
fzacts() { echo "$1" | sed -E 's/.* acts=(.*) arts=.*/\1/' | tr -d ','; }
fzfeet() { echo "$1" | sed -E 's/.* feet=(.*) floor=.*/\1/' | tr -d ','; }
fzfloor() { echo "$1" | grep -o 'floor=[0-9]*' | cut -d= -f2; }
fzxs() { echo "$1" | grep -o 'xs=[-0-9,]*' | cut -d= -f2; }
fzground() { # 발들 · 바닥 → 모두 바닥 ±2 면 참
  local ft d
  for ft in $1; do d=$(( ft - $2 )); [ ${d#-} -le 2 ] || return 1; done
  return 0
}
fzwin() { # n번째(1부터) 펫 창 가운데 "x y" — 없으면 빈 줄
  sh dumpsys window windows | awk -v n="$1" '/Window #.*pet-p/{c++; f=(c==n)} f&&/ frame=\[/{s=$0; sub(/.* frame=\[/,"",s); sub(/\] .*/,"",s); gsub(/\]\[/,",",s); split(s,a,","); print int((a[1]+a[3])/2), int(a[2]+(a[4]-a[2])*0.5); exit}'
}
fzrow() { # 장면 · 칸 · 동작 · 발 · 바닥 · 판정
  echo "| $1 | $2 | $3 | $4 · $5 | $6 |" | tee -a "$FZ"
  case "$6" in 됨*) ;; *) fail=1; echo "::error::멈춤 시험 '$1': $6 (동작 $3 · 발 $4 · 바닥 $5)";; esac
}
# 그 안에 칸이 넘어가고, 모든 펫이 땅에 내려와 있으면(끌기·떨어짐·매달림·벽 타기 없음 · 발 = 바닥) 됨
fzsettle() { # 장면 · 기다릴 초
  local st d0 d1 acts="" feet="" floor="" ok="안 됨(굳음)" end
  st=$(fzstat); d0=$(fzdrawn "$st"); d1=$d0
  end=$(( $(date +%s) + $2 ))
  while [ "$(date +%s)" -lt "$end" ]; do
    sleep 1
    st=$(fzstat); d1=$(fzdrawn "$st"); acts=$(fzacts "$st"); feet=$(fzfeet "$st"); floor=$(fzfloor "$st")
    if [ "${d1:-0}" -gt "${d0:-0}" ] && ! echo "$acts" | grep -qE "DRAG|FALL|CLING|CLIMB" && fzground "$feet" "${floor:-0}"; then ok=됨; break; fi
  done
  [ "${d1:-0}" -gt "${d0:-0}" ] || ok="안 됨(칸이 안 넘어감 — 멈춤)"
  fzrow "$1" $(( ${d1:-0} - ${d0:-0} )) "$acts" "$feet" "$floor" "$ok"
}
# 4초 동안 칸이 넘어가면 됨(땅 위인지는 보지 않음 — 자연 동작 중)
fzmoving() { # 장면
  local a b st ok
  a=$(fzdrawn "$(fzstat)"); sleep 4; st=$(fzstat); b=$(fzdrawn "$st")
  if [ "${b:-0}" -gt "${a:-0}" ]; then ok=됨; else ok="안 됨(칸이 안 넘어감 — 멈춤)"; fi
  fzrow "$1" $(( ${b:-0} - ${a:-0} )) "$(fzacts "$st")" "$(fzfeet "$st")" "$(fzfloor "$st")" "$ok"
}
# 끌기: 펫 n 을 (dx, dy) 만큼 옮김. 마지막 인자가 up 이면 놓고, hold 면 손을 안 뗌. 펫 창을 못 찾으면 거짓
FZX=""; FZY=""
fzdrag() { # n · dx · dy · up|hold
  local xy x y k
  xy=$(fzwin "$1"); [ -n "$xy" ] || { echo "::warning::펫 창 $1 을 못 찾음"; return 1; }
  x=${xy% *}; y=${xy#* }
  sh input motionevent DOWN "$x" "$y"
  # 화면 밖(음수)으로는 안 끌게: 왼쪽 끝 5 · 위 끝 200(상태 줄 아래)에서 자름
  for k in 1 2 3 4 5 6; do
    FZX=$(( x + $2 * k / 6 )); FZY=$(( y + $3 * k / 6 ))
    [ "$FZX" -lt 5 ] && FZX=5; [ "$FZY" -lt 200 ] && FZY=200
    sh input motionevent MOVE "$FZX" "$FZY"
  done
  [ "$4" = up ] && sh input motionevent UP "$FZX" "$FZY"
  return 0
}
fzdial() { sh am start -a android.intent.action.DIAL > /dev/null; sleep 2; }
# 끄고 켠 뒤 화면이 정말 켜졌는지 맞춤: 에뮬레이터가 빠른 전원 단추 하나를 씹으면 그 뒤 켬·끔이 모두 뒤집힘(CI 49004439652 API 33)
awake() { sh input keyevent KEYCODE_WAKEUP; sleep 1; }

# ---- 준비: 다른 앱(전화 앱) 위에 루키·냥키, 쉬기만(놓은 펫이 바닥에 내려와 쉬는지 보기 쉽게)
sh input keyevent KEYCODE_HOME; sleep 1
fzdial
svc HOLD --es act idle --es packs 루키,냥키
sleep 6
shot fz_start 0

# 0) 끌지 않고 끄고 켜기(손대지 않아도 굳음).
#    예전엔 잠금 값(isKeyguardLocked)·잠금 풂 알림(USER_PRESENT)이 오지 않으면 멈춤이 안 풀렸음 → 이제 화면 켜짐만 봄
sh locksettings set-disabled true; sleep 1
power 3; power 2
fzmoving "끌지 않고 끔 → 켬(잠금 없음)"
sh locksettings set-disabled false; sleep 1
power 3; power 2
sh wm dismiss-keyguard; sleep 1
fzmoving "끌지 않고 끔 → 켬 → 밀어서 풂"
for k in 1 2 3; do sh input keyevent KEYCODE_SLEEP; sleep 0.5; sh input keyevent KEYCODE_WAKEUP; sleep 0.5; done
awake; sh wm dismiss-keyguard; sleep 1
fzmoving "끌지 않고 빠르게 끔·켬 세 번"
# 꺼진 동안 크기를 바꿈(설정에서 바꾸고 바로 끈 것과 같음) → 켠 뒤 새 크기로 돌고 발이 바닥에
sh input keyevent KEYCODE_SLEEP; sleep 2
svc SIZE --ei size 150
sleep 2; awake
sh wm dismiss-keyguard
fzsettle "꺼진 동안 크기 150% → 켬" 15
st=$(fzstat); echo "$st" | grep -o 'sizes=[^ ]*' | sed 's/^/꺼진 동안 크기: /' | tee -a "$OUT/freeze_wall.txt"
echo "$st" | grep -q ':150' || fzrow "꺼진 동안 크기 150% → 켬: 크기 저장" "-" "-" "-" "-" "안 됨(크기 안 바뀜)"
svc SIZE --ei size 100; sleep 2
# 멈춤만 남은 상태(서비스가 화면 켜짐을 놓친 것과 같음)를 흉내 → ① 펫을 누르면 바로 ② 손대지 않아도 1분 확인(TIME_TICK)으로 풀림
svc TEST --es stall pause; sleep 2
xy=$(fzwin 1)
if [ -n "$xy" ]; then sh input tap ${xy% *} ${xy#* }; sleep 1; fi
fzmoving "멈춤만 남음 → 펫을 누름"
# 앞 장면(빠르게 끔·켬)에서 이미 찍힌 "다시 돎(1분 확인)" 줄을 보고 1초 만에 끝내던 것(CI 49008929895 API 33) → 늘어난 것만 셈
n1=$(adb logcat -d -s mypet:* | grep -c "다시 돎(1분 확인)")
svc TEST --es stall pause; sleep 1
for k in $(seq 1 70); do sleep 1; [ "$(adb logcat -d -s mypet:* | grep -c "다시 돎(1분 확인)")" -gt "$n1" ] && break; done
fzmoving "멈춤만 남음 → 손대지 않고 1분 안에 풀림(${k}초)"
# 지킴이(3초마다): 박자가 끊김 · 펫 창이 그리기를 멈춤 → 스스로 다시 살림
r0=$(fzstat | grep -o 'revived=[0-9]*' | cut -d= -f2)
svc TEST --es stall tick; sleep 7
fzmoving "박자가 끊김 → 지킴이가 다시 켬"
svc TEST --es stall draw; sleep 7
fzmoving "펫 창이 그리기를 멈춤 → 지킴이가 창을 새로 띄움"
r1=$(fzstat | grep -o 'revived=[0-9]*' | cut -d= -f2)
echo "지킴이가 살린 횟수: ${r0:-?} → ${r1:-?}" | tee -a "$OUT/freeze_wall.txt"
# 그리기를 멈춘 창은 지킴이만 살림(다른 길 없음) → 적어도 한 번은 늘어야. 박자는 그림이 풀려 박자를 부르면 먼저 살아날 수도 있음
[ "${r1:-0}" -ge $(( ${r0:-0} + 1 )) ] || fzrow "지킴이가 살린 횟수" "-" "-" "-" "-" "안 됨(${r0:-?} → ${r1:-?})"
sh input keyevent KEYCODE_HOME; sleep 1
fzdial
svc HOLD --es act idle --es packs 루키,냥키
sleep 4

# 1) 공중에 놓고 바로 끔 → 켬(밀어서 잠금 화면) → 풂: 떨어지다 만 자리에서 굳지 않는지
if fzdrag 1 0 -1100 up; then
  power 3; power 2; awake
  shot fz_lock 0
  sh wm dismiss-keyguard
  fzsettle "공중에 놓고 바로 끔 → 켬 → 풂" 15
  shot fz1_after 0
fi

# 2) 왼쪽 벽에 놓아 매달림 → 끔 → 켬 → 풂: 벽에 붙은 채 굳지 않는지(매달림은 3~8초 뒤 떨어짐)
if fzdrag 2 -2000 -800 up; then
  sleep 1
  st=$(fzstat); echo "벽에 놓은 뒤: $(fzacts "$st")" | tee "$OUT/freeze_wall.txt"
  shot fz_wall 0
  power 3; power 2; awake
  sh wm dismiss-keyguard
  fzsettle "왼쪽 벽에 놓아 매달린 채 끔 → 켬 → 풂" 25
  shot fz2_after 0
fi

# 3) 끄는 중(손을 안 뗀 채) 화면 꺼짐 → 켬 → 풂: '들린 그림'으로 굳지 않는지
if fzdrag 1 0 -900 hold; then
  sleep 1
  power 3; power 2; awake
  sh wm dismiss-keyguard
  fzsettle "끄는 중 화면 꺼짐 → 켬 → 풂(손 안 뗌)" 15
  shot fz3_after 0
  sh input motionevent UP "$FZX" "$FZY"; sleep 1
fi

# 3-2) 끄는 중(손을 안 뗀 채) 화면 크기가 바뀜(폴드 접기·펴기 — 시험은 펼친 크기 1812×2176): 굳지 않는지
if fzdrag 1 0 -900 hold; then
  sleep 1
  sh wm size 1812x2176; sleep 3
  fzsettle "끄는 중 화면 크기 바뀜(폴드 펼침, 손 안 뗌)" 15
  shot fz3b_after 0
  sh input motionevent UP "$FZX" "$FZY"; sleep 1
  sh wm size reset; sleep 3
fi

# 4) 끄는 중 홈 → 다른 앱으로 넘어간 뒤 손을 뗌: 다른 앱 위에서도 놓임을 받아 떨어지는지('들린 그림'으로 굳지 않는지)
if fzdrag 2 0 -900 hold; then
  sleep 1
  sh input keyevent KEYCODE_HOME; sleep 1
  fzdial
  sh input motionevent UP "$FZX" "$FZY"
  fzsettle "끄는 중 홈 → 다른 앱 → 손 뗌" 15
  shot fz4_after 0
fi

# 5) 다른 앱 오가기(자연 동작): 홈 · 최근 앱 · 전화 · 설정(시스템이 다른 앱 위 창을 가림) · 다시 전화
svc HOLD --es act none
sh input keyevent KEYCODE_HOME; sleep 2; fzmoving "다른 앱 오가기: 홈"
sh input keyevent KEYCODE_APP_SWITCH; sleep 2; fzmoving "다른 앱 오가기: 최근 앱 화면"
sh input keyevent KEYCODE_BACK; fzdial; fzmoving "다른 앱 오가기: 전화 앱"
sh am start -a android.settings.SETTINGS > /dev/null; sleep 3; fzmoving "다른 앱 오가기: 설정 앱(펫 창 가려짐)"
sh input keyevent KEYCODE_HOME; fzdial; fzmoving "다른 앱 오가기: 설정 → 전화 앱"

# 6) 다른 앱 알림 셋이 잇달아 들어옴(위 띠 알림) — 직접 까는 판은 알림을 읽지 않지만 펫은 계속 돌아야
for k in 1 2 3; do sh su 2000 cmd notification post -t "새_메시지_$k" "fz$k" "시험_알림_$k" > /dev/null; sleep 1; done
shot fz_noti 0
fzmoving "다른 앱 알림 셋이 들어옴"
for k in 1 2 3; do sh su 2000 cmd notification cancel "fz$k" > /dev/null 2>&1 || true; done

# 7) 오래 두기 4분(사람 손 없이 자연 동작 · 말풍선 한 번): 20초마다 칸이 넘어가는지, 같은 자리에서 벽·공중 그림으로
#    1분 넘게 굳은 펫이 없는지, 4분 동안 펫마다 자리를 한 번은 옮겼는지(걷기)
svc HOLD --es act none
svc TEST --es say 오래_두기_시험
LONG="$OUT/freeze_long.txt"; : > "$LONG"
st=$(fzstat); d0=$(fzdrawn "$st"); xs0=$(fzxs "$st"); prev=""; same=0; stuck=""; still=""; moved=""
acts=""; feet=""
for k in $(seq 1 12); do
  sleep 18
  st=$(fzstat); d1=$(fzdrawn "$st"); acts=$(fzacts "$st"); feet=$(fzfeet "$st"); xs=$(fzxs "$st")
  echo "$(( k * 20 ))초: 칸 +$(( ${d1:-0} - ${d0:-0} )) · $acts · 발 $feet · 자리 $xs" | tee -a "$LONG"
  [ "${d1:-0}" -gt "${d0:-0}" ] || still="${still}${still:+, }$(( k * 20 ))초"
  d0=$d1
  # 땅 위가 아닌 그림으로 같은 자리·같은 동작이 이어진 횟수
  if echo "$acts" | grep -qE "DRAG|FALL|CLING|CLIMB" && [ "$acts|$feet|$xs" = "$prev" ]; then same=$(( same + 1 )); else same=0; fi
  [ "$same" -ge 3 ] && stuck="$acts · 발 $feet"
  prev="$acts|$feet|$xs"
  # 펫마다 자리를 옮긴 적이 있는지(처음 자리와 견줌)
  i=0; for x in $(echo "$xs" | tr ',' ' '); do i=$(( i + 1 )); [ "$x" = "$(echo "$xs0" | cut -d, -f$i)" ] || moved="$moved $i"; done
done
ok=됨
[ -z "$still" ] || ok="안 됨(칸이 안 넘어간 구간: $still)"
[ -z "$stuck" ] || ok="안 됨(벽·공중에서 1분 넘게 굳음: $stuck)"
npets=$(echo "$xs0" | tr ',' '\n' | grep -c .)
for i in $(seq 1 "$npets"); do echo " $moved " | grep -q " $i " || ok="안 됨(펫 $i 가 4분 동안 자리를 한 번도 안 옮김)"; done
fzrow "오래 두기 4분(자연 동작·말풍선 한 번)" "20초마다 늘어남" "$acts" "$feet" "$(fzfloor "$st")" "$ok"
shot fz_long 0
adb logcat -d -s mypet:* | grep -E "화면 알림|멈춤|다시 돎|말풍선|끄던 펫 놓음" | tail -60 > "$OUT/freeze_log.txt"
