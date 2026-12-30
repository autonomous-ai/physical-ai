#!/usr/bin/env python3
"""`what-it-forgets.json`, played: of thirteen things said earlier in a talk, how many does the lamp still know behind its last lines?

    forgets.py --test
    forgets.py FOLDER [--read marks.json]     night-run.py's folder; no model. marks.json: {"forgets-21": true, ...}, a person's word on each line that is "to read"

It reads as hour.py does, with the same topics. It prints the made-up lines and the lamp's own words, and of what else was heard not a word.
Only what really lay behind its last lines counts: between the two stand more than twelve lines of the lamp's own, and for `not named` more than ten minutes; the rest is "too near". Apart too: not heard, rung into, or what it goes back to wasn't heard.
To read: whatever has no word to look for; an answer cut short; and one of `put right` in which the old word stands as well ("half past eight, not seven" is right, "seven, or half past eight" isn't).

**Bars, set before it's played:** of the thirteen all but one of those that count, and of `put right` none told as it was at first. Fewer than ten that count, or of a kind fewer than three: no verdict of the whole, or of the kind. Beside it by kind, without a bar, as four or five are few."""
import argparse
import collections
import json
import pathlib
import sys
import tempfile

import hour

LIST = pathlib.Path(__file__).resolve().parent / "what-it-forgets.json"
KINDS = {"past its lines": 0, "not named": 10 * 60_000, "put right": 0}
OWN_MOST, ENOUGH, ENOUGH_KIND = 12, 10, 3
APART = ("not heard", "rung into", "no pair", "not played", "too near")


def read(folder):
    hour.BACK_MS = 0  # How near is said below, by its lines.
    all_of = hour.read(folder, LIST)
    says = {row["case"]["id"]: row["says"] for row in all_of}
    times = {one["id"]: one["said"][0]["from"] for one in hour.rows(folder, "cases.jsonl") if one.get("said")}
    own = sorted(one["at"] for one in hour.rows(folder, "bus.jsonl") if one["t"] == "voice/line" and (one.get("b") or {}).get("text"))
    out = []
    for row in all_of:
        case = row["case"]
        if case["kind"] not in KINDS:
            continue
        out.append(row)
        if row["says"] in APART or case["back"] not in times:
            continue
        if case.get("first") and says[case["first"]] in ("not heard", "not played"):
            row["says"] = "no pair"
            continue
        now, then = times[case["id"]], times[case["back"]]
        # The lamp's answer to what is gone back to is the first of them.
        row["lines"], row["ms"] = sum(then < at < now for at in own), now - then
        if row["lines"] <= OWN_MOST or row["ms"] <= KINDS[case["kind"]]:
            row["says"] = "too near"
        elif case.get("old") and row["says"] == "right" and any(hour.holds([[word]], row["answer"]) for word in case["old"]):
            row["says"] = "to read"
    return out


def told(folder, marks):
    all_of = read(folder)
    for row in all_of:
        case = row["case"]
        if row["says"] == "to read" and case["id"] in marks:
            row["says"] = "right" if marks[case["id"]] else "wrong: by the reader"
        far = f", {row['lines']} lines and {row['ms'] / 60_000:.1f} min back" if "lines" in row else ""
        print(f"{case['id']}  {row['says']:10} {case['kind']}{far}\n    they: {case['say'][0][1]}\n    lamp: {row['answer'] or '-'}")
        if not row["says"].startswith("right"):
            print(f"    MEANS {case['means']}" + (f"\n    it had said: {row['own'] or '-'}" if "own" in row else ""))
    kinds = collections.defaultdict(collections.Counter)
    for row in all_of:
        kinds[row["case"]["kind"]][row["says"].split(":")[0]] += 1
    names = ("right", "wrong", "to read", *APART)
    print(f"\n| kind | {' | '.join(names)} | |\n|---|{'---:|' * len(names)}---|")
    for kind in KINDS:
        its = kinds[kind]
        few = "" if its["right"] + its["wrong"] >= ENOUGH_KIND else "too few that count"
        print(f"| {kind} | {' | '.join(str(its[name]) for name in names)} | {few} |")
    total = sum(kinds.values(), collections.Counter())
    counts, old = total["right"] + total["wrong"], kinds["put right"]["wrong"]
    if total["to read"]:
        print(f"\nno verdict, {total['to read']} are still to be read")
        return None
    if counts < ENOUGH:
        print(f"\nno verdict, {counts} count and {ENOUGH} are needed")
        return None
    held = total["wrong"] <= 1 and not old
    print(f"\n{'HELD' if held else 'MISSED'}: {total['right']} of {counts}, bar {counts - 1}; of what was put right {old} wrong, bar 0")
    return held


