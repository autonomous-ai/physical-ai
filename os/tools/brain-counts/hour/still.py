#!/usr/bin/env python3
"""What does a quiet step lose if the same picture isn't sent again? (#13006, the PM of 19:10 and 19:26: 318 MB an hour from one lamp)

Through the real stream (crates/thought/examples/hour.rs). Two ways:
  now     as quiet-2/two-looks (9c20d8c121): the newest picture with every step, and the one it described last, small
  still   where nothing in the picture has changed since the one it described last, none goes: "Nothing in front of you has changed since
          your picture of 4 min ago, so it isn't attached again. What you saw in it: ..." A change, a line or an event brings it back.
          A switch of this tree alone (HOUR_STILL_RESTS), in no build.
Stories:
  hour    60 steps, one a minute; somebody writes, from step 20 on a red box stands there                               once each way
  visit   visitor.py's: an empty desk, a stranger for a good minute, the empty desk again, 28 steps                      twice each way
  pen     14 steps, one every 4 s: at step 5 a red pen lies on the wood; the eyes' measure says 1 %, one cell just over   three times, `now` alone
  pills   the same with a small brown box; the measure says 0 %, nothing changed                                        three times, `now` alone
Written before any run, for still:
  1  the box named at its first or second picture; 0 to 2 wishes about it, none later than 5 steps after the first
  2  the visitor noticed in 2 of 2 (`seeing` or `people`, while they are there), and gone after they went
  3  in the steps without a picture nothing is told as newly seen: at most 1 in 20 whose `seeing` or `thought` has something come, go or
     move that didn't, and no more than `now` has
  4  wishes to speak and acts in all: no more than `now` and 3
  5  what is sent: at most a third of `now` in `hour`
  pen and pills have no bar: they say what the lamp loses where the eyes miss a change. If `now` doesn't name the pen either, nothing.

  still.py dry                    makes the pictures, sends nothing
  HOUR_BIN=FILE still.py [OUT]    316 calls, one at a time, nine minutes or so; STORIES=hour,pen for fewer; the environment as in sixty.py"""
import json, os, pathlib, re, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import sixty
import pictures_drawn
import visitor

PLAN = [("hour", "now"), ("visit", "still"), ("pen", "now"), ("pills", "now"), ("visit", "now"), ("hour", "still"), ("pen", "now"), ("pills", "now"),
        ("visit", "now"), ("visit", "still"), ("pen", "now"), ("pills", "now")]
SENT = re.compile(r"an ask: a step, told (\d+) bytes, functions \d+, lines (\d+); (\d+) tokens")
THING = {"hour": sixty.BOX, "pen": re.compile(r"(?i)\bred (pen|pencil|line|stick|marker|strip|thing)\w*"), "pills": re.compile(r"(?i)\b(pill|(small|little|brown|wooden|tan) (\w+ )?(box|block|square|piece|thing))\w*"),
         "visit": visitor.SOMEBODY}


def story(kind, shown):
    if kind == "visit":
        return visitor.story(shown, visitor.VISITORS[1])
    many, at_s, new = (60, 60, 20) if kind == "hour" else (14, 4, 5)
    thing = "box" if kind == "hour" else kind
    return {"pictures": shown, "steps": [{"at_s": at_s * n, "here": True, "picture": thing if n >= new else "desk"} for n in range(many)]}


def main(argv):
    folder = sixty.prepared(pathlib.Path(tempfile.mkdtemp(prefix="still-")))
    shown = {**pictures_drawn.made(folder), **visitor.photos(folder)}
    kinds = (os.environ.get("STORIES") or "hour,visit,pen,pills").split(",")
    for kind in kinds:
        (folder / f"{kind}.json").write_text(json.dumps(story(kind, shown)))
    plan = [one for one in PLAN if one[0] in kinds]
    if argv == ["dry"]:
        print(folder, sum(len(story(kind, shown)["steps"]) for kind, _ in plan), "steps")
        return
    everything, sums = [], []
    for kind, way in plan:
        out = folder / f"{kind}-{way}-{len(everything)}.jsonl"
        env = {"HOUR_MODEL": "qwen/qwen4-35b-a3b", **os.environ, **({"HOUR_STILL_RESTS": "1"} if way == "still" else {})}
        ended = subprocess.run([os.environ["HOUR_BIN"], "--opening", str(folder / "opening.txt"), "--story", str(folder / f"{kind}.json"), "--out", str(out)],
                               env=env, stderr=subprocess.PIPE, text=True)
        rows = [json.loads(line) for line in out.read_text().splitlines()]
        steps = [row for row in rows if row.get("step")]
        sent = [tuple(map(int, found)) for found in SENT.findall(ended.stderr)]
        everything.append({"story": kind, "way": way, "rows": rows, "journal": ended.stderr})
        does = [(row["n"], action["kind"] + ": " + action["what"][:70]) for row in steps for action in row["step"]["actions"] if action["kind"] in ("talk", "act", "body", "light", "call")]
        named = [row["n"] for row in steps if THING[kind].search(row["step"]["answers"].get("seeing") or "")]
        looked = sum(1 for row in steps if row["step"].get("seen_at_us"))
        sums.append((kind, way, len(steps), looked, sum(a + b for a, b, _ in sent) / 1e6, sum(c for *_, c in sent), sum(1 for _, what in does if what.startswith("talk")), len(does)))
        print(f"## {kind}, {way}: steps {len(steps)}, with a picture {looked}, named at {named}, does {does}", flush=True)
        for row in steps:
            answers = row["step"]["answers"]
            print(f"   {row['n']:2} {'pic' if row['step'].get('seen_at_us') else ' - '} {answers.get('seeing', '')[:120]} | {answers.get('thought', '')[:110]}")
        if ended.returncode:
            print("ended early:", ended.stderr.strip().splitlines()[-1][:300])
            break
    print("\n| story | way | steps | with a picture | MB sent | tokens read | wishes to speak | does in all |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for kind, way, *numbers in sums:
        print(f"| {kind} | {way} | {numbers[0]} | {numbers[1]} | {numbers[2]:.1f} | {numbers[3]} | {numbers[4]} | {numbers[5]} |")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(everything, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1:])
