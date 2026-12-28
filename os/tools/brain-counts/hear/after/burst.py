"""Sound given to the live reader in ONE burst: how long until it has said all of it? Against the same given at the speed of speech.
   burst.py OUT.jsonl     RELAY_ENV as in tongue2.py. Made-up lines, computer voices (tongue/b*.wav). Two streams at a time."""
import concurrent.futures as cf, json, os, random, statistics as st, sys, threading, time, urllib.parse
from tongue2 import lines, clip, arm, P
def one(job):
    secs, n, how, who, pcm, said = job; KF = os.environ["RELAY_ENV"]
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1); row = dict(secs=secs, n=n, how=how, who=who, said=said)
    try: s = arm.Socket(b + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")})
    except Exception as e: return dict(row, error=type(e).__name__)
    s.sock.setsockopt(6, 1, 1); time.sleep(.3); got = []; done = threading.Event(); t0 = time.monotonic()
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") != "Results": continue
            got.append((round(time.monotonic() - t0, 2), round(r["start"] + r["duration"], 2), bool(r.get("is_final")), bool(r.get("from_finalize")), r["channel"]["alternatives"][0].get("transcript") or ""))
            if r.get("from_finalize"): done.set()
    threading.Thread(target=rd, daemon=True).start(); step = 3200  # 0.1 s
    for i in range(0, len(pcm), step):
        if how == "live": time.sleep(max(0, t0 + i / 32000 - time.monotonic()))
        s.send(pcm[i:i + step], 2)
    sent = time.monotonic() - t0; s.send(b'{"type":"Finalize"}', 1); done.wait(max(20, secs * 1.5)); s.close()
    return dict(row, sent=round(sent, 2), done=done.is_set(), first=next((t for t, *_, w in got if w), None), last=got[-1][0] if got else None, got=" ".join(w for *_, f, _, w in got if f and w), trace=[g[:4] for g in got])
if __name__ == "__main__":
    L = [l for l in lines() if l[1] in ("English", "a call")]; r = random.Random(4); J = []
    for secs in (5, 15, 30):
        for n in range(4):
            pcm, said = b"", []
            while len(pcm) < secs * 32000: l = r.choice(L); pcm += clip(l[0], *l[2:]); said.append(l[3])
            pcm = pcm[:secs * 32000]; J += [(secs, n, "burst", "nova", pcm, " ".join(said))] + ([(secs, n, "live", "nova", pcm, "")] if n == 0 else [])
    with cf.ThreadPoolExecutor(2) as p, open(sys.argv[1], "w") as o:
        for d in p.map(one, J): o.write(json.dumps(d) + "\n"); o.flush()
    R = [json.loads(l) for l in open(sys.argv[1])]
    for secs in (5, 15, 30):
        for how in ("burst", "live"):
            X = [d for d in R if d["secs"] == secs and d["how"] == how and "error" not in d]
            if X: print(secs, "s", how, "| sent in", [d["sent"] for d in X], "| first words", [d["first"] for d in X], "| all said after", [d["last"] for d in X], "| answered", [d["done"] for d in X], "| words", [len(d["got"].split()) for d in X])
    print("errors", [d["error"] for d in R if "error" in d])
