"""The television hour asleep: the lamp's recording holds no sound while it sleeps, so each piece that sounded like the name is taken from the played file itself.
The place: after a waking the television plays on for some 15 s and the head's microphone is heard again; that sound is laid over the file (cross-correlation of the envelopes' detail). tv_align.py LAMPFOLDER TV.wav OUT.json"""
import sys, os, json, re, gzip, base64, wave, datetime, numpy as np
D, W, O = sys.argv[1:4]
def op(f): f = D + "/" + f; return gzip.open(f + ".gz", "rt") if os.path.exists(f + ".gz") else open(f)
def rows(f):
    for l in op(f):
        r = json.loads(l)
        if "header" in r: yield r["header"], json.loads(base64.b64decode(r["payload_b64"]))
w = wave.open(W); sr = w.getframerate(); tv = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32)
n = int(len(tv) * 16000 / sr); tv = np.interp(np.arange(n) * sr / 16000, np.arange(len(tv)), tv).astype(np.float32)
G, p = [], None
for h, b in rows("gate_senses.jsonl"):
    if b["open"] != p: G.append((h["at_us"], b["open"])); p = b["open"]; off = h["at_unix_ms"] * 1000 - h["at_us"]
wakes = [a for a, o in G[1:] if o]; sleeps = [a for a, o in G if not o]
F = {}; rx = re.compile(r'"at_us":\s*(\d+)'); need = [(a, a + 10_000_000) for a in wakes]
for l in op("mic2_audio.jsonl"):
    m = rx.search(l, 0, 900)
    if m and "payload_b64" in l and any(a < int(m[1]) <= b for a, b in need): y = base64.b64decode(json.loads(l)["payload_b64"]); F[int(m[1])] = np.frombuffer(y[y.index(b"\n") + 1:], "<i2")
def feat(x):  # 10 ms steps, log energy in 12 bands, each made flat over time
    N = 400; H = 160; k = (len(x) - N) // H; out = np.empty((k, 12), np.float32); win = np.hanning(N); e = np.linspace(200, 3800, 13) * N / 16000
    for s in range(0, k, 20000):
        i = np.arange(s, min(k, s + 20000)); X = np.abs(np.fft.rfft(x[i[:, None] * H + np.arange(N)] * win)) ** 2
        for b in range(12): out[i, b] = np.log(X[:, int(e[b]):int(e[b + 1]) + 1].sum(1) + 1e3)
    return out
T = feat(tv); L = 1 << 20; Z = (T - T.mean(0)) / T.std(0); FZ = np.fft.rfft(Z, L, axis=0); FQ = np.fft.rfft(Z ** 2, L, axis=0)
hear = {}
for h, b in rows("name_heard.jsonl"): hear[b["hearing"]] = max(hear.get(b["hearing"], 0), b["score"])
out = []; t = lambda u: datetime.datetime.fromtimestamp((u + off) / 1e6).strftime("%H:%M:%S")
for a in wakes:
    ks = sorted(k for k in F if a < k <= a + 10_000_000)
    if len(ks) < 200: print(t(a), "too little sound", len(ks)); continue
    x = np.concatenate([F[k] for k in ks]).astype(np.float32); q = feat(x); q = (q - q.mean(0)) / (q.std(0) + 1e-6); m = len(q)
    one = np.ones(m); c = sum(np.fft.irfft(FZ[:, b] * np.conj(np.fft.rfft(q[:, b], L)), L) / (m * np.sqrt(np.maximum(np.fft.irfft(FQ[:, b] * np.conj(np.fft.rfft(one, L)), L) / m, 1e-3))) for b in range(12))[:len(Z) - m] / 12
    i = int(c.argmax()); c2 = c.copy(); c2[max(0, i - 100):i + 100] = -9; pos = i / 100 - (ks[0] - a) / 1e6 + (20 / 1000)
    s = max([z for z in sleeps if z < a], default=None); H = [(k, round(v, 3)) for k, v in sorted(hear.items()) if s and s < k <= a + 300_000 and v >= .5]
    print(t(a), "place", round(pos, 2), "fit", round(float(c[i]), 2), "next", round(float(c2.max()), 2), "asleep before", round((a - s) / 1e6), "s; heard", [(round((k - a) / 1e6, 2), v) for k, v in H]); out.append(dict(wake=a, sleep=s, clock=t(a), place=pos, fit=float(c[i]), next=float(c2.max()), heard=H))
json.dump(out, open(O, "w")); A = [k for k, v in hear.items() if v >= .5 and any(s < k <= min([a for a in wakes if a > s], default=9e18) + 300_000 for s in sleeps)]
print("asleep: heard from 0.5 on", len(A), "sure", sum(hear[k] >= .9 for k in A))
