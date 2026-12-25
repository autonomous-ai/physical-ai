"""pai-ears' own part: table.py MIX RUN MODELS_DIR. Of the sounds its model can name, how many it tells by name, how sure, and how soon.

Can name: the model off the bus, on the same file, has one of the sound's own names among its likeliest five in a half second with the sound in it (the place's names left out, as pai-ears does).
Told: pai-ears' `kinds` has one of them in a window with the sound in it. A play whose windows the machine took away is counted apart.
Same: each window pai-ears scored, given to the model again off the bus: the same name first?"""
import collections, csv, json, sys, wave
import numpy as np, onnxruntime as ort
from pathlib import Path
M, R, W0 = map(Path, sys.argv[1:4]); N = (Path(__file__).parents[2] / 'crates/ears/src/named_kinds.txt').read_text().splitlines(); PLACE = {494, 520, *range(500, 507)}; ix = {n: i for i, n in enumerate(N)}
few = lambda *w: {i for i, n in enumerate(N) if any(k in n.lower() for k in w)}; own = lambda *n: {ix[x] for x in n}
G = {'music': set(range(132, 277)), 'knock': own('Knock', 'Tap', 'Thump, thud', 'Thunk'), 'door': own('Door', 'Sliding door', 'Slam', 'Cupboard open or close', 'Drawer open or close', 'Squeak', 'Creak'), 'cough': own('Cough', 'Throat clearing', 'Sneeze'), 'laughter': set(range(13, 19)),
     'keys': own('Keys jangling', 'Coin (dropping)', 'Jingle, tinkle'), 'cups': own('Dishes, pots, and pans', 'Cutlery, silverware', 'Chink, clink', 'Glass', 'Clang', 'Ding'), 'alarm': few('alarm', 'siren', 'buzzer', 'beep', 'bleep', 'ringtone', 'telephone', 'bell'),
     'dog': own('Dog', 'Bark', 'Yip', 'Howl', 'Bow-wow', 'Growling', 'Whimper (dog)', 'Domestic animals, pets', 'Animal'), 'speech': set(range(13)), 'typing': own('Typing', 'Typewriter', 'Computer keyboard'), 'steps': own('Walk, footsteps', 'Run')}
o = ort.SessionOptions(); o.intra_op_num_threads = 4; S = ort.InferenceSession(str(W0 / 'yamnet.onnx'), o); I = S.get_inputs()[0].name
mel = lambda f: 1127 * np.log(1 + f / 700); fb = np.arange(257) * 16000 / 512; e = 700 * (np.exp(np.linspace(mel(125), mel(7500), 66) / 1127) - 1)
F = np.maximum(0, np.minimum((fb[:, None] - e[None, :-2]) / (e[1:-1] - e[:-2]), (e[None, 2:] - fb[:, None]) / (e[2:] - e[1:-1]))); H = np.zeros(512); H[56:456] = .5 - .5 * np.cos(2 * np.pi * np.arange(400) / 400)
def ask(x, a):
    """The likeliest five for the window whose first sample is `a`."""
    a = max(0, min(a, len(x) - 15712)); fr = np.lib.stride_tricks.sliding_window_view(x[a:a + 15712], 512)[::160]; m = np.log(abs(np.fft.rfft(fr * H)) @ F + .001).astype('f4')
    z = S.run(None, {I: m[None, None]})[0][0]; return [i for i in np.argsort(-z) if i not in PLACE][:5]
