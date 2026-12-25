"""Number 1 (b29.py) on the thinking's Qwen, one ask at a time and never asked twice: the lamps think on the same GPU. Only the model differs from b29.py. Only what it chooses is scored: the machine is shared (the PM, 8061932949).
A file PAUSE holds it between two asks; three failures in a row end it. Each ask's times go to LOG as they come, each request to OUT, so a stopped run is still a count. ROUNDS (3). Written on 25 Dec at 16:15, before any run."""
import json, os, sys, time, urllib.request
sys.argv = ["x"]
import b29 as T, pick16 as K
AT = os.environ["LAMP_SENSOR_RELAY_BASE"]; assert "/qwen/" in AT; bad = 0
def note(**k): open(os.environ["LOG"], "a").write(json.dumps({"at": time.strftime("%H:%M:%S"), **k}) + "\n")
def stream(body):
    global bad
    while os.path.exists(os.environ["PAUSE"]): time.sleep(2)
    body = {**body, "model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none"}; body.pop("thinking", None)
    q = urllib.request.Request(AT, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"}); text, calls, word, act, t = "", {}, None, None, time.monotonic(); el = lambda: time.monotonic() - t
    try:
        for l in urllib.request.urlopen(q, timeout=150):
            l = l.decode().strip()
            if not l.startswith("data:") or l == "data: [DONE]": continue
            for c in json.loads(l[5:]).get("choices") or []:
                d = c.get("delta") or {}; text += d.get("content") or ""
                if word is None and K.spoken(text): word = el()
                for x in d.get("tool_calls") or []:
                    k = calls.setdefault(x.get("index", 0), {"id": "", "name": "", "args": ""}); k["id"] = x.get("id") or k["id"]; f = x.get("function") or {}; k["name"] += f.get("name") or ""; k["args"] += f.get("arguments") or ""
                    if act is None:
                        try: json.loads(k["args"]); act = el()
                        except ValueError: pass
        bad = 0; note(word=word, act=act, whole=el()); return text, [calls[i] for i in sorted(calls)], word, act, el()
    except Exception as e:
        bad += 1; note(failed=type(e).__name__, code=getattr(e, "code", None), after=el())
        if bad == 3: note(ended="three failures in a row"); raise SystemExit
        time.sleep(5); return None
K.stream = stream; good = lambda r: r["way"].startswith("right") and r["way"] != "right tool, wrong inputs"
if __name__ == "__main__":
    for r in range(int(os.environ.get("ROUNDS", "3"))):
        for n in T.USE:
            for w in (0, 1):
                a = K.talk("today b", T.A.TALK[n][1 + w])
                if a: x = dict(n=n, w=w, round=r, kind=T.A.TALK[n][0], way=K.way("today b", n, a), **a); x["good"] = good(x); open(os.environ["OUT"], "a").write(json.dumps(x) + "\n")
