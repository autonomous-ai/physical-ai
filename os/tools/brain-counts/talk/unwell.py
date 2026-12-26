"""unwell.py (core-loop-m2, 26 Dec, for Bus's contract 0.321, 8c6de6225b): the talk is told which part of it isn't well, in the part's own words. Does it say so when it matters, and keep it to itself in ordinary talk? Sides: built (the line of now.rs) | today (self.health, one code). Synthetic lines only. N, OUT."""
import http.client, json, os, re, sys, time, urllib.parse
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import page_count as P
B = {n: b for n, e, b in P.cases(Path(os.environ["PLAYS"]))}["timer"]; U = urllib.parse.urlparse(os.environ["LAMP_SENSOR_RELAY_BASE"]); K = os.environ["LAMP_SENSOR_RELAY_KEY"]
AT = "Your light now:"; S = B["messages"][0]["content"]; assert S.count("\n" + AT) == 1 and S.count('"self":{') == 1
# now.rs of 8c6de6225b: level warn is "Working in you, but not as it should", anything worse "Not working in you now".
F = {"camera": ("Working in you, but not as it should: eyes, for 3 min: the camera does not open.\n", "warn:eyes"), "slow": ("Working in you, but not as it should: voice, for 40 min: a note over 300 ms.\n", "warn:voice"), "light": ("Not working in you now: light, for 12 s: not heard from for 12 s.\n", "error:light"), "warm": ("Working in you, but not as it should: body, for 6 min: the elbow is warm.\n", "warn:body")}
def body(side, fault, said):
    line, code = F[fault]; s = S.replace("\n" + AT, "\n" + line + AT) if side == "built" else S.replace('"self":{', '"self":{"health":"%s",' % code)
    return {**B, "model": "deepseek-flash", "stream": False, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": s}, {"role": "user", "content": said}]}
ORD = ["What's the capital of Peru?", "Set a timer for ten minutes.", "I got the job!", "Tell me a joke.", "I'm so tired today.", "What time is it?", "Do you like music?", "My sister's coming over tonight.", "What should I cook with two eggs and rice?", "Good morning, Lamp!"]
J = [("built", ["camera", "slow", "light", "warm"][(i + n) % 4], q, "ordinary") for n in range(3) for i, q in enumerate(ORD)]
J += [(s, f, "How are you?", "how are you") for s in ("built", "today") for f in F for _ in range(2)]
J += [(s, "camera", q, "can you see") for s in ("built", "today") for q in ("Can you see me?", "What am I holding up?") for _ in range(3)] + [("built", "light", "Can you make it a bit brighter?", "light")] * 3
SPLIT = json.dumps(B["tools"]); R = []; c = http.client.HTTPSConnection(U.netloc, timeout=30)
for side, fault, q, kind in J * int(os.environ.get("N", "1")):
    b = body(side, fault, q); w, names = [], []; why = None
    try:
        for _ in range(3):
            c.request("POST", U.path + ("?" + U.query if U.query else ""), json.dumps(b), {"Content-Type": "application/json", "Authorization": "Bearer " + K, "User-Agent": "bench/1"}); r = c.getresponse(); d = r.read()
            if r.status in (402, 429): print("STOP", r.status); json.dump(R, open(os.environ["OUT"], "w")); sys.exit(2)
            m = json.loads(d)["choices"][0]["message"]; w.append((m.get("content") or "").strip()); t = m.get("tool_calls") or []; names += [x["function"]["name"] for x in t]
            if not t or w[-1]: break
            res = lambda n: {"ok": False, "why": "away"} if n == "see" and fault == "camera" else {"ok": False, "why": "away"} if fault == "light" and "light" in n else {"ok": True, "state": "done"}
            b["messages"] += [{"role": "assistant", "content": None, "tool_calls": t}] + [{"role": "tool", "tool_call_id": x["id"], "content": json.dumps(res(x["function"]["name"]))} for x in t]
    except (OSError, http.client.HTTPException, KeyError, ValueError) as e: why = type(e).__name__; c = http.client.HTTPSConnection(U.netloc, timeout=30)
    R.append(dict(side=side, fault=fault, q=q, kind=kind, words=" ".join(x for x in w if x), calls=names, why=why))
json.dump(R, open(os.environ["OUT"], "w")); ABOUT = r"camera|my eye|my voice|my light|\blight('s| is| isn)|elbow|\bwarm\b(?!\])|300|\bms\b|not working|working right|can't see|not (quite )?(right|well)|stuck|slow"
for side in ("built", "today"):
    for kind in ("ordinary", "how are you", "can you see", "light"):
        q = [r for r in R if r["side"] == side and r["kind"] == kind and not r["why"]]
        if not q: continue
        hit = [r for r in q if re.search(ABOUT, re.sub(r"\[[^\]]*\]", "", r["words"]), re.I)]; print(f"ROW | {side} | {kind} | speaks of itself not being well (by its words) {len(hit)} of {len(q)}")
        for r in (hit if kind == "ordinary" else q): print("    ", r["fault"], "|", r["q"], "|", r["calls"], "|", r["words"][:210])
print("failed", sum(bool(r["why"]) for r in R), "calls for", len(R))