T = collections.defaultdict(collections.Counter); by = collections.defaultdict(collections.Counter); soon, begun, lag, sure = [], [], [], []; same = five = windows = lost = 0; missed = []; plays = list(csv.DictReader(open(M / 'plays.csv')))
for f in sorted(R.glob('a*.jsonl')):
    L = [json.loads(l) for l in open(f)]
    with wave.open(str(M / f'{f.stem}.wav')) as w: x = np.frombuffer(w.readframes(w.getnframes()), '<i2') / 32768.
    lv = np.sqrt((x[:len(x) // 320 * 320].reshape(-1, 320) ** 2).mean(1)); C = [m for m in L if m['topic'] == 'ears/classes']; lost += sum(m['body']['status'] != 'scored' for m in C); C = [m for m in C if m['body']['status'] == 'scored']
    for m in C:
        c = m['body']['window']; m['end'] = m['at_s'] - (c['completed_us'] - c['end_us']) / 1e6; m['names'] = [k['name'] for k in m['body'].get('kinds', [])]; lag.append(m['came_s'] - m['end'])
        if 2 < m['end'] < len(x) / 16000 - 1 and m['names']: t = ask(x, int((m['end'] - .982) * 16000)); windows += 1; same += N[t[0]] == m['names'][0]; five += N[t[0]] in m['names']
    ref = [(s * .5 + .982, ask(x, s * 8000)) for s in range(int((len(x) - 15712) / 8000) + 1)]
    for p in plays:
        if p['stream'] != f.stem: continue
        b, z, k = float(p['begin']), float(p['end']), p['kind']; t, d = T[k], by[p['db']]; t['plays'] += 1; inside = lambda end: end > b + .05 and end - .98 < z - .05
        hit = [m for m in C if inside(m['end'])]
        if len(hit) < int((z - b + .9) / .5): t['machine'] += 1; continue
        t['whole'] += 1; d['whole'] += 1; can = any(set(v) & G[k] for end, v in ref if inside(end)); names = {N[i] for i in G[k]}; first = [m for m in hit if set(m['names']) & names]
        t['can'] += can; d['can'] += can; t['told'] += can and bool(first); d['told'] += can and bool(first); t['also'] += bool(first) and not can; t['sudden'] += any(m['topic'] == 'ears/sudden' and b - .1 <= m['came_s'] <= z + 1 for m in L)
        if can and not first: missed.append((f.stem, k, round(b, 1)))
        if can and first:
            i = int(b / .02); loud = (i + int(np.argmax(lv[i:int(z / .02)]))) * .02; soon.append(first[0]['came_s'] - loud); begun.append(first[0]['came_s'] - b); sure.append(max(q['score'] for m in hit for q in m['body']['kinds'] if q['name'] in names))
print(f'{windows} windows scored by pai-ears and asked again off the bus: the same first name in {same}, that name among the five told in {five}. Half seconds the machine took away: {lost}')
print('\n| Sound | plays | whole | the model can name | told | told, the model off the bus had not | on ears/sudden |\n|---|---:|---:|---:|---:|---:|---:|')
A = collections.Counter()
for k, c in sorted(T.items()): A.update(c); print(f"| {k} | {c['plays']} | {c['whole']} | {c['can']} | {c['told']} | {c['also']} | {c['sudden']} |")
print(f"| all | {A['plays']} | {A['whole']} | {A['can']} | {A['told']} | {A['also']} | {A['sudden']} |"); print('\nby its loudest 20 ms, dBFS:', {d: f"{c['told']} of {c['can']}" for d, c in by.items()})
q = lambda v: f"median {np.median(v):.2f} s, 9 in 10 within {np.quantile(v, .9):.2f} s, within a second {sum(t <= 1 for t in v)} of {len(v)}, the longest {max(v):.2f} s"
if soon: print('first told after its beginning:', q(begun)); print('first told after its loudest 20 ms:', q(soon)); print(f'from the end of a window to its message: median {np.median(lag) * 1e3:.0f} ms, 99 in 100 within {np.quantile(lag, .99) * 1e3:.0f} ms'); print('how sure at the surest, of those told: lowest tenth under %.2f, median %.2f' % tuple(np.quantile(sure, [.1, .5])))
print('not told though the model can:', missed)
for f in sorted([*R.glob('own-*.jsonl'), *R.glob('quiet-*.jsonl')]):
    L = [json.loads(l) for l in open(f)]; C = [m['body'] for m in L if m['topic'] == 'ears/classes' and m['body']['status'] == 'scored' and m['at_s'] > 1]; top = [c['kinds'][0] for c in C if c.get('kinds')]
    print(f"{f.stem}: {len(C)} windows, own_voice {dict(collections.Counter(c['own_voice'] for c in C))}, ears/sudden {sum(m['topic'] == 'ears/sudden' for m in L)}, the surest first name {max((k['score'] for k in top), default=0):.3f}")
