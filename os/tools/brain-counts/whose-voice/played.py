#!/usr/bin/env python3
"""Whose voice was it? The number a real lamp gave each line, held against the voice that was really played to it. No model, no lamp.

    python3 -B played.py [--plan LIST.json ...] FOLDER [FOLDER ...]     each folder has the `cases.jsonl` (or `.gz`) of a played list
    python3 -B played.py --test

A line's voice comes from its case (`voices`, one for each thing said, or one for all; or `voice`), else from the list it was played from (`--plan`), by the case's id. A line of which
neither says it is left out and told.
**Each line is taken as the lamp had it as the line ended,** against the ten played before it with the numbers those have by then (`voices` on a later line puts an earlier one right). That is how the
judge and the world get it. A number is never used again once the senses were shut, so nothing is held against a line from before that, or in another folder.
- *one voice, one number:* of two lines of one voice that both have a number, how many have the same. **Bar: 9 of 10.**
- *two under one:* of two lines of two voices, how many have the same. **Bar: at most 1 in 10.**
- *a pair is of its shorter line,* whichever came first, and of the lamp's own voice if one of the two was said over that. So what a short line costs stands in its own row, and has **a bar of its
  own: of pairs with a line of 0.5 to 1.2 s in it, two under one in at most 1 in 10.** (Until 2e705e038d a pair was of its later line, and a short one with another's number could stand among the long.)
- *a number:* of lines with 1.2 s and more, spoken while the lamp was silent. **Bar: 9 of 10.** Shorter ones, and those over its own voice, are told apart: nobody is asked about the latter.
- *why none:* of those lines of 1.2 s and more without a number, the first that holds. It was the first or second that this voice said since the senses opened, as a voice has none before its second line ·
  a later line told whose it was, so it was known a little late · it was soft, its loudest under 12 dB over the room · it was 1.2 to 2 s long, so half of it may have been quiet · none of these.
- *a first line under another's number:* the first a voice says in a folder, or since the senses were shut.
**What it can't show:** they are computer voices from a loudspeaker, in a quiet room, and each says everything alike. For people it is the easy half (`docs/same-voice.md`).
Prints numbers alone: no word, no name, no time of day."""
import collections
import gzip
import json
import os
import sys

BEFORE = 10
LINE, SENSES, PLAYED = "hearing/line", "gate/senses", "speaker/played"
LENGTHS = ((0, 500, "under 0.5 s"), (500, 1200, "0.5 to 1.2 s"), (1200, 1 << 40, "1.2 s and more"))
OVER = "over its own voice"
# Whose row a pair stands in: the first of these that one of its two lines is.
FIRST = (OVER, *(name for *_, name in LENGTHS))


def cases(folder):
    path = os.path.join(folder, "cases.jsonl")
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        return [json.loads(row) for row in rows if row.strip()]


def voices_of(case, plans):
    """The voice of each thing said in it, none where nobody wrote it down."""
    said = case.get("said") or []
    told = [one.get("voice") for one in said]
    for source in (case, plans.get(case.get("id")) or {}):
        its = source.get("voices") or source.get("voice")
        its = its if isinstance(its, list) else [its] * len(said)
        if len(its) == 1:
            its = its * len(said)
        told = [one or (its[n] if n < len(its) else None) for n, one in enumerate(told)]
    return told


def read(folder, plans):
    """What happened in a folder, in order: ("said", voice, its number then, length, over the lamp's voice), ("better", line, number), ("shut",)."""
    events, played = [], []
    for case in cases(folder):
        said = case.get("said") or []
        for one, voice in zip(said, voices_of(case, plans)):
            if one.get("from") and one.get("to"):
                played.append([one["from"], one["to"], voice, 0])
        for one in case.get("events") or []:
            body = one.get("b")
            if one.get("t") in (LINE, SENSES, PLAYED) and isinstance(body, dict):
                events.append((one["at"], one["t"], body))
    events.sort(key=lambda one: one[0])
    sounds = [at for at, topic, body in events if topic == PLAYED and body.get("level", 0) > 0.03]
    told, done, missed = [], set(), collections.Counter()
    for at, topic, body in events:
        if topic == SENSES and body.get("open") is False:
            told.append(("shut",))
        if topic != LINE:
            continue
        for known in body.get("voices") or []:
            told.append(("better", known.get("of"), known.get("voice")))
        if not body.get("final") or not body.get("words") or body.get("line") in done or body.get("since_name"):
            continue
        done.add(body.get("line"))
        sound = body.get("sound") or {}
        length = sound.get("for_ms") or 0
        # Its last word was played to its end before the line was told, and it began in what was said.
        near = [one for one in played if one[1] - 700 <= at <= one[1] + 6000 and at - length <= one[1] + 3000]
        if not near:
            missed["a line that nobody was played for"] += 1
            continue
        mine = max(near, key=lambda one: one[1])
        mine[3] += 1
        if any(other is not mine and other[2] != mine[2] and other[1] > at - length - 1500 for other in near):
            missed["a line in which two voices were played"] += 1
        elif not mine[2]:
            missed["nobody wrote down which voice it was"] += 1
        else:
            over = any(mine[0] <= one <= mine[1] for one in sounds)
            told.append(("said", body.get("line"), mine[2], sound.get("voice"), length, over, sound.get("over_room_db")))
    missed["said, and no line of it"] += sum(one[3] == 0 for one in played)
    return told, missed


