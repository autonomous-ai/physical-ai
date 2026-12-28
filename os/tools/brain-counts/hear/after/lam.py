"""1. Vietnamese lines to a person called Lâm, or that begin with "làm": does the reader told English write the lamp's name? (Builder 4 on #13038, 8148467247)
   2. The two readers side by side on one sound: how much later is the slower one than the English one alone? (Reviewer 1, 8148644176)
   lam.py OUT.jsonl     RELAY_ENV as in tongue2.py. Two streams at a time."""
import json, os, re, sys, threading, time, urllib.parse, statistics as st
from tongue2 import clip, arm, P, CALL, EN, VI2
LAM = ["Này Lâm, em xong chưa?", "Này Lâm, đi ăn trưa không?", "Lâm ơi, lấy giúp chị cái ghế.", "Này, làm xong thì gọi anh nhé.", "Này, làm gì vậy?", "Hây Lâm, lại đây chút đi.", "Này Lam, mai họp mấy giờ?", "Ê Lâm, gửi file chưa?",
       "Này, lắm chuyện quá.", "Này Lâm, máy in hư rồi."]
def one(pcm, lang, go, out):
    KF = os.environ["RELAY_ENV"]; Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", lang), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1)
    try: s = arm.Socket(b + P["nova"] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")})
    except Exception as e: out[lang] = dict(error=type(e).__name__); go.wait(20); return
    s.sock.setsockopt(6, 1, 1); fin, done, at = [], threading.Event(), [0]
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") == "Results" and r.get("is_final"):
                fin.append(r["channel"]["alternatives"][0].get("transcript") or "")
                if r.get("from_finalize"): at[0] = time.monotonic(); done.set()
    threading.Thread(target=rd, daemon=True).start(); go.wait(20); t0 = time.monotonic()
    for i in range(len(pcm) // 640): time.sleep(max(0, t0 + i * .02 - time.monotonic())); s.send(pcm[i * 640:i * 640 + 640], 2)
    e = time.monotonic(); s.send(b'{"type":"Finalize"}', 1); ok = done.wait(8); s.close(); out[lang] = dict(got=" ".join(w for w in fin if w), ms=round((at[0] - e) * 1000) if ok else None)
if __name__ == "__main__":
    L = [("lam", "Linh", t) for t in LAM] + [("call", v, t) for v, t in zip(("Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa"), CALL)] + [("en", "Samantha", t) for t in EN[:4]] + [("vi", "Linh", t) for t in VI2[:6]]
    with open(sys.argv[1], "w") as o:
        for k, (kind, v, t) in enumerate(L):
            pcm = clip(940 + k, v, t); go, out = threading.Event(), {}; T = [threading.Thread(target=one, args=(pcm, l, go, out)) for l in ("en", "vi")]
            [x.start() for x in T]; time.sleep(.8); go.set(); [x.join(40) for x in T]; o.write(json.dumps(dict(kind=kind, said=t, **out), ensure_ascii=False) + "\n"); o.flush()
    R = [json.loads(l) for l in open(sys.argv[1])]
    for r in R:
        if r["kind"] == "lam": print(r["said"], "| en:", r["en"].get("got"), "| vi:", r["vi"].get("got"))
    X = [(r["en"]["ms"], r["vi"]["ms"]) for r in R if r["en"].get("ms") is not None and r["vi"].get("ms") is not None]; more = sorted(max(a, b) - a for a, b in X)
    print("both answered", len(X), "of", len(R), "| English alone: middle", st.median(a for a, _ in X), "most", max(a for a, _ in X), "| Vietnamese: middle", st.median(b for _, b in X), "most", max(b for _, b in X), "| the wait for the slower over English alone: middle", st.median(more), "9 of 10 under", more[int(len(more) * .9)], "most", more[-1])
