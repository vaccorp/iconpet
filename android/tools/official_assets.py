# 앱에 든 기본 펫(assets/packs/*.zip)을 서버의 공식 펫 최신판으로 다시 만드는 도구(0.4.4).
# 쓰는 법: python3 -I official_assets.py <받은 pack.zip 폴더> <assets/packs 폴더>
#   앱 크기를 지키려고 예전 기본 펫과 같은 12동작만 넣음(공식 펫 24동작 전부면 마리당 약 50MB — 스스로 업데이트마다 받는 apk 가 커짐).
#   판은 "lite-<version>" 으로 적어, 폰이 와이파이일 때 Official.kt 가 같은 펫의 전체 묶음(모든 동작)으로 바꿈.
#   받은 폴더에 refrooki.zip · refnyangky.zip · refmungky.zip(https://iconpet.co.kr/app/gallery/<id>/pack.zip)과
#   versions.json({"refrooki": "<version>", …} — 목록 /app/gallery 의 version)을 먼저 둠.
# 하는 일: 칸 그림을 쉬기 칸 높이 256 에 맞춘 같은 배율로 줄여
#   WebP(색 q90·투명 무손실 — 무손실이면 마리당 15~25MB, 이러면 그 반쯤) 로. 동작마다 같은 배율이라 공방 vscale(크기 맞춤) 비율이 그대로. pet.json 의 다른 값은 그대로.
#   나가는 versions.json({"rooki": "<version>", …})을 앱이 읽어 폰의 공식 펫 판을 앎(Official.kt).
import json, os, subprocess, sys, tempfile, zipfile

src, dst = sys.argv[1], sys.argv[2]
H = 256
NAMES = {'refrooki': 'rooki', 'refnyangky': 'nyangky', 'refmungky': 'mungky'}
LITE = ['idle', 'walk', 'turn', 'think', 'work', 'sleep', 'hello', 'cheer', 'sad', 'look', 'climb', 'cling']
vers_in = json.load(open(os.path.join(src, 'versions.json')))
vers_out = {}


def size(path):
    wh = subprocess.check_output(['ffprobe', '-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', path]).decode().strip().split(',')
    return int(wh[0]), int(wh[1])


for gid, name in NAMES.items():
    z = zipfile.ZipFile(os.path.join(src, gid + '.zip'))
    pre = next(n for n in z.namelist() if n.endswith('pet.json') and not n.startswith('__MACOSX'))[:-len('pet.json')]
    man = json.loads(z.read(pre + 'pet.json'))
    all_ids = list(man['motions'])
    w = tempfile.mkdtemp()
    os.makedirs(f'{w}/motions')
    ms = {k: v for k, v in man['motions'].items() if k in LITE}
    # 쉬기 칸 높이로 배율을 정함(모든 동작 같은 배율)
    raw = f'{w}/raw.png'
    idle = ms['idle']
    open(raw, 'wb').write(z.read(pre + idle['file']))
    cols = idle.get('cols', idle['frames'])
    f = H / (size(raw)[1] // ((idle['frames'] + cols - 1) // cols))
    out = {}
    for mid, m in ms.items():
        open(raw, 'wb').write(z.read(pre + m['file']))
        n, cols = m['frames'], m.get('cols', m['frames'])
        rows = (n + cols - 1) // cols
        h2 = max(16, round(size(raw)[1] // rows * f))
        w2 = max(1, round(m['w'] * f))
        png = f'{w}/s.png'
        subprocess.check_call(['ffmpeg', '-v', 'error', '-y', '-i', raw, '-vf', f'scale={w2 * cols}:{h2 * rows}:flags=lanczos', '-pix_fmt', 'rgba', png])
        subprocess.check_call(['cwebp', '-quiet', '-q', '90', '-alpha_q', '100', '-m', '6', '-sharp_yuv', png, '-o', f'{w}/motions/{mid}.webp'])
        m2 = dict(m); m2['w'] = w2; m2['file'] = f'motions/{mid}.webp'
        out[mid] = m2
    os.remove(raw); os.remove(f'{w}/s.png')
    man['motions'] = out
    man['h'] = H
    names = ['pet.json'] + [f'motions/{k}.webp' for k in out]
    prev = man.get('preview')
    if prev:
        try:
            open(f'{w}/preview.png', 'wb').write(z.read(pre + prev))
            man['preview'] = 'preview.png'
            names.append('preview.png')
        except KeyError:
            man.pop('preview', None)
    json.dump(man, open(f'{w}/pet.json', 'w'), ensure_ascii=False)
    out_zip = os.path.join(dst, name + '.zip')
    if os.path.exists(out_zip):
        os.remove(out_zip)
    with zipfile.ZipFile(out_zip, 'w', zipfile.ZIP_STORED) as oz:
        for n in names:
            oz.write(f'{w}/{n}', n)
    subprocess.call(['rm', '-rf', w])
    vers_out[name] = 'lite-' + vers_in[gid]
    dropped = [k for k in all_ids if k not in out]
    print(f'{name}: {man["name"]} · {len(out)}동작 · 뺀 것 {",".join(dropped) or "없음"} · {os.path.getsize(out_zip) // 1024}KB')

json.dump(vers_out, open(os.path.join(dst, 'versions.json'), 'w'), ensure_ascii=False, indent=1)
