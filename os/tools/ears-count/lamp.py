"""Twenty sounds beside the test lamp: does pai-ears tell each by name? Two of each of ten kinds, drawn by lot from clips.json's CC0 and CC-BY recordings; no speech.

python3 lamp.py get                      fetches the 20 into ./clips
python3 lamp.py play [VOLUME]            plays them 6 s apart, about 3 minutes; writes played-TIME.csv by this Mac's clock
python3 lamp.py count PLAYED.csv REC...  REC: `pai-bus record DIR ears/classes ears/sudden`, names and numbers alone, no sound
Needs macOS for the playing, and nothing but Python 3."""
import base64, collections, csv, json, random, subprocess, sys, time
from pathlib import Path
from names import G, N
HERE = Path(__file__).resolve().parent; C = HERE / 'clips'; KINDS = ('alarm', 'cough', 'cups', 'dog', 'door', 'keys', 'knock', 'laughter', 'music', 'typing')
FREE = ('CC0', 'CC-BY', 'http://creativecommons.org/publicdomain/zero/1.0/', 'http://creativecommons.org/licenses/by/3.0/')
lot = random.Random(26); ALL = [c for c in json.loads((HERE / 'clips.json').read_text()) if c['licence'] in FREE]
LIST = [c for k in KINDS for c in lot.sample([c for c in ALL if c['kind'] == k], 2)]; lot.shuffle(LIST)
def get():
    C.mkdir(exist_ok=True)
    for c in LIST: subprocess.run(['curl', '-sSfL', '--retry', '5', '--max-time', '60', '-o', C / f"{c['n']}.wav", c['url']], check=True); print(c['kind'], c['credit'])
def play(volume='1'):
    out = HERE / time.strftime('played-%H%M%S.csv')
    with out.open('w', newline='') as f:
        w = csv.writer(f); w.writerow(['n', 'kind', 'begin_unix_s', 'end_unix_s', 'volume'])
        for i, c in enumerate(LIST, 1):
            a = time.time(); subprocess.run(['afplay', '-t', '5', '-v', volume, C / f"{c['n']}.wav"], check=True); w.writerow([c['n'], c['kind'], f'{a:.3f}', f'{time.time():.3f}', volume]); f.flush(); print(f"{i}/20 {c['kind']}"); time.sleep(6)
    print('written:', out)
def count(played, *recs):
    seen = []; right = 0
    for l in (l for r in recs for l in open(r, errors='replace') if '"ears/' in l and 'payload_b64' in l):
        d = json.loads(l); b = json.loads(base64.b64decode(d['payload_b64'])); at = d['header']['at_unix_ms'] / 1000
        seen += [(at, d['header']['topic'], k['name'], k['score']) for k in b.get('kinds', [])] + ([(at, 'ears/sudden', b.get('what') or 'no name', b.get('sure') or 0)] if 'peak_db' in b else [])
    if not seen: sys.exit('nothing of pai-ears in the recording')
    print('| Sound | Told by name | How sure | First after, s | The surest told otherwise |\n|---|---|---:|---:|---|')
    for p in csv.DictReader(open(played)):
        a, z = float(p['begin_unix_s']), float(p['end_unix_s']) + 1; own = {N[i] for i in G[p['kind']]}; near = [m for m in seen if a <= m[0] <= z and m[1] == 'ears/classes']
        mine = [m for m in near if m[2] in own]; other = max((m for m in near if m[2] not in own), key=lambda m: m[3], default=None); right += bool(mine); top = max(mine, key=lambda m: m[3], default=None)
        print(f"| {p['kind']} | {top[2] if top else 'no'} | {f'{top[3]:.2f}' if top else '–'} | {f'{min(m[0] for m in mine) - a:.1f}' if mine else '–'} | {f'{other[2]} {other[3]:.2f}' if other else '–'} |")
    print(f'\n{right} of {sum(1 for _ in open(played)) - 1} told by name; ears/sudden in all:', dict(collections.Counter(m[2] for m in seen if m[1] == 'ears/sudden')))
do = {'get': get, 'play': play, 'count': count}.get(sys.argv[1] if len(sys.argv) > 1 else '')
do(*sys.argv[2:]) if do else sys.exit(__doc__)
