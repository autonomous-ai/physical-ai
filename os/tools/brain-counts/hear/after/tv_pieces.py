"""Cuts what sounded like the name while the lamp slept out of the television file, plain and as the room and the head's microphone make it, for our own Parakeet alone. tv_pieces.py LAMPFOLDER TV.wav PLACES.json OUT.jsonl"""
import sys, os, json, re, gzip, base64, wave, collections, numpy as np, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import stop_read as q
D, W, P, O = sys.argv[1:5]; P = json.load(open(P)); good = [p for p in P if p["fit"] > .6]
w = wave.open(W); sr = w.getframerate(); tv = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float64); n = int(len(tv) * 16000 / sr); tv = np.interp(np.arange(n) * sr / 16000, np.arange(len(tv)), tv)
F = {}; rx = re.compile(r'"at_us":\s*(\d+)'); f = D + "/mic2_audio.jsonl"
for l in (gzip.open(f + ".gz", "rt") if os.path.exists(f + ".gz") else open(f)):
    m = rx.search(l, 0, 900)
    if m and "payload_b64" in l and any(p["wake"] < int(m[1]) <= p["wake"] + 10_000_000 for p in good): y = base64.b64decode(json.loads(l)["payload_b64"]); F[int(m[1])] = np.frombuffer(y[y.index(b"\n") + 1:], "<i2")
N = 16384; XY = np.zeros(N // 2 + 1, complex); XX = np.zeros(N // 2 + 1); YY = np.zeros(N // 2 + 1); pairs = []; win = np.hanning(N)
for p in good:
    ks = sorted(k for k in F if p["wake"] < k <= p["wake"] + 10_000_000); y = np.concatenate([F[k] for k in ks]).astype(float); s0 = int((p["place"] + (ks[0] - p["wake"]) / 1e6 - .02) * 16000) - 3200; x = tv[s0:s0 + len(y) + 6400]; L = 1 << 19
    c = np.fft.irfft(np.conj(np.fft.rfft(x, L)) * np.fft.rfft(np.pad(y, (6400, 0)), L), L); 
    X, Y = np.fft.rfft(x, L), np.fft.rfft(y, L); G = np.conj(Y) * X; c = np.abs(np.fft.irfft(G / (np.abs(G) + 1e-9), L))[:6400]; d = int(c.argmax()); d0 = max(0, d - 400); x = x[d0:d0 + len(y)]; print(p["clock"], "lag", d - 3200, "peak", round(c.max() / np.median(c), 1)); g = np.sqrt((y ** 2).mean())
    pairs.append((x, y))
    for s in range(0, min(len(x), len(y)) - N, N // 4): A, B = np.fft.rfft(x[s:s + N] * win), np.fft.rfft(y[s:s + N] * win); XY += np.conj(A) * B; XX += abs(A) ** 2; YY += abs(B) ** 2
R = XY / (XX + XX.mean() * 1e-3); h = np.fft.irfft(R)[:8000]; print("coherence 200-3800 Hz", round(float((abs(XY) ** 2 / (XX * YY + 1))[200 * N // 16000:3800 * N // 16000].mean()), 2))
x, y = pairs[0]; e = y - np.convolve(x, h)[:len(y)]; q10 = np.sort([np.sqrt((y[i:i + 1600] ** 2).mean()) for i in range(0, len(y) - 1600, 1600)])[2]; print("loud", round(np.sqrt((y ** 2).mean())), "floor", round(q10)); r = np.random.default_rng(1); M = []; q.H = H + "/tv"; os.makedirs(q.H + "/half", exist_ok=True)
for p in good:
    for k, v in p["heard"]:
        a = p["place"] + (k - p["wake"]) / 1e6; b = tv[max(0, int((a - 1.5) * 16000)):int((a + 3) * 16000)]
        for how, z in (("file", b * 4000 / np.sqrt((b ** 2).mean()) / 2), ("room", np.convolve(b, h)[:len(b)] + r.normal(0, q10, len(b)))):
            fn = f"{how}-{k}.pcm"; open(f"{q.H}/half/{fn}", "wb").write(np.clip(z, -32768, 32767).astype("<i2").tobytes()); M.append(dict(hearing=k, score=v, how=how, place=round(a, 2), woke=abs(k - p["wake"]) < 700_000, clock=p["clock"], file=fn))
with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, [(m, "parakeet") for m in M]))
open(O, "w").write("\n".join(json.dumps(z) for z in Z)); print("errors", sum("error" in z for z in Z)); ok = lambda z: bool(re.search(r"\blamp\b", z.get("got") or "", re.I))
for how in ("file", "room"):
    A = [z for z in Z if z["how"] == how]; S = [z for z in A if z["score"] >= .9]; print(how, "| sure", len(S), "name written", sum(map(ok, S)), "| 0.5 to 0.9", len(A) - len(S), "name written", sum(ok(z) for z in A if z["score"] < .9), "| no word", sum(not (z.get("got") or "").strip() for z in A))
for z in Z:
    if z["score"] >= .9 or ok(z) or re.search(r"\bla\w+", z.get("got") or "", re.I): print(z["how"], z["clock"], round(z["score"], 2), z["place"], z.get("got"))
