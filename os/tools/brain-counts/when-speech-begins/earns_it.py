#!/usr/bin/env python3
"""Does the ear of 29 December's evening stay? Its lists on the lamp before it and with it, and the bars that were set before (#13080 8166490824, 8166934839, 8168717532).

    earns_it.py --test
    earns_it.py music BEFORE AFTER tv BEFORE AFTER many BEFORE AFTER      folders of played lists, cases.jsonl[.gz] and bus.jsonl[.gz]; any of the three pairs

A line is *late* where it isn't over a second after the last played word and most of that time something still sounded as speech, or where it has no end in the
record at all (held_open.py leaves those out). One that waits for the mind's "in the middle" is the mind's. Heard in pieces, the last piece counts. *Not heard* is a question of which the
lamp settled no line as said to it within 20 s (`call/verdict`, as Hear 2's words_right.py has it): beside a television or music some line is always open, and taking that for the question's would let
a deaf ear pass. Each such question is told with its reason. Also how often the ear began a line with nothing played, for each minute between the questions: with a beep in one list and not in
the other the two can't be compared. No words. Needs Python 3.12, as words_right.py does."""
import json, os, pathlib, statistics, sys, tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "words-right"))
from held_open import TOPICS, bus_of, held, together  # noqa: E402
from words_right import cases, lists  # noqa: E402

LATE_MS, LEAD_MS, TAKEN_MS = 1_000, 300, 20_000


def read(folder):
    found = sorted(set(lists([folder])))
    if len(found) != 1:
        raise SystemExit(f"{os.path.basename(folder)}: {len(found)} lists in it, one was expected")
    file = found[0][1]
    bus, got = bus_of(os.path.dirname(file)), {"asked": 0, "late": [], "no end": [], "not heard": [], "took": [], "nobody": 0, "minutes": 0.0, "judged": 0, "why": []}
    for case in cases(file):
        said = [one for one in case["said"] if one.get("from") and one.get("to")]
        if not said:
            continue
        verdicts = [e for e in case.get("events", []) if e.get("t") == "call/verdict" and isinstance(e.get("b"), dict)]
        got["judged"] += len(verdicts)
        events = [e for e in case.get("events", []) if e.get("t") in TOPICS and isinstance(e.get("b"), dict)]
        events = together(events, [row for row in bus if said[0]["from"] - 120_000 < row["at"] < said[-1]["to"] + 180_000])
        turns = sorted((e for e in events if e["t"] == "hearing/turn"), key=lambda e: e["at"])
        begins = {}
        for e in turns:
            begins.setdefault(e["b"].get("line"), e["at"])
        for one in said:
            got["asked"] += 1
            # The line may have been open before the question: music had begun it, and the question fell into it.
            taken = {e["b"].get("line") for e in verdicts if one["from"] <= e["at"] < one["to"] + TAKEN_MS and e["b"].get("settled") and (e["b"].get("called") or {}).get("open")}
            mine = [line for line in taken if begins.get(line, one["to"]) < one["to"]]
            name = str(case.get("id", "?")).rpartition("-")[2]
            if not mine:
                got["not heard"].append(name)
                # Whose miss it is: without its name the ear can have it whole, and the mind says it wasn't for the lamp.
                own = {line for line, at in begins.items() if one["from"] - LEAD_MS <= at < one["to"]}
                said_of = [e["b"] for e in verdicts if e["b"].get("line") in own and e["b"].get("settled")]
                late = any((b.get("called") or {}).get("open") for b in said_of)
                got["why"].append(f"{name}: " + ("no line began in it" if not own else "taken, but later than 20 s" if late else "a line began, and was judged not for the lamp" if said_of else "a line began, and nobody judged it")
                                  + (", its name was said" if "lamp" in str(one.get("words", "")).lower() else ", said without its name"))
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
    if got["asked"] and not got["judged"]:
        raise SystemExit(f"{os.path.basename(folder)}: no call/verdict in its cases, so nobody can say which line was the question's")
    return got


