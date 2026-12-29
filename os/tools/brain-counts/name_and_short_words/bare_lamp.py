"""A bare "Hey Lamp." as the lamp's own microphone had it, with more or less of the room around it: who writes the name? Played lines alone, from 1 s before to 1 s after. bare_lamp.py cut | read"""
import sys, os, json, gzip, re, base64, glob, collections, random, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); D = H + "/bare_lamp"; os.makedirs(D + "/stops", exist_ok=True); C = os.path.expandvars("$RUNS/")
def op(p): return gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
W = [("0.3 s before, 0.15 s after", .3, .15), ("0.5, 0.15", .5, .15), ("0.5, 0.5", .5, .5), ("0.5, 1.0", .5, 1.), ("1.0, 0.15", 1., .15), ("1.0, 0.5", 1., .5), ("1.0, 1.0", 1., 1.)]
L = os.path.expandvars("$SESSIONS/"); bad = re.compile("hour|people|owner|mon-|office|load-1228")
def plays(run):
    P = []
    try:
        for l in op(C + run + "/cases.jsonl"):
            i = l.find('"a":'); c = l[:i].rstrip().rstrip(",") + "}" if i > 0 else l
            for x in json.loads(c).get("said", []):
                if re.sub(r"\W+", " ", re.sub(r"\[\[[^\]]*\]\]", " ", x["words"])).strip().lower() == "hey lamp": P.append((x["from"], x["to"], x["voice"], run))
    except Exception: pass
    return P
def span(d):
    T = []
    try:
        for l in op(d + "/name_heard.jsonl"):
            m = re.search(r'"at_unix_ms":\s*(\d+)', l[:900]); T += [int(m[1])] if m else []
    except Exception: pass
    return (d, min(T), max(T)) if T else (d, 0, 0)
def cut(job):
    d, S = job; rx = re.compile(r'"at_unix_ms":\s*(\d+)'); B = [{} for _ in S]; k = 0
    try:
        for l in op(d + "/mic2_audio.jsonl"):
            m = rx.search(l, 0, 900)
            if not m: continue
            t = int(m[1])
            for n, x in enumerate(S):
                if x[0] - 1100 < t < x[1] + 1100: y = base64.b64decode(json.loads(l)["payload_b64"]); B[n][t, k] = y[y.index(b"}\n") + 2:]; k += 1
    except (OSError, EOFError, ValueError): pass
    out = []
    for x, b in zip(S, B):
        y = b"".join(b[q] for q in sorted(b, key=lambda q: q[1]))
        if len(y) < 32 * (x[1] - x[0] + 1900): continue
        out.append(dict(run=x[3], id=str(x[0]), voice=x[2], file=f"{x[3]}-{x[0]}.pcm", t0=min(q[0] for q in b) - 20 - x[0], len=len(y) // 32, dur=x[1] - x[0])); open(f"{D}/{out[-1]['file']}", "wb").write(y)
    return out
def main():
    if sys.argv[1] == "cut":
        with cf.ProcessPoolExecutor(6) as e:
            P = sorted({x for r in e.map(plays, [d for d in os.listdir(C) if not bad.search(d)]) for x in r}); G = [d.rstrip("/") for d in glob.glob(L + "*/") + glob.glob(L + "*/*/") + glob.glob(C + "*/lamp/") if not bad.search(d) and (os.path.exists(d + "mic2_audio.jsonl") or os.path.exists(d + "mic2_audio.jsonl.gz"))]
            Q = [(d, [x for x in P if a <= x[0] <= z]) for d, a, z in e.map(span, G)]; print(len(P), "bare calls played,", len(G), "recordings", flush=True)
            R = list({x["id"]: x for r in e.map(cut, [q for q in Q if q[1]]) for x in r}.values())
        json.dump(R, open(D + "/cut.json", "w")); print(len(R), collections.Counter(r["run"] for r in R).most_common(30), collections.Counter(r["voice"] for r in R)); return
    sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import array, stop_read as q; from is_call import name; q.H = D; J = []
    for r in json.load(open(D + "/cut.json")):
        y = open(D + "/" + r["file"], "rb").read(); a = array.array("h", y); E = [max(map(abs, a[i:i + 320])) for i in range(0, len(a) - 320, 320)]; b0 = max(0, -r["t0"] // 20); e0 = b0 + r["dur"] // 20; top = max(E[b0:e0] or [0]); on = [i for i in range(b0, min(e0 + 10, len(E))) if E[i] > top * .12]
        if top < 300 or not on: continue
        f, t = on[0] * 640, (on[-1] + 1) * 640
        for w, b, z in W:
            fn = f"{r['file'][:-4]}-{b}-{z}.pcm"; open(f"{D}/stops/{fn}", "wb").write(y[max(0, f - int(b * 32000)):t + int(z * 32000)] + bytes(9600)); J += [(dict(r, w=w, file=fn, said=(t - f) // 32), who) for who in ("parakeet",)]
    random.Random(5).shuffle(J); print("readings", len(J))
    with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, J))
    json.dump(Z, open(D + "/read.json", "w")); print("errors", sum("error" in z for z in Z))
    for w, *_ in W:
        X = [z for z in Z if z["w"] == w and "error" not in z]; P, N = [{z["run"] + z["id"] + z["file"]: z for z in X if z["who"] == who} for who in ("parakeet", "parakeet")]; k = P.keys(); n = lambda A, i: bool(name(A[i].get("got")))
        print(f"{w:28s} n {len(k)} | ours writes the name {sum(n(P, i) for i in k)} | ours no word {sum(not (P[i].get('got') or '').strip() for i in k)}")
    print(collections.Counter(z.get("got") for z in Z if z["who"] == "parakeet" and not name(z.get("got"))).most_common(14))
if __name__ == "__main__": main()
