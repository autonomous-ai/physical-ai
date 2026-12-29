"""When did a played line really begin and when do the ears say it did? The voice is made again by `say` and found in the lamp's own recording by matched filter (whitened), so no reader and no guess.
onset.py RUN...   (runs of $RUNS/ with mic2_over_voice or mic2_audio)"""
import sys, os, json, gzip, base64, re, wave, tempfile, subprocess as sp, statistics as st, numpy as np, concurrent.futures as cf
C = os.path.expandvars("$RUNS/"); SR = 16000
def op(p): return gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
def there(p): return os.path.exists(p) or os.path.exists(p + ".gz")
def rows(p):
    if there(p):
        for l in op(p):
            try: r = json.loads(l); yield r["header"]["at_us"], r["header"]["at_unix_ms"], base64.b64decode(r["payload_b64"])
            except Exception: pass
def say(v, t):
    with tempfile.TemporaryDirectory() as d:
        f = d + "/a.wav"; sp.run(["say", "-v", v, "--file-format=WAVE", "--data-format=LEI16@16000", "-o", f, t], check=True); x = np.frombuffer(wave.open(f).readframes(10 ** 9), "<i2").astype(float)
    return x
def find(y, x):
    n = 1 << int(np.ceil(np.log2(len(y) + len(x)))); Y, X = np.fft.rfft(y, n), np.fft.rfft(x, n); f = np.fft.rfftfreq(n, 1 / SR); b = (f > 250) & (f < 5000)
    sm = lambda a: np.convolve(np.abs(a), np.ones(401) / 401, "same") + 1e-9
    c = np.abs(np.fft.irfft(Y / sm(Y) * np.conj(X) * sm(X) ** 0 / sm(X) * b, n))[:max(1, len(y) - len(x) // 3)]; k = int(c.argmax()); m = c.copy(); m[max(0, k - 1600):k + 1600] = 0; return k, c[k] / m.max()
def run(r):
    d = C + r + "/lamp/"; H = [(a, u, json.loads(p)) for a, u, p in rows(d + "hearing_line.jsonl")]
    if not H: return []
    off = st.median(u - a / 1000 for a, u, _ in H); S = [(c["id"], s) for l in op(C + r + "/cases.jsonl") for c in [json.loads(l)] for s in c.get("said", [])]; F = [{} for _ in S]; out = []
    for t in ("mic2_over_voice", "mic2_audio"):
        if not there(d + t + ".jsonl"): continue
        for a, u, p in rows(d + t + ".jsonl"):
            t0 = a / 1000 + off
            for n, (_, s) in enumerate(S):
                if s["from"] - 300 < t0 < s["to"] + 2000: i = p.index(b"}\n"); F[n].setdefault(a, p[i + 2:])
        break
    P = [(a / 1000 + off, json.loads(p)) for a, _, p in rows(d + "stop_heard.jsonl")]; W = [json.loads(p) for _, _, p in rows(d + "hearing_word.jsonl")]
    for (cid, s), f in zip(S, F):
        ks = sorted(f)
        if len(ks) < 50: out.append(dict(run=r, id=cid, words=s["words"], no="no sound")); continue
        y = np.frombuffer(b"".join(f[k] for k in ks), "<i2").astype(float); x = say(s["voice"], s["words"]); lead = int(np.flatnonzero(np.abs(x) > np.abs(x).max() * .03)[0]); k, sure = find(y, x); block = len(f[ks[0]]) / 32
        i = k + lead; acc = np.cumsum([len(f[q]) // 2 for q in ks]); j = int(np.searchsorted(acc, i, "right")); at = ks[min(j, len(ks) - 1)] / 1000 + off - block + (i - (acc[j - 1] if j else 0)) / 16
        near = sorted(b["start_us"] / 1000 + off - at for b in {b["line"]: b for _, _, b in H}.values() if -2500 < b["start_us"] / 1000 + off - at < 3000)
        out.append(dict(run=r, id=cid, words=s["words"], sure=round(float(sure), 2), begins=round(at - s["from"]), late=[round(q) for q in near], stops=[(round(t - at), round(b["score"], 2)) for t, b in P if -1500 < t - at < 6000], reads=[(round(b["from_us"] / 1000 + off - at), round(b["until_us"] / 1000 + off - at), b["words"]) for b in W if -1500 < b["until_us"] / 1000 + off - at < 6000]))
    return out
if __name__ == "__main__":
    with cf.ProcessPoolExecutor(5) as e: Z = [x for r in e.map(run, sys.argv[1:]) for x in r]
    json.dump(Z, open(os.path.dirname(os.path.abspath(__file__)) + "/onset.json", "w"), indent=0)
    for z in Z:
        if len(sys.argv) < 3 or z.get("reads"): print(z["run"], z["id"], z["words"][:42], *(f"{k}={z[k]}" for k in ("no", "sure", "begins", "late", "stops", "reads") if k in z))
    G = [z for z in Z if z.get("sure", 0) > 1.5 and z["late"]]; L = sorted(min(z["late"], key=abs) for z in G); print(len(Z), "lines, found surely with a line", len(G), "| the ears' line begins behind the voice by 10/50/90%", [L[int(len(L) * q)] for q in (.1, .5, .9)] if L else "")