def main(*given):
    pairs = {given[n]: (given[n + 1], given[n + 2]) for n in range(0, len(given), 3)}
    print("| list | | asked | late | of these with no end | not heard | over after, middle | lines of nobody's a minute |\n|---|---|---:|---:|---:|---:|---:|---:|")
    says, told = [], []
    for kind, folders in pairs.items():
        both = [read(folder) for folder in folders]
        told += both
        for when, one in zip(("before", "after"), both):
            late = one["late"] + one["no end"]
            a_minute = f"{one['nobody'] / one['minutes']:.1f}" if one["minutes"] > 1 else "-"
            print(f"| {kind} | {when} | {one['asked']} | {len(late)} | {len(one['no end'])} | {len(one['not heard'])} | {statistics.median(one['took']) if one['took'] else 0:.2f} s | {a_minute} |")
            print(f"| | | | *{' '.join(late) or '-'}* | | *{' '.join(one['not heard']) or '-'}* | | |")
        for when, one in zip(("before", "after"), both):
            if one["why"]:
                print(f"| | *not heard, {when}:* {' · '.join(one['why'])} | | | | | | |")
        before, after = (len(one["late"]) + len(one["no end"]) for one in both)
        # One more or less is chance.
        heard = len(both[1]["not heard"]) <= len(both[0]["not heard"]) + 1
        if both[0]["asked"] != both[1]["asked"]:
            says.append(f"{kind}: not the same number of questions, no word")
        elif kind == "music":
            says.append("music: " + (f"{before} of {both[0]['asked']} late before, under 5: nothing to mend, OUT" if before < 5 else f"{before} -> {after}, at most half: {'held' if after * 2 <= before and heard else 'MISSED, OUT'}"))
        else:
            says.append(f"{kind}: {before} -> {after}, at most one more: {'held' if after <= before + 1 and heard else 'MISSED, OUT'}")
    if any(one["asked"] and len(one["not heard"]) * 2 > one["asked"] for one in told):
        says.append("in one of the lists more than half weren't heard: how late the others were says little")
    print("\n" + "\n".join(f"- {one}" for one in says))
    print("- *Beside it, by hand:* `soft15` by levels (compare_soft.py), and whether something beeped in one of a pair and not in the other: then no word from that pair.")


def test():
    """Beside a television whose own line is open all the time: taken and over at once, taken late, never taken."""
    def case(n, line, ended):
        a = 1_798_500_000_000 + n * 60_000
        b = a + 2_000
        turn = lambda at, line, state: {"t": "hearing/turn", "at": at, "b": {"line": line, "state": state, "since_us": at}}
        events = [turn(at, f"tv-{n}", "goes_on") for at in range(a - 5_000, b + 15_000, 100)]
        if line:
            events += [turn(at, f"q-{n}", "speaking") for at in range(a + 200, b + ended, 100)] + [turn(b + ended, f"q-{n}", "ended")]
        events.append({"t": "call/verdict", "at": b + ended + 100, "b": {"line": f"q-{n}" if line else f"tv-{n}", "settled": True, "called": {"open": bool(line)}}})
        return {"id": f"loud12-tv-{n:02}", "kind": "tv", "said": [{"from": a, "to": b, "words": "Hey Lamp, what time is it?", "voice": "K"}], "a": a - 5_000, "z": b + 15_000, "events": sorted(events, key=lambda e: e["at"])}
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "cases.jsonl"), "w") as file:
            file.writelines(json.dumps(one) + "\n" for one in (case(1, True, 400), case(2, True, 6_000), case(3, False, 0)))
        got = read(folder)
    assert (got["asked"], got["late"], got["no end"], got["not heard"]) == (3, ["02"], [], ["03"]), got
    assert got["why"] == ["03: no line began in it, its name was said"], got["why"]
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        sys.exit(test())
    if len(sys.argv) < 4 or (len(sys.argv) - 1) % 3 or any(kind not in ("music", "tv", "many") for kind in sys.argv[1::3]):
        sys.exit(__doc__)
    main(*sys.argv[1:])
