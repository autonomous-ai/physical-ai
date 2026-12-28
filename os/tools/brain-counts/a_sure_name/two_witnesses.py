#!/usr/bin/env python3
"""Awake, a sure sound of its name is a call by itself. If it were one witness and the written words the other (the PM on #13038, 28 Dec, 18:11): what of the
lines whose sound was sure and whose words hold no name? The judge would be asked. How well does it do, and by which sentence?

    python3 -B two_witnesses.py --list [--from HH:MM] [--to HH:MM] RUN...      each such line by its clock and what became of it, no word: for the reader who says which were calls
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -B two_witnesses.py --calls HH:MM:SS,... [--from ..] [--to ..] RUN...
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -B two_witnesses.py --made     the 32 made-up lines of ../a_sound_alone/count.py, three times each new way: 192 calls (`as_was` had 42 and 27 of 48)
    python3 -B two_witnesses.py --test                                         asks nobody, reads nothing

RUN: as for name_facts.py, with world/state in it. Which were calls is said by `--calls`, or by the cases.jsonl of a night that our Mac played. The question is the judge's
(`for_me_yours.md`), with the room as `for_me::Heard::of` has it from the world/state of that moment. *Left out: how the speaker was turned to it.* No word anybody said is printed.

- `as_was`   what the judge was told in `472bd8b301`, which fell over its bars: "A name there may be yours, written down wrong: that happens often."
             On the lamp's own day that isn't so: 5 of 38 (the PM's reading)
- `unwritten` that the words were written by a better reader, who found no name there, and what else sounds like it
- `silent`   nothing of the sound: a line like any other

Bars, set before any call:
- **today's lines:** at least 25 of the 33 that weren't calls are turned away, and at least 4 of the 5 calls kept
- **nights, calls that our Mac played and whose name wasn't written:** at least 8 of 10 kept. hear-m2's hundred hardest have 9 such, so some 2 of 100 calls would be lost
- **made up, as Builder 4 and Hearing had set it:** 44 of 48 calls kept, 36 of 48 others turned away
A way has to hold all three. If none does, the sound goes on calling as today, and the next step is Hearing's: it looks up, says nothing, and the next line decides.
"""
import argparse
import bisect
import datetime
import gzip
import importlib.util
import json
import os
from pathlib import Path
import sys
import time
import urllib.error

HERE = Path(__file__).resolve().parent


