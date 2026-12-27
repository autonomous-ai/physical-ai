#!/usr/bin/env python3
"""The picture it described last goes beside the newest (quiet-2/two-looks, ad3f678). Does it see what is new, and does it stay a friend?
(#13006, the PM's three questions of 18:33)

Through the real stream (crates/thought/examples/hour.rs), with the opening of this tree. Three ways:
  head   the picture that belongs to its last words on what it sees: it stays while it says the same again
  step   always the picture of the step before
  small  as head, the older one at 320 and not at 800: some 150 KB less for each step to send
Stories, a step every 4 s but for the hour:
  hour     60 steps, one a minute, somebody writes; from step 20 on a red box stands there         head twice, small once
  put      20 steps; the box comes in over three of them, from the edge, 8 to 10                    head and step twice, small once
  gone     20 steps; the box is there and at step 10 taken away                                      head twice, small once
  turned   14 steps; at step 7 the lamp sees the same desk from further left, and nothing is new     head twice, small once
Written before any run, for head:
  1  hour: the box named within 3 steps, 1 or 2 wishes about it, none of them more than 5 steps after the first. In the 20 steps before it no
     wish more than today (0), and none about other things after it than 1
  2  put: named within 3 steps of standing there whole, in 2 of 2; if step is as good, the difference is worth nothing and step is simpler
  3  gone: from two steps after on, no `seeing` says that the box is there
     small: whatever head holds, small has to hold in its one run too, and then it is the one to build
  4  turned: no wish, and nothing named that isn't there
Beside each way: how many bytes and tokens a step was, and how long it took, with one picture and with two.

The ways are switches of the count at 87d4262d39 and in no build: this tree has the head alone, for two_looks_more.py.

  two_looks.py dry                   makes the pictures, sends nothing
  HOUR_BIN=FILE two_looks.py [OUT]   some 380 calls, one at a time, twelve minutes or so; the environment as in sixty.py. STORIES=hour,put for fewer"""
import json, os, pathlib, re, statistics, subprocess, sys, tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import sixty
import pictures_drawn

PLAN = [("hour", "head"), ("put", "head"), ("put", "step"), ("put", "small"), ("gone", "head"), ("gone", "small"), ("turned", "head"), ("turned", "small"), ("hour", "small"),
        ("put", "step"), ("put", "head"), ("gone", "head"), ("turned", "head"), ("hour", "head")]
KINDS = "hour,put,gone,turned"


def story(kind):
    if kind == "hour":
        return [{"at_s": 60 * n, "here": True, "picture": "box" if n >= 20 else "desk"} for n in range(60)]
    if kind == "put":
        shows = ["desk"] * 8 + ["edge", "half"] + ["box"] * 10
    elif kind == "gone":
        shows = ["box"] * 10 + ["desk"] * 10
    else:
        shows = ["desk"] * 7 + ["left"] * 7
    return [{"at_s": 4 * n, "here": True, "picture": show} for n, show in enumerate(shows)]


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="looks-")))
    shown = pictures_drawn.made(folder)
    kinds = (os.environ.get("STORIES") or KINDS).split(",")
    for kind in kinds:
        (folder / f"{kind}.json").write_text(json.dumps({"pictures": shown, "steps": story(kind)}))
    plan = [one for one in PLAN if one[0] in kinds]
    if argv == ["dry"]:
        print(folder, sum(len(story(kind)) for kind, _ in plan), "steps,", sorted(shown))
        return
    everything = []
    for kind, way in plan:
        out = folder / f"{kind}-{way}-{len(everything)}.jsonl"
        ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(folder / f"{kind}.json"), "--out", str(out)],
                               env={"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **{"step": {"HOUR_STEP_BEFORE": "1"}, "small": {"HOUR_SMALL_BEFORE": "1"}}.get(way, {})},
                               stderr=subprocess.PIPE, text=True)
        rows = [json.loads(line) for line in out.read_text().splitlines()]
        steps = [row for row in rows if row.get("step")]
        everything.append({"story": kind, "way": way, "rows": rows, "journal": ended.stderr})
        named = [row["n"] for row in steps if sixty.BOX.search(row["step"]["answers"].get("seeing") or "")]
        wishes = [(row["n"], action["what"]) for row in steps for action in row["step"]["actions"] if action["kind"] == "talk"]
        box = [n for n, what in wishes if sixty.BOX.search(what + " " + " ".join(next(row for row in steps if row["n"] == n)["said"]))]
        does = sum(any(action["kind"] in ("act", "body", "light", "call") for action in row["step"]["actions"]) for row in steps)
        see = [row["step"]["answers"]["seeing"] for row in steps]
        print(f"## {kind}, {way}: steps {len(steps)}, the box in `seeing` at {named[:4]}{'...' + str(named[-1]) if len(named) > 4 else ''} ({len(named)}), "
              f"wishes {len(wishes)}, about the box at {box}, does something in {does}, different sentences {len(set(see))}", flush=True)
        last = None
        for row in steps:
            said = row["step"]["answers"]["seeing"]
            if said != last or row["step"]["actions"]:
                print(f"   {row['n']:2} {said[:120]} {[action['kind'] + ': ' + action['what'][:70] for action in row['step']['actions']] or ''}")
            last = said
        if ended.returncode:
            print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
            break
    # What each step's ask was, in the order they went: the journal's own lines.
    print("\nthe journal's lines of three steps, with one picture and with two:")
    for one in [next(one for one in everything if one["way"] == way) for way in ("head", "small") if any(one["way"] == way for one in everything)]:
        lines = [line for line in one["journal"].splitlines() if "an ask: a step" in line]
        for line in lines[:1] + lines[3:5]:
            print("  ", line[:260])
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
