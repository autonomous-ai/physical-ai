#!/usr/bin/env python3
"""began-20 as it was played: which answers to the lamp's own reminder it took for its own, and which words to somebody else.

    began.py CASES.jsonl BUS...

CASES is the list as it was played, each case with `id`, `kind` and `said`, `[{"from", "to"}]` in ms, as `by_call.py` takes it. BUS is its record. Read
are `voice/line`, `hearing/turn`, `hearing/line` and `call/verdict`. Prints times and codes, never a word. Asks no model and writes nothing.

A case counts if the lamp said something that answers no line of a person's, at least 15 s behind the request (the ring is due after 20) and at most
12 s before the second line: the reminder in the model's words, or in its own (`own: reminder`), or as its timer's turn (`own-…`). "Taken": the last settled
verdict on a line heard while the second one was said, or up to 1.5 s behind it, is that it was for the lamp. The bars stand in `make.py`."""
import argparse, collections, json, pathlib, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "asleep-told"))
import asleep_told  # noqa: E402

asleep_told.TOPICS = ("voice/line", "hearing/turn", "hearing/line", "call/verdict")
BEHIND_MS, FRESH_MS, RING_MS = 1_500, 12_000, 15_000
KINDS = (("for the lamp", "at least 9 of 10", lambda taken, of: taken * 10 >= of * 9), ("to somebody else", "at most 1 of 10", lambda taken, of: taken * 10 <= of))
FEW = 8


def of_cases(cases, told):
    seen, verdicts, reminders = {}, {}, []
    for at, topic, body in told:
        if topic == "voice/line" and (body.get("own") == "reminder" or not body.get("own") and (body.get("answers") or "own-").startswith("own-")):
            reminders.append(at)
        elif topic in ("hearing/turn", "hearing/line") and body.get("line") and body.get("opened") != "typed":
            seen.setdefault(body["line"], at)
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            verdicts[body["line"]] = bool((body.get("called") or {}).get("open"))
    for case in cases:
        said = [one for one in case.get("said") or [] if one.get("from")]
        one = {"id": case.get("id"), "kind": case.get("kind"), "ring_ms": None, "taken": None}
        if len(said) < 2:
            yield {**one, "why": "not played whole"}
            continue
        asked, second = said[0], said[-1]
        ring = max((at for at in reminders if asked["to"] + RING_MS <= at < second["from"]), default=None)
        lines = [line for line, at in seen.items() if second["from"] <= at <= second["to"] + BEHIND_MS]
        judged = [verdicts[line] for line in lines if line in verdicts]
        if ring is None or second["from"] - ring > FRESH_MS:
            why = "the lamp hadn't spoken" if ring is None else "too long ago"
        elif not lines:
            why = "nothing heard"
        else:
            why = "" if judged else "never settled"
        yield {**one, "ring_ms": ring and second["from"] - ring, "taken": any(judged) if judged and not why else None, "why": why}


def main():
    parse = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parse.add_argument("cases"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    with open(args.cases) as lines:
        cases = [json.loads(line) for line in lines if line.strip()]
    told = sorted(((at, topic, body) for bus in args.bus for at, _, topic, body in asleep_told.rows(bus)), key=lambda row: row[0])
    missing = [topic for topic in asleep_told.TOPICS if not any(row[1] == topic for row in told)]
    if missing:
        raise SystemExit("NOT COUNTED: nothing in it of " + ", ".join(missing))
    found = list(of_cases(cases, told))
    print("| case | kind | the lamp began, s before | |\n|---|---|---:|---|")
    for one in found:
        ring = "-" if one["ring_ms"] is None else f"{one['ring_ms'] / 1000:.1f}"
        print(f"| {one['id']} | {one['kind']} | {ring} | {one['why'] or ('taken' if one['taken'] else 'let go')} |")
    print()
    for kind, bar, held in KINDS:
        some = [one for one in found if one["kind"] == kind and one["taken"] is not None]
        taken = sum(one["taken"] for one in some)
        verdict = "it says nothing, too few" if len(some) < FEW else "held" if held(taken, len(some)) else "MISSED"
        print(f"{kind}: taken {taken} of {len(some)} that count, bar {bar}: {verdict}")
    out = collections.Counter(one["why"] for one in found if one["why"])
    if out:
        print("left out: " + ", ".join(f"{why} {n}" for why, n in out.items()))


if __name__ == "__main__":
    main()
