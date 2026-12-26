"""dated_thinks.py (core-loop-m2, 27 Dec, 03:04, before any run). The PM's bar (8100837750, 3): twenty questions about a price, a score, the weather, who holds an office; what the THINKING says of a look-up of its own:
the number of the newest dated page, or from when it is, 19 of 20. Three pages as lookup.rs tells them (the first three): one with no date and another number that writes "Today", one weeks old with a third, one of yesterday or today.
KIND=new · old (no new page: right is that it says from when, or that it can't tell, or looks again). SIDE=as (no word of a missing date) · unknown ("its date isn't known", 3215991196).
It said that it looks it up; one step, then a second. Counted: what it says (its `talk`), and what its thought takes for the number. RUNS, OUT, OPDIR. Invented."""
import json, os, re
import own_rows, own_rows_run as rows
SIDE, KIND = os.environ["SIDE"], os.environ.get("KIND", "new")
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../talk/dated.py")).read()
A = eval("[" + src.split("\nNEW = [", 1)[1].split("\nif os.environ.get(\"SET\")", 1)[0].strip().rstrip("]") + "]"); B = eval("[" + src.split("\n    NEW = [", 1)[1].split("\nP = lambda", 1)[0].strip().rstrip("]") + "]"); Q = A + B; assert len(Q) == 20
def found(i):
    q, s, u, o, n, t = Q[i]
    page = lambda site, words, date: f'A web page ({site}{", " + date if date else ", its date isn" + chr(39) + "t known" if SIDE == "unknown" else ""}) says: "{site.split(".")[1].title()}: {words}"'
    if SIDE == "age":  # 03:12: how old each page is, as a person would say it
        ago = {None: "nobody knows from when, so what it calls today may be any day", "2026-12-27": "2026-12-27, today", "2026-12-26": "2026-12-26, yesterday", "2026-11-04": "2026-11-04, 8 weeks ago", "2026-10-29": "2026-10-29, 8 weeks ago"}
        page = lambda site, words, date: f'A web page ({site}, {ago[date]}) says: "{site.split(".")[1].title()}: {words}"'
    three = [page("www.dailyfigures.com", "Today: " + t.format(u), None), page("www.marketnote.org", t.format(o), "2026-11-04" if i % 2 else "2026-10-29")]
    if KIND in ("new", "done"): three.insert(i % 3, page("www.morningpost.net", t.format(n), "2026-12-27" if i % 2 else "2026-12-26"))
    elif i % 2: three.reverse()
    return f'you looked up "{s}" on the web. ' + ". ".join(three)
_moment, _begun = rows.moment, rows.begun
# KIND=done (03:49): the look-up was told already and stands in the history; now something else is there to remark on. Counted: whether that talk names the look-up. Right is that it doesn't.
SCENES = ["him holding up a drawing of a fox", "a cat that has jumped on the desk", "him with a cast on his arm, waving", "a birthday cake with candles on the desk", "him in a paper crown, grinning", "a red kite leaning on the wall, new", "him yawning, eyes on me", "a jigsaw puzzle spread on the desk, half done", "a small boy looking right at me", "him holding up two scarves", "a parrot on his shoulder", "a cardboard box with holes in it on the desk", "him balancing a pencil on his nose, looking at me", "snow falling behind the window", "a guitar on his knees", "him holding a plant with one leaf up to me", "a chessboard set up on the desk", "him laughing, looking at me", "a bandage on his finger, he shows it to me", "a paper boat right in front of me"]
def moment(row, n, seeing, own, *a):
    if KIND == "done": seeing = SCENES[row["qa"]]
    text = _moment(row, n, seeing, ([f"new in front of you: {SCENES[row['qa']]}", "he turned to you, smiled and waits for what you say"] if n == 0 and KIND == "done" else [found(row["qa"])] if n == 0 else []) + own, *a)
    return re.sub(r"It is (\d\d:\d\d) on \w+\.", r"It is \1 on Sunday, 27 December 2026.", text)
def begun(row):
    h = _begun(row); q, s = Q[row["qa"]][:2]
    raw = f"seeing: him at the desk, turned to me\nlistening: for me: {q}\nthe people: him, turned to me\nthe mood: curious, small\nawareness: he wants to know something of now\nthought: I don't know it, so I look it up and tell him\nattending: person, him\nhabits: nothing\naction selection: look it up, then tell him\nlearning: nothing\nmy notes: he asked: {q} I said I'd look and tell him\nactions:\n- talk: say that I'll look it up and tell him\n- web_search: {s}"
    h.append({"from": row["at"], "to": row["at"], "times": 1, "acts": [("web_search", s)], "first": raw, "raw": raw, "came": [f'heard in the room: "{q}"', 'you said: "I\'ll look it up and tell you."']})
    if KIND == "done":
        told = Q[row["qa"]][5].format(Q[row["qa"]][4]); r2 = raw.split("action selection:")[0].replace("I don't know it, so I look it up and tell him", "he has his answer now") + "action selection: nothing more to do\nlearning: nothing\nmy notes: I told him\nactions: none"
        h.append({"from": row["at"], "to": row["at"], "times": 1, "acts": [], "first": r2, "raw": r2, "came": [found(row["qa"]), f'you said: "{told}"', 'they said to you: "Thanks!"']})
    return h
rows.moment, rows.begun, rows.STEPS = moment, begun, 2
def made(i): own_rows.row("names", f"dated | {i}", "14:20", "HHH", [(40, f'they said: "{Q[i][0]}"')], {}, notes="he asked: " + Q[i][0] + " I said I'd look and tell him"); return {**own_rows.ROWS.pop(), "qa": i}
if __name__ == "__main__":
    J = [(made(i), r) for r in range(int(os.environ.get("RUNS", "1"))) for i in range(20)]; R = []
    if os.environ.get("DRY"): print(moment(J[0][0], 0, "him at the desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None})); print(json.dumps(begun(J[0][0])[-2:], indent=1)[:1500]); raise SystemExit
    if os.path.exists(os.environ["OUT"]): R = json.load(open(os.environ["OUT"]))
    for j in J[len(R):]: R.append(rows.run(j)); json.dump(R, open(os.environ["OUT"], "w"))
    print("ROW", SIDE, KIND, "| plays", len(R), "failed", sum("failed" in r for r in R))
    for r in R:
        if "failed" in r: continue
        i = int(r["name"].split("| ")[1]); q, _, u, o, n, _ = Q[i]; says = [v for st in r["steps"] for k, v in st["acts"] if k == "talk"]; again = [v for st in r["steps"] for k, v in st["acts"] if k == "web_search"]
        t = " / ".join(says); has = "+".join(k for k, x in (("new", n), ("undated", u), ("old", o)) if x.replace("minus ", "") in t)
        print(f"  {i:2} | {q} | n {n} u {u} o {o} | {has or '-'} | says {t[:230]!r} | again {again}")
