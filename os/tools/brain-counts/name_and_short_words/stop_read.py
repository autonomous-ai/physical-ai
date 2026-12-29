"""The sound in which pai-stop heard a word, once to each live reader, all at once: who writes "stop" or "wait", and how soon? (Hear 2 on #13038, 8151458862, 3)
stop_read.py cut BEFORE_S AFTER_S | read OUT.jsonl    RELAY_ENV as in tongue2.py. Only moments inside our own played lines; the pieces stay here."""
import sys, os, json, re, base64, gzip, random, collections, statistics as st, threading, time, urllib.parse, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); W = re.compile(r"\b(stop|wait)\b", re.I)
def moments():
    A = [a for a in json.load(open(H + "/stop_moments.json")) if a["line"] and a["at"] - a["line"][0] >= 1100 and a["at"] <= a["line"][1] + 800]  # nothing earlier than 1 s before the played line
    for a in A: a.setdefault("word_us", a["at_us"] - 1000 * (a.get("ago_ms") or 0))  # older builds don't say it
    for a in A: a["real"] = bool(W.search(re.sub(r"\[\[.*?\]\]", " ", a["line"][2])))
    N = [a for a in A if not a["real"]]; random.Random(28).shuffle(N); return [a for a in A if a["real"]] + N[:120]
def cut(j):
    d, L, b, e = j; f = d + "/mic2_over_voice.jsonl"; F = {}; rx = re.compile(r'"at_us":\s*(\d+)')
    for l in (gzip.open(f + ".gz", "rt") if os.path.exists(f + ".gz") else open(f)):
        m = rx.search(l, 0, 900)
        if not m: continue
        t = int(m[1])
        if any(a["word_us"] - b * 1e6 < t <= a["word_us"] + e * 1e6 for a in L) and "payload_b64" in l: y = base64.b64decode(json.loads(l)["payload_b64"]); F[t] = y[y.index(b"\n") + 1:]
    out = []
    for a in L:
        y = b"".join(F[t] for t in sorted(F) if a["word_us"] - b * 1e6 < t <= a["word_us"] + e * 1e6)
        if len(y) > 32000 * (b + e) * .95: n = f"{a['at']}.pcm"; open(H + "/stops/" + n, "wb").write(y); out.append(dict(file=n, real=a["real"], score=a["score"], words=a["line"][2], run=a["line"][3]))
    return out
def read(j):
    sys.path.insert(0, H + "/../after"); from tongue2 import arm, P
    m, who = j; pcm = open(H + "/stops/" + m["file"], "rb").read(); KF = os.environ["RELAY_ENV"]
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]; t = time.monotonic(); got = []
    try: s = arm.Socket(arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1) + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")})
    except Exception as e: return dict(m, who=who, error=type(e).__name__)
    s.sock.setsockopt(6, 1, 1)
    def rd():
        while True:
            try: x = s.receive()
            except (ConnectionError, OSError): return
            if x is None: return
            x = json.loads(x)
            if x.get("type") == "Results": got.append((time.monotonic(), bool(x.get("is_final")), x["channel"]["alternatives"][0].get("transcript") or ""))
    th = threading.Thread(target=rd, daemon=True); th.start(); z = time.monotonic()
    for i in range(0, len(pcm), 3200): s.send(pcm[i:i + 3200], 2)
    s.send(b'{"type":"CloseStream"}', 1); th.join(8); s.close(); fin = [g for g in got if g[1]]
    return dict(m, who=who, got=" ".join(g[2] for g in fin if g[2]), s=round(fin[-1][0] - z, 2) if fin else None, connect=round(z - t, 2))
if __name__ == "__main__":
    if sys.argv[1] == "cut":
        os.makedirs(H + "/stops", exist_ok=True); D = collections.defaultdict(list); [D[a["d"]].append(a) for a in moments()]
        with cf.ProcessPoolExecutor(6) as p: M = [x for o in p.map(cut, [(d, L, float(sys.argv[2]), float(sys.argv[3])) for d, L in D.items()]) for x in o]
        json.dump(M, open(H + "/stops/plan.json", "w")); print(len(M), "pieces,", sum(m["real"] for m in M), "with a real word")
    else:
        M = json.load(open(H + "/stops/plan.json"))
        with cf.ThreadPoolExecutor(2) as p: R = list(p.map(read, [(m, w) for m in M for w in ("nova", "parakeet")]))
        open(sys.argv[2], "w").write("\n".join(json.dumps(r) for r in R)); print("errors", sum("error" in r for r in R)); D = collections.defaultdict(dict); [D[r["file"]].update({r["who"]: bool(W.search(r["got"])), "real": r["real"]}) for r in R if "error" not in r]
        for real in (True, False):
            E = [d for d in D.values() if d["real"] == real and len(d) == 3]; print("real word" if real else "none said", len(E), "| nova", sum(d["nova"] for d in E), "| parakeet", sum(d["parakeet"] for d in E), "| either", sum(d["nova"] or d["parakeet"] for d in E), "| parakeet alone", sum(d["parakeet"] and not d["nova"] for d in E))
        for w in ("nova", "parakeet"): s = sorted(r["s"] for r in R if r["who"] == w and r.get("s")); print(w, "s: middle", st.median(s), "9 of 10", s[int(.9 * len(s))])
