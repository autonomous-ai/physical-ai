"""How many of the played sounds the lamp's own sound model names, and how often it names one when nothing was played. Prints counts, never sound or words.

python3 count.py MODEL_DIR REC.jsonl [REC2.jsonl ...] [--played played-TIME.csv] [--lamp-ahead 0.2]

REC: `pai-bus record DIR mic1/audio ears/sudden ears/classes` (mic1/audio needs PAI_BUS_AUDIO=on in pai-ears). MODEL_DIR: yamnet.onnx and yamnet.data as on the lamp.
Needs numpy and onnxruntime. The model is fed as pai-ears feeds it (os/docs/sound-events.md)."""
import argparse, base64, csv, json, re
import numpy as np, onnxruntime as ort
a = argparse.ArgumentParser(); a.add_argument('model'); a.add_argument('rec', nargs='+'); a.add_argument('--played'); a.add_argument('--lamp-ahead', type=float, default=.2); a = a.parse_args()
S = ort.InferenceSession(a.model + '/yamnet.onnx'); IN = S.get_inputs()[0].name
mel = lambda f: 1127 * np.log(1 + f / 700); fb = np.arange(257) * 16000 / 512; e = np.linspace(mel(125), mel(7500), 66)
W = np.maximum(0, np.minimum((mel(fb)[:, None] - e[None, :-2]) / (e[1:-1] - e[:-2]), (e[None, 2:] - mel(fb)[:, None]) / (e[2:] - e[1:-1]))); W[0] = 0
H = np.zeros(512); H[56:456] = .5 - .5 * np.cos(2 * np.pi * np.arange(400) / 400)
GROUPS = {'knock or door (the product\'s "door")': ([348, 351, 352, 353], ('knock', 'door')), 'knock alone': ([353], ('knock',)), 'keys': ([378, 379, 380], ('keys',)), 'cup': ([358, 359, 435, 436], ('cup',)), 'cough': ([42], ('cough',))}
BARS = (.5, .3, .2, .1, .05)
def scored(x):
    n = 1 + (len(x) - 512) // 160
    for i in range(0, n - 95, 50):
        F = np.stack([x[k * 160:k * 160 + 512] * H for k in range(i, i + 96)]); m = np.log(abs(np.fft.rfft(F)) @ W + .001).astype('f4')
        z = S.run(None, {IN: m[None, None]})[0][0]; yield i * .01, 1 / (1 + np.exp(-np.clip(z, -60, 60)))
runs, sudden, door, bad = [], [], [], 0
for f in a.rec:
    now = None
    for l in open(f, errors='replace'):
        t = re.search(r'"topic":"(mic1/audio|ears/sudden|ears/classes)"', l)
        if not t or 'payload_b64' not in l: continue
        try: d = json.loads(l); at = d['header']['at_unix_ms'] / 1000; p = base64.b64decode(d['payload_b64'])
        except (ValueError, KeyError): bad += 1; continue
        if t[1] == 'mic1/audio':
            head, pcm = p.split(b'\n', 1); q = json.loads(head)['sequence']
            if now is None or q != now[1] + 1: now = [at - .02, q, []]; runs.append(now)
            now[1] = q; now[2].append(pcm)
        elif t[1] == 'ears/sudden': sudden.append(at)
        else:
            c = json.loads(p)
            if c.get('status') == 'scored': door.append((at, c['scores'].get('door', 0)))
marks, hours = [], 0
for t0, _, blocks in runs:
    x = np.frombuffer(b''.join(blocks), '<i2') / 32768; hours += len(x) / 16000 / 3600
    marks += [(t0 + s, v) for s, v in scored(x)]
if not marks: raise SystemExit('no mic1/audio long enough in it')
T = np.array([m[0] for m in marks]); V = np.array([m[1] for m in marks]); o = np.argsort(T); T, V = T[o], V[o]
plays = [(r['sound'].rsplit('-', 1)[0], float(r['command_unix_s']) + a.lamp_ahead, float(r['ended_unix_s']) + a.lamp_ahead) for r in csv.DictReader(open(a.played))] if a.played else []
plays = [p for p in plays if T[0] <= p[1] and p[2] <= T[-1] + 1]
near = lambda t: any(b - 1.5 <= t <= c + 1 for _, b, c in plays); free = np.array([not near(t) for t in T])
def times(ts):
    n, last = 0, -9
    for t in ts: n += t - last > 2; last = t
    return n
print(f'{hours * 60:.1f} minutes of sound in {len(runs)} pieces, {len(plays)} played sounds in it, {bad} lines not read; free of played sounds: {free.sum() / 2 / 60:.1f} minutes')
print('\n| Named by the model as | ' + ' | '.join(f'bar {b}' for b in BARS) + ' |\n|---' + '|---:' * len(BARS) + '|')
fh = max(free.sum() / 2 / 3600, 1e-9)
for name, (idx, kinds) in GROUPS.items():
    v = V[:, idx].max(1); cells = []
    for b in BARS:
        mine = [p for p in plays if p[0] in kinds]; other = [p for p in plays if p[0] not in kinds]
        hit = lambda ps: sum(bool((v[(T >= s - .96) & (T <= c)] >= b).any()) for _, s, c in ps)
        cells.append((f'{hit(mine)}/{len(mine)} right, {hit(other)}/{len(other)} wrong, ' if plays else '') + f'{times(T[free & (v >= b)]) / fh:.1f} an hour')
    print(f'| {name} | ' + ' | '.join(cells) + ' |')
print('\n"an hour": how often it is named while nothing was played, two within 2 s as one')
kinds = sorted({p[0] for p in plays})
print('pai-ears itself, sudden:', {k: f"{sum(any(s - .2 <= t <= c + 1 for t in sudden) for q, s, c in plays if q == k)}/{sum(q == k for q, _, _ in plays)}" for k in kinds}, f'and {sum(not near(t) for t in sudden) / fh:.1f} an hour')
print('pai-ears itself, door at 0.5:', {k: f"{sum(any(s <= t <= c + 1.5 and v >= .5 for t, v in door) for q, s, c in plays if q == k)}/{sum(q == k for q, _, _ in plays)}" for k in kinds}, f'and {times([t for t, v in door if v >= .5 and not near(t)]) / fh:.1f} an hour')
