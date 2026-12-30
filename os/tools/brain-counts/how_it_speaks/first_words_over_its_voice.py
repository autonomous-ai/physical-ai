#!/usr/bin/env python3
"""Whoever speaks while the lamp speaks: is it their first words that are lost, and are they lost because of its voice?

    python3 -B -I first_words_over_its_voice.py FOLDER...        played lists, cases.jsonl or .gz, with the lamp's own topics beside them (hearing/line, hearing/turn, speaker/played)
    python3 -B -I first_words_over_its_voice.py --test

`enough10` had 0 of 10 words of the first halves in the five lines that were half read or less, and 5 of 9 of the second: twelve lines, and all of them over its voice. Here every line we played of three words and more, in two lots:
  over its voice   something of the lamp's sounded within 0.1 s of the beginning of our clip, louder than its own pauses
  into silence     nothing of the lamp's sounded from 1 s before the clip to its end
What lies between is left out and counted. Of the lines the ear had open from the clip's beginning to 2 s behind its end, the one with the most of our words counts; none at all is all words lost.
For each lot: of the words of the first half and of the second, how many stand in the line, in their order. The first word by itself beside it: in a call that's "hey" or its name.
Set before any run, from 20 lines in each lot on, by the share of words lost:
  BECAUSE OF ITS VOICE, THE BEGINNING   over its voice the first halves lose at least twice what the second halves do, and at least twice what first halves lose into silence
  THE SOUND                             over its voice the second halves lose at least two thirds of what the first do, and that's more than into silence
  else                                  no verdict
A misread word counts as lost, "27" for "twenty-seven" too, in both lots alike. Numbers alone, no word."""
import collections, sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import whom_it_was_said_to as T

NEAR_MS, BEFORE_MS, LEAST = 100, 1_000, 20
OVER, SILENT = "over its voice", "into silence"


def halves(played, read):
    at, had = 0, []
    for word in played:
        found = word in read[at:]
        at = read.index(word, at) + 1 if found else at
        had.append(found)
    half = (len(played) + 1) // 2
    return (sum(had[:half]), half, sum(had[half:]), len(played) - half, had[0])


def lines_of(cases, of):
    lags = [at - body["since_us"] / 1000 for at, body in of["hearing/turn"] if body.get("since_us")]
    lag = min(lags, default=None)
    if lag is None:
        return [], 0
    # The lamp's clock against the record's: no message comes before what it tells of.
    own = sorted((body["start_us"] / 1000 + lag, body["end_us"] / 1000 + lag) for _, body in of["speaker/played"] if body.get("end_us", 0) > body.get("start_us", 0) > 0 and body.get("level", 0) > T.Y.V.SOUNDS)
    first, words = {}, {}
    for at, body in of["hearing/turn"]:
        first.setdefault(body["line"], at)
    for _, body in of["hearing/line"]:
        if body.get("final"):
            words[body["line"]] = T.plain(body.get("words"))
    out, between = [], 0
    for case in cases:
        for part in case.get("said") or []:
            played = T.plain(part.get("words"))
            if not part.get("from") or not part.get("to") or len(played) < 3:
                continue
            sounded = lambda since, until: any(a < until and b > since for a, b in own)
            lot = OVER if sounded(part["from"] - NEAR_MS, part["from"] + NEAR_MS) else SILENT if not sounded(part["from"] - BEFORE_MS, part["to"]) else None
            if lot is None:
                between += 1
                continue
            read = [halves(played, words.get(line, [])) for line, at in first.items() if part["from"] <= at <= part["to"] + T.Y.BEHIND_MS]
            out.append((lot, max(read, key=lambda one: one[0] + one[2], default=halves(played, []))))
    return out, between


