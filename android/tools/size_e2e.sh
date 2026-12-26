# 0.2.5 시험: 펫 메뉴 크기 [이 펫만 | 모든 펫] · 크기를 바꿔도 자리 그대로(다른 앱 위 방식).
# 홈 화면 배경(라이브 배경화면) 시험은 0.2.7 에서 배경 방식을 없애면서 뺐음 — 홈 화면 위젯 시험은 widget_e2e.sh.
# emulator_e2e.sh 가 fix_e2e.sh 다음에 source 로 부름(sh · svc · shot · fxfind · fxtap · fxtop · awake · fail · OUT · W · H · PKG · NS 를 같이 씀).
# 판정은 숫자·로그 줄로.

WL="$OUT/wall.md"
{ echo; echo "### 0.2.5 시험 — 크기 범위 · 크기 뒤 자리"; echo "| 장면 | 본 것 | 판정 |"; echo "|---|---|---|"; } > "$WL"
wlrow() { # 장면 · 본 것 · 판정
  echo "| $1 | $2 | $3 |" | tee -a "$WL"
  case "$3" in 됨*) ;; *) fail=1; echo "::error::0.2.5 시험 '$1': $3 ($2)";; esac
}
wlcount() { adb logcat -d -s mypet:* | grep -c "$1" || true; }
# 배경 펫 자리 기록 한 줄(마지막 '시험: 보임' 줄)
wldump() { svc TEST --ez wallDump true "$@"; sleep 1.2; adb logcat -d -s mypet:* | grep "시험: 보임" | tail -1 | sed 's/.*시험: //'; }
# 기록 줄에서 그려진(상자가 빈 것이 아닌) 펫 수
wldrawn() { echo "$1" | grep -o 'p[a-z0-9]*=[-0-9]*,[-0-9]*,[-0-9]*,[-0-9]*' | awk -F'[=,]' '$4>$2 {n++} END {print n+0}'; }
# 기록 줄에서 펫 하나(첫 펫 또는 id)의 상자 "x0 y0 x1 y1"
wlbox() { echo "$1" | grep -o "${2:-p[a-z0-9]*}=[-0-9]*,[-0-9]*,[-0-9]*,[-0-9]*" | head -1 | sed 's/.*=//; s/,/ /g'; }
# 기록 줄에서 화면 가운데에 가장 가까운 펫 id(벽에 붙은 펫은 커질 때 화면 안으로 밀려 자리 시험에 안 맞음)
wlmid() { echo "$1" | grep -o 'p[a-z0-9]*=[-0-9]*,[-0-9]*,[-0-9]*,[-0-9]*' | awk -F'[=,]' -v w="$W" '$4>$2 {c=($2+$4)/2-w/2; if(c<0)c=-c; if(!n||c<m){m=c;id=$1;n=1}} END {print id}'; }
# 기록 줄의 [설정] 칩 상자 "x0 y0 x1 y1"(보일 때만)
wlchip() { echo "$1" | grep -o '칩=[-0-9]*,[-0-9]*,[-0-9]*,[-0-9]*' | head -1 | sed 's/.*=//; s/,/ /g'; }
wlsizes() { sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -o 'quot;size&quot;:[0-9]*' | sed 's/.*://' | sort | tr '\n' ' '; }
DEN=$(sh wm density | grep -o '[0-9]*' | tail -1); DEN=${DEN:-420}
dp() { echo $(( $1 * DEN / 160 )); }

awake; sh wm dismiss-keyguard
sh input keyevent KEYCODE_HOME; sleep 1
svc TEST --es zone bottom --es appRule off
svc HOLD --ei pets 3 --es act idle
sleep 3
svc SIZE --ei size 100
sleep 3
PET=$(sh cat /data/data/$PKG/shared_prefs/pet.xml | grep -o 'quot;id&quot;:&quot;p[a-z0-9]*' | head -1 | sed 's/.*;//')

# ---- 1) 메뉴 크기 범위
sh am start -W -n $PKG/$NS.MenuActivity --es pet "$PET" > /dev/null; sleep 1.5
shot wall_menu_open 0
fxfind "x" > /dev/null
ui=$(sh cat /sdcard/ui.xml)
has_one=$(echo "$ui" | grep -c 'text="이 펫만"' || true)
has_all=$(echo "$ui" | grep -c 'text="모든 펫"' || true)
note0=$(echo "$ui" | tr '>' '\n' | grep -o 'text="[^"]*바꿔요[^"]*"' | head -1)
ok=됨; { [ "$has_one" -ge 1 ] && [ "$has_all" -ge 1 ]; } || ok="안 됨(범위 칩이 없음)"
echo "$note0" | grep -q "바꿔요 · 지금" || ok="$ok · 안 됨(무엇을 바꾸는지 글 없음)"
wlrow "메뉴: 범위 칩·글" "칩 이 펫만 ${has_one}·모든 펫 ${has_all} · 글 ${note0:-없음}" "$ok"

