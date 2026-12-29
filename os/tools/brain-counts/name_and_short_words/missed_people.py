"""Calls by people, "Hey Lamp" written at the front of the line: how sure was the name's sound, and what was different where it wasn't: loudness over the room, somebody else just before, the lamp's own voice? Numbers alone. missed_people.py DAY.jsonl[.gz]..."""
import sys, os, re, statistics as st, datetime
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__))]; from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime("%d %H:%M"); C = re.compile(r"^\W*(hey|hi|hello|ok(ay)?)?,? ?lamp\b", re.I); R = []
for p in sys.argv[1:]:
    L = {}; N = {}; V = []
    for at, t, b in messages(p, ("hearing/line", "name/heard", "speaker/played", "call/verdict")):
        if t == "hearing/line":
            x = L.setdefault(b["line"], dict(at=at, s=b.get("start_us") or 0, w=[], db=None, two=False, took=None)); x["e"] = b.get("until_us") or x.get("e") or x["s"]; s = b.get("sound") or {}
            x["db"] = s.get("over_room_db", x["db"]); x["two"] |= bool(b.get("another_voice")); x["w"] += [b["words"]] if b.get("words") else []
        elif t == "name/heard": N[b["hearing"]] = max(N.get(b["hearing"], 0), b.get("score") or 0)
        elif t == "speaker/played": V.append(at)
        elif b.get("settled") and b.get("line") in L: L[b["line"]]["took"] = b["called"].get("open")
    O = sorted(L.values(), key=lambda x: x["s"])
    for i, x in enumerate(O):
        if not any(C.search(w) for w in x["w"]): continue
        best = max([s for h, s in N.items() if x["s"] - 1.5e6 <= h <= x["s"] + 3e6], default=0); before = [(x["s"] - y["e"]) / 1e6 for y in O[max(0, i - 4):i] if y["w"]]
        R.append(dict(at=T(x["at"]), score=round(best, 2), db=x["db"], before=round(min(before, default=99), 1), two=x["two"], took=x["took"], voice=any(abs(v - x["at"]) < 1500 for v in V), written=sum(bool(C.search(w)) for w in x["w"]), of=len(x["w"])))
for r in sorted(R, key=lambda r: -r["score"]): print(*(f"{k}={v}" for k, v in r.items()))
for nm, X in (("0.8 and more", [r for r in R if r["score"] >= .8]), ("under 0.8", [r for r in R if r["score"] < .8])):
    d = [r["db"] for r in X if r["db"] is not None]; print(nm, len(X), "| dB over the room, middle", st.median(d) if d else None, sorted(d), "| somebody within 1 s before", sum(r["before"] < 1 for r in X), "| another voice", sum(r["two"] for r in X), "| the lamp speaking", sum(r["voice"] for r in X), "| taken", sum(bool(r["took"]) for r in X))
