"""Streams for the count: mix.py CLIPS_DIR OUT. Fetches the clips of clips.json (once), puts each in a room's echo and made-up room noise at -53 dBFS, its loudest 20 ms at -20, -30 or -36 dBFS: 8 streams for each loudness.
Also quiet-0/1 (the noise alone) and own-0/1 (streams a20-00 and a30-00 again, fed as the lamp's own voice)."""
import csv, io, json, sys, time, urllib.request, wave
import numpy as np, soundfile
from pathlib import Path
from scipy.signal import fftconvolve, resample_poly
clips, out = map(Path, sys.argv[1:3]); clips.mkdir(parents=True, exist_ok=True); out.mkdir(parents=True, exist_ok=True); SR = 16000; LANES = 8
C = json.loads((Path(__file__).parent / 'clips.json').read_text())
def fetch():
    """In passes, as a runner's shared address is refused now and then; what never comes is left out, and said."""
    for wait in (0, 15, 30, 60, 90, 120):
        left = [c for c in C if not (clips / f"{c['n']}.wav").exists()]
        if not left: break
        time.sleep(wait); why = None
        for c in left:
            try:
                b = urllib.request.urlopen(urllib.request.Request(c['url'], headers={'User-Agent': 'count'}), timeout=30).read(); soundfile.info(io.BytesIO(b)); (clips / f"{c['n']}.wav").write_bytes(b); time.sleep(.2)
            except Exception as e: why = f"{c['n']}: {e}"
        print(len(left), 'to fetch; the last refusal:', why, flush=True)
    return [c for c in C if (clips / f"{c['n']}.wav").exists()]
rng = np.random.default_rng(5); n = int(.45 * SR); rir = rng.normal(size=n) * np.exp(-6.9 * np.arange(n) / (.4 * SR)); rir[:40] = 0; rir *= .35 / np.sqrt((rir ** 2).sum()); rir[0] = 1
def rms20(x): m = len(x) // 320 * 320; return np.sqrt((x[:m].reshape(-1, 320) ** 2).mean(1) + 1e-12)
def part(c):
    x, rate = soundfile.read(clips / f"{c['n']}.wav"); x = x if x.ndim == 1 else x.mean(1); g = np.gcd(rate, SR); x = resample_poly(x, SR // g, rate // g)
    want = int((4 if c['kind'] in ('music', 'speech', 'laughter', 'alarm') else 2) * SR); e = rms20(np.pad(x, (0, 640))) ** 2; k = want // 320
    if len(e) > k: s = np.concatenate([[0], np.cumsum(e)]); a = max(0, int(np.argmax(s[k:] - s[:-k])) - 3) * 320; x = x[a:a + want]
    f = min(160, len(x) // 4); x = x.copy(); x[:f] *= np.linspace(0, 1, f); x[-f:] *= np.linspace(1, 0, f)
    y = fftconvolve(x, rir); return y / rms20(np.pad(y, (0, 640))).max()
C = fetch(); print(len(C), 'of 160 recordings fetched', flush=True)
if len(C) < 120: sys.exit('too few recordings')
P = {c['n']: part(c) for c in C}
def noise(seconds, seed):
    m = int(seconds * SR); f = np.fft.rfftfreq(m, 1 / SR); x = np.fft.irfft(np.fft.rfft(np.random.default_rng(seed).normal(size=m)) / np.maximum(f, 60) ** .8, m)
    x += .4 * x.std() * np.sin(2 * np.pi * 100 * np.arange(m) / SR); return x / np.sqrt((x ** 2).mean()) * 10 ** (-53 / 20)
def write(name, z):
    with wave.open(str(out / name), 'wb') as w: w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR); w.writeframes((np.clip(z, -1, 1) * 32767).astype('<i2').tobytes())
rows = []
for db in (-20, -30, -36):
    order = list(C); np.random.default_rng(7).shuffle(order)
    for lane in range(LANES):
        t, marks = 10., []
        for c in order[lane::LANES]:
            y = P[c['n']]; marks.append((t, y)); rows.append(dict(stream=f'a{-db}-{lane:02}', n=c['n'], kind=c['kind'], db=db, begin=round(t, 3), end=round(t + len(y) / SR, 3))); t += len(y) / SR + 2.2
        z = noise(t + 1, 100 * lane - db)
        for a, y in marks: i = int(a * SR); z[i:i + len(y)] += y * 10 ** (db / 20)
        write(f'a{-db}-{lane:02}.wav', z)
        if lane == 0 and db > -36: write(f'own-{0 if db == -20 else 1}.wav', z)
for k in (0, 1): write(f'quiet-{k}.wav', noise(110, 900 + k))
with open(out / 'plays.csv', 'w') as f: w = csv.DictWriter(f, rows[0].keys()); w.writeheader(); w.writerows(rows)
print(len(rows), 'plays; the longest stream', max(r['end'] for r in rows), 's')