def tell(lines, between, out=print):
    lost, many = {}, collections.Counter(lot for lot, _ in lines)
    out("| | lines | first half read | second half read | the very first word read | nothing of ours read |\n|---|---:|---:|---:|---:|---:|")
    for lot in (OVER, SILENT):
        some = [one for name, one in lines if name == lot]
        a, b, c, d = (sum(one[n] for one in some) for n in range(4))
        lost[lot] = ((b - a) / b if b else 0, (d - c) / d if d else 0)
        out(f"| {lot} | {len(some)} | {a} of {b} | {c} of {d} | {sum(one[4] for one in some)} | {sum(not one[0] + one[2] for one in some)} |")
    (first, second), (quiet, quiet_second) = lost[OVER], lost[SILENT]
    says = "FEW, no verdict" if min(many[OVER], many[SILENT]) < LEAST else "BECAUSE OF ITS VOICE, THE BEGINNING" if first and first >= 2 * second and first >= 2 * quiet else "THE SOUND" if first and second * 3 >= first * 2 and second > quiet_second else "no verdict"
    out(f"\nlost over its voice: {100 * first:.0f} of 100 words of the first halves, {100 * second:.0f} of the second; into silence {100 * quiet:.0f} and {100 * quiet_second:.0f}. Left out, as it's neither: {between}. **{says}**")
    return says


def test():
    base, body = 1_798_000_000_000, collections.defaultdict(list)
    cases = []

    def played(n, words, read, sounds):
        """The lamp's clock runs at 5 s where the record's is at base; each line 20 s behind the one before."""
        at = n * 20_000 + 10_000
        cases.append({"id": f"c{n}", "said": [{"from": base + at, "to": base + at + 2_000, "words": words}]})
        us = lambda ms: (5_000 + ms) * 1_000
        body["hearing/turn"].append((base + at + 500, {"line": f"l{n}", "state": "speaking", "since_us": us(at + 500)}))
        body["hearing/line"].append((base + at + 2_500, {"line": f"l{n}", "final": True, "words": read}))
        for since, until, level in sounds:
            body["speaker/played"].append((base + at, {"start_us": us(at + since), "end_us": us(at + until), "level": level}))
    played(0, "That's enough, thanks.", "thanks", [(-3_000, 700, 0.2)])
    played(1, "That's enough, thanks.", "that's enough thanks", [])
    played(2, "That's enough, thanks.", "x", [(1_000, 1_500, 0.2)])
    played(3, "That's enough, thanks.", None, [(-3_000, 700, 0.0)])
    played(4, "Go on", "go on", [])
    got, between = lines_of(cases, body)
    assert got == [(OVER, (0, 2, 1, 1, False)), (SILENT, (2, 2, 1, 1, True)), (SILENT, (0, 2, 0, 1, False))] and between == 1, (got, between)
    over, quiet, said = lambda one: [(OVER, one)] * 20, [(SILENT, (2, 2, 1, 1, True))] * 20, []
    assert tell(over((0, 2, 1, 1, False)) + quiet, 0, said.append).startswith("BECAUSE") and tell(over((1, 2, 0, 1, False)) + quiet, 0, said.append) == "THE SOUND"
    assert tell(over((2, 2, 1, 1, True)) + quiet, 0, said.append) == "no verdict" and tell(over((0, 2, 1, 1, False)), 0, said.append).startswith("FEW")
    # As much lost into silence: it isn't its voice.
    assert tell(over((0, 2, 1, 1, False)) + [(SILENT, (0, 2, 1, 1, False))] * 20, 0, said.append) == "no verdict"
    print("ok")


def main(folders):
    every, left = [], 0
    for folder in folders:
        of = collections.defaultdict(list)
        for at, topic, body in T.Y.V.rows(str(folder)):
            of[topic].append((at, body))
        for rows in of.values():
            rows.sort(key=lambda one: one[0])
        lines, between = lines_of(T.Y.E.rows(folder), of)
        lots = collections.Counter(lot for lot, _ in lines)
        missing = [topic for topic in ("hearing/turn", "hearing/line", "speaker/played") if not of[topic]]
        print(f"{Path(folder).name}: {lots[OVER]} {OVER}, {lots[SILENT]} {SILENT}, {between} neither" + (f"; NOT IN THIS RECORD: {', '.join(missing)}" if missing else ""))
        if "speaker/played" in missing:
            print("  left out: nobody can say when the lamp spoke")
            continue
        every, left = every + lines, left + between
    print()
    tell(every, left)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        main(sys.argv[1:])
    else:
        raise SystemExit(__doc__)
