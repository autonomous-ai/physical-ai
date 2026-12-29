#!/usr/bin/env python3
"""Does the ear of 29 December's evening stay? Its lists on the lamp before it and with it, and the bars that were set before (#13080 8166490824, 8166934839, 8168717532).

    earns_it.py music BEFORE AFTER tv BEFORE AFTER many BEFORE AFTER      folders of played lists, cases.jsonl[.gz] and bus.jsonl[.gz]; any of the three pairs

A line is *late* where it isn't over a second after the last played word and most of that time something still sounded as speech, or where it has no end in the
record at all (held_open.py leaves those out). One that waits for the mind's "in the middle" is the mind's. Heard in pieces, the last piece counts. Without a line
at all a question is *not heard*. Also how often the ear began a line with nothing played, for each minute between the questions: with a beep in one list and not in
the other the two can't be compared. No words. Needs Python 3.12, as words_right.py does."""
import os, pathlib, statistics, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "words-right"))
from held_open import TOPICS, bus_of, held, together  # noqa: E402
from words_right import cases, lists  # noqa: E402

LATE_MS, LEAD_MS = 1_000, 300


def read(folder):
    found = sorted(set(lists([folder])))
    if len(found) != 1:
        raise SystemExit(f"{os.path.basename(folder)}: {len(found)} lists in it, one was expected")
    file = found[0][1]
    bus, got = bus_of(os.path.dirname(file)), {"asked": 0, "late": [], "no end": [], "not heard": [], "took": [], "nobody": 0, "minutes": 0.0}
    for case in cases(file):
        said = [one for one in case["said"] if one.get("from") and one.get("to")]
        if not said:
            continue
        events = [e for e in case.get("events", []) if e.get("t") in TOPICS and isinstance(e.get("b"), dict)]
        events = together(events, [row for row in bus if said[0]["from"] - 120_000 < row["at"] < said[-1]["to"] + 180_000])
        turns = sorted((e for e in events if e["t"] == "hearing/turn"), key=lambda e: e["at"])
        begins = {}
        for e in turns:
            begins.setdefault(e["b"].get("line"), e["at"])
        for one in said:
            got["asked"] += 1
            # One that was open before the question is it too: music had begun it, and the question fell into it.
            mine = [line for line, at in begins.items() if at < one["to"] and any(e["b"].get("line") == line and one["from"] < e["at"] and e["b"].get("state") != "ended" for e in turns)]
            name = str(case.get("id", "?")).rpartition("-")[2]
            if not mine:
                got["not heard"].append(name)
                continue
            last = held(events, max(mine, key=begins.get), one["to"])
            if last is None:
                got["no end"].append(name)
                continue
            got["took"].append(last[0] / 1000)
            if last[0] >= LATE_MS and last[1]["sounds"] * 2 >= max(1, sum(last[1].values())):
                got["late"].append(name)
        # Before the question nobody speaks: from the case's first word on the bus until it.
        first = min((e["at"] for e in turns), default=said[0]["from"])
        first = max(first, said[0]["from"] - 30_000)
        got["minutes"] += (said[0]["from"] - first) / 60_000
        got["nobody"] += sum(first <= at < said[0]["from"] - LEAD_MS for at in begins.values())
    return got


def main(*given):
    pairs = {given[n]: (given[n + 1], given[n + 2]) for n in range(0, len(given), 3)}
    print("| list | | asked | late | of these with no end | not heard | over after, middle | lines of nobody's a minute |\n|---|---|---:|---:|---:|---:|---:|---:|")
    says = []
    for kind, folders in pairs.items():
        both = [read(folder) for folder in folders]
        for when, one in zip(("before", "after"), both):
            late = one["late"] + one["no end"]
            a_minute = f"{one['nobody'] / one['minutes']:.1f}" if one["minutes"] > 1 else "-"
            print(f"| {kind} | {when} | {one['asked']} | {len(late)} | {len(one['no end'])} | {len(one['not heard'])} | {statistics.median(one['took']) if one['took'] else 0:.2f} s | {a_minute} |")
            print(f"| | | | *{' '.join(late) or '-'}* | | *{' '.join(one['not heard']) or '-'}* | | |")
        before, after = (len(one["late"]) + len(one["no end"]) for one in both)
        # One more or less is chance.
        heard = len(both[1]["not heard"]) <= len(both[0]["not heard"]) + 1
        if both[0]["asked"] != both[1]["asked"]:
            says.append(f"{kind}: not the same number of questions, no word")
        elif kind == "music":
            says.append("music: " + (f"{before} of {both[0]['asked']} late before, under 5: nothing to mend, OUT" if before < 5 else f"{before} -> {after}, at most half: {'held' if after * 2 <= before and heard else 'MISSED, OUT'}"))
        else:
            says.append(f"{kind}: {before} -> {after}, at most one more: {'held' if after <= before + 1 and heard else 'MISSED, OUT'}")
    print("\n" + "\n".join(f"- {one}" for one in says))
    print("- *Beside it, by hand:* `soft15` by levels (compare_soft.py), and whether something beeped in one of a pair and not in the other: then no word from that pair.")


if __name__ == "__main__":
    if len(sys.argv) < 4 or (len(sys.argv) - 1) % 3 or any(kind not in ("music", "tv", "many") for kind in sys.argv[1::3]):
        sys.exit(__doc__)
    main(*sys.argv[1:])
