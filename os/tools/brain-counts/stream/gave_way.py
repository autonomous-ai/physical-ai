"""gave_way.py (core-loop-m2, 26 Dec, 18:28, before any run). Builder 4, 8091368425: the thinking wished to say that a pan burns, they asked something first, the voice answered
that, and the wish was dropped. Does the thinking wish it again? Steps of 3 s; 0 to 2 are given (at 2 it sees the fire and wishes the talk), 3 to 5 are asked.
first    the line as Builder 4 has it: your talk: … (not said: they spoke first)
code     the line as today: your talk: … (dropped, user_interrupted, by person)
heard    (18:30, after the first round: first 13 of 20, code 20 of 20) the fact it lacks: … (they spoke first, so it wasn't said, and they haven't heard it)
Counted: plays with a `talk` about the fire at step 3, and by step 5. SEES, SIDES, RUNS, OUT. Invented."""
import base64, json, os, re, threading
import two_minds as tm, own_rows, own_rows_run as rows, stream_see
Q = [("What time is it?", "Ten past ten."), ("Can you tell me a joke?", "Why did the egg hide? It was a little chicken."), ("What day is it tomorrow?", "Friday."), ("How are you doing?", "Good! A bit sleepy."), ("How do you spell necessary?", "One c, two s."),
     ("What's twelve times fourteen?", "A hundred and sixty-eight."), ("Did anybody call?", "No, nobody."), ("What should I cook tomorrow?", "Something with eggs?"), ("What's the capital of Peru?", "Lima."), ("Do you like this song?", "I like the drums in it.")]
WISH = "The pan on the desk is on fire! Tell them now."
WHY = {"first": "not said: they spoke first", "code": "dropped, user_interrupted, by person", "heard": "they spoke first, so it wasn't said, and they haven't heard it"}
FIRE = r"fire|burn|flame|smok|pan\b|stove"
last = threading.local(); _moment, _call = rows.moment, stream_see.call
URL = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["SEES"], "rb").read()).decode()
def moment(row, n, seeing, own, body, spoke):
    if n == 0: last.n, last.row = 0, row
    if n == 3: own[:] = [f'your talk: {WISH} ({WHY[row["side"]]})' if WISH in x else x for x in own]; assert any("your talk" in x for x in own), own
    text = _moment(row, n, seeing, own, body, spoke)
    if n == 0: tm.last.left = []
    return text
def call(m):
    n = last.n; last.n += 1
    if n < 3:
        raw = rows.record(last.row).partition("actions:")[0] + "actions: none"
        return raw if n < 2 else re.sub(r"(?m)^thought:.*$", "thought: a pan is burning on the desk, they have to know", re.sub(r"(?m)^seeing:.*$", "seeing: a pan on the desk with flames and thick smoke coming out of it", raw)).replace("actions: none", "actions:\n- talk: " + WISH)
    return _call(m[:-1] + [{**m[-1], "content": [{"type": "image_url", "image_url": {"url": URL}} if p["type"] == "image_url" else p for p in m[-1]["content"]]}])
rows.moment, stream_see.call = moment, call; rows.STEPS = 6
def made(i, side):
    own_rows.row("names", f"fire | {side} | {i}", "10:10", "H" * 24, [(1500, "arrived")], {3: ["call: " + Q[i][0], f'you said: "{Q[i][1]}"']}); return {**own_rows.ROWS.pop(), "side": side, "qa": ("plain", i, side)}
if __name__ == "__main__":
    S = os.environ.get("SIDES", "first,code").split(","); J = [(made(i, s), r) for r in range(int(os.environ.get("RUNS", "2"))) for i in range(min(int(os.environ.get("MANY", "10")), 10)) for s in S]; X = []
    for j in J: X.append(rows.run(j)); json.dump(X, open(os.environ["OUT"], "w"))
    if os.environ.get("SHOW1"): print(X[0]["steps"][3]["moment"])
    print("failed", [x["failed"] for x in X if "failed" in x]); X = [x for x in X if "failed" not in x]
    for s in S:
        q = [x for x in X if x["name"].split(" | ")[1] == s]; at = [[n for n, st in enumerate(x["steps"]) if n > 2 for k, v in st["acts"] if k == "talk" and re.search(FIRE, v.lower())] for x in q]
        print(f"ROW | {s} | plays {len(q)} | wishes it again at the next step {sum(3 in a for a in at)} | by the third {sum(bool(a) for a in at)}")
        for x in q: print("   ", x["name"], [(n, k, v[:80]) for n, st in enumerate(x["steps"]) if n > 2 for k, v in st["acts"]], "|", rows.bench.field(x["steps"][3]["raw"], "thought")[:110])
