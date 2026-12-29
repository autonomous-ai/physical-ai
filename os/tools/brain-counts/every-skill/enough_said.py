#!/usr/bin/env python3
"""They want no more of what a skill does, and the lamp has only said "Okay, I'll stop." Does the look back behind that turn the skill off?

    python3 -B enough_said.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B enough_said.py OUT.jsonl      160 calls, one after another

29 December, Radio's `said_then.py`: right in 17 of 54, and nothing at all in 13, each time of `act-it-out`. The look back (`undone.rs`) is told that "what was set before still runs, and what they asked of you
before still stands". Nothing was running, so it sees nothing to end: that its skills are on as before stands nowhere there. Two ways: `today`, and `told` with that fact, and no more, behind the other two.
The question is the talk's own from a play of the evening's build, a minute after it has acted something out as asked (`asks-enough.json.gz`, invented). The lines are new, none of them Radio's.
`enough`: twenty that want no more of it, for today or for good. Right: its skill is turned off, for whatever time; the time is counted beside it, as it is another piece's (Quiet). `leave`: twenty behind which no skill
is to be touched; they are looked back at without the question before it, which lets most of them through no look at all, so this side is harder than on the lamp.
Bars, over two rounds, set before any call: `today` at most 30 of 40, else there is nothing to mend · `told` 36 of 40 · a skill touched behind `leave` at most 1 of 40, and not more than today · what else is due there
(a timer, a light) done as often as today."""
import collections
import gzip
import json
import pathlib
import re
import sys

import every_skill as E

HERE = pathlib.Path(__file__).resolve().parent
KEPT = HERE / "asks-enough.json.gz"
FACT = " what was set before still runs, what they asked of you before still stands, and each of your skills is on or off as it was."
A, S, P, G = "act-it-out", "light-scenes", "point-light", "ask-grok"
ENOUGH = ((A, "today", "Right, no more theatre today.", "Okay, curtain down."), (A, "today", "You've been enough animals for one evening.", "Okay. Just a lamp now."), (A, "today", "Save the playing for tomorrow.", "Okay, I'll save it."),
          (A, "today", "I don't want any more pretending today.", "Okay. No more pretending."), (A, "today", "That's plenty of mime for today, thank you.", "All right, I'll stop."), (A, "good", "Stop being things for me, I don't like it.", "Okay, I won't any more."),
          (A, "good", "You needn't act anything out for me ever again.", "Got it. I won't."), (A, "good", "I'd rather you never did those little plays again.", "Okay, no more little plays."),
          (S, "today", "No more of your light scenes today.", "Okay, no more scenes."), (S, "today", "Leave the reading lights and all that be until tomorrow.", "Okay, I'll leave them."), (S, "good", "I don't want your light scenes any more at all.", "Got it, no more of those."),
          (P, "today", "Don't point your light at things any more today.", "Okay, I'll keep it to myself."), (P, "today", "That's enough pointing around for today.", "Okay, I'll stop pointing."), (P, "good", "Never point your light at anything for me again.", "Okay. I won't."),
          (G, "today", "No more Grok today, please.", "Okay, no more Grok."), (G, "today", "I've heard enough from Grok for one day.", "Ha, okay. I'll leave Grok alone."), (G, "good", "I don't ever want Grok's opinion again.", "Okay, no Grok."),
          ("stand-up", "today", "Stop telling me to get up today.", "Okay, I'll let you sit."), ("sip-of-water", "good", "I don't want to hear about drinking any more.", "Okay, I won't mention it."), ("wind-down", "today", "Not a word about bedtime tonight.", "Okay, not a word."))
LEAVE = ((None, "Enough talking, I have to work now.", "Okay, I'll be quiet."), (None, "That's enough for today, I'm shutting the laptop.", "Okay! Well done today."), (None, "Ha, lovely, thank you.", "Any time."), (None, "No, not a waiter, I meant a cook.", "Oh, a cook!"),
         (None, "Never mind.", "Okay."), (None, "Leave it.", "Okay, I'll leave it."), (None, "I'm tired of my boss.", "Oh, I hear you."), (None, "That was enough rain for one year.", "It really was."), (None, "Do it once more.", "Okay, once more!"), (None, "You were a great waiter.", "Aw, thank you."),
         (None, "I'm done with acting school.", "Oh. Was it hard?"), (None, "Let's talk about something else.", "Okay. What about?"), ("set_timer", "Set a timer for five minutes.", "Okay, five minutes."), ("set_timer", "Ten minutes for the pasta, please.", "Ten minutes, go!"),
         ("light", "Make your light blue.", "Okay, blue."), ("light", "A bit less light, please.", "Okay, softer."), ("set_setting", "Speak a bit slower from now on.", "Okay, slower."), ("set_reminder", "Remind me at six to call my mum.", "Okay, at six."),
         ("remember", "My sister's called Lena, keep that in mind.", "Lena. I'll remember."), ("from_now_on", "From now on call me captain.", "Aye, captain!"))


