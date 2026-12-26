"""film_replies.py OUT SEED DIR[:ID;ID]...: a reply as somebody sees it: head and ring of one run of play_replies.py, five pictures a second for
twelve seconds from the end of the person's line, and under them what the lamp says. OUT.key.json has which is which."""
import re, base64, bisect, json, math, pathlib, random, statistics, sys
ACTS = pathlib.Path(__import__('os').environ['ACTS_TOOL'])  # os/tools/mujoco/acts, where setup.sh has run
sys.path.insert(0, str(ACTS)); import strip
from PIL import Image, ImageDraw
NAMES = ["head_pitch", "head_roll", "base_yaw", "shoulder", "elbow"]
def joints(d):
    out = []
    for line in open(d + '/rec.jsonl'):
        if '"body/joint_states"' not in line: continue
        r = json.loads(line)
        if 'header' not in r: continue
        p = json.loads(base64.b64decode(r['payload_b64'])); at = dict(zip(p['name'], p['position']))
        out.append((r['header']['at_unix_ms'] / 1e3, [at[n] * 4096 / 2 / math.pi for n in NAMES]))
    return out
def ring(d): return [(f['at_unix_ms'] / 1e3, f['pixels']) for f in map(json.loads, (l for l in open(d + '/ring-film.jsonl') if l.endswith('}\n')))]
def at(rows, t): return rows[max(0, bisect.bisect_right(rows, t, key=lambda r: r[0]) - 1)][1]
def rows(d, only):
    J, F = joints(d), ring(d)
    for kind, t, rc, words in json.load(open(d + '/times.json')):
        if kind == 'calm' or only and kind not in only: continue
        rest = [statistics.median(at(J, t - 3 + k * .1)[j] for k in range(28)) for j in range(5)]
        pictures = []
        for k in range(60):
            now = t + k * .2; h = at(F, now)
            light = [tuple(min(1, int(h[i + c:i + c + 2], 16) / 30) * 120 / 255 for c in (0, 2, 4)) for i in range(0, 192, 6)]
            pictures.append(([a - b for a, b in zip(at(J, now), rest)], light))
        most = [round(max(abs(p[0][j]) for p in pictures) * 360 / 4096, 1) for j in range(5)]
        yield d, kind, pictures, most, clean(words)
def clean(t): return ' '.join(re.sub(r'\[[^\]]*\]','',t).split())
def main():
    out, seed, *dirs = sys.argv[1:]; strip.AZIMUTH = 180
    all_ = [r for one in dirs for d, _, only in [one.partition(':')] for r in rows(d, only.split(';') if only else None)]
    random.Random(int(seed)).shuffle(all_); room = strip.Room(); W = 150; sheet = Image.new('RGB', (24 + 15 * (W + 2), len(all_) * (4 * (W + 2) + 34)), (60, 60, 64)); pen = ImageDraw.Draw(sheet)
    for i, (d, kind, pictures, most, words) in enumerate(all_):
        y = i * (4 * (W + 2) + 34); pen.text((30, y + 4 * (W + 2) + 6), 'It says: "' + words + '"', fill='white', font_size=20)
        for k, (counts, light) in enumerate(pictures):
            sheet.paste(Image.fromarray(room.picture(counts, light)).resize((W, W)), (24 + k % 15 * (W + 2), y + k // 15 * (W + 2)))
            face = Image.new('RGB', (48, 48), (12, 12, 14)); dot = ImageDraw.Draw(face)
            for n, c in enumerate(light):
                x, y0 = 24 + 19 * math.sin(math.tau * n / 32), 24 - 19 * math.cos(math.tau * n / 32); dot.ellipse([x - 2, y0 - 2, x + 2, y0 + 2], fill=tuple(int(255 * min(1, v * 255 / 120) ** .6) for v in c))
            sheet.paste(face, (24 + k % 15 * (W + 2) + 2, y + k // 15 * (W + 2) + 2))
        print('ABCDEFGHIJKLMN'[i], most)
    sheet.save(out); json.dump([[r[0], r[1]] for r in all_], open(out + '.key.json', 'w'))
main()