def count(told, sums):
    held, seen, times = [], set(), collections.Counter()
    better = {its[0] for what, *its in told if what == "better" and its[1] is not None}
    for what, *its in told:
        if what == "shut":
            held, seen, times = [], set(), collections.Counter()
        elif what == "better":
            for one in held:
                if one[0] == its[0]:
                    one[2] = its[1]
        else:
            line, voice, number, length, over, loud = its
            times[voice] += 1
            kind = next(name for least, most, name in LENGTHS if least <= length < most)
            if over:
                kind = OVER
            row = sums[kind]
            row["lines"] += 1
            row["number"] += number is not None
            if number is None and kind == LENGTHS[2][2]:
                why = ("it was the voice's first since the senses opened" if times[voice] == 1 else "it was the voice's second" if times[voice] == 2 else "a later line told whose it was" if line in better
                       else "soft, under 12 dB over the room" if loud is not None and loud < 12 else "1.2 to 2 s long" if length < 2000 else "none of these")
                sums["why"][why] += 1
            if voice not in seen and seen:
                row["first"] += 1
                row["first wrong"] += number is not None and any(one[2] == number for one in held)
            seen.add(voice)
            if number is not None:
                for other in held[-BEFORE:]:
                    if other[2] is not None:
                        pair = "same" if other[1] == voice else "two"
                        its_row = sums[min(kind, other[3], key=FIRST.index)]
                        its_row[pair] += 1
                        its_row[pair + " one"] += other[2] == number
            held.append([line, voice, number, kind])


def of(part, whole):
    return f"{part} of {whole}" + (f" ({100 * part / whole:.0f})" if whole else "")


def show(sums, missed, voices, folders):
    print(f"{folders} lists, {voices} voices.\n\n| lines | how many | a number | one voice, one number | two under one | a first line under another's |\n|---|---:|---:|---:|---:|---:|")
    names = [name for *_, name in LENGTHS] + [OVER]
    for name in names:
        row = sums[name]
        if row["lines"]:
            print(f"| {name} | {row['lines']} | {of(row['number'], row['lines'])} | {of(row['same one'], row['same'])} | {of(row['two one'], row['two'])} | {of(row['first wrong'], row['first'])} |")
    long = sums["1.2 s and more"]
    short = sums["0.5 to 1.2 s"]
    every = sum((sums[name] for name in names[:3]), collections.Counter())
    bars = (("a number, 1.2 s and more", long["number"], long["lines"], 0.9, True), ("one voice, one number", every["same one"], every["same"], 0.9, True), ("two under one", every["two one"], every["two"], 0.1, False),
            ("two under one, with a line of 0.5 to 1.2 s", short["two one"], short["two"], 0.1, False))
    print("\nBars, all lines while the lamp was silent:")
    came = {}
    for name, part, whole, bar, least in bars:
        holds = "nothing to count" if not whole else "holds" if (part / whole >= bar if least else part / whole <= bar) else "MISSED"
        came[name] = holds
        print(f"- {name}: {of(part, whole)}, bar {'at least' if least else 'at most'} {bar * 100:.0f} of 100: {holds}")
    why = sums["why"]
    if why:
        print("\nWhy no number, 1.2 s and more: " + " · ".join(f"{name} {many}" for name, many in why.most_common()) + ".")
    print("\nLeft out: " + (", ".join(f"{name} {many}" for name, many in missed.items() if many) or "nothing") + ".")
    return came


