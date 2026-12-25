"""Fifty short sounds to play beside the lamp, for the ears' count (#12964). No person's data: 40 clips of the public ESC-50 set whose own licence is CC0 or CC-BY (credits in clips.json), and 10 made-up cups.

python3 play.py get            fetches the 40 clips, makes the 10 cups, checks each clip's sum; writes ./clips
python3 play.py play [VOLUME]  plays all in a mixed order, 6 s apart, about 9 minutes; writes played-TIME.csv: when each sound begins and ends, by this Mac's clock
Needs only macOS and its own Python 3."""
import csv, hashlib, json, math, random, subprocess, sys, time, wave, struct
from pathlib import Path as P
HERE = P(__file__).resolve().parent; C = HERE / 'clips'; BASE = 'https://raw.githubusercontent.com/karolpiczak/ESC-50/master/audio/'
LIST = json.loads((HERE / 'clips.json').read_text())

def loudest(x, rate, want=2.0):
    """The part of a clip with most in it, from a little before: the clips are 5 s, much of it silence."""
    step = rate // 50; e = [sum(v * v for v in x[i:i + step]) for i in range(0, len(x), step)]; n = int(want * 50)
    k = max(range(max(1, len(e) - n)), key=lambda i: sum(e[i:i + n])); a = max(0, (k - 3) * step); return x[a:a + int(want * rate)]

def write(f, x, rate):
    top = max(map(abs, x)) or 1
    with wave.open(str(f), 'wb') as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(b''.join(struct.pack('<h', int(v / top * 26000)) for v in x))

def cup(n):
    """A cup set down, made up: a few ringing tones and a short thud, once or twice."""
    r = random.Random(n); rate = 44100; x = [0.0] * int(1.2 * rate)
    for k, at in enumerate([.05] + ([.05 + r.uniform(.06, .2)] if n % 2 else [])):
        base = r.uniform(1500, 2900); tones = [(base * m * r.uniform(.98, 1.02), a, r.uniform(.03, .16)) for m, a in ((1, 1), (1.52, .6), (2.31, .5), (3.4, .3), (4.6, .2))]; thud = r.uniform(120, 240)
        for i in range(int(at * rate), len(x)):
            u = i / rate - at; x[i] += .6 ** k * (sum(a * math.sin(6.2832 * f * u) * math.exp(-u / d) for f, a, d in tones) + .9 * math.sin(6.2832 * thud * u) * math.exp(-u / .025)) + .5 * r.gauss(0, 1) * math.exp(-u / .003)
    return x

def get():
    C.mkdir(exist_ok=True)
    for c in LIST:
        b = subprocess.run(['curl', '-sSf', '--max-time', '60', '-A', 'bench', BASE + c['source']], check=True, capture_output=True).stdout
        if hashlib.sha256(b).hexdigest() != c['sha256']: sys.exit(f"{c['source']}: not the file that was chosen")
        raw = C / 'one.tmp'; raw.write_bytes(b)
        with wave.open(str(raw)) as w: rate = w.getframerate(); x = struct.unpack(f'<{w.getnframes()}h', w.readframes(w.getnframes()))
        raw.unlink(); write(C / c['file'], loudest(x, rate), rate)
    for n in range(1, 11): write(C / f'cup-{n:02}.wav', cup(n), 44100)
    print(len(list(C.glob('*.wav'))), 'sounds in', C)

def play(volume):
    fs = sorted(C.glob('*.wav')); random.Random(5).shuffle(fs)
    if len(fs) != 50: sys.exit('run "get" first')
    out = HERE / time.strftime('played-%H%M%S.csv')
    with out.open('w', newline='') as f:
        w = csv.writer(f); w.writerow(['sound', 'command_unix_s', 'ended_unix_s', 'volume'])
        for n, s in enumerate(fs, 1):
            a = time.time(); subprocess.run(['afplay', '-v', volume, str(s)], check=True); w.writerow([s.stem, f'{a:.3f}', f'{time.time():.3f}', volume]); f.flush(); print(f'{n}/50 {s.stem}'); time.sleep(6)
    print('written:', out)

if sys.argv[1:2] == ['get']: get()
elif sys.argv[1:2] == ['play']: play(sys.argv[2] if len(sys.argv) > 2 else '1')
else: sys.exit(__doc__)
