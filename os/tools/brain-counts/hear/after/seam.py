"""The past as one recording, the present live: does the seam hold, and how soon are the words there? (Hear 2 on #13038, 8150318218, 3)
   seam.py OUT.jsonl     RELAY_ENV as in tongue2.py. Twelve made-up lines, joined 1 s and 2 s into the line.
The recording is read here by a second live stream, given it in one burst: this Mac's programs may not use the address for recordings. So its words are Nova's all
the same, but its time isn't measured: it is taken as the lamp's, 1.15 s. `at_once`: the live one begins where the recording ends. `as_hearing`: as
`since_name.rs` does it, begun when the recording has been read, at the seam `meets` finds."""
import concurrent.futures as cf, json, os, statistics as st, sys, threading, time, urllib.parse
from tongue2 import lines, clip, arm, P
COVERED = float(os.environ.get("COVERED", .05)); READ_S = 1.15
W = lambda t: ["".join(c for c in w if c.isalnum()) for w in t.lower().split() if any(c.isalnum() for c in w)]
def stream(pcm, t0, hold, until, once=False):
    """Reads pcm; its first `hold` seconds are given at once at t0, the rest at the speed of speech. Asked at `until` (clock). -> words, ms after asked"""
    KF = os.environ["RELAY_ENV"]; Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1)
    s = arm.Socket(b + P["nova"] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")}); s.sock.setsockopt(6, 1, 1); got = []; asked = None; secs = len(pcm) / 32000
    t0 = max(t0, time.monotonic()) if t0 else time.monotonic()
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") == "Results": got.append((time.monotonic(), r["start"] + r["duration"], bool(r.get("is_final")), bool(r.get("from_finalize")), r["channel"]["alternatives"][0].get("words") or []))
    th = threading.Thread(target=rd, daemon=True); th.start(); start = t0 - hold
    for i in range(0, len(pcm), 3200):
        w = start + (i + 3200) / 32000 - time.monotonic()
        if w > 0: time.sleep(w)
        s.send(pcm[i:i + 3200], 2)
    while until and time.monotonic() < until: time.sleep(.01)
    if once:  # as a recording is read: told that this was all, it reads to the end and closes
        s.send(b'{"type":"CloseStream"}', 1); th.join(8); s.close()
        return [(w.get("punctuated_word") or w["word"], w["start"], w["end"]) for _, _, fin, _, ws in got if fin for w in ws], None
    asked = time.monotonic(); s.send(b'{"type":"Finalize"}', 1); end = asked + 6; seen = 0
    while time.monotonic() < end and not any(f and to >= secs - .15 for _, to, _, f, _ in got):
        k = sum(f for *_, f, _ in got)
        if k > seen: seen = k; s.send(b'{"type":"Finalize"}', 1)
        time.sleep(.02)
    s.close(); hit = next((t for t, to, _, f, _ in got if f and to >= secs - .15), None)
    return [(w.get("punctuated_word") or w["word"], w["start"], w["end"]) for _, _, fin, _, ws in got if fin for w in ws], hit and hit - asked
def meets(before, ended):
    longest = max((w[2] - w[1] for w in before), default=0)
    if before and before[-1][2] + COVERED >= ended:
        near = before[-1][1] - COVERED; gap = (before[-2][2] + before[-1][1]) / 2 if len(before) > 1 else None
        return max(max(gap, near) if gap is not None else near, 0), len(before) - 1
    read = before[-1][2] + COVERED if before else 0
    return max(read, ended - longest - COVERED, 0), len(before)
def one(job):
    late, n, pcm, said = job; secs = len(pcm) / 32000; late = min(late, secs - .3); cut = int(late * 16000) * 2; row = dict(late=late, n=n, secs=round(secs, 2), said=said); quiet = b"\0" * 11200  # asked .35 s after the last word
    try:
        before, _ = stream(pcm[:cut], 0, late, 0, True); whole, _ = stream(pcm + quiet, 0, secs + 1, 0, True)
        live, took = stream(pcm[cut:] + quiet, 0, 0, 0); row["at_once"] = dict(got=" ".join(w[0] for w in before + live), ms=took and round(max(took, READ_S - (secs - late) - .35) * 1000))
        frm, only = meets(before, late); a = int(frm * 16000) * 2; known = late + READ_S  # by then this much more has been said
        over = secs + .35; hold = min(known, over) - frm; live, took = stream((pcm + quiet)[a:], 0, hold, 0); wait = max(0, known - over)
        row["as_hearing"] = dict(got=" ".join(w[0] for w in before[:only] + live), ms=took and round((took + wait) * 1000), seam=round(frm, 2)); row["whole"] = dict(got=" ".join(w[0] for w in whole))
        row["past"] = " ".join(w[0] for w in before)
    except Exception as e: row["error"] = type(e).__name__ + str(e)[:80]
    return row
if __name__ == "__main__":
    L = [l for l in lines() if l[1] in ("English", "a call")][:12]; J = [(late, i, clip(l[0], *l[2:]), l[3]) for late in (1, 2) for i, l in enumerate(L)]
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(one, J))
    open(sys.argv[1], "w").write("\n".join(json.dumps(r) for r in R)); print("errors", [r["error"] for r in R if "error" in r]); R = [r for r in R if "error" not in r]
    for k, X in ((1, [r for r in R if r["late"] <= 1]), (2, [r for r in R if r["late"] > 1])):
        print("joined after", k, "s,", len(X), "lines | whole right", sum(W(r["whole"]["got"]) == W(r["said"]) for r in X))
        for v in ("at_once", "as_hearing"): m = sorted(r[v]["ms"] for r in X if r[v]["ms"]); print("  ", v, "right", sum(W(r[v]["got"]) == W(r["said"]) for r in X), "| same words as whole", sum(W(r[v]["got"]) == W(r["whole"]["got"]) for r in X), "| ms middle", m and st.median(m), "most", m and m[-1], "none", len(X) - len(m))
    for r in R[:24]: print(r["late"], r["secs"], "|", r["said"], "| past:", r["past"], "| once:", r["at_once"]["got"], "| hearing:", r["as_hearing"]["got"])