def test():
    line = lambda at, name, voice, ms=2000, **more: {"at": at, "t": LINE, "b": {"line": name, "final": True, "words": "x", "sound": {"for_ms": ms, "voice": voice}, **more}}
    said = lambda *spans: [{"words": "x", "from": a, "to": b} for a, b in spans]
    import tempfile
    rows = [
        {"id": "a", "voices": ["A", "B"], "said": said((1000, 3000), (10_000, 12_000)), "events": [line(3500, "l1", None), line(12_500, "l2", 7)]},
        # The second line of A says whose the first was. A short one, B's, has A's number.
        {"id": "b", "said": said((20_000, 22_000), (30_000, 30_800)), "events": [line(22_500, "l3", 5, voices=[{"of": "l1", "voice": 5}]), line(31_300, "l4", 5, 800)]},
        # Over its own voice, and then the senses were shut: A's old number counts for nothing.
        {"id": "c", "voices": ["A"], "said": said((40_000, 42_000), (60_000, 62_000)),
         "events": [{"at": 41_000, "t": PLAYED, "b": {"level": 0.5}}, line(42_500, "l5", None), {"at": 50_000, "t": SENSES, "b": {"open": False}}, line(62_500, "l6", 9)]},
        {"id": "d", "said": said((70_000, 72_000), (80_000, 81_000)), "events": [line(72_500, "l7", 9)]},
    ]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "cases.jsonl"), "w") as out:
            out.writelines(json.dumps(row) + "\n" for row in rows)
        told, missed = read(folder, {"b": {"voices": ["A", "B"]}})
    sums = collections.defaultdict(collections.Counter)
    count(told, sums)
    long, short, over = sums["1.2 s and more"], sums["0.5 to 1.2 s"], sums["over its own voice"]
    assert (long["lines"], long["number"], over["lines"], over["number"]) == (4, 3, 1, 0), (long, over)
    assert (long["same"], long["same one"], long["two"], long["two one"]) == (1, 1, 1, 0), long
    assert (short["same"], short["same one"], short["two"], short["two one"]) == (1, 0, 2, 2), short
    assert sums["why"] == {"it was the voice's first since the senses opened": 1}, sums["why"]
    assert (long["first"], long["first wrong"]) == (1, 0), long
    assert missed == {"nobody wrote down which voice it was": 1, "said, and no line of it": 1}, missed
    # Learn's: ten stretches of forty long lines, two voices in turns and each its own number, and once a third voice, 800 ms, with the first one's. Wherever the short line stands, the price of it is its own.
    for first in (True, False):
        for over in (False, True):
            told = []
            for _ in range(10):
                long_ones = [("said", f"l{n}", "AB"[n % 2], n % 2 + 1, 2000, False, 20) for n in range(40)]
                odd = [("said", "s", "C", 1, 800, over, 20)]
                told += [("shut",)] + (odd + long_ones if first else long_ones + odd)
            sums = collections.defaultdict(collections.Counter)
            count(told, sums)
            came = show(sums, collections.Counter(), 3, 1)
            row, other = (sums[OVER], sums["0.5 to 1.2 s"]) if over else (sums["0.5 to 1.2 s"], sums[OVER])
            assert (row["two one"], row["two"], other["two"]) == (50, 100, 0), (first, over, row)
            assert (sums["1.2 s and more"]["two one"], sums["1.2 s and more"]["two"]) == (0, 1750), sums["1.2 s and more"]
            assert came["two under one"] == "holds"
            assert came["two under one, with a line of 0.5 to 1.2 s"] == ("nothing to count" if over else "MISSED"), came
    print("holds")


def main(args):
    if args == ["--test"]:
        return test()
    plans, folders = {}, []
    while args:
        one = args.pop(0)
        if one == "--plan":
            with open(args.pop(0)) as plan:
                its = json.load(plan)
            for case in its if isinstance(its, list) else its.get("cases", []):
                plans[case.get("id")] = case
        else:
            folders.append(one)
    if not folders:
        sys.exit(__doc__)
    sums, missed, voices = collections.defaultdict(collections.Counter), collections.Counter(), set()
    for folder in folders:
        told, left = read(folder, plans)
        count(told, sums)
        missed += left
        voices |= {one[2] for one in told if one[0] == "said"}
    show(sums, missed, len(voices), len(folders))


if __name__ == "__main__":
    main(sys.argv[1:])
