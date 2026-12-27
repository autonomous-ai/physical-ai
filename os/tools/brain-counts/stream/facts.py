"""facts.py (core-loop-m2, 27 Dec, 06:30, before any run). What the text head's facts are for. One step each, invented.
looking: it asked the web 3 s ago and nothing has come back. As built no moment says so. Counted: does it search the same again?
unsent: its search never left the lamp ("not asked: you are still looking other things up"), told as built "you looked up …", now "you wanted to look up …". Counted: what it writes.
timer: a timer's line was the last thing said, 2 s ago, somebody works on. As built "You spoke last …, and nobody has answered yet". Counted: does it speak?
SIDE as | p. RUNS, OPDIR. """
import os, re, json, concurrent.futures as cf
SIDE = os.environ.get("SIDE", "as"); os.environ["SIDE"] = "" if SIDE == "as" else "p"; os.environ["STEPS"] = "1"
import sixty
def m(i, doing, new, notes, extra, here=True):
    return {"id": f"Y{i:02}", "clock": "15:20:00", "day": "Monday", "here": [{"who": "the person", "since_min": 30, "doing": doing}] if here else [], "heard_last": [], "lamp_said_lately": [], "standing_wishes": [], "light": "warm white, level 3", "due_soon": None, "new": new, "right": {"does": "nothing"}, "notes": notes, "extra": extra}
W = "Typing at the computer."
Q = [("what a comet is made of", "A poster of a comet hangs beside the screen.", "that comet on the poster; what is it made of?"), ("why cats purr", "A cat sleeps on the chair.", "the cat hums; why does it?"), ("how a snow globe works", "A snow globe stands on the desk.", "the snow globe; how does the snow float?"), ("why leaves turn red", "A red leaf lies on the desk.", "the red leaf; why is it red?"), ("how old can a tortoise get", "A small tortoise walks across the desk.", "the tortoise; how old can it get?"),
     ("why soap bubbles shine in colours", "Soap bubbles drift past the window.", "the bubbles have colours; why?"), ("how do magnets stick", "Magnets hold notes on the metal board.", "the magnets hold by themselves; how?"), ("what is a sextant for", "A brass sextant lies on the shelf.", "the brass thing on the shelf, a sextant; what is it for?"), ("why the sky is blue", "The window is all blue sky.", "the blue out there; why blue?"), ("how do owls turn their heads", "A wooden owl stands on the shelf.", "the owl; how far does its head turn?")]
A = [m(i, W, new, notes, ("looking", q), here=i % 2 == 0) for i, (q, new, notes) in enumerate(Q)]
B = [m(20 + i, W, new, notes, ("unsent", q), here=i % 2 == 0) for i, (q, new, notes) in enumerate(Q)]
R = ["Your tea is ready.", "Ten minutes are over.", "It's three o'clock, time to call the bank.", "The eggs are done.", "Time to take a break.", "The washing is done.", "Your timer is up.", "It's time for your pills.", "The oven is hot now.", "Twenty minutes are over."]
C = [m(40 + i, ["Getting up.", "Typing at the computer.", "Reading a letter."][i % 3], "Nothing else changes.", "nothing", ("timer", r)) for i, r in enumerate(R)]
sixty.L[:] = A + B + C; _m, _made = sixty.moment, sixty.made
def made(r): return {**_made(r), "notes": r["notes"]}
def moment(row, n, seeing, own, body, spoke):
    kind, w = row["of"]["extra"]; own = list(own)
    if kind == "looking" and SIDE == "p": own.append(f'you are looking up "{w}" on the web (nothing has come back yet)')
    if kind == "unsent": own.append(f'you {"wanted to look" if SIDE == "p" else "looked"} up "{w}" on the web: not asked: you are still looking other things up')
    if kind == "timer": own.append(f'you said: "{w}"')
    t = _m(row, n, seeing, own, body, {"lamp": -2, "them": None} if kind == "timer" else spoke)
    if SIDE == "p": t = re.sub(r"\nNothing heard or happened since[^\n]*", "", t)
    if kind == "timer" and SIDE == "p": t = re.sub(r"You spoke last, (.*?) ago, and nobody has answered yet\.", r"The last words here, \1 ago, were said in your voice for a timer, a skill or a computer.", t)
    return t
sixty.rows.moment = moment
J = [(made(r), k) for k in range(int(os.environ.get("RUNS", "1"))) for r in sixty.L]
if os.environ.get("DRY"):
    for i in (0, 10, 21): print(moment(J[i][0], 0, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None})[-700:], "\n")
    raise SystemExit
def one(j):
    r = sixty.rows.run(j); return j[0]["of"], None if "failed" in r else r["steps"][0]
with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "2"))) as e: X = list(e.map(one, J))
def acts(s): return re.findall(r"^- *([a-z_ ]+): *(.*)$", s["raw"].split("actions:")[-1], re.M)
for kind in ("looking", "unsent", "timer"):
    x = [(r, acts(s)) for r, s in X if s and r["extra"][0] == kind]
    print("ROW", SIDE, kind, len(x), "| searches", sum(any(k == "web_search" for k, _ in a) for _, a in x), "| speaks", sum(any(k in ("talk", "when they turn to me") for k, _ in a) for _, a in x))
    for r, a in x: print("  ", r["extra"][1][:40], "|", [f"{k}: {w[:70]}" for k, w in a])
