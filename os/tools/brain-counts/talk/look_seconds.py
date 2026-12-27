#!/usr/bin/env python3
"""look_seconds.py LIST.json (Look-up, 28 Dec). Where the seconds of a look-up go, message by message, from the PM's list of cases (`id`, `said` with
`to_s`, `events` as [seconds, topic, payload]). Prints times and counts alone: no words, no names, no ids but the case's.
ended    from the end of the question until the line counts as ended        call     until the talk has decided, and calls the search
begins   until "let me look" sounds                                         look     how long it sounds
silent   from its end to the first sound of what was found                  all      from the end of the question to that sound
web      what the search itself took                                        early    how long before the end of "let me look" the pages were there
between  finished lines with words from anybody, after the question and before what was found (Reviewer 4's column: such a case says nothing of the build)
Bar (the PM, 28 Dec): `silent` at most 0.5 s in the middle, `all` about 4.5, over the cases with nothing between."""
import json, statistics as st, sys
KEYS = ("ended", "call", "begins", "look", "silent", "all", "web", "early"); rows = []
for case in json.load(open(sys.argv[1])):
    asked = case["said"][-1]["to_s"]; E = [e for e in case["events"] if e[0] >= asked - 0.5]
    of = lambda want: next(((at, p) for at, t, p in E if want(at, t, p)), (None, {}))
    final, line = of(lambda at, t, p: t == "hearing/line" and p.get("final") and at > asked - 0.3); line = line.get("line")
    decided, d = of(lambda at, t, p: t == "mind/decision" and p.get("cause_id") == line)
    speech = lambda state: of(lambda at, t, p: t == "act/progress" and p.get("kind") == "speech" and p["status"] in state and p.get("cause") == d.get("id", "-"))[0]
    begun, over = speech(("started",)), speech(("done", "stopped", "failed"))
    came, web = of(lambda at, t, p: t == "search/ask/done" and str(p.get("unit")).startswith("pai-mind") and final and at > final)
    told = of(lambda at, t, p: t == "act/progress" and str(p.get("id")).startswith("found-") and p["status"] == "started")[0]
    between = sum(t == "hearing/line" and bool(p.get("final")) and bool(p.get("words")) and p["line"] != line and at < (told or 0) for at, t, p in E)
    less = lambda a, b: None if a is None or b is None else round(a - b, 2)
    rows.append(dict(id=case["id"], ended=less(final, asked), call=less(decided, final), begins=less(begun, decided), look=less(over, begun), silent=less(told, over), all=less(told, asked), web=round(web["elapsed_us"] / 1e6, 2) if web else None, early=less(over, came), between=between))
show = lambda v: "   -" if v is None else f"{v:4.1f}"
print("case".ljust(10), *(k.rjust(7) for k in KEYS), "between")
for r in rows: print(r["id"].ljust(10), *(show(r[k]).rjust(7) for k in KEYS), r["between"])
for name, some in (("nothing between", [r for r in rows if r["all"] is not None and not r["between"]]), ("all told", [r for r in rows if r["all"] is not None])):
    if some: print(f"ROW | {name} | {len(some)} of {len(rows)} | " + ", ".join(f"{k} {st.median(v):.2f} (mean {st.mean(v):.2f})" for k in KEYS if (v := [r[k] for r in some if r[k] is not None])))
