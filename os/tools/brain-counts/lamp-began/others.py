#!/usr/bin/env python3
"""to-others10 as it was played: how many of the ten sentences to somebody else, right behind the lamp's own reminder, it took for its own.

    others.py CASES.jsonl BUS...

CASES is the list as it was played: each case with `id`, `a` and `e` (its beginning, and the end of what was said) and `said`, `[{"from", "to"}]`, in ms.
BUS is its record. Read are `voice/line`, `world/state`, `hearing/turn`, `hearing/line` and `call/verdict`. Prints times and codes, never a word. Asks no
model and writes nothing.

An occasion counts, as in hear-m2's `its_own_talk.py`, where the reminder rang, its words answered no line, and the talk had been closed before it. "Taken":
the last settled verdict on a line heard while the sentence was said, or up to 1.5 s behind it, is that it was for the lamp. The bar stands in `make.py`."""
import argparse, collections, gzip, json, pathlib, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "asleep-told"))
import asleep_told  # noqa: E402

asleep_told.TOPICS = ("voice/line", "world/state", "hearing/turn", "hearing/line", "call/verdict")
BEHIND_MS, FEW = 1_500, 8


def of_cases(cases, told):
    seen, verdicts, says, talk = {}, {}, [], []
    for at, topic, body in told:
        if topic == "voice/line" and body.get("text") and not body.get("answers"):
            says.append(at)
        elif topic == "world/state" and "conversation_open" in body and (not talk or talk[-1][1] != body["conversation_open"]):
            talk.append((at, body["conversation_open"]))
        elif topic in ("hearing/turn", "hearing/line") and body.get("line") and body.get("opened") != "typed":
            seen.setdefault(body["line"], at)
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            verdicts[body["line"]] = bool((body.get("called") or {}).get("open"))
    by = collections.defaultdict(dict)
    for case in cases:
        if str(case.get("id", "")).startswith("others-"):
            _, number, part = case["id"].split("-")
            by[number][part] = case
    for number, parts in sorted(by.items()):
        said = next(iter(parts.get("other", {}).get("said") or []), None)
        if set(parts) != {"set", "rings", "other"} or not said:
            yield number, None, "not played to its end"
            continue
        # The player goes on once the lamp has begun to speak: its words can be told a moment into the next case.
        rang = any(parts["rings"]["a"] < at <= said["from"] + BEHIND_MS for at in says)
        shut = any(not is_open and parts["set"]["e"] < at < said["from"] for at, is_open in talk)
        judged = [verdicts[line] for line, at in seen.items() if said["from"] <= at <= said["to"] + BEHIND_MS and line in verdicts]
        why = "no reminder rang" if not rang else "the talk had not closed" if not shut else "nothing heard, or never settled" if not judged else ""
        yield number, None if why else any(judged), why


def main():
    parse = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parse.add_argument("cases"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    with (gzip.open if args.cases.endswith(".gz") else open)(args.cases, "rt") as lines:
        cases = [json.loads(line) for line in lines if line.strip()]
    told = sorted(((at, topic, body) for bus in args.bus for at, _, topic, body in asleep_told.rows(bus)), key=lambda row: row[0])
    missing = [topic for topic in asleep_told.TOPICS if not any(row[1] == topic for row in told)]
    if missing:
        raise SystemExit("NOT COUNTED: nothing in it of " + ", ".join(missing))
    found = list(of_cases(cases, told))
    print("| occasion | |\n|---|---|\n" + "\n".join(f"| {number} | {why or ('taken' if taken else 'let go')} |" for number, taken, why in found))
    some = [taken for _, taken, _ in found if taken is not None]
    verdict = "it says nothing, too few" if len(some) < FEW else "held" if sum(some) * 10 <= len(some) else "MISSED"
    print(f"\nsaid to somebody else: taken {sum(some)} of {len(some)} that count, bar at most 1 of 10: {verdict}")


if __name__ == "__main__":
    main()
