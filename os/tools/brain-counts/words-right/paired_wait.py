#!/usr/bin/env python3
"""Is one build really quicker than another, or were they other lines? The same played questions of two evenings, one beside the other.

  paired_wait.py BEFORE AFTER [AFTER ...]      folders of played lists: cases.jsonl[.gz], and bus.jsonl[.gz] beside it where that is kept

The middle of 32 waits in one evening against the middle of 32 in another says little: which lines were slow weighs as much as the build. Here each question is held against
itself. Two waits, both from the end of its clip: `the words`, until its last words stood, and `it is over`, until the ears had ended its line (held_open.py). A question that has no
such time in one of the two is left out of that row and counted. The span is where the middle difference lies in 95 of 100 fresh draws of the same questions. Quicker or slower is
said only if the span leaves nothing out on the other side; else it's chance.

The span knows chance between questions and not between evenings: on 29 December one build was "quicker" than itself by 0.2 s, 29 of 32 questions, with another room and another
hour. So "quicker" is the evening's. To call it the build's, play the old build right before the new one, in the same room. No words. Python 3.12."""
import os, random, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from held_open import TOPICS, bus_of, held, together
from words_right import TYPED, lists, cases, plain, played

DRAWS = 4_000


def waits(folder):
    """{question: (until its words, until it was over)}, in ms or None."""
    found = sorted(set(lists([folder])))
    if len(found) != 1:
        raise SystemExit(f"{os.path.basename(folder.rstrip('/'))}: {len(found)} lists in it, one was expected")
    name, file = found[0]
    words = {(p["id"], p["at"]): p["ends"][1] for p in played(name, file) if p["voice"] != TYPED}
    bus, out = bus_of(os.path.dirname(file)), {}
    for case in cases(file):
        said = [one for one in case["said"] if one.get("from") and one.get("to") and one.get("words") and one.get("voice") != TYPED]
        if not said:
            continue
        events = [e for e in case.get("events", []) if e.get("t") in TOPICS and isinstance(e.get("b"), dict)]
        events = together(events, [row for row in bus if said[0]["from"] - 120_000 < row["at"] < said[-1]["to"] + 180_000])
        turns = [e for e in events if e["t"] == "hearing/turn"]
        begins = {}
        for e in sorted(turns, key=lambda e: e["at"]):
            begins.setdefault(e["b"].get("line"), e["at"])
        for n, one in enumerate(said):
            mine = [line for line, at in begins.items() if at < one["to"] and any(e["b"].get("line") == line and one["from"] < e["at"] and e["b"].get("state") != "ended" for e in turns)]
            over = held(events, max(mine, key=begins.get), one["to"]) if mine else None
            out[case.get("id"), n, " ".join(plain(one["words"]))] = (words.get((case.get("id"), one["from"])), over and over[0])
    return out


def beside(before, after):
    """The differences of those that have a time on both evenings, their middle, and its span."""
    both = [(before[one], after[one]) for one in before.keys() & after.keys() if before[one] is not None and after[one] is not None]
    if len(both) < 10:
        return None
    by = sorted(b - a for a, b in both)
    draw = random.Random(1)
    middles = sorted(statistics.median(draw.choices(by, k=len(by))) for _ in range(DRAWS))
    return dict(lines=len(both), before=statistics.median(a for a, _ in both), after=statistics.median(b for _, b in both), middle=statistics.median(by),
                low=middles[DRAWS // 40], high=middles[-DRAWS // 40 - 1], quicker=sum(one < 0 for one in by), slower=sum(one > 0 for one in by))


def main(folders):
    all_of = [waits(folder) for folder in folders]
    names = [os.path.basename(folder.rstrip("/")) for folder in folders]
    print("| against | wait until | the same questions | before, the middle | after | each against itself, the middle | 95 of 100 | quicker, slower | that evening |\n|---|---|---:|---:|---:|---:|---:|---:|---|")
    for name, after in zip(names[1:], all_of[1:]):
        same = all_of[0].keys() & after.keys()
        for k, what in enumerate(("the words", "it is over")):
            got = beside({one: all_of[0][one][k] for one in same}, {one: after[one][k] for one in same})
            if got is None:
                print(f"| {name} | {what} | under 10 of {len(same)} | | | | | | says nothing |")
                continue
            so = "quicker" if got["high"] < 0 else "slower" if got["low"] > 0 else "chance"
            print(f"| {name} | {what} | {got['lines']} of {len(same)} | {got['before'] / 1000:.2f} s | {got['after'] / 1000:.2f} | {got['middle'] / 1000:+.2f} | {got['low'] / 1000:+.2f} to {got['high'] / 1000:+.2f} | {got['quicker']}, {got['slower']} | **{so}** |")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 2 else sys.exit(__doc__)
