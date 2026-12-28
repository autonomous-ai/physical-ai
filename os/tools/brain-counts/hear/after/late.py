"""A called line that a live reader joins late: the sound so far in one burst, the rest as it is said, asked at the pause. How long until it has said all of it?
   late.py OUT.jsonl     RELAY_ENV as in tongue2.py. Made-up lines, computer voices. `late` = seconds given at once; 0 = heard from the first sound."""
import concurrent.futures as cf, json, os, statistics as st, sys, threading, time, urllib.parse
from tongue2 import lines, clip, arm, P
def one(job):
    late, n, pcm, said = job; KF = os.environ["RELAY_ENV"]; secs = len(pcm) / 32000; row = dict(late=late, n=n, secs=round(secs, 2), said=said)
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1)
    try: s = arm.Socket(b + P["nova"] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")})
    except Exception as e: return dict(row, error=type(e).__name__)
    s.sock.setsockopt(6, 1, 1); got = []; time.sleep(.2); t0 = time.monotonic() - late
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") == "Results": got.append((time.monotonic(), r["start"] + r["duration"], bool(r.get("from_finalize")), r["channel"]["alternatives"][0].get("transcript") or ""))
    threading.Thread(target=rd, daemon=True).start()
    all_ = pcm + b"\0" * 32000  # 1 s of quiet behind it; asked .35 s into it
    asked = None; ask_at = secs + .35
    for i in range(0, len(all_), 3200):
        wait = t0 + (i + 3200) / 32000 - time.monotonic()
        if wait > 0: time.sleep(wait)
        s.send(all_[i:i + 3200], 2)
        if asked is None and (i + 3200) / 32000 >= ask_at: asked = time.monotonic(); s.send(b'{"type":"Finalize"}', 1)
    end = time.monotonic() + 5
    seen = 0; again = 0
    while time.monotonic() < end and not any(f and to >= secs - .1 for _, to, f, _ in got):  # as the lamp does: answered for less than it was asked, it asks once more
        k = sum(f for _, _, f, _ in got)
        if k > seen: seen = k; again += 1; s.send(b'{"type":"Finalize"}', 1)
        time.sleep(.02)
    s.close(); hit = next((t for t, to, f, _ in got if f and to >= secs - .1), None); first = next((t for t, _, f, _ in got if f), None)
    return dict(row, again=again, trace=[(round((t - asked) * 1000), round(to, 2), f, w) for t, to, f, w in got][-7:], all_ms=hit and round((hit - asked) * 1000), first_ms=first and round((first - asked) * 1000))
if __name__ == "__main__":
    L = [l for l in lines() if l[1] in ("English", "a call")][:12]; J = [(late, i, clip(l[0], *l[2:]), l[3]) for i, l in enumerate(L) for late in (0, 1, 2)]
    J = [(min(a, len(p) / 32000), i, p, t) for a, i, p, t in J]
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(one, J))
    open(sys.argv[1], "w").write("\n".join(json.dumps(r) for r in R))
    for k in (0, 1, 2):
        X = R[k::3]; a = sorted(r["all_ms"] for r in X if r.get("all_ms") is not None); print("given at once", k, "s | all said, ms after asked: middle", a and st.median(a), "most", a and a[-1], "| over 1 s or never", sum(1 for r in X if not r.get("all_ms") or r["all_ms"] > 1000), "of", len(X), "errors", sum("error" in r for r in X))
