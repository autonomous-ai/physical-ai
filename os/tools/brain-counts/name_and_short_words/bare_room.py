"""Bare "Hey Lamp." by eight computer voices in a made room with noise at 12, 6 and 3 dB, with more or less of that room around it: does our own reader write the name?"""
import sys, os, json, wave, collections, tempfile, subprocess as sp, concurrent.futures as cf, numpy as np
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import stop_read as q; from is_call import name; q.H = H + "/bare_room"; os.makedirs(q.H + "/stops", exist_ok=True)
V = ["Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa", "Fred", "Kathy"]; J = []; W = [(.5, .15, 300), (.5, .5, 300), (.5, 1., 300), (1., .15, 300), (1., .5, 300), (1., 1., 300), (1.5, .15, 300), (.5, .15, 0)]
for v in V:
    for i, t in enumerate(("Hey Lamp.", "Hey Lamp?")):
        with tempfile.TemporaryDirectory() as d: f = d + "/a.wav"; sp.run(["say", "-v", v, "--file-format=WAVE", "--data-format=LEI16@16000", "-o", f, t], check=True); x = np.frombuffer(wave.open(f).readframes(10 ** 9), "<i2").astype(float)
        on = np.flatnonzero(np.abs(x) > np.abs(x).max() * .03); x = x[on[0]:on[-1] + 1]; l = np.sqrt((x ** 2).mean())
        for db in (12, 6, 3):
            r = np.random.default_rng(len(J)); y = np.concatenate([np.zeros(32000), x, np.zeros(24000)]); w = np.fft.rfft(r.normal(0, 1, len(y))); w /= np.sqrt(np.maximum(np.arange(len(w)), 40)); n = np.fft.irfft(w, len(y)); n *= l * 10 ** (-db / 20) / n.std(); e = np.zeros(4000); e[0] = 1; e[1:] = r.normal(0, 1, 3999) * np.exp(-np.arange(1, 4000) / 900) * .06; y = np.clip((np.convolve(y, e)[:len(y)] + n) * .4, -32768, 32767).astype("<i2")
            for b, a, z in W: fn = f"{v}-{i}-{db}-{b}-{a}-{z}.pcm"; open(f"{q.H}/stops/{fn}", "wb").write(y[int(32000 - b * 16000):int(32000 + len(x) + a * 16000)].tobytes() + bytes(32 * z)); J.append((dict(v=v, db=db, w=f"{b} before, {a} after, {z} ms of nothing", file=fn), "parakeet"))
import random; random.Random(1).shuffle(J)
with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, J))
json.dump(Z, open(H + "/bare_room.json", "w")); print(len(Z), "errors", sum("error" in z for z in Z))
for b, a, z in W: X = [r for r in Z if r["w"] == f"{b} before, {a} after, {z} ms of nothing" and "error" not in r]; print(X[0]["w"], "| n", len(X), "name written", sum(bool(name(r.get("got"))) for r in X), {d: sum(bool(name(r.get("got"))) for r in X if r["db"] == d) for d in (12, 6, 3)}, "no word", sum(not (r.get("got") or "").strip() for r in X))
