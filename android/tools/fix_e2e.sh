# 0.2.4 시험: 알람 진동 멈춤 · 가만히 둔 폰에서 덜덜거림·예민함 · 키보드 피하기 · 보일 곳(홈 화면만) ·
#   30분 숨기기(길게 누르기 메뉴·알림) · 알림 [구역] → 화면 위를 눌러 고르기 · 사용 정보 접근 '제한된 설정' 길.
# emulator_e2e.sh 가 play_e2e.sh 다음에 source 로 부름(sh · svc · shot · fz* · pl* · appchk · fail · OUT · W · H 를 같이 씀). 따로 돌리지 않음.
# 판정은 숫자·로그 줄로. 설정 앱 글은 에뮬레이터 영어(Allow restricted settings 등).

FX="$OUT/fix.md"
{ echo; echo "### 0.2.4 시험 — 진동 · 떨림 · 키보드 · 보일 곳 · 30분 숨기기 · 구역 · 제한된 설정"; echo "| 장면 | 본 것 | 판정 |"; echo "|---|---|---|"; } > "$FX"
fxrow() { # 장면 · 본 것 · 판정
  echo "| $1 | $2 | $3 |" | tee -a "$FX"
  case "$3" in 됨*) ;; *) fail=1; echo "::error::0.2.4 시험 '$1': $3 ($2)";; esac
}
fxlog() { adb logcat -d -s mypet:* | grep -c "$1" || true; }
# 글자로 찾아 그 가운데 "x y"(없으면 빈 줄) — text 또는 content-desc
fxfind() {
  sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  sh cat /sdcard/ui.xml | tr '>' '\n' | grep -E "(text|content-desc)=\"$1\"" | grep -o 'bounds="[^"]*"' | head -1 \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/' | awk '{print int(($1+$3)/2), int(($2+$4)/2)}'
}
fxtap() { local xy; xy=$(fxfind "$1"); [ -n "$xy" ] || return 1; sh input tap ${xy% *} ${xy#* }; }
fxtop() { sh dumpsys activity activities | grep -m1 "topResumedActivity" | grep -o '[^ /]*/[^ }]*' | tail -1; }
# 지금 울리는 진동 덩이(CurrentVibration)에 우리 앱이 있으면 1
fxvib() { sh dumpsys vibrator_manager | awk '/CurrentVibration:/{f=1;next} /NextVibration:/{f=0} f' | grep -c "opPkg=$PKG" || true; }
fxacc() { adb emu sensor set acceleration "$1" > /dev/null 2>&1; }
# 알림 창을 내리고 우리 알림을 펼침(다른 알림이 있으면 접혀 단추가 안 보임) — 제목 '아이콘펫'과 같은 줄의 펼침 단추를 누름
fxnote() {
  sh cmd statusbar expand-notifications; sleep 2
  [ -n "$(fxfind "$1")" ] && return 0
  local ty bx
  ty=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -E 'text="아이콘펫"' | grep -o 'bounds="[^"]*"' | head -1 | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\2 \4/' | awk '{print int(($1+$2)/2)}')
  [ -n "$ty" ] || return 1
  bx=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep 'android:id/expand_button' | grep -o 'bounds="[^"]*"' \
    | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/' \
    | awk -v ty="$ty" '{cy=int(($2+$4)/2); d=cy-ty; if(d<0)d=-d; print d, int(($1+$3)/2), cy}' | sort -n | head -1 | cut -d' ' -f2-)
  [ -n "$bx" ] && sh input tap ${bx% *} ${bx#* }
  sleep 1.5
}
ACC0="0:9.77622:0.812349"

awake; sh wm dismiss-keyguard
sh input keyevent KEYCODE_HOME; sleep 1
svc TEST --es zone bottom --es appRule off
svc HOLD --es act idle
sleep 3

# ---- 1) 알람 진동: 화면을 켠 채 울림 → 세 번 눌러 끔 → 2초 안에 우리 앱 진동이 없어야(0.2.3 은 화면을 끌 때까지 울림)
n0=$(fxlog "알람 울림")
svc TEST --ei alarm 3
for k in $(seq 1 45); do sleep 2; [ "$(fxlog "알람 울림")" -gt "$n0" ] && break; done
sleep 3
v1=$(fxvib)
shot fix_alarm_ring 0
for k in 1 2 3; do sh input tap $((W / 2)) $((H / 2)); sleep 0.6; done
sleep 2
v2=$(fxvib)
hist=$(sh dumpsys vibrator_manager | grep "$PKG" | grep -o 'cancelled_by_user\|finished\|cancelled_[a-z_]*' | head -1)
ok=됨
[ "$(fxlog "알람 울림")" -gt "$n0" ] || ok="안 됨(알람이 안 울림)"
[ "$v1" -ge 1 ] || ok="$ok · 안 됨(울리는 동안 진동 없음)"
[ "$(fxlog "알람 진동 멈춤")" -ge 1 ] || ok="$ok · 안 됨('알람 진동 멈춤' 줄 없음)"
[ "$v2" = 0 ] || ok="$ok · 안 됨(끈 뒤에도 진동 ${v2})"
fxrow "알람 진동: 세 번 눌러 끔" "울리는 동안 우리 진동 ${v1} · 끈 뒤 2초 ${v2} · 기록 ${hist:-없음}" "$ok"
sh input keyevent KEYCODE_HOME; sleep 2

# ---- 2) 덜덜거림·예민함: 거의 평평(화면 안 세기 0.13~0.21, 1초마다 사방으로)을 25초 → 자리 하나·떨어짐 없음
#      이어 또렷한 기울기(뒤집기)는 여전히 위로 떨어지고, 바로 세우면 바닥으로 돌아옴
svc TEST --es zone bottom; sleep 2
fxacc "$ACC0"; sleep 4
awk 'BEGIN{srand(5); G=9.80665; pi=3.14159265; for(i=0;i<250;i++){ if(i%10==0){d=(rand()*2-1)*pi; m=0.17+(rand()*2-1)*0.04}
  gx=-sin(d)*m; gy=cos(d)*m; printf "%.3f:%.3f:%.3f\n", -gx*G, gy*G, sqrt(1-m*m)*G }}' > "$OUT/noise_flat.txt"
( while read -r v; do fxacc "$v"; sleep 0.08; done < "$OUT/noise_flat.txt" ) &
np=$!
xs=""; acts=""
while kill -0 $np 2>/dev/null; do st=$(fzstat); xs="$xs $(fzxs "$st")"; acts="$acts $(fzacts "$st")"; sleep 1; done
wait $np
fxacc "$ACC0"
nx=$(echo "$xs" | tr ' ' '\n' | grep -v '^$' | sort -u | wc -l | tr -d ' ')
nf=$(echo "$acts" | tr ' ' '\n' | grep -c FALL || true)
ok=됨; [ "$nx" = 1 ] || ok="안 됨(자리 ${nx}가지 — 떨림)"; [ "$nf" = 0 ] || ok="$ok · 안 됨(떨어짐 ${nf}번)"
fxrow "덜덜거림: 거의 평평한 잡음 25초" "잰 번 $(echo "$xs" | wc -w | tr -d ' ') · 서로 다른 자리 ${nx} · FALL ${nf}" "$ok"
fxacc "0:-9.7:0.8"; sleep 7; st=$(fzstat); up=$(echo "$st" | grep -o 'ys=[0-9,]*' | cut -d= -f2)
fxacc "$ACC0"; sleep 8; st=$(fzstat); back=$(fzfeet "$st"); floor=$(fzfloor "$st")
ok=됨
for y in $(echo "$up" | tr ',' ' '); do [ "$y" -lt $((H / 3)) ] || ok="안 됨(뒤집어도 위로 안 감: ys $up)"; done
fzground "$back" "$floor" || ok="$ok · 안 됨(바로 세워도 바닥으로 안 옴: 발 $back · 바닥 $floor)"
fxrow "또렷한 기울기(뒤집기 → 바로)" "뒤집은 뒤 ys $up · 바로 세운 뒤 발 $back · 바닥 $floor" "$ok"

# ---- 3) 키보드: 전화 앱 검색칸을 누름 → 펫은 위 띠로(바닥이 키보드 위로) · 글이 쳐짐 → 키보드를 내리면 바닥으로
sh settings put secure show_ime_with_hard_keyboard 1
sh am start -n com.android.dialer/.main.impl.MainActivity > /dev/null 2>&1 || fzdial
sleep 3
sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
sh cat /sdcard/ui.xml | grep -q 'resource-id="com.android.dialer:id/digits"' && { sh input keyevent KEYCODE_BACK; sleep 2; }
sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
sb=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep -E 'resource-id="com.android.dialer:id/(search_box_collapsed|search_view_container)"' | grep -o 'bounds="[^"]*"' | head -1 \
  | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/' | awk '{print int(($1+$3)/2), int(($2+$4)/2)}')
st=$(fzstat); f0=$(fzfloor "$st")
if [ -n "$sb" ]; then
  sh input tap ${sb% *} ${sb#* }
  for k in $(seq 1 8); do sleep 1; st=$(fzstat); ime=$(plget ime "$st"); [ "${ime:-0}" -gt 0 ] && break; done
  sleep 3; st=$(fzstat); ime=$(plget ime "$st"); fup=$(fzfloor "$st"); feet=$(fzfeet "$st")
  shown=$(sh dumpsys input_method | grep -m1 -o "mInputShown=[a-z]*" | cut -d= -f2)
  shot fix_ime_up 0
  sh input text "abc"; sleep 1.5
  sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; typed=$(sh cat /sdcard/ui.xml | grep -c 'text="[^"]*abc"' || true)  # 전화 숫자판에 남은 글(#)이 앞에 붙을 수 있음
  sh input keyevent KEYCODE_BACK
  for k in $(seq 1 10); do sleep 1; st=$(fzstat); [ "$(plget ime "$st")" = 0 ] && fzground "$(fzfeet "$st")" "$(fzfloor "$st")" && break; done
  fdown=$(fzfloor "$st"); feet2=$(fzfeet "$st")
  ok=됨
  [ "$shown" = true ] || ok="안 됨(키보드가 안 올라옴)"
  [ "${ime:-0}" -gt 0 ] || ok="$ok · 안 됨(키보드를 못 알아봄 ime=${ime})"
  for ft in $feet; do { [ "$ft" -le $(( fup + 2 )) ] && [ "$fup" -lt $(( H / 3 )) ]; } || ok="$ok · 안 됨(펫이 위 띠로 안 감: 발 $feet · 바닥 $fup)"; done
  [ "${typed:-0}" -ge 1 ] || ok="$ok · 안 됨(키보드로 글이 안 쳐짐)"
  [ "$fdown" = "$f0" ] || ok="$ok · 안 됨(키보드를 내려도 바닥 $fdown ≠ $f0)"
  fzground "$feet2" "$fdown" || ok="$ok · 안 됨(내려온 발 $feet2)"
  fxrow "키보드 피하기(전화 앱 검색칸)" "키보드 윗변 $ime · 바닥 $f0 → $fup · 발 $feet · 글 쳐짐 ${typed} · 내린 뒤 바닥 $fdown 발 $feet2" "$ok"
  sh input keyevent KEYCODE_BACK
else
  fxrow "키보드 피하기" "전화 앱 검색칸을 못 찾음" "안 됨"
fi
sh input keyevent KEYCODE_HOME; sleep 2

# ---- 4) 보일 곳 '홈 화면만'(사용 정보 접근으로 홈 앱을 앎): 홈 → 보임 · 전화 앱 → 숨음 · 홈 → 다시
sh appops set $PKG GET_USAGE_STATS allow
svc TEST --es appRule home
sh input keyevent KEYCODE_HOME; appchk "홈 화면만: 홈" 있음
fzdial; appchk "홈 화면만: 전화 앱" 0
sh input keyevent KEYCODE_HOME; appchk "홈 화면만: 다시 홈" 있음
svc TEST --es appRule off; sleep 2

# ---- 5) 30분 숨기기: 펫 길게 누르기 메뉴 [30분 숨기기] → 펫 창 0 · 알림 글 '30분 숨김 — HH:MM' → 알림 [다시 보이기]
#      짧게(6초) 숨기면 시간이 지나 저절로 다시 보임
# 걷는 중이면 창 자리를 읽은 뒤 손가락이 닿을 때 펫이 비켜 있음(API 34 에서 겪음) → 위 길게 누르기 시험처럼 먼저 세워 둠
sh input keyevent KEYCODE_HOME; svc HOLD --es act idle; sleep 4
xy=$(fzwin 1)
if [ -n "$xy" ]; then
  sh input swipe ${xy% *} ${xy#* } ${xy% *} ${xy#* } 900; sleep 3
  top=$(fxtop)
  fxtap "30분 숨기기"; sleep 3
  st=$(fzstat); h1=$(plget hidden "$st"); w1=$(plwins)
  txt=$(sh dumpsys notification --noredact | grep -o "android.text=String (30분 숨김[^)]*)" | head -1 | sed 's/android.text=String (//; s/)$//')
  fxnote "다시 보이기"
  shot fix_note_hidden 0
  fxtap "다시 보이기"; sleep 3
  sh cmd statusbar collapse; sleep 1
  st=$(fzstat); h2=$(plget hidden "$st"); w2=$(plwins)
  ok=됨
  echo "$top" | grep -q MenuActivity || ok="안 됨(길게 눌러 메뉴가 안 열림: $top)"
  { [ "$h1" = true ] && [ "$w1" = 0 ]; } || ok="$ok · 안 됨(숨지 않음: hidden=$h1 창 $w1)"
  [ -n "$txt" ] || ok="$ok · 안 됨(알림 글에 '30분 숨김' 없음)"
  { [ "$h2" = false ] && [ "$w2" != 0 ]; } || ok="$ok · 안 됨(알림 [다시 보이기] 뒤 hidden=$h2 창 $w2)"
  fxrow "30분 숨기기(길게 누르기 메뉴 → 알림 [다시 보이기])" "메뉴 $top · 숨김 $h1 창 $w1 · 알림 '$txt' · 다시 보이기 뒤 $h2 창 $w2" "$ok"
else
  fxrow "30분 숨기기" "펫 창을 못 찾음" "안 됨"
fi
svc TEST --ei hideSecs 6; sleep 2; w1=$(plwins)
for k in $(seq 1 10); do sleep 1; [ "$(plwins)" != 0 ] && break; done
w2=$(plwins)
ok=됨; [ "$w1" = 0 ] || ok="안 됨(숨기지 않음 창 $w1)"; [ "$w2" != 0 ] || ok="$ok · 안 됨(시간이 지나도 안 나옴)"
fxrow "숨김 시간이 지나면 저절로(시험 6초)" "숨긴 뒤 창 $w1 · $((k + 2))초 뒤 창 $w2" "$ok"

# ---- 6) 알림 [구역] → 구역 화면(펫 창 0) → 화면 그림 위쪽 가운데를 누름 → '위' → [저장] → 구역 top
fxnote "구역"
fxtap "구역"; sleep 3
top=$(fxtop); pets=$(plwins)
shot fix_zone_from_note 0
sh input tap $((W / 2)) $((H * 36 / 100)); sleep 1
shot fix_zone_tap_top 0
fxtap "저장"; sleep 3
st=$(fzstat)
ok=됨
echo "$top" | grep -q ZoneActivity || ok="안 됨(구역 화면이 안 열림: $top)"
[ "$pets" = 0 ] || ok="$ok · 안 됨(구역 화면인데 펫 창 ${pets}개)"
[ "$(plget zone "$st")" = top ] || ok="$ok · 안 됨(저장 뒤 구역 $(plget zone "$st"))"
fxrow "알림 [구역] → 화면 위쪽을 눌러 '위' → 저장" "연 화면 $top · 펫 창 $pets · 저장 뒤 구역 $(plget zone "$st") $(plget room "$st")" "$ok"
svc TEST --es zone bottom; sleep 2

# ---- 6b) 보일 곳 빈 상태: '고른 앱 숨김'인데 고른 앱이 없음 → "아직 고른 앱이 없어요" + [앱 고르기 (0)]
#       → '고른 앱만'을 누르면(고른 앱 없음) 앱 고르기 화면이 바로 열림
sh appops set $PKG GET_USAGE_STATS allow
svc TEST --es appRule hide --es apps ","
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
for k in 1 2 3 4 5 6; do [ -n "$(fxfind "아직 고른 앱이 없어요")" ] && break; sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 3)) 400; sleep 1; done
sh input swipe $((W / 2)) $((H * 3 / 5)) $((W / 2)) $((H * 2 / 5)) 400; sleep 1
shot fix_apps_empty 0
sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
e1=$(sh cat /sdcard/ui.xml | grep -c 'text="아직 고른 앱이 없어요"' || true)
e2=$(sh cat /sdcard/ui.xml | grep -c 'text="앱 고르기 (0)"' || true)
fxtap "고른 앱만"; sleep 3
top=$(fxtop)
shot fix_apps_empty_pick 0
ok=됨
[ "$e1" -ge 1 ] || ok="안 됨('아직 고른 앱이 없어요' 없음)"
[ "$e2" -ge 1 ] || ok="$ok · 안 됨([앱 고르기 (0)] 없음)"
echo "$top" | grep -q PickActivity || ok="$ok · 안 됨(고른 앱 없이 '고른 앱만'을 눌러도 앱 고르기가 안 열림: $top)"
fxrow "보일 곳 빈 상태(고른 앱 없음)" "빈 글 ${e1} · 앱 고르기 (0) ${e2} · '고른 앱만' 누른 뒤 $top" "$ok"
sh input keyevent KEYCODE_BACK; sleep 1
sh input keyevent KEYCODE_HOME; sleep 1
svc TEST --es appRule off; sleep 1

# ---- 7) 사용 정보 접근 '제한된 설정'(15+ 파일로 깐 앱): 잠김을 흉내(appops 거부 + 시험 고리 gateLock — adb 로 깐 앱은 안 잠겨서)
#      설정의 '홈 화면만' → ① 사용 정보 접근(회색 스위치 누르고 닫기) → ② 앱 정보 ⋮ → Allow restricted settings → ③ 켜기 → '켜짐'
#      13·14 는 사용 정보 접근이 잠기지 않아 ①에서 바로 켜짐 — 화면을 보고 그때그때 맞게 누름
sh appops set $PKG GET_USAGE_STATS deny
sh appops set $PKG ACCESS_RESTRICTED_SETTINGS deny
svc TEST --ez gateLock true --es appRule off
sh am start -W -n $PKG/$NS.MainActivity > /dev/null; sleep 2
for k in 1 2 3 4 5 6; do [ -n "$(fxfind "홈 화면만")" ] && break; sh input swipe $((W / 2)) $((H * 4 / 5)) $((W / 2)) $((H / 3)) 400; sleep 1; done
shot fix_gate_main 0
# 로그는 지우지 않음(emulator_e2e.sh 끝에서 처음부터 읽음) — 이 장면 앞의 줄 수를 세어 두고 그 뒤만 봄
g0=$(fxlog "사용 정보 접근 길"); on0=$(fxlog "사용 정보 접근 켜짐")
fxtap "홈 화면만"
path=""
for k in 1 2 3 4; do
  sleep 3
  [ "$(fxlog "사용 정보 접근 켜짐")" -gt "$on0" ] && break
  top=$(fxtop)
  case "$top" in
    *UsageAccess*)
      shot fix_gate_usage_$k 0
      sh uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
      sw=$(sh cat /sdcard/ui.xml | tr '>' '\n' | grep 'checkable="true"' | head -1)
      sxy=$(echo "$sw" | grep -o 'bounds="[^"]*"' | sed -E 's/bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]"/\1 \2 \3 \4/' | awk '{print int(($1+$3)/2), int(($2+$4)/2)}')
      if echo "$sw" | grep -q 'enabled="true"'; then
        path="$path → 켬"; sh input tap ${sxy% *} ${sxy#* }; sleep 1
      else
        path="$path → 회색 스위치"; sh input tap ${sxy% *} ${sxy#* }; sleep 2
        shot fix_gate_dialog 0
        fxtap "CLOSE" || fxtap "Close" || fxtap "닫기" || fxtap "OK"
        sleep 1; path="$path($(sh appops get $PKG ACCESS_RESTRICTED_SETTINGS | cut -d';' -f1 | awk '{print $2}'))"
      fi
      sh input keyevent KEYCODE_BACK ;;
    *Spa*|*AppInfo*|*InstalledAppDetails*)
      shot fix_gate_appinfo 0
      path="$path → 앱 정보 ⋮"
      fxtap "More options" || sh input tap $((W - 74)) 136; sleep 1.5
      fxtap "Allow restricted settings" || fxtap "제한된 설정 허용"; sleep 2
      path="$path($(sh appops get $PKG ACCESS_RESTRICTED_SETTINGS | cut -d';' -f1 | awk '{print $2}'))"
      sh input keyevent KEYCODE_BACK ;;
    *) path="$path → ?($top)"; sh input keyevent KEYCODE_BACK ;;
  esac