def beside(name, path):
    spec = importlib.util.spec_from_file_location(name, HERE / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


F, C = beside("name_facts", "name_facts.py"), beside("made_up", "../a_sound_alone/count.py")
S = F.S
OLD = "and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours."
NEW = ("and from 90 you are sure. But a better reader wrote these words down, and your name isn't among them. Your name can get lost in the writing. "
       "Another word, a piece of one or a noise can sound just like it, too, and then nobody called you.")
WAYS = ("as_was", "unwritten", "silent")


def sound(way, at_ms, score):
    if way == "silent":
        return ""
    when = "before" if at_ms < 0 else "after"
    return f"{abs(at_ms)} ms {when} the start of this line you heard something much like your name: {score} of 100, {OLD if way == 'as_was' else NEW}\n"


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def asked(world, line, over_us):
    """The room and the line as the judge is told them: what stands before the sound, and after it."""
    entries = [one for one in (world.get("happened") or {}).get("entries") or [] if one.get("at_us", 0) <= over_us]
    people = world.get("people") or []

    def of_voice(voice):
        for one in reversed(entries):
            heard = one.get("heard") or {}
            if voice is not None and heard.get("face") and (heard.get("sound") or {}).get("voice") == voice:
                return heard["face"]
        return None

    def who(heard):
        voice = (heard.get("sound") or {}).get("voice")
        face = heard.get("face") or of_voice(voice)
        if not face:
            return "somebody" if voice is None else f"voice {voice}"
        return next((one["track"] for one in people if one.get("track") == face or face in (one.get("ids") or [])), face)

    names = {}

    def told(name):
        return name if name in ("you", "somebody") else "voice " + chr(65 + names.setdefault(name, len(names)))

    camera = (world.get("signals") or {}).get("camera")
    faces = world.get("people_in_view")
    count = {1: "one person", 2: "two people"}
    head = "Your camera is shut, so you can't see who is here.\n" if camera is False else "" if faces is None else f"In view: {count.get(faces, f'{faces} people') if faces else 'nobody'}.\n"
    before = []
    for one in entries:
        heard, said = one.get("heard"), one.get("said")
        if heard and one.get("ref") != line["line"] and heard.get("words"):
            before.append(((over_us - one["at_us"]) // 1_000_000, who(heard), heard["words"]))
        elif said and said.get("text"):
            before.append(((over_us - one["at_us"]) // 1_000_000, "you", said["text"]))
    head += "Said before, oldest first:\n"
    head += "".join(f"- {ago} s ago, {told(by)} said: {quoted(words)}\n" for ago, by, words in sorted(before, key=lambda one: -one[0])) or "- nothing\n"
    return head, f"Just now, {told(who(line))} said: {quoted(line['words'])}"


def found(told, played):
    """Each line with a sure sound and no name in its words: when, what became of it, and its question in two parts."""
    lines, worlds, scores = {}, [], {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/line" and body.get("line") and body.get("words") and not body.get("since_name"):
            lines[body["line"]] = (at, body)
        elif topic == "world/state":
            worlds.append((at, body))
        elif topic == "name/heard" and body.get("hearing"):
            scores[body["hearing"]] = max(scores.get(body["hearing"], 0), body.get("score") or 0)
    when, seen = [at for at, _ in worlds], set()
    for one in F.names(told, played):
        if one["group"] != "not read" or one["line"] in seen or one["own"]:
            continue
        seen.add(one["line"])
        at, line = lines[one["line"]]
        n = bisect.bisect_right(when, at) - 1
        if n < 0:
            continue
        world = worlds[n][1]
        # The newest thing the world tells is by the lamp's own clock, as the line's beginning is.
        over_us = line["start_us"] + ((line.get("sound") or {}).get("for_ms") or 0) * 1000
        head, tail = asked(world, line, over_us)
        yield {**one, "head": head, "tail": tail, "ms": round(one["into"]), "score": round(100 * scores[one["hearing"]])}


def word_of(said):
    return "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.split() else ""


def ask_all(asks, groups):
    """`asks`: (group, way, text). Counts how often each way says that a line was for the lamp."""
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    for_it, had, late = {}, {}, 0
    for n, (group, way, text) in enumerate(asks):
        try:
            said, *_ = C.ask(url, key, text, 20 if n else 60)
        except urllib.error.HTTPError as error:
            print("ended: refused,", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("late:", type(error).__name__, flush=True)
            if late == 3:
                print("ended: three in a row without an answer")
                break
            time.sleep(60)
            continue
        late = 0
        had[group, way] = had.get((group, way), 0) + 1
        for_it[group, way] = for_it.get((group, way), 0) + (word_of(said) == "lamp")
        if (n + 1) % 30 == 0:
            print(f"{n + 1} of {len(asks)}", flush=True)
    print("\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for group in groups:
        kept = group.startswith("call")
        cells = [f"{for_it.get((group, way), 0) if kept else had.get((group, way), 0) - for_it.get((group, way), 0)} of {had.get((group, way), 0)}" for way in WAYS]
        print(f"| {group}: {'kept' if kept else 'turned away'} | " + " | ".join(cells) + " |")


def made():
    asks = []
    for _ in range(3):
        for group, cases in (("call", C.CALL), ("no call", C.NOT)):
            for case in cases:
                text = C.told(case)
                line = next(one for one in text.splitlines() if "something much like your name" in one)
                assert OLD in line
                for way in WAYS[1:]:
                    asks.append((group, way, text.replace(line + "\n", sound(way, case[5], case[6]))))
    ask_all(asks, ("call", "no call"))


def test():
    base = 1_000_000_000
    entry = lambda n, ago, **more: {"n": n, "at_us": base - ago * 1_000_000, "kind": "heard", **more}
    world = {"people_in_view": 2, "people": [{"track": "t9", "ids": ["t1"]}], "happened": {"entries": [
        entry(1, 9, ref="l1", heard={"words": "Did you book it?", "face": "t1", "sound": {"voice": 4}}),
        entry(2, 5, said={"text": "Not me."}), entry(3, 3, ref="l3", heard={"words": 'He said "no".', "sound": {"voice": 7}}),
        entry(4, 0, ref="l5", heard={"words": "Plan."})]}}
    head, tail = asked(world, {"line": "l5", "words": "Plan.", "sound": {"voice": 4}}, base)
    assert head == ('In view: two people.\nSaid before, oldest first:\n- 9 s ago, voice A said: "Did you book it?"\n- 5 s ago, you said: "Not me."\n'
                    "- 3 s ago, voice B said: \"He said 'no'.\"\n"), head
    assert tail == 'Just now, voice A said: "Plan."', tail
    at = 1_766_900_000_000
    told = [(at - 100, "call/verdict", {"at_us": base - 100_000}), (at, "name/heard", {"hearing": base, "score": 0.96}), (at + 700, "world/state", world),
            (at + 800, "hearing/line", {"line": "l5", "start_us": base - 100_000, "words": "Plan.", "sound": {"for_ms": 600, "voice": 4}}),
            (at + 900, "call/verdict", {"line": "l5", "settled": True, "at_us": base + 900_000, "called": {"open": True, "why": "name"}})]
    (only,) = found(told, ())
    assert (only["line"], only["ms"], only["became"], only["score"]) == ("l5", 100, "called by name", 96), only
    assert sound("unwritten", -40, 97).startswith("40 ms before") and "that happens often" not in sound("unwritten", 1, 97) and sound("silent", 1, 97) == ""
    text = C.told(C.CALL[0])
    assert OLD in text
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--made"]:
        return made()
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--list", action="store_true")
    asks.add_argument("--calls", help="the clocks of --list that were calls, by commas")
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told, played = [], []
    for run in args.runs:
        told += list(S.rows(run))
        for cases in (Path(run) / "cases.jsonl", Path(run) / "cases.jsonl.gz"):
            if cases.exists():
                with (gzip.open if cases.suffix == ".gz" else open)(cases, "rt") as file:
                    for text in file:
                        played += [(said["from"], said["to"]) for said in json.loads(text).get("said") or []
                                   if isinstance(said, dict) and said.get("from") and said.get("to") and F.NAME.search(said.get("words") or "")]
    some = list(found(told, played))
    if some and (args.begins or args.ends):
        day = datetime.datetime.fromtimestamp(some[-1]["at"] / 1000, S.ZONE).date()
        clock = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
        some = [one for one in some if (not args.begins or clock(args.begins) <= one["at"]) and (not args.ends or one["at"] < clock(args.ends))]
    print(f"lines with a sure sound and no name in the words: {len(some)}; calls our Mac played: {len(played)}")
    if args.list or not some:
        for one in some:
            print(f"  {S.clock(one['at'])}  {one['became']}, {'answered' if one['answered'] else 'no answer aloud'}{', a call was playing' if one['real'] else ''}")
        return
    if not played and args.calls is None:
        sys.exit("which of them were calls? --list first, then --calls")
    real = {one.strip() for one in (args.calls or "").split(",") if one.strip()}
    unknown = real - {S.clock(one["at"]) for one in some}
    if unknown:
        sys.exit(f"no such line: {', '.join(sorted(unknown))}")
    group = lambda one: "call" if one["real"] or S.clock(one["at"]) in real else "no call"
    ask_all([(group(one), way, one["head"] + sound(way, one["ms"], one["score"]) + one["tail"]) for one in some for way in WAYS], ("call", "no call"))


if __name__ == "__main__":
    main()
