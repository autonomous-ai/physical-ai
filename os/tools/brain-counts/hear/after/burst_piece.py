"""The sleeping lamp's piece (2.53 s) given to a live reader all at once, as it would come asleep: has it the name, and after how long? burst_piece.py OUT.jsonl    KEYFILE as in read.py
The 72 calls in one breath by Daniel, Karen and Moira that were streamed at the speed of speech at noon. Told that this was all (CloseStream), it reads to the end. My own played lines alone."""
import sys, json, re, time, threading, wave, os, statistics as st, collections, urllib.parse
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, "../after"); from tongue2 import arm, P
ok = lambda t: bool(re.search(r"\blamp\b", t, re.I))
R = [json.loads(l) for f in ("out2.jsonl", "out3.jsonl") for l in open(f)]; R = [r for r in R if r["hint"] and r["piece"] == "2.53" and r["voice"] in ("Daniel", "Karen", "Moira") and re.match(r"[,\s]*[a-z]", re.sub(r"^\s*hey lamp\b", "", r["words"], flags=re.I), re.I)]
def one(r):
    f = next(d + "/" + r["file"] for d in ("p2", "p3", "p") if os.path.exists(d + "/" + r["file"])); w = wave.open(f); pcm = w.readframes(w.getnframes()); KF = os.environ["RELAY_ENV"]
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]; t = time.monotonic()
    try: s = arm.Socket(arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1) + P[r["who"]] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")})
    except Exception as e: return dict(r, error=type(e).__name__)
    s.sock.setsockopt(6, 1, 1); got = []; con = time.monotonic() - t
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            x = json.loads(m)
            if x.get("type") == "Results": got.append((time.monotonic(), x["start"] + x["duration"], bool(x.get("is_final")), x["channel"]["alternatives"][0].get("transcript") or ""))
    th = threading.Thread(target=rd, daemon=True); th.start(); z = time.monotonic()
    for i in range(0, len(pcm), 3200): s.send(pcm[i:i + 3200], 2)
    s.send(b'{"type":"CloseStream"}', 1); th.join(8); s.close()
    fin = [g for g in got if g[2]]; first = next((g[0] for g in got if ok(g[3])), None)
    return dict(r, noon=ok(r["got"]), burst=" ".join(g[3] for g in fin if g[3]), con=round(con, 2), all_s=fin and round(fin[-1][0] - z, 2), name_s=first and round(first - z, 2))
if __name__ == "__main__":
    with ThreadPoolExecutor(2) as e: X = list(e.map(one, R))
    open(sys.argv[1], "w").write("\n".join(json.dumps(x) for x in X)); print("errors", sum("error" in x for x in X)); X = [x for x in X if "error" not in x]
    for w in ("nova", "parakeet"):
        Z = [x for x in X if x["who"] == w]; c = collections.Counter(x["voice"] for x in Z); a = sorted(x["all_s"] for x in Z if x["all_s"]); b = sorted(x["name_s"] for x in Z if x["name_s"])
        print(w, len(Z), "| at the speed of speech", sum(x["noon"] for x in Z), "| all at once", sum(ok(x["burst"]) for x in Z), {v: (sum(ok(x["burst"]) for x in Z if x["voice"] == v), c[v]) for v in c}, "| s to its last word: middle", st.median(a), "9 of 10", a[int(.9 * len(a))], "| to the name: middle", b and st.median(b), "9 of 10", b and b[int(.9 * len(b))], "| connecting", st.median(x["con"] for x in Z))
    D = collections.defaultdict(dict); [D[x["file"]].update({x["who"]: ok(x["burst"]), "v": x["voice"]}) for x in X]; E = [d for d in D.values() if len(d) == 3]
    print("either of the two, all at once", sum(d["nova"] or d["parakeet"] for d in E), "of", len(E), {v: (sum(d["nova"] or d["parakeet"] for d in E if d["v"] == v), sum(d["v"] == v for d in E)) for v in ("Daniel", "Karen", "Moira")})
