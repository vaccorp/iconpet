# 시험 묶음 줄이기 — CI 에뮬레이터 시험에 쓸 작은 묶음(tools/testpacks/*.zip)을 만든 도구.
# 쓰는 법: python3 -I shrink_test_pack.py <원본.zip> <나갈.zip> <칸높이> <동작,동작,...>
# 펫 묶음(규격 v1)의 칸 그림을 칸높이로 줄이고(256색 팔레트, 투명은 켬/끔) 고른 동작만 남김(ffmpeg). 칸 자리·pet.json 값은 그대로 맞춤.
# 3D 로 구운 판다·호랑이 묶음(char-bake, 각 약 30MB)을 128px·12동작으로 줄여 각 약 1MB 로 넣음.
import json, os, subprocess, sys, tempfile, zipfile
src, dst, H, keep = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4].split(',')
z = zipfile.ZipFile(src)
pre = next(n for n in z.namelist() if n.endswith('pet.json') and not n.startswith('__MACOSX'))[:-len('pet.json')]
man = json.loads(z.read(pre + 'pet.json'))
w = tempfile.mkdtemp()
os.makedirs(f'{w}/motions')
out = {}
for mid, m in man['motions'].items():
    if mid not in keep: continue
    raw = f'{w}/raw.png'
    open(raw, 'wb').write(z.read(pre + m['file']))
    wh = subprocess.check_output(['ffprobe', '-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', raw]).decode().strip().split(',')
    n, cols = m['frames'], m.get('cols', m['frames'])
    rows = (n + cols - 1) // cols
    h0 = int(wh[1]) // rows
    w2 = max(1, round(m['w'] * H / h0))
    subprocess.check_call(['ffmpeg', '-v', 'error', '-y', '-i', raw, '-vf', f'scale={w2 * cols}:{H * rows}:flags=area,split[a][b];[a]palettegen=reserve_transparent=1:stats_mode=full[p];[b][p]paletteuse=dither=none:alpha_threshold=96', '-compression_level', '9', f'{w}/motions/{mid}.png'])
    m2 = dict(m); m2['w'] = w2; m2['file'] = f'motions/{mid}.png'
    out[mid] = m2
man['motions'] = out
man['h'] = H
man['name'] = man['name'] + ' 시험'
names = ['pet.json'] + [f'motions/{k}.png' for k in out]
if man.get('preview'):
    open(f'{w}/preview.png', 'wb').write(z.read(pre + man['preview'])); names.append('preview.png')
json.dump(man, open(f'{w}/pet.json', 'w'), ensure_ascii=False)
os.remove(f'{w}/raw.png')
with zipfile.ZipFile(dst, 'w', zipfile.ZIP_STORED) as o:
    for n in names: o.write(f'{w}/{n}', n)
print(dst, len(out), '동작', os.path.getsize(dst) // 1024, 'KB')