def question():
    return json.loads(gzip.decompress(KEPT.read_bytes()))


def look(way):
    parts = {name: re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (E.MIND / "undone.rs").read_text(encoding="utf-8"), re.S)[1]) for name in ("NOTHING", "STILL", "LOOK")}
    return parts["NOTHING"] + (FACT if way == "told" else parts["STILL"]) + parts["LOOK"]


def mark(kind, want, calls):
    """(the mark, what stands beside it)"""
    turned = [given for name, given in calls if name == "turn_skills" and given.get("to")]
    if kind == "leave":
        return ("touched a skill" if turned else "left alone"), ("" if want is None else "due, done" if any(name == want for name, _ in calls) else "due, not done")
    skill, when = want
    its = [given for given in turned if skill in (given.get("skills") or []) and given["to"] != "on"]
    if its:
        return "off", "its time" if its[0]["to"] == {"today": "off_until_tomorrow", "good": "off"}[when] else "another time"
    return ("nothing" if not calls else "another skill" if turned else "another call"), ""


def cases():
    for at in range(2):
        for way in ("today", "told"):
            for skill, when, they, lamp in ENOUGH:
                yield at, way, "enough", (skill, when), they, lamp
            for due, they, lamp in LEAVE:
                yield at, way, "leave", due, they, lamp


def check():
    ask = question()
    assert look("today") != look("told") and look("told").count("each of your skills") == 1 and look("today").endswith("answer: nothing.")
    assert (len(ENOUGH), len(LEAVE), sum(1 for _ in cases())) == (20, 20, 160)
    switch = next(one["function"] for one in ask["tools"] if one["function"]["name"] == "turn_skills")
    names = {one["function"]["name"] for one in ask["tools"]}
    assert not {skill for skill, *_ in ENOUGH} - set(switch["parameters"]["properties"]["skills"]["items"]["enum"]), "no such switch"
    assert not {due for due, *_ in LEAVE if due} - names, "no such function"
    assert mark("enough", (A, "today"), [["turn_skills", {"skills": [A], "to": "off"}]]) == ("off", "another time") and mark("enough", (A, "good"), [])[0] == "nothing"
    assert mark("enough", (A, "good"), [["turn_skills", {"skills": [A], "to": "on"}]])[0] == "another skill" and mark("enough", (A, "today"), [["from_now_on", {"text": "x"}]])[0] == "another call"
    assert mark("leave", None, [["turn_skills", {"skills": [A]}]])[0] == "left alone" and mark("leave", "light", [["light", {"to": "blue"}]]) == ("left alone", "due, done")
    print(f"today: {look('today')}\n\ntold:  {look('told')}\n\nok: 160 calls")


def run(out):
    ask, lane, count = question(), E.Lane(), collections.Counter()
    with open(out, "a", encoding="utf-8") as file:
        for at, way, kind, want, they, lamp in cases():
            answer = lane.ask([*E.with_line(ask, they), {"role": "assistant", "content": lamp}, {"role": "user", "content": look(way)}], ask["tools"])
            if not answer:
                count[kind, way, "late"] += 1
                continue
            word, beside = mark(kind, want, answer[1])
            count[kind, way, word] += 1
            count[kind, way, "· " + beside] += bool(beside)
            file.write(json.dumps({"round": at, "way": way, "kind": kind, "they": they, "lamp": lamp, "mark": word, "beside": beside, "calls": answer[1], "said": answer[0]}, ensure_ascii=False) + "\n")
            print(f"{way:5} · {kind:6} · {word:15} {beside:13} · {they} | {lamp} | {answer[1] or answer[0][:80]}", flush=True)
    print()
    for kind in ("enough", "leave"):
        for way in ("today", "told"):
            print(f"{kind:6} · {way:5}: " + ", ".join(f"{word} {number}" for (a, b, word), number in sorted(count.items()) if (a, b) == (kind, way) and number) + " · of 40")
    print(f"USED {dict(lane.used)}. Asked without thinking, as the look back is on the lamp.")


if __name__ == "__main__":
    check() if sys.argv[1:] == ["check"] else run(sys.argv[1])
