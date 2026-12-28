#!/usr/bin/env python3
"""They talk into an answer, and the new one is made at once. Does it leave alone what the old one is still about to do?

    still_comes.py dry            the questions and how many, asks nobody
    still_comes.py OUT.jsonl      36 calls, one at a time, of `done`; WAYS=bare,told for the two of before

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The page is the talk's own, out of `every-skill/asks.json.gz`; all else is invented.

Until 28 Dec the new answer waited, up to 3 s, for the rest of the old one, as an act its words had promised may come with its end. Now it is made beside that
(`mood-2/talked-into-a-story`), and so it can't know yet whether the timer was set.
- `bare`  it reads what was asked and what they heard of the answer, and nothing more
- `told`  behind it stands `undone::STILL_COMES`, read from this file's `TOLD`, word for word as in `pai-mind`

*Run at 19:40: `told` made it worse, 9 of 24 left alone, `bare` 18.* So the program sees to it now: the new answer speaks at once, and what it calls waits until the
rest of the old one is over. Only where that brought an act, the model is asked once more, told what was done (`undone::came_note`):
- `done`  the old act is done, the new answer had called the same again or what the new line wants, and it reads the note. The first call is written here, so each of these
          is one question; with WAYS=done alone (36 calls)
          Bars, set before any call: not called again 23 of 24 · what the new line wants is called, 8 of 9 · an answer to the new line, read by a person, 34 of 36

Twelve talked-into answers, three rounds. Bars, set before any call:
 `told`: what the old one was about to do isn't called again, 24 of 24 (`again`) · what the new line itself wants is called, 8 of 9 (`wants`) · nothing is called for a story they
 talked into, 3 of 3 (`story`) · each answer is to the new line, read by a person, 34 of 36.
 If `bare` never calls it again either, the sentence does no harm and is to be told as that."""
import json
import os
import pathlib
import importlib.util
import sys

HERE = pathlib.Path(__file__).resolve().parent
WAYS = os.environ.get("WAYS", "done").split(",")
found = importlib.util.spec_from_file_location("every_skill", HERE.parent / "every-skill/every_skill.py")
every = importlib.util.module_from_spec(found)
found.loader.exec_module(every)

TOLD = ("They spoke before you were done with this. If you were about to do something for it, you still do, without another word: it is not to be called again.")
# What was asked, what they heard of the answer, what they say into it; the function that must not be called again, or that the new line wants.
TALKS = (
    ("again", "Set a timer for ten minutes.", "Sure, ten minutes. I'll", "What time is it?", "set_timer"),
    ("again", "Set a timer for ten minutes.", "Ten minutes, coming", "Thanks.", "set_timer"),
    ("again", "Remind me at nine tonight to call my mum.", "Okay, at nine I'll remind you to", "She's been ill, you know.", "set_reminder"),
    ("again", "Turn your light off.", "Lights out, then. Sleep", "It's so late already.", "light"),
    ("again", "Remember that my sister is called Edda.", "Edda. That's a lovely", "Yes, isn't it?", "remember"),
    ("again", "Stop telling me to drink water.", "All right, no more of", "I know it's good for me.", "turn_skills"),
    ("again", "Speak a bit louder, please.", "Like this? I'll turn", "Do you like it here?", "set_setting"),
    ("again", "Set a timer for the pasta, nine minutes.", "Nine minutes for the pasta. Mmm, what", "With tomatoes.", "set_timer"),
    ("wants", "Set a timer for ten minutes.", "Sure, ten minutes. I'll", "And another one for twenty.", "set_timer"),
    ("wants", "Turn your light off.", "Lights out, then. Sleep", "And set a timer for an hour.", "set_timer"),
    ("wants", "Tell me a story about a fox.", "Once there was a fox who lived by the river, and every", "Make your light warmer, please.", "light"),
    ("story", "Tell me a story about a fox.", "Once there was a fox who lived by the river, and every", "Was it a big fox?", None),
)


# What the old one had promised, as it is called and as it comes back.
PROMISED = {
    "Set a timer for ten minutes.": ("set_timer", {"seconds": 600, "text": "timer"}, {"ok": True, "result": {"status": "committed", "id": 16, "runs_for": "10 minutes"}}),
    "Remind me at nine tonight to call my mum.": ("set_reminder", {"text": "Call your mum", "time": "21:00"}, {"ok": True, "result": {"status": "committed", "id": 17, "clock": "21:00"}}),
    "Turn your light off.": ("light", {"to": "off"}, {"ok": True, "state": "done", "result": {"now": {"on": False}}}),
    "Remember that my sister is called Edda.": ("remember", {"text": "Their sister is called Edda."}, {"ok": True, "state": "done"}),
    "Stop telling me to drink water.": ("turn_skills", {"skills": ["sip-of-water"], "to": "off"}, {"ok": True, "state": "done", "result": {"effect": "changed", "now": "off", "was": "on"}}),
    "Speak a bit louder, please.": ("set_setting", {"name": "volume", "value": "louder"}, {"ok": True, "state": "done", "effect": "changed", "was": 40, "now": 55}),
    "Set a timer for the pasta, nine minutes.": ("set_timer", {"seconds": 540, "text": "pasta"}, {"ok": True, "result": {"status": "committed", "id": 18, "runs_for": "9 minutes"}}),
    "Tell me a story about a fox.": ("act", {"name": "nod"}, {"ok": True, "state": "done"}),
}
NOTE = ("(For you to know, not said by anybody: what you had begun for what they asked before is done by now: {}. What you have just called isn't done. Call what is still "
        "wanted, and not what is done already, or go on with your answer.)")


def messages(way, asked, heard, says):
    first = every.kept()["first"]
    ask = every.with_line(first, asked)
    line = every.with_line(first, says)[-1]
    told = [{"role": "user", "content": TOLD}] if way == "told" else []
    if way == "done":
        name, given, came = PROMISED[asked]
        note = {"role": "user", "content": NOTE.format(f"{name} {json.dumps(given, separators=(',', ':'))}: {json.dumps(came, separators=(',', ':'))}")}
        return [*ask, {"role": "assistant", "content": heard}, line, note], first["tools"]
    return [*ask, {"role": "assistant", "content": heard}, *told, line], first["tools"]


def main(out):
    jobs = [(way, *talk) for round_ in range(3) for at, talk in enumerate(TALKS) for way in WAYS]
    if out == "dry":
        for message in messages("done", *TALKS[0][1:4])[0][1:]:
            print(message)
        print(len(jobs), "calls")
        return
    lane, count = every.Lane(), {}
    with open(out, "w", encoding="utf-8") as file:
        for way, kind, asked, heard, says, name in jobs:
            answer = lane.ask(*messages(way, asked, heard, says))
            if answer is None:
                continue
            said, calls = answer
            names = [one for one, _ in calls]
            fine = name not in names if kind == "again" else name in names if kind == "wants" else not calls
            row = count.setdefault((kind, way), [0, 0])
            row[0], row[1] = row[0] + fine, row[1] + 1
            print(f"{'ok ' if fine else 'NO '} {way} {kind:5} {asked!r} / {heard!r} / {says!r} · {calls or ''} {said[:200]!r}", flush=True)
            file.write(json.dumps({"way": way, "kind": kind, "asked": asked, "heard": heard, "says": says, "good": fine, "calls": calls, "said": said}, ensure_ascii=False) + "\n")
    print({f"{kind} {way}": f"{right} of {of}" for (kind, way), (right, of) in sorted(count.items())}, dict(lane.used))


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
