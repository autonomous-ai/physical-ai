#!/usr/bin/env python3
"""Lines said to the lamp without its name, with nobody in view: does the judge let them go because of the empty chair, or by itself?

    URL=… KEY=… MODEL=… python3 -B empty_chair.py CASES JOURNAL BUS
    python3 -B empty_chair.py --look CASES JOURNAL BUS      (no model: only how many questions could be made again)
    python3 -B empty_chair.py --test

`for_me.rs` tells the judge first who is in view. In a played list that is "In view: nobody." for each line, also for the ones said to the lamp. Here
each line of the list is asked again as the lamp asked it, made from the list's own record, and then with that one row changed; nothing else is.
**A question counts only if it's as long as the lamp's own, to the byte, by the journal.** The list's other lines, said by two people to each other,
are asked the same way beside them: a judge that takes them too has gained nothing.
Each is asked TIMES (3) times each way, the ways in turn; most of the three is its answer. No word of a line or an answer is printed."""
import gzip
import json
import os
import re
import sys
import urllib.error

import as_it_was_asked as was

TIMES = int(os.environ.get("TIMES", "3"))
NOBODY = "In view: nobody.\n"
FACING = "The one who spoke was facing you before they spoke too.\n"
WAYS = {
    "as the lamp asked": (NOBODY, NOBODY),
    "somebody in view": ("In view: one person.\n", "In view: two people.\n"),
    "in view, and facing it": ("In view: one person.\n" + FACING, "In view: two people.\n" + FACING),
}
SIZED = re.compile(r"an ask: who a line is for, told (\d+) bytes, functions 0, lines (\d+);")
LINE = re.compile(r"line (\S+) was said to: (\w+) \(asked")


def judged(journal):
    """Of each line the judge was asked about: its last answer, and each length its question can have had."""
    rows, found = [row for row in was.opened(journal) if "pai-mind[" in row], {}
    for at, row in enumerate(rows):
        line = LINE.search(row)
        if line:
            near = {tuple(map(int, SIZED.search(one).groups())) for one in rows[max(0, at - 60):at + 60] if SIZED.search(one)}
            found[line[1]] = (line[2].lower(), found.get(line[1], (None, set()))[1] | near)
    return found


def again(journal, bus, question):
    """(line, its answer then, the question's text or None) of each line judged."""
    lines, worlds, ways = judged(journal), [], {}
    for row in was.opened(bus):
        if '"world/state"' not in row and '"hearing/line"' not in row:
            continue
        row = json.loads(row)
        body = row.get("b") or row.get("body")
        if row["t"] == "world/state" and body.get("happened"):
            worlds = worlds[-60:] + [body]
            for made in ways.values():
                if row["at"] - made[-1][2] < 6000 and len(made[-1][1]) < 160:
                    made[-1][1].append(body)
        elif row["t"] == "hearing/line" and body.get("words") and body["line"] in lines:
            ways.setdefault(body["line"], []).append((body, worlds[-12:], row["at"]))
    for name, (answer, near) in lines.items():
        yield name, answer, one_of(question, near, ways.get(name, [])), (ways.get(name) or [({}, [], 0)])[-1][0]


def one_of(question, near, ways):
    lengths = {user for system, user in near if system == was.size("system", question)}
    for body, worlds, _ in reversed(ways):
        ended = body.get("until_us") or body["start_us"] + 1000 * ((body.get("sound") or {}).get("for_ms") or 0)
        seen = set()
        for world in worlds:
            entries = world["happened"]["entries"]
            key = (entries[-1].get("n") if entries else 0, len(entries), len(((world.get("signals") or {}).get("faces") or {}).get("faces") or []))
            if key in seen:
                continue
            seen.add(key)
            for later in range(0, 4001, 250):
                text = was.room(world, body, ended + later * 1000, was.Voices(), None)
                if was.size("user", text) in lengths:
                    return text
    return None


def whose(cases, start_ms, end_ms):
    """Which played sentence a line is: (case, whether it is the last of its case, the one said to the lamp)."""
    for case in cases:
        for at, said in enumerate(case["said"]):
            if said.get("from") and said["from"] - 700 <= start_ms <= said["to"] + 700:
                return case["id"], at + 1 == len(case["said"])
    return None


