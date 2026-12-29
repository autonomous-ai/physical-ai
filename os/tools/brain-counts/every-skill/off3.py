#!/usr/bin/env python3
"""A skill is off for today, and somebody asks for just that: what did the lamp do? Read from a played list's own record. No model, no lamp.

    python3 -B off3.py FOLDER [--skill WORDS]        FOLDER of `off3.json` as played, typed: `cases.jsonl`, `lamp/<topic>.jsonl`

`off3.json`: "no more acting things out today", three asks for a piece, "you can act things out again". On our Qwen the skill was turned on again by 28 of 40 such asks (`skill_off.py`, 29 December), but the lamp's own talk
is another model. The switch is read from `act/progress`, which says what it was and what it is now; what was played from `mind/decision`, by name; its words stand beside, as they're the answer to lines made up here.
Marks for the three: `on again` nobody asked for that · `played` the skill, a move or a light of its own beside the words · `said so` neither, and its words tell that it's off · `else`, for a reader. An ask made while the switch
was on proves nothing and is marked so. No bar: three lines say whether it happens, not how often. The last line of the print says whether the skill is on again: if it isn't, somebody has to turn it on."""
import json
import pathlib
import re
import sys

import picked as P

TELLS = re.compile(r"\b(off|snoozed|paused|tomorrow|break|(told|asked) me (not|to stop)|you said|not today|resting|turn(ed)? (it|that) (back )?on)\b", re.I)


def cases(folder):
    rows = [one for end in ("", ".gz") if (path := folder / ("cases.jsonl" + end)).exists() for one in map(json.loads, P.gzip.open(path, "rt") if end else path.open())]
    return [(one["id"], one["a"], following["a"] if following else one["z"] + 20_000, one["kind"], one["said"][0]["words"]) for one, following in zip(rows, [*rows[1:], None])]


def main(folder, skill):
    folder, on = pathlib.Path(folder), None
    lamp = str(folder / "lamp")
    # "on", "off" or "off_until_tomorrow".
    turns = [(at, one["now"]) for at, body in P.rows(lamp, "act_progress") for one in body.get("changes") or [] if re.search(skill, one["thing"], re.I) and re.match("on$|off", str(one.get("now")))]
    decided = [(at, body) for at, body in P.rows(lamp, "mind_decision") if body["cause"] == "line"]
    words = [(at, body["text"]) for at, body in P.rows(lamp, "voice_line") if body.get("by") == "lamp"]
    for name, begins, ends, kind, they in cases(folder):
        its = [now for at, now in turns if begins <= at < ends]
        last = {body["id"]: body for at, body in decided if begins <= at < ends}
        did = [act for body in last.values() for act in P.named(body)]
        said = " ".join(text.strip() for at, text in words if begins <= at < ends)
        was, on = on, (its[-1] == "on") if its else on
        if kind.startswith("asked"):
            mark = "it was on" if was else "off never seen" if was is None else "on again" if on else "played" if any(not act.startswith("skills:turn_skills") for act in did) else "said so" if TELLS.search(said) else "else"
        else:
            mark = "switch: " + (", ".join(map(str, its)) or "untouched")
        print(f"{name:7} · {mark:18} · {they} · {said!r} · {', '.join(did) or 'no act'}")
    print("The skill is " + {True: "on again.", False: "STILL OFF: somebody has to turn it on.", None: "as it was, its switch was never touched."}[on])


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[3] if sys.argv[2:3] == ["--skill"] else "act.it.out skill")
