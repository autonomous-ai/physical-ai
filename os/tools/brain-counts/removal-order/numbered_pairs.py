"""Cases 13–20 of 3522, changing only the presence of the matching numbered fact.

--check is offline. --synthetic makes 16 serial asks, no tools executed.
The numerator is correct(number=<matching ID>, text=...) in the first
round. Read the synthetic arguments too for wrong text or extra deletions.
This measures selection conditional on retrieval, never a stored result.
"""
import argparse
from collections import Counter
import json
import sys

from removal_order import HERE, REMOVE, ask_writer, prompts, reply, synthetic_line

OLD = (
    "My locker is seven.", "I live in York.", "The keys are in the hall.",
    "My project name is Stone.", "My bike is green.", "My library is Pine.",
    "Ed feeds the cat.", "The rehearsal is in hall A.",
)
ANCHOR = "- kept (number 4): her sister is Eva"


def pairs():
    ask = json.loads((HERE / "ask.json").read_text())
    base = ask["system"]["content"]
    if base.count(ANCHOR) != 1:
        raise ValueError("unexpected starting message")
    for group, n, text in prompts():
        if group != "new-first" or n < 13:
            continue
        number = 79100 + n - 1  # same IDs as the scripted writer-input test
        line = f"\n- kept (number {number}), from an unidentified speaker: {OLD[n-13]}"
        for shown in (n % 2 == 1, n % 2 == 0):
            system = base.replace(ANCHOR, ANCHOR + line) if shown else base
            row = dict(messages=[dict(role="system", content=system),
                                 dict(role="user", content=text)], tools=ask["tools"])
            yield n, shown, number, row


def hit(calls, target):
    for fn in calls:
        if fn["name"] != "correct":
            continue
        try:
            args = json.loads(fn["arguments"])
        except ValueError:
            continue
        if (isinstance(args, dict) and type(args.get("number")) is int
                and args["number"] == target and args.get("asked_number") is None
                and isinstance(args.get("text"), str) and args["text"].strip()):
            return True
    return False


def check():
    data = list(pairs())
    assert len(data) == 16 and len({x[2] for x in data}) == 8
    for i in range(0, 16, 2):
        (n, off, target, absent), (_, on, _, present) = sorted(data[i:i+2])
        assert not off and on and absent["tools"] == present["tools"]
        assert absent["messages"][1] == present["messages"][1]
        base = absent["messages"][0]["content"]
        assert OLD[n-13] not in base and str(target) not in base
        extra = f"\n- kept (number {target}), from an unidentified speaker: {OLD[n-13]}"
        assert present["messages"][0]["content"].replace(extra, "") == base
    for args, wanted in [({"number": 3}, True), ({"number": 4}, False),
                         ({"asked_number": 3}, False), ({"number": "3"}, False),
                         ({"number": 3, "asked_number": 1}, False), ({}, False)]:
        fn = dict(name="correct", arguments=json.dumps(dict(text="new", **args)))
        assert hit([fn], 3) == wanted


def run():
    totals = Counter()
    for n, shown, target, row in pairs():
        group = "shown" if shown else "absent"
        try:
            choice = ask_writer(row)
            names = reply(choice)
            offered = {t["function"]["name"] for t in row["tools"]}
            line = synthetic_line(group, n, row["messages"][1]["content"], choice, offered)
            calls = json.loads(line.removeprefix("SYNTHETIC "))["calls"]
            matched = hit(calls, target)
        except (OSError, ValueError, TypeError, AttributeError, KeyError, IndexError) as err:
            sys.exit(f"Case {n} {group} incomplete ({type(err).__name__}). No score.")
        print(line, flush=True)
        totals[group] += matched
        totals[group, "remove"] += bool(REMOVE.intersection(names))
    for group in ("absent", "shown"):
        print(group, "correct with target", totals[group], "/ 8",
              "any removal", totals[group, "remove"], "/ 8")
    print("Target met" if totals["shown"] >= 7 else "Target missed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--synthetic", action="store_true")
    args = parser.parse_args()
    check()
    if args.check:
        print("Eight paired prompts and six argument controls passed.")
    else:
        run()
