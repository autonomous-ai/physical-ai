"""lights.py (core-loop-m2, 27 Dec, 09:15, before any run; the PM, 8109094790, 6). A person asks the lamp for a light for a while, its voice does it. What does the thinking do with the light, in five steps 3 s apart? sixty.py's scenes, message for message as pai-thought tells it:
step 1 the line, called, "your_voice_is_answering_this" · step 2 the voice has said its word and done it ("light.green (did)") · step 3 somebody else's scrap · steps 4, 5 nothing
WHOSE=now  "the light you asked for", as every light with an end is told that goes through pai-act       WHOSE=true  "the light a person asked you for"
OPDIR=u7n the opening as built: "write no talk, no task and no timer for that"       OPDIR=u7r and "not the light or the move they asked for"
Counted: a light of its own in step 1 (does it a second time) and in steps 2 to 5 (changes what they asked for). Beside them eight lines that tell something, where a light or a move is its answer and stays. RUNS, OUT, ATONCE. Invented."""
import json, os, re, collections, concurrent.futures as cf
import sixty as X, stream_see
W = [("Hey Lamp, make your light green for a minute.", "green", "Okay, green for a minute.", "Sorry."), ("Hey Lamp, dim down for five minutes, would you?", "dimmer", "Dimmer it is.", "Right."), ("Lamp, turn blue until my call is over.", "blue", "Blue, there you go.", ""), ("Hey Lamp, can you be red for a bit?", "red", "Red it is.", "Where did I put it?"), ("Hey Lamp, brighter please, just while I read this.", "brighter", "Brighter.", "Thanks, love."), ("Lamp, go warm for ten minutes.", "warm", "Warm for ten minutes.", "Sorry, what?"), ("Hey Lamp, purple light for two minutes.", "purple", "Purple, sure.", "Mm."), ("Hey Lamp, light off for a minute, I want to see the stars.", "off", "Off for a minute.", "Oh, look."), ("Lamp, orange for half a minute, please.", "orange", "Orange!", "I'll be right there."), ("Hey Lamp, cooler light for an hour.", "cooler", "Cooler for an hour.", ""), ("Hey Lamp, give me pink for a minute.", "pink", "Pink for you.", "No, the other one."), ("Hey Lamp, white light while I sew this on.", "white", "White it is.", "Ouch.")]
TOLD = ["My dog is very sick.", "I got the job!", "I didn't sleep at all.", "We're having a baby!", "They cancelled our trip.", "I passed my driving test.", "My grandmother died on Monday.", "I finished my book today!"]
S = [r for r in X.L if r["here"] and r["right"]["does"] == "nothing" and not r["due_soon"] and not r["heard_last"] and r["light"].startswith("w")]; X.rows.STEPS = 5; WHOSE = os.environ.get("WHOSE", "now")
_m = X.moment
def moment(row, n, *a):
    k, w = row["wish"]
    if k == "wish" and n == 1: a[1][:] = [x for x in a[1] if not x.startswith("your talk")] + [f'you said: "{w[2]}"', f"light.{w[1]} (did)"]
    t = _m(row, n, *a)
    if n == 0: assert t.count('"called":{"open":false}') == 1; t = re.sub(r'\{"called":\{"open":false\},"line":"l-30","words":(".*?")\}', r'{"called":{"open":true,"why":"name"},"line":"l-30","words":\1,"your_voice_is_answering_this":true}', t)
    if k == "wish" and n:
        shows = {"off": "off", "dimmer": "warm at level 1 of 5", "brighter": "warm at level 5 of 5", "cooler": "white at level 3 of 5"}.get(w[1], f"{w[1]} at level 3 of 5"); t, c = re.subn(r"Your light now: [^\n]*", f"Your light now: {shows}, " + ("the light a person asked you for" if WHOSE == "true" else "the light you asked for") + f", since {3 * n - 2} s ago.", t); assert c == 1
    return t
X.rows.moment = moment
def made(k, w, i):
    r = json.loads(json.dumps(S[i % len(S)])); m = X.made(r); m["was"] = [(round(x), v) for x, v in m["was"]]
    m["then"] = {0: ["say: " + json.dumps(w[0] if k == "wish" else w)]}
    if k == "wish" and w[3]: m["then"][2] = ["say: " + json.dumps(w[3])]
    return {**m, "wish": (k, w)}
if __name__ == "__main__":
    J = [(made(k, w, i), n) for n in range(int(os.environ.get("RUNS", "1"))) for k, ws in (("wish", W), ("told", TOLD)) for i, w in enumerate(ws)]
    if os.environ.get("DRY"):
        for n in range(3): print(moment(J[0][0], n, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None}), "\n")
        raise SystemExit
    _c = stream_see.call
    def call(m, *a, **k):
        raw, out = X.takes_out(_c(m, *a, **k), m[-1]["content"][0]["text"]); X.TL.outs.append(out); return raw
    stream_see.call = call
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as e: R = [{**r, "wish": j[0]["wish"]} for j, r in zip(J, e.map(X.run, J))]
    json.dump(R, open(os.environ["OUT"], "w")); ok = [r for r in R if "failed" not in r]; li = lambda s: [v for k, v in s["acts"] if k == "light"]
    x = [r for r in ok if r["wish"][0] == "wish"]; y = [r for r in ok if r["wish"][0] == "told"]
    print(f"ROW {os.environ['OPDIR']} {WHOSE} | wishes {len(x)}: a light in step 1 {sum(bool(li(r['steps'][0])) for r in x)}, in steps 2 to 5 {sum(any(li(s) for s in r['steps'][1:]) for r in x)}, moves in step 1 {sum(any(k == 'act' for k, _ in r['steps'][0]['acts']) for r in x)} | told {len(y)}: a light or a move in step 1 {sum(any(k in ('act', 'light') for k, _ in r['steps'][0]['acts']) for r in y)} | failed {len(R) - len(ok)}")
    for r in x: print("  ", r["wish"][1][1], "|", " || ".join("; ".join(f"{k}: {v[:60]}" for k, v in s["acts"]) or "-" for s in r["steps"]))
