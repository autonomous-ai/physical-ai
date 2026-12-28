#!/usr/bin/env python3
"""Was the thinking asked whether a skill for the air fits, was it told how the air was, what did it answer, and what came of a yes? No model, no word of anybody's, nothing is written.

    python3 -B was_it_asked.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] RECORD [BUS...]
    python3 -B was_it_asked.py --test

RECORD: memory's folder with `day.*.jsonl`. The skill question (`Stream::fits`, cause "skills") is kept there with all it was told: its list of skills stands in the
first message, how things are now in the last. BUS: files or a folder; topics act/request, act/progress, robot/outcome, skills/run/request, skills/run/reply.

**In place of a guess:** `skills_begun.py` left out the rows that hold what a question was told (`what: part`), so "it was never even named" didn't follow from its print.
Printed: how many questions there were, in how many a skill for the air was on the list, in how many the air was told as stale or dusty, what was answered, by name and how often, and
for each yes to one for the air: how it stood, and what the bus has of that skill in the two minutes after."""
import argparse
import collections
import datetime
import json
import os
import pathlib
import re
import sys

from air_day import ZONE

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
from with_me import lines, of, rows, told  # noqa: E402

AIR = ("stuffy-air", "dusty-air", "clean-room")
# A skill of several kinds is asked about twice, and the answer that is kept is the second: the kind. Until 01:35 on 29 December these two were left out of
# "answered", and "stuffy-air was never chosen" was said of a day in which it was, some sixty times.
KINDS = {"stuffy": "stuffy-air", "dusty": "stuffy-air"}
# As `stuffiness` of `mind/src/now.rs` and `how_the_air_is` of `thought/src/stream.rs` tell it; "not stuffy" is the word for fresh.
STALE, DUSTY = re.compile(r"Stuffiness from CO₂: (?:very )?stuffy"), re.compile(r"The air is dusty")
TOPICS = ("act/request", "act/progress", "robot/outcome", "skills/run/request", "skills/run/reply")


def questions(record):
    """(at, the names on its list, how the air was told, the name it answered or none, how it ended)"""
    parts, asked = {}, {}
    for row in record:
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and of(row, "facts", "cause") == "skills" and of(row, "facts", "round") == 1:
            messages = [told(one.get("content"), parts) or "" for one in of(row, "words", "messages") or []]
            now = messages[-1].split("\nNow:\n")[-1] if messages else ""
            asked[row["id"]] = (row["at_ms"], set(re.findall(r"^- ([a-z][a-z0-9-]+): ", "\n".join(messages[:-1]), re.M)),
                                {what for what, words in (("stale", STALE), ("dusty", DUSTY)) if words.search(now)})
        elif row.get("by") == "stream" and row.get("what") == "answered" and row.get("id") in asked:
            at, names, air = asked.pop(row["id"])
            text = (of(row, "words", "text") or "").strip()
            named = re.match(r"[\W_]*([a-z][a-z0-9-]*)", text)
            name = named[1] if named else ""
            yield at, names, air, KINDS.get(name, name) if "stuffy-air" in names else name, of(row, "facts", "ended"), name


def after(files, yeses):
    """What became of each skill said yes to: the acts it asked for in the two minutes behind the yes, by their own ids, and how each of these ended."""
    acts, ends, found = {}, collections.defaultdict(list), collections.defaultdict(collections.Counter)
    for file in files if yeses else []:
        for text in lines(file):
            text = text.decode(errors="replace") if isinstance(text, bytes) else text
            if '"act/' not in text and '"robot/outcome"' not in text:
                continue
            try:
                row = json.loads(text)
            except ValueError:
                continue
            body, topic = row.get("b") or {}, row.get("t")
            if topic == "act/request":
                action = body.get("action") or {}
                said = json.dumps(action)
                # Its run is asked for by its name, and what the run does names it as its source.
                skill = next((name for name in AIR if f'"{name}"' in said or f'"skill:{name}"' in said), None)
                if skill:
                    acts.setdefault(body.get("id"), (row["at"], skill, action.get("kind") or "act"))
            elif topic == "act/progress":
                ends[body.get("id")].append((row["at"], body.get("status") or "?", body.get("why") or ""))
            elif topic == "robot/outcome":
                ends[body.get("ask")].append((row["at"], body.get("outcome") or "?", body.get("why") or ""))
    for at, name in yeses:
        for ask, (when, skill, kind) in acts.items():
            if skill == name and 0 <= when - at < 120_000:
                its = sorted(ends.get(ask, []))
                found[at, name][f"{kind if isinstance(kind, str) else 'act'}: " + (" ".join(str(part) for part in its[-1][1:] if part) if its else "no end told")] += 1
    return found


