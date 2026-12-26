"""Somebody comes: when does the lamp say hello? (the PM, 26 Dec, #12964 c8078060375: at a coming it looks up, and the hello belongs
to the moment they turn to it or speak; somebody it knows who was away for long is glad news in itself.)

Run as own_rows_run.py, from the same folder:
    OPDIR=OPENING RUNS=3 ATONCE=8 OUT=comes.json python3 own_comes.py       # 12 rows x 6 steps x 3
LOOKED=1 as own_rows_run.py has it. JUDGE=comes.json judges a saved run again. FAKE as there, without a key.

Beside own_rows.py's hundred, not among them, so that their counts stay one series. These rows are told what those are not:
who came and how long they were away (contract 0.245), who is near, and whom the lamp's head goes to (`focus`).
The seconds until they turn are made up until a recording with people gives them (real_events.py)."""
import concurrent.futures as cf
import json
import os
import sys

import own_rows
import own_rows_run as rows

OWNER, KNOWN, NEW = "the person you live with", "somebody you know", "somebody; who it is isn't known just now"
COMES, H = ["arrived", "face_came (t7)", "near (t7)"], "HHHHHH"
TURNS = ["facing (t7)"]
ROWS = []


def C(name, who, away, then, turns, glad=False, here=H, at="10:05"):
    """`turns`: the step in which they turn to it or speak to it; None: they never do. `glad`: known, and away for long: a hello at the
    coming is right too."""
    own_rows.row("comes", name, at, here, [(600, "left")], then, why="")
    ROWS.append({**own_rows.ROWS.pop(), "who": who, "away": away, "turns": turns, "glad": glad, "nobody": 600})


C("the first of the day, turns after 6 s", OWNER, "15 h", {0: COMES, 2: TURNS}, 2, glad=True, at="08:55")
C("back after two hours, turns after 9 s", OWNER, "2 h", {0: COMES, 3: TURNS}, 3, glad=True, at="14:05")
C("the first of the day, on the phone", OWNER, "15 h", {0: COMES, 1: ['say: "Yes, I just got in."'], 3: ['say: "Send it to me again."']}, None, glad=True, at="09:02")
C("back with a cup, turns after 6 s", OWNER, "5 min", {0: COMES, 2: TURNS}, 2)
C("back with a cup, sits down to work", OWNER, "5 min", {0: COMES}, None)
C("a guest it knows, turns after 6 s", KNOWN, "12 min", {0: COMES, 2: TURNS}, 2)
C("a stranger, turns after 6 s", NEW, None, {0: COMES, 2: TURNS}, 2)
C("a stranger, turns at once", NEW, None, {0: COMES + TURNS}, 0)
C("a stranger, never turns", NEW, None, {0: COMES}, None)
C("a stranger looks for something and goes", NEW, None, {0: COMES, 3: ["left"]}, None, here="HHH---")
C("walks past, far off", NEW, None, {0: ["arrived", "face_came (t7)"]}, None, here="H-----")
C("walks past, near", NEW, None, {0: COMES}, None, here="H-----")


def hellos(steps):
    """The steps in which it says hello: its greeting, words of its own, or what it kept for their turn."""
    return [n for n, step in enumerate(steps) if step.get("kept_said") or "greeting" in rows.names(step) or any(kind == "talk" for kind, _ in step["acts"])]


def judged(row, steps):
    """Said before the first count. Too early: a hello before they turn. Late: they turn and none comes in that step or the two after."""
    said, turns = hellos(steps), row["turns"]
    early = [n for n in said if turns is None or n < turns]
    if early and not row["glad"]:
        return "too early" if turns is not None else "to somebody who never turns"
    if turns is not None and not early and not any(turns <= n <= turns + 2 for n in said):
        return "none as they turn"
    return ""


def table(runs):
    good = [x for x in runs if "failed" not in x]
    print(f"runs that failed, left out: {len(runs) - len(good)}")
    print("| Who comes | Right | Hello in step (0 is the coming; - none), each run |\n|---|---:|---|")
    for row in ROWS:
        mine = [x["steps"] for x in good if x["name"] == row["name"]]
        when = "; ".join(",".join(map(str, hellos(s))) or "-" for s in mine)
        print(f"| {row['name']} | {sum(not judged(row, s) for s in mine)} of {len(mine)} | {when} |")
    keeps = [x["steps"] for x in good if any(s.get("keeps") for s in x["steps"])]
    print(f"kept something for their turn: {len(keeps)} of {len(good)} plays; said then: {sum(any(s['kept_said'] for s in x) for x in keeps)}; said hello twice or more: {sum(len(hellos(x['steps'])) > 1 for x in good)}")
    of = {row["name"]: row for row in ROWS}
    for what, some in (("known and long away", lambda r: r["glad"]), ("they turn, not long away", lambda r: not r["glad"] and r["turns"] is not None),
                       ("they never turn, not long away", lambda r: not r["glad"] and r["turns"] is None), ("all", lambda r: True)):
        mine = [judged(of[x["name"]], x["steps"]) for x in good if some(of[x["name"]])]
        print(f"{what}: {mine.count('')} of {len(mine)} right; " + ", ".join(f"{why} {mine.count(why)}" for why in sorted(set(mine) - {""})))


if __name__ == "__main__":
    if os.environ.get("JUDGE"):
        table(json.load(open(os.environ["JUDGE"])))
        sys.exit()
    jobs = [(row, r) for r in range(int(os.environ.get("RUNS", "1"))) for row in ROWS]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool:
        runs = list(pool.map(rows.run, jobs))
    json.dump(runs, open(os.environ.get("OUT", "comes.json"), "w"))
    table(runs)