done
sleep 2
steps=$(adb logcat -d -s mypet:* | grep -o "사용 정보 접근 길: .*" | tail -n +$((g0 + 1)) | sed 's/사용 정보 접근 길: //' | tr '\n' ',' | sed 's/,$//')
shot fix_gate_done 0
ok=됨
[ "$(fxlog "사용 정보 접근 켜짐")" -gt "$on0" ] || ok="안 됨(끝까지 가도 안 켜짐)"
# 파이프로 판정하지 않음: fxtop 안의 grep -m1 이 dumpsys 를 일찍 끊어 pipefail 로 '안 맞음'이 됨(API 36 에서 겪음)
back=$(fxtop); case "$back" in "$PKG/"*) ;; *) ok="$ok · 안 됨(앱으로 안 돌아옴: $back)" ;; esac
fxrow "제한된 설정 길(잠김 흉내)" "연 차례 $steps · 누른 것$path · 사용 정보 $(sh appops get $PKG GET_USAGE_STATS | cut -d';' -f1 | awk '{print $2}')" "$ok"
svc TEST --ez gateLock false --es appRule off
sh appops set $PKG ACCESS_RESTRICTED_SETTINGS default
sh input keyevent KEYCODE_HOME; sleep 2
adb logcat -d -s mypet:* | grep -E "알람 진동|키보드|30분|사용 정보|구역|숨김|다시 보임" | tail -60 > "$OUT/fix_log.txt"
