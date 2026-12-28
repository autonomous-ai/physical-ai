"""Reviewer 6's early_words.rs (e30f593a45) without a build: the same recordings, the same two live readers, the same rules of `Words` and of the pause (200 ms of quiet, then Finalize; 600 ms end the line; the 300 ms before it go first).
One difference: whether somebody speaks is told by loudness, not by the product's detector. LATE_MS puts the end of speech so much later, as a detector may. early_here.py FOLDER -> EARLY lines for early.py's `tell`."""
import sys, os, json, time, threading, urllib.parse, pathlib, re, concurrent.futures as cf, numpy as np
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.dirname(os.path.abspath(__file__)) + "/../hint/tools"]; import stt_arm_deepgram as arm, early
P = {"the room's": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions", "a talk's": "/api/v1/ai/v1/ws/audio/transcriptions"}; LATE = int(os.environ.get("LATE_MS", "0")) // 10; COV = .05; plain = lambda w: "".join(c for c in (w or "") if c.isalnum()).lower()
Q = [(a, x) for a, x in arm.QUERY if a != "language"] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]; KF = os.environ["RELAY_ENV"]; B = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1); H = {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")}
class Words:
    def __init__(s): s.settled = ""; s.open = ""; s.through = s.listened = 0.
    def add(s, r):
        w = r["channel"]["alternatives"][0].get("transcript", "").strip(); to = r.get("start", 0) + r.get("duration", 0); s.listened = max(s.listened, to)
        if not r.get("is_final"): s.open = w; return
        s.open = ""
        if to <= s.through and w: return
        s.through = max(s.through, to); s.settled = (s.settled + " " + w).strip() if w else s.settled
    def all(s): return " ".join(x for x in (s.settled, s.open) if x)
def play(job):
    who, f = job; x = np.frombuffer(f.read_bytes(), "<i2"); n = len(x) // 160; loud = np.sqrt((x[:n * 160].reshape(n, 160).astype(float) ** 2).mean(1)) > 45; z = np.flatnonzero(loud); sp = loud.copy()
    for d in range(1, LATE + 1): sp[d:] |= loud[:-d]
    first = max(0, int(z[0]) + 6 - 30)
    try: s = arm.Socket(B + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), H)
    except Exception as e: return who, f.stem, "failed", type(e).__name__
    s.sock.setsockopt(6, 1, 1); W = Words(); L = threading.Lock(); p = [None]; gone = [0]
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): m = None
            if m is None: gone[0] = 1; return
            r = json.loads(m)
            if r.get("type") != "Results": continue
            with L:
                W.add(r); q = p[0]
                if not q: continue
                ms = round((time.monotonic() - q["at"]) * 1000)
                if q["early"] is None and W.listened + COV >= q["spoke"]: q["early"] = (ms, W.all())
                if q["settled"] is None and not W.open and W.through + COV >= q["spoke"]: q["settled"] = (ms, W.settled)
    threading.Thread(target=rd, daemon=True).start(); t0 = time.monotonic(); quiet = 0; over = False; began = int(z[0]) + 5
    for i in range(n):
        time.sleep(max(0, t0 + (i + 1) * .01 - time.monotonic()))
        if i < began: continue
        if i == began: s.send(x[first * 160:(i + 1) * 160].tobytes(), 2); continue
        if not over: s.send(x[i * 160:(i + 1) * 160].tobytes(), 2)
        if sp[i]:
            quiet = 0
            with L: p[0] = None
            continue
        quiet += 1
        if quiet == 20 and not over:
            spoke = (i - 19 - first) * .01
            with L: had = W.listened + COV >= spoke; p[0] = dict(at=time.monotonic(), spoke=spoke, had=had, words=W.all(), early=(0, W.all()) if had else None, settled=(0, W.settled) if not W.open and W.through + COV >= spoke else None)
            s.send(b'{"type":"Finalize"}', 1)
        if quiet >= 60: over = True
    q = p[0]; g = gone[0]; s.close()
    if g: return who, f.stem, "failed", "gone"
    if not q: return who, f.stem, "no pause", ""
    last = plain(q["settled"][1]) if q["settled"] else None; same = lambda w: str(last is not None and plain(w) == last).lower(); i = int(f.stem); q["said"] = early.ASKED[i % 16]
    row = (who, f.stem, "paused", str(q["had"]).lower(), same(q["words"]), str(q["early"][0]) if q["early"] else "never", same(q["early"][1]) if q["early"] else "false", str(q["settled"][0]) if q["settled"] else "never")
    KEEP.append(dict(row=row, had=q["words"], early=q["early"], settled=q["settled"], said=q["said"])); return row
KEEP = []
if __name__ == "__main__":
    J = [(w, f) for f in sorted(pathlib.Path(sys.argv[1]).glob("*.raw")) for w in P]
    with cf.ThreadPoolExecutor(4) as e: R = list(e.map(play, J))
    print(early.tell("\n".join("EARLY\t" + "\t".join(r) for r in R))); json.dump(KEEP, open(sys.argv[2], "w"), indent=1)
    for w in P:
        X = [k for k in KEEP if k["row"][0] == w]; r = lambda t, k: plain(t) == plain(k["said"]); print(w, "settled words are what was said", sum(bool(k["settled"]) and r(k["settled"][1], k) for k in X), "| had words at the pause that are what was said", sum(r(k["had"], k) for k in X), "of", len(X))
        G = sorted(k["settled"][0] - k["early"][0] for k in X if k["row"][3] == "true" and k["row"][4] == "true" and k["settled"]); print("  gain where right at the pause, ms: middle", G[len(G) // 2] if G else None, "n", len(G)); print("  wrong at the pause:", [(k["had"], k["settled"] and k["settled"][1]) for k in X if k["row"][4] != "true"][:7])