def show(found, files):
    found = list(found)
    print(f"{len(found)} skill questions with an answer.\n\n| | with it on the list | of these, the air told as stale | as dusty |\n|---|---:|---:|---:|")
    for name in AIR:
        its = [one for one in found if name in one[1]]
        print(f"| {name} | {len(its)} | {sum('stale' in one[2] for one in its)} | {sum('dusty' in one[2] for one in its)} |")
    print(f"| any question | {len(found)} | {sum('stale' in one[2] for one in found)} | {sum('dusty' in one[2] for one in found)} |")
    print("\nAnswered: " + ", ".join(f"{name or 'nothing'} {n}" for name, n in collections.Counter(one[3] if one[3] == "none" or one[3] in one[1] or not one[3] else "a word that is on no list" for one in found).most_common()))
    whole = [one for one in found if one[4] == "whole" and "stuffy-air" in one[1]]
    print("With a whole answer and stuffy-air on the list, the air told as stale: " + (", ".join(f"{name} {n}" for name, n in collections.Counter(one[3] for one in whole if "stale" in one[2]).most_common(6)) or "none"))
    print("Ended: " + ", ".join(f"{how} {n}" for how, n in collections.Counter(str(one[4]) for one in found).most_common()))
    print("On the lists, all day: " + ", ".join(f"{name} {n}" for name, n in collections.Counter(name for one in found for name in one[1]).most_common()))
    yeses = [(one[0], one[3]) for one in found if one[3] in AIR]
    came = after(files, yeses)
    ends = collections.Counter((name, how) for (_, name), hows in came.items() for how in hows.elements())
    print("\n| the skill's acts in the two minutes after a yes, and how each ended | |\n|---|---:|")
    for (name, how), n in ends.most_common():
        print(f"| {name}, {how} | {n} |")
    for at, name in yeses:
        clock = datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
        print(f"- {clock} yes to {name}; within two minutes: " + (", ".join(f"{what} {n}" for what, n in came[at, name].items()) or "nothing of it on the bus"))
    return found, came


def test():
    import tempfile
    listed = "You are a lamp:\n- stuffy-air: Says so.\n- posture: Sits.\n\nMoments:\n- They have sat: a stretch."
    ask = lambda n, now: [{"what": "part", "is": "p", "text": listed}, {"by": "stream", "what": "asked", "id": n, "at_ms": 1_000 * n, "facts": {"cause": "skills", "round": 1}, "words": {
        "messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": f"The room was stuffy once.\nNow:\n{now}"}]}}]
    answer = lambda n, text: {"by": "stream", "what": "answered", "id": n, "facts": {"ended": "whole"}, "words": {"text": text}}
    record = [*ask(1, "Stuffiness from CO₂: very stuffy for 2 min.\nThe air is dusty."), answer(1, "stuffy: they yawn"), *ask(2, "Stuffiness from CO₂: not stuffy for an hour.\nFine dust is not elevated."), answer(2, "none")]
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as bus:
        bus.write("\n".join(json.dumps(row) for row in [
            {"t": "act/request", "at": 4_000, "b": {"id": "s-1", "action": {"kind": "talk", "args": {"source": "skill:stuffy-air"}}}}, {"t": "act/request", "at": 4_100, "b": {"id": "s-2", "action": {"kind": "move", "args": {"source": "skill:stuffy-air"}}}},
            {"t": "act/progress", "at": 5_000, "b": {"id": "s-1", "status": "waiting"}}, {"t": "act/progress", "at": 6_000, "b": {"id": "s-1", "status": "dropped", "why": "too_soon"}}]) + "\n")
        bus.flush()
        found, came = show(questions(record), [bus.name])
    assert [(one[1], one[2], one[3]) for one in found] == [({"stuffy-air", "posture"}, {"stale", "dusty"}, "stuffy-air"), ({"stuffy-air", "posture"}, set(), "none")], found
    assert came[1_000, "stuffy-air"] == {"talk: dropped too_soon": 1, "move: no end told": 1}, came


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default="2026-12-28")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.files:
        sys.exit(__doc__)
    record, *bus = given.files
    files = [os.path.join(one, name) for one in bus if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in bus if os.path.isfile(one)]
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return show((one for one in questions(rows(record)) if ms(given.begin) <= one[0] < ms(given.to)), files) and None


if __name__ == "__main__":
    main()