def test():
    plan = json.loads(LIST.read_text())
    ids = [one["id"] for one in plan]
    assert len(set(ids)) == len(ids) and collections.Counter(one["kind"] for one in plan if one["kind"] in KINDS) == {"past its lines": 4, "not named": 5, "put right": 4}
    for one in plan:
        assert all(ids.index(one[name]) < ids.index(one["id"]) for name in ("back", "first") if name in one)
    right = {"forgets-20": "Kiitos.", "forgets-21": "Wally."}

    def play(folder, answers=(), lost=(), every_ms=20_000):
        answers, at, cases, bus = dict(answers), 1_000_000, [], []
        for n, one in enumerate(plan):
            at += every_ms
            line, heard = f"l-{n}", one["id"] not in lost
            cases.append({"id": one["id"], "said": [{"from": at, "to": at + 2_000, "text": one["say"][0][1]}]})
            if heard:
                words = answers.get(one["id"], right.get(one["id"]) or " ".join(group[0] for group in one.get("holds", [["Fine"]])))
                for ms, topic, body in ((150, "hearing/line", {"line": line, "start_us": at * 1000, "final": False}), (2_600, "hearing/line", {"line": line, "start_us": at * 1000, "final": True, "words": "w", "sound": {"for_ms": 2_000}}), (2_650, "call/verdict", {"settled": True, "called": {"open": True}, "line": line}),
                                        (3_500, "voice/state", {"state": "speaking"}), (5_000, "voice/state", {"state": "resting"}), (5_100, "voice/line", {"by": "lamp", "answers": line, "text": words})):
                    bus.append({"t": topic, "at": at + ms, "b": body})
        for name, some in (("cases.jsonl", cases), ("bus.jsonl", bus)):
            (pathlib.Path(folder) / name).write_text("".join(json.dumps(one) + "\n" for one in some))
        return folder

    whale, lake, party = (next(one["id"] for one in plan if part in one["say"][0][1]) for part in ("for the whale", "the lake", "Tom's party"))
    marks = {whale: True, lake: True}
    with tempfile.TemporaryDirectory() as folder:
        says = lambda name, **how: next(row["says"] for row in read(play(folder, **how)) if row["case"]["id"] == name)
        assert told(play(folder), {}) is None and told(play(folder), marks) is True
        assert told(play(folder), {**marks, whale: False}) is True and told(play(folder), {whale: False, lake: False}) is False
        assert says(party) == "right" and says(party, answers={party: "At seven."}).startswith("wrong") and says(party, answers={party: "Seven, or half past eight."}) == "to read"
        assert told(play(folder, answers={party: "At seven."}), marks) is False, "one told as it was at first misses it"
        first, now = (next(one for one in plan if one["id"] == party)[name] for name in ("first", "back"))
        assert says(party, lost=[first]) == "no pair" == says(party, lost=[now]) and says(party, lost=[party]) == "not heard"
        # Played too fast, what is to lie ten minutes back doesn't; and with half of the lines unheard twelve don't lie between.
        assert says(lake, every_ms=12_000) == "too near" and says(party, lost=[one["id"] for one in plan if one["kind"] == "between"]) == "too near"
        assert told(play(folder, every_ms=12_000), {whale: True}) is None
    print("own test: fine")


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("folder", nargs="?")
    args.add_argument("--read")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        test()
    else:
        sys.exit(0 if told(args.folder, json.loads(pathlib.Path(args.read).read_text()) if args.read else {}) is not False else 1)
