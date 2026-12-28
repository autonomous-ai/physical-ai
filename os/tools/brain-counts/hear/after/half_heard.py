"""PM's (b) for the sleeping lamp: asleep a line counts only if the name's sound was sure (0.9) or our own reader wrote the name. What does the second half bring back?
half_heard.py cut | read OUT.jsonl      Played "Hey Lamp" lines of the lists, awake, by the head's microphone: from 1.5 s before the hearing began to the line's end, as `pai-hear` would have it. Our own Parakeet alone, all at once."""
import sys, os, json, re, gzip, glob, base64, random, wave, collections, statistics as st, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H + "/../stream"); L = os.path.expanduser("~/lamp-sessions/")
def op(p): return gzip.open(p + ".gz", "rt", errors="ignore") if os.path.exists(p + ".gz") else open(p, errors="ignore")
def there(p): return os.path.exists(p) or os.path.exists(p + ".gz")
def played():
    P = []
    for f in glob.glob(os.path.expanduser("~/lamp-camera/*/cases.jsonl*")):
        if os.path.getsize(f) > 2.4e8: continue
        try:
            for l in (gzip.open(f, "rt", errors="ignore") if f.endswith("gz") else open(f, errors="ignore")):
                i = l.find('"a":'); c = l[:i].rstrip().rstrip(",") + "}" if i > 0 else l
                try: P += [(s["from"], s["to"], s["words"], s["voice"]) for s in json.loads(c).get("said", []) if re.match(r"\W*hey,? lamp\b", s["words"], re.I)]
                except (ValueError, KeyError): pass
        except (OSError, EOFError): pass
    return sorted(set(P))
def names(d):
    N = {}
    for l in op(d + "/name_heard.jsonl"):
        try: r = json.loads(l); b = json.loads(base64.b64decode(r["payload_b64"])); h = r["header"]; n = N.setdefault(b["hearing"], [0, h["at_unix_ms"] - h["at_us"] / 1000]); n[0] = max(n[0], b["score"])
        except Exception: pass
    return d, N
def cut(j):
    d, W = j; F = {}; rx = re.compile(r'"at_us":\s*(\d+)'); out = []
    for l in op(d + "/mic2_audio.jsonl"):
        m = rx.search(l, 0, 900)
        if m and any(w["a"] < int(m[1]) <= w["b"] for w in W) and "payload_b64" in l: y = base64.b64decode(json.loads(l)["payload_b64"]); F[int(m[1])] = y[y.index(b"\n") + 1:]
    for w in W:
        y = b"".join(F[t] for t in sorted(F) if w["a"] < t <= w["b"])
        if len(y) > 32 * (w["b"] - w["a"]) / 1000 * .95: n = f"{w['hearing']}.pcm"; open(H + "/half/" + n, "wb").write(y); out.append(dict(w, file=n))
    return out
if __name__ == "__main__":
    if sys.argv[1] == "cut":
        os.makedirs(H + "/half", exist_ok=True); P = played(); D = sorted({os.path.dirname(p) for p in glob.glob(L + "*/*/name_heard.jsonl*") + glob.glob(L + "*/name_heard.jsonl*") if there(os.path.dirname(p) + "/mic2_audio.jsonl")}); D = [d for d in D if "owner" not in d]
        import bisect; S = [p[0] for p in P]; W = []
        with cf.ProcessPoolExecutor(6) as e:
            for d, N in e.map(names, D):
                best = {}
                for k, (s, o) in N.items():
                    t = k / 1000 + o; i = bisect.bisect_right(S, t + 300) - 1
                    if i < 0 or t > P[i][0] + 2600 or s < .5: continue
                    if P[i] not in best or s > best[P[i]][1]: best[P[i]] = (k, s, o)
                for p, (k, s, o) in best.items(): W.append(dict(session=d, hearing=k, score=round(s, 3), voice=p[3], words=p[2], a=max(k - 1_500_000, (p[0] - 1000 - o) * 1000), b=(p[1] + 500 - o) * 1000))
        half, sure = [w for w in W if w["score"] < .9], [w for w in W if w["score"] >= .9]; print(len(D), "recordings,", len(P), "played calls; half heard", len(half), "sure", len(sure)); r = random.Random(29); r.shuffle(half); r.shuffle(sure); B = collections.defaultdict(list); [B[w["session"]].append(w) for w in half[:160] + sure[:60]]
        with cf.ProcessPoolExecutor(6) as e: M = [x for o in e.map(cut, B.items()) for x in o]
        json.dump(M, open(H + "/half/plan.json", "w")); print(len(M), "pieces", collections.Counter((m["score"] >= .9, m["voice"]) for m in M))
    else:
        import stop_read as q
        q.H = H; M = json.load(open(H + "/half/plan.json")); os.path.islink(H + "/stops") or os.symlink("half", H + "/stops")
        with cf.ThreadPoolExecutor(2) as e: R = list(e.map(q.read, [(m, "parakeet") for m in M]))
        open(sys.argv[2], "w").write("\n".join(json.dumps(r) for r in R)); print("errors", sum("error" in r for r in R)); R = [r for r in R if "error" not in r]; ok = lambda t: bool(re.search(r"\blamp\b", t, re.I)); near = lambda t: bool(re.search(r"\b(lamp|lamb|lam)\w*", t, re.I))
        for nm, lo, hi in (("0.5 to 0.7", .5, .7), ("0.7 to 0.9", .7, .9), ("sure", .9, 2)):
            Z = [r for r in R if lo <= r["score"] < hi]; print(nm, len(Z), "| Lamp written", sum(ok(r["got"]) for r in Z), "| or Lamb, Lamped", sum(near(r["got"]) for r in Z), {v: (sum(ok(r["got"]) for r in Z if r["voice"] == v), sum(r["voice"] == v for r in Z)) for v in sorted({r["voice"] for r in Z})})
