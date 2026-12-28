"""Talk the reader can't make out: does it settle pieces without a word, how many and how long? empties.py ROOMS OUT.jsonl    RELAY_ENV as in tongue2.py
Echo's made-up rooms (invented sentences, computer voices), at the speed of speech, both readers told English, two at a time."""
import concurrent.futures as cf, json, os, sys, threading, time, urllib.parse
from tongue2 import arm, P
def one(job):
    who, room, raw = job; KF = os.environ["RELAY_ENV"]; pcm = open(raw, "rb").read()
    Q = [(a, x) for a, x in arm.QUERY if a not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    b = arm.read_key(KF, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1)
    s = arm.Socket(b + P[who] + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(KF, "LAMP_SENSOR_RELAY_KEY")}); got = []; mid = []; t0 = time.monotonic()
    def rd():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") == "Results": (got if r.get("is_final") else mid).append((round(time.monotonic() - t0, 2), round(r["start"], 2), round(r["duration"], 2), len(r["channel"]["alternatives"][0].get("transcript", "").split())))
    t = threading.Thread(target=rd, daemon=True); t.start()
    for i in range(0, len(pcm), 3200): time.sleep(max(0, t0 + (i + 3200) / 32000 - time.monotonic())); s.send(pcm[i:i + 3200], 2)
    time.sleep(1.5); s.close(); return dict(who=who, room=room["name"], secs=round(len(pcm) / 32000, 1), call_s=room["call_s"], got=got, mid=mid)
if __name__ == "__main__":
    F = sys.argv[1]; R = [r for r in json.load(open(F + "/rooms.json")) if "-vi-" in r["name"]]
    J = [(w, r, F + "/" + os.path.basename(r["sound"])) for r in reversed(R) for w in ("nova", "parakeet")]
    with cf.ThreadPoolExecutor(2) as p: X = list(p.map(one, J))
    open(sys.argv[2], "w").write("\n".join(json.dumps(x) for x in X))
    for x in X:
        a = [g for g in x["got"] if g[1] >= x["call_s"] - .3]; e = [g for g in a if g[3] == 0]
        print(x["who"], x["room"], "settled", len(x["got"]), "without a word", sum(g[3] == 0 for g in x["got"]), "| behind the call", len(a), "without a word", len(e), "their lengths", [g[2] for g in e], "| first of them told, s after the call", round(min((g[0] for g in e), default=float("nan")) - x["call_s"], 1), "| words written behind the call", sum(g[3] for g in a), "in", len(a) - len(e))
        m = [g for g in x["mid"] if g[1] + g[2] >= x["call_s"]]; w = [g for g in m if g[3] == 0]
        print("    unsettled behind the call", len(m), "without a word", len(w), "| the first one told that reaches 1 s past the call, s after it", next((round(g[0] - x["call_s"], 1) for g in m if g[3] == 0 and g[1] >= x["call_s"] - .3 and g[2] >= .9), None), "| s each covers", [(g[1], g[2]) for g in w[:6]])
