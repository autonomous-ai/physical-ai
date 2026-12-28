#!/usr/bin/env python3
"""What became of a wish with a stop word in it, said over the lamp's own voice: `python3 -B wishes.py FOLDER...` (a played `wishes.json`).

For each: did the talk end within 3 s of their last word, was the timer taken away before the next line was said, and in what the words reached the mind: a
line of the ears', one that the mind told itself (`word-...`, contract 0.550), or none. A case whose timer was never set, or whose story hadn't begun, says
nothing and isn't counted. Numbers alone, no words."""
import gzip, json, pathlib, sys

LOUD, SOON_MS = 0.03, 3_000

def rows(folder):
    at = pathlib.Path(folder) / "cases.jsonl"
    with at.open() if at.exists() else gzip.open(f"{at}.gz", "rt") as lines:
        for line in lines:
            if line.endswith("\n"): yield json.loads(line)

def done(case, what, since=0):
    return [event["at"] for event in case["events"] if event["t"] == "act/progress" and (event["b"] or {}).get("what") == what
            and event["b"].get("status") == "done" and event["at"] >= since]

def read(cases):
    out, timer = [], False
    for case in cases:
        kind = case["id"].split("-")[0]
        if kind == "set": timer = bool(done(case, "set_timer"))
        if kind != "wish": continue
        name, spoken = case["id"], case["said"][-1]
        if not timer or len(case["said"]) < 2 or not spoken.get("into"):
            out.append({"id": name, "counts": False}); continue
        begun, over = spoken["from"], spoken["to"]
        sounds = [event["at"] for event in case["events"] if event["t"] == "speaker/played" and (event["b"] or {}).get("level", 0) > LOUD]
        after = sorted(at for at in sounds if at >= over)
        # Silent for a second and more at any time within the 3 s: what it says of the timer comes behind that.
        points = [over, *after, float("inf")]
        ended = any(b - a >= 1_000 for a, b in zip(points, points[1:]) if a <= over + SOON_MS)
        lines = {event["b"]["line"] for event in case["events"] if event["t"] == "hearing/line" and event["b"].get("final") and event["b"].get("words") and event["at"] >= begun}
        gone = done(case, "cancel_reminder", begun)
        out.append({"id": name, "counts": True, "ended": ended, "gone_ms": gone[0] - over if gone else None,
                    "by": "the mind's" if any(line.startswith("word-") for line in lines) else "the ears'" if lines else "none"})
        timer = False
    return out

def table(all_):
    counted = [one for one in all_ if one["counts"]]
    many, both = len(counted), sum(one["ended"] and one["gone_ms"] is not None for one in counted)
    say = [f"| wishes into its voice | {many} of {len(all_)} count |", "|---|---:|", f"| the talk ended | {sum(one['ended'] for one in counted)} |",
           f"| the timer was taken away | {sum(one['gone_ms'] is not None for one in counted)} |", f"| **both** | **{both}** |"]
    for by in ("the ears'", "the mind's", "none"):
        its = [one for one in counted if one["by"] == by]
        say.append(f"| in a line of {by} | {len(its)}, timer away {sum(one['gone_ms'] is not None for one in its)} |" if by != "none"
                   else f"| in no line | {len(its)}, timer away {sum(one['gone_ms'] is not None for one in its)} |")
    return "\n".join(say) + "\n\n" + "\n".join(json.dumps(one) for one in all_)

if __name__ == "__main__": print(table([one for folder in sys.argv[1:] for one in read(rows(folder))]))
