#!/usr/bin/env bash
# 펫 묶음 만들기(시험용 · STILLS·WEBP 를 켜면 앱에 든 기본 펫 — make_builtin_packs.sh) — assets/characters/<펫>/move-*.png(움직이는 PNG)를 규격 v1 칸 그림 zip 으로.
#   make_test_pack.sh assets/characters/rooki 루키 out/rooki.zip
#   앱에 든 기본 펫: STILLS="look sad" WEBP=1 make_test_pack.sh assets/characters/rooki 루키 android/app/src/main/assets/packs/rooki.zip (냥키 nyangky · 멍키 mungky)
# 펫 공방 묶음과 같은 꼴(pet.json · motions/<동작>.png · preview.png). 그림은 새로 그리지 않고 있는 칸만 16칸씩 늘어놓음(ffmpeg tile).
set -euo pipefail
SRC=$1; NAME=$2; DST=$3
W=$(mktemp -d)
mkdir -p "$W/motions" "$(dirname "$DST")"
motions=""
for f in "$SRC"/move-*.png; do
  id=$(basename "$f" .png); id=${id#move-}
  IFS=, read -r w h n < <(ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=width,height,nb_read_frames -of csv=p=0 "$f")
  cols=$(( n < 16 ? n : 16 )); rows=$(( (n + cols - 1) / cols ))
  ffmpeg -v error -y -i "$f" -vf "format=rgba,tile=${cols}x${rows}:color=0x00000000" -frames:v 1 -pix_fmt rgba "$W/motions/$id.png"
  loop=true; case $id in turn|land) loop=false;; esac
  motions="$motions${motions:+,}\"$id\":{\"file\":\"motions/$id.png\",\"frames\":$n,\"w\":$w,\"cols\":$cols,\"fps\":16,\"loop\":$loop,\"still\":0,\"foot\":0.02}"
done
# 정지 그림뿐인 감정(보기·슬픔 — 공식 셋은 still-look·still-sad 만 있음)은 한 칸 동작으로(1초). 그림은 그대로, 칸 높이만 256 으로
for id in ${STILLS:-}; do
  [ -f "$SRC/still-$id.png" ] && [ ! -f "$SRC/move-$id.png" ] || continue
  ffmpeg -v error -y -i "$SRC/still-$id.png" -vf "format=rgba,scale=-1:256:flags=lanczos" -frames:v 1 -pix_fmt rgba "$W/motions/$id.png"
  sw=$(ffprobe -v error -select_streams v:0 -show_entries stream=width -of csv=p=0 "$W/motions/$id.png")
  motions="$motions${motions:+,}\"$id\":{\"file\":\"motions/$id.png\",\"frames\":1,\"w\":$sw,\"cols\":1,\"fps\":1,\"loop\":false,\"still\":0,\"foot\":0.02}"
done
prev=""
[ -f "$SRC/still-idle.png" ] && { cp "$SRC/still-idle.png" "$W/preview.png"; prev=preview.png; }
# WEBP=1: 칸 그림을 무손실 WebP 로(앱에 든 기본 펫 — 그림은 한 점도 안 바뀌고 크기는 1/3)
if [ "${WEBP:-0}" = 1 ]; then
  for f in "$W"/motions/*.png; do
    cwebp -quiet -lossless -z 6 -exact "$f" -o "${f%.png}.webp" && rm -f "$f"
  done
  motions=${motions//.png\"/.webp\"}
fi
printf '{"format":"iconpet-pet","version":1,"name":"%s","made":"2026-12-12","h":256,"foot":0.02,"preview":"%s","motions":{%s}}' "$NAME" "$prev" "$motions" > "$W/pet.json"
rm -f "$DST"
DST_ABS=$(cd "$(dirname "$DST")" && pwd)/$(basename "$DST")
(cd "$W" && zip -q -0 -r "$DST_ABS" pet.json motions $prev)
rm -rf "$W"
echo "$DST: $NAME · $(echo "$motions" | grep -o '"file"' | wc -l | tr -d ' ')동작 · $(( $(wc -c < "$DST") / 1024 ))KB"
