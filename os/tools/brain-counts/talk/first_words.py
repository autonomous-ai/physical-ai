"""first_words.py (core-loop-m2, 26 Dec, 11:40). How long the talk's model alone takes from the request to the first token, to the first whole sentence and to the first function call, from this Mac, on a played build's prompt. A new connection each, and one kept open. N (12), OUT."""
import http.client, json, os, re, statistics as st, sys, time, urllib.parse
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import page_count as P
B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}["timer"]; U = urllib.parse.urlparse(os.environ["LAMP_SENSOR_RELAY_BASE"]); K = os.environ["LAMP_SENSOR_RELAY_KEY"]
Q = ["What's the capital of Peru?", "How long do I boil an egg?", "Set a timer for ten minutes.", "Tell me something about whales.", "What time is it?", "Turn the light down a little."]
def one(c, q):
    b = {**B, "model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}, "messages": [B["messages"][0], {"role": "user", "content": q}]}; t = time.time()
    c.request("POST", U.path + ("?" + U.query if U.query else ""), json.dumps(b), {"Content-Type": "application/json", "Authorization": "Bearer " + K, "User-Agent": "bench/1"}); r = c.getresponse(); h = time.time() - t; f = s = k = None; w = ""; bad = r.status != 200
    for l in r:
        l = l.decode().strip()
        if not l.startswith("data: {"): continue
        d = json.loads(l[6:]); d = d["choices"][0]["delta"] if d.get("choices") else {}
        if d.get("content"): f = f or time.time() - t; w += d["content"]; s = s or (time.time() - t if re.search(r"[.!?](\s|$)", re.sub(r"\[[^\]]*\]", "", w)) else None)
        if d.get("tool_calls"): f = f or time.time() - t; k = k or time.time() - t
    return dict(q=q, head=h, first=f, sentence=s or (time.time() - t if w else None), call=k, all=time.time() - t, bad=bad)
R = []; new = lambda: http.client.HTTPSConnection(U.netloc, timeout=30); keep = new()
for i in range(int(os.environ.get("N", "12"))):
    for how in ("new", "kept"):
        try: x = one(new() if how == "new" else keep, Q[i % len(Q)])
        except Exception as why: x = dict(q=Q[i % len(Q)], why=type(why).__name__); keep = new()
        R.append(dict(how=how, **x))
json.dump(R, open(os.environ["OUT"], "w")); print("failed", [r.get("why") or "status" for r in R if r.get("why") or r.get("bad")]); print("prompt chars", len(B["messages"][0]["content"]), "functions", len(B["tools"]), len(json.dumps(B["tools"])))
for how in ("new", "kept"):
    for k in ("head", "first", "sentence", "call", "all"): v = sorted(r[k] for r in R if r["how"] == how and r.get(k)); v and print(f"ROW | {how} | {k:8} | n {len(v)} | median {st.median(v):.2f} | 90 % {v[int(len(v) * .9)]:.2f}")