n0=$(wlcount "크기 110%")
fxtap "모든 펫"; sleep 0.8
fxtap "모든 펫 크기 크게"; sleep 3
n1=$(wlcount "크기 110%")
fxfind "x" > /dev/null
note1=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -o 'text="[^"]*바꿔요[^"]*"' | head -1)
shot wall_menu_all 0
s1=$(wlsizes)
ok=됨; [ $((n1 - n0)) -eq 3 ] || ok="안 됨(바뀐 펫 $((n1 - n0))마리, 3이어야)"
[ "$s1" = "110 110 110 " ] || ok="$ok · 안 됨(저장된 크기 $s1)"
echo "$note1" | grep -q "모든 펫 3마리 바꿔요 · 지금 모두 110%" || ok="$ok · 안 됨(글 $note1)"
wlrow "메뉴: [모든 펫] + 크게" "바뀐 펫 $((n1 - n0)) · 저장 ${s1}· 글 ${note1}" "$ok"

n0=$(wlcount "크기 120%")
fxtap "이 펫만"; sleep 0.8
fxtap '\+'; sleep 3
n1=$(wlcount "크기 120%")
fxfind "x" > /dev/null
note2=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -o 'text="[^"]*바꿔요[^"]*"' | head -1)
shot wall_menu_one 0
s2=$(wlsizes)
ok=됨; [ $((n1 - n0)) -eq 1 ] || ok="안 됨(바뀐 펫 $((n1 - n0))마리, 1이어야)"
[ "$s2" = "110 110 120 " ] || ok="$ok · 안 됨(저장된 크기 $s2)"
echo "$note2" | grep -q "만 바꿔요 · 지금 120%" || ok="$ok · 안 됨(글 $note2)"
wlrow "메뉴: [이 펫만] + 크게" "바뀐 펫 $((n1 - n0)) · 저장 ${s2}· 글 ${note2}" "$ok"
# 다시 열면: 크기가 제각각 → 고른 범위(이 펫만)를 기억
sh input keyevent KEYCODE_BACK; sleep 1
sh am start -W -n $PKG/$NS.MenuActivity --es pet "$PET" > /dev/null; sleep 1.5
fxfind "x" > /dev/null
note3=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -o 'text="[^"]*바꿔요[^"]*"' | head -1)
fxtap "모든 펫"; sleep 0.8
fxfind "x" > /dev/null
note4=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -o 'text="[^"]*바꿔요[^"]*"' | head -1)
shot wall_menu_mixed 0
ok=됨; echo "$note3" | grep -q "만 바꿔요" || ok="안 됨(다시 열 때 범위를 잊음: $note3)"
echo "$note4" | grep -q "지금 제각각(110~120%)" || ok="$ok · 안 됨(제각각 글 $note4)"
wlrow "메뉴: 다시 열기·제각각" "${note3} / ${note4}" "$ok"
sh input keyevent KEYCODE_BACK; sleep 1

# ---- 2) 크기를 바꿔도 자리 그대로 — 위 크기 바꿈 줄의 전·후 자리
moved=$(adb logcat -d -s mypet:* | grep "크기 1[12]0% · 몸 .* · 자리 " | sed 's/.*· 자리 //' \
  | awk '{split($1,a,","); split($4,b,","); dx=a[1]-b[1]; dy=a[2]-b[2]; if(dx<0)dx=-dx; if(dy<0)dy=-dy; n++; if(dx>1||dy>1) bad++} END {printf "%d %d", n, bad+0}')
ok=됨; [ "${moved% *}" -ge 4 ] || ok="안 됨(크기 바꿈 줄 ${moved% *})"
[ "${moved#* }" = 0 ] || ok="$ok · 안 됨(자리가 바뀐 펫 ${moved#* })"
wlrow "크기 뒤 자리(다른 앱 위)" "크기 바꿈 ${moved% *}번 · 1px 넘게 옮겨진 것 ${moved#* }" "$ok"
svc SIZE --ei size 100; sleep 3