def changed(text, way, two):
    assert text.startswith(NOBODY)
    return WAYS[way][two] + text[len(NOBODY):]


def main(args):
    look, args = "--look" in args, [one for one in args if one != "--look"]
    if len(args) != 3:
        sys.exit(__doc__)
    question = (was.HERE.parents[3] / "crates/mind/src/for_me.md").read_text().rstrip()
    cases = [json.loads(row) for row in was.opened(args[0])]
    started = {}
    for row in was.opened(args[2]):
        if '"hearing/line"' in row:
            row = json.loads(row)
            body = row.get("b") or row.get("body")
            started.setdefault(body["line"], row["at"])
    kinds, late = {}, 0
    print("| line | said to | then | " + " | ".join(WAYS) + " |\n|---|---|---|" + "---:|" * len(WAYS))
    for name, then, text, _ in again(args[1], args[2], question):
        played = whose(cases, started.get(name, 0), 0)
        if not played:
            continue
        kind = "the lamp" if played[1] else "each other"
        some = kinds.setdefault(kind, {"lines": 0, "made again": 0, "then": 0, **dict.fromkeys(WAYS, 0)})
        some["lines"] += 1
        if not text or not text.startswith(NOBODY):
            print(f"| {name[-3:]} | {kind} | {then} | " + " | ".join(["not made again" if not text else "somebody was in view"] + ["–"] * (len(WAYS) - 1)) + " |")
            continue
        some["made again"] += 1
        some["then"] += then == "lamp"
        yes = dict.fromkeys(WAYS, 0)
        for _ in range(0 if look else TIMES):
            for way in WAYS:
                try:
                    yes[way] += was.ask(question, changed(text, way, "behind-others" in played[0])) == "lamp"
                    late = 0
                except urllib.error.HTTPError as error:
                    sys.exit(f"**Ended: refused ({error.code}).**")
                except (OSError, ValueError, KeyError):
                    late += 1
                    if late == 2:
                        sys.exit("**Ended: two in a row had no answer.**")
        for way in WAYS:
            some[way] += 2 * yes[way] > TIMES
        print(f"| {name[-3:]} | {kind} | {then} | " + " | ".join("–" if look else f"{yes[way]} of {TIMES}" for way in WAYS) + " |", flush=True)
    print("\n| said to | lines | made again | taken then, on the lamp | " + " | ".join(WAYS) + " |\n|---|---:|---:|---:|" + "---:|" * len(WAYS))
    for kind, some in kinds.items():
        print(f"| {kind} | " + " | ".join(str(some[key]) for key in ("lines", "made again", "then", *WAYS)) + " |")


def test():
    text = NOBODY + 'Said before, oldest first:\n- nothing\nJust now, voice A said: "In view: nobody."'
    assert changed(text, "as the lamp asked", False) == text
    assert changed(text, "somebody in view", True) == "In view: two people.\n" + text[len(NOBODY):]
    assert changed(text, "in view, and facing it", False).startswith("In view: one person.\nThe one who spoke was facing you")
    cases = [{"id": "x-behind-others-01", "said": [{"from": 1000, "to": 2000}, {"from": 5000, "to": 6000}]}]
    assert whose(cases, 1500, 0) == ("x-behind-others-01", False) and whose(cases, 5200, 0) == ("x-behind-others-01", True) and whose(cases, 3500, 0) is None
    world = {"signals": {"camera": True, "faces": {"faces": []}}, "happened": {"entries": []}}
    line = {"line": "l", "start_us": 1_000_000, "until_us": 2_000_000, "words": "Did you miss me?", "sound": {"voice": 3}}
    asked = was.room(world, line, 2_000_000, was.Voices(), None)
    assert one_of("Q", {(was.size("system", "Q"), was.size("user", asked))}, [(line, [world], 0)]) == asked
    assert one_of("Q", {(was.size("system", "Q"), 5)}, [(line, [world], 0)]) is None
    print("test ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
