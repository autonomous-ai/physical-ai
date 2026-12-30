#!/usr/bin/env python3
"""Two people talk beside the lamp, and one more line comes. Did the lamp take that one for itself?

  whose.py FOLDER              one play: each case, and the kinds
  whose.py --beside OLD NEW    two plays, the build without `the judge is told whom each line before was for` and the one with it: the bars
  whose.py --test              the script by itself

`whose-40.json`, ten of each: `murmur`, "yeah" behind half a minute of two others, the lamp's last word before that, in every other case a question of its own that nobody answered; `first`, a question to a lamp nobody has
called; `answer`, to what the lamp has just asked; `again`, a question asked twice, 7 s apart. A case is right where the line is taken, but for `murmur`,
where it is let go. Taken: the last settled `call/verdict` on the line is open, whatever opened it.

Bars, set before (Builder 4 on #13196, 30 Dec): `murmur` wrongly taken at most half of the build without it, and none fewer right of the other three.
Fewer than four taken there: the list doesn't show the fault and says nothing. A line that ran together with the talk before it can't be told and is left out;
fewer than eight usable of a kind: no verdict. It prints no word that isn't the list's own, and none at all of what was heard."""
import gzip
import json
import pathlib
import sys

KINDS = ("murmur", "first", "answer", "again")


def rows(path):
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            try:
                yield json.loads(line)
            except ValueError:
                continue


def of(folder, name):
    found = sorted(pathlib.Path(folder).glob(name + "*"))
    if not found:
        raise SystemExit(f"no {name} in the folder")
    return rows(found[0])


def heard(folder):
    """Each line: when its first words came, and whether its last settled verdict is open."""
    began, taken = {}, {}
    for row in of(folder, "bus.jsonl"):
        if row.get("t") not in ("hearing/line", "call/verdict"):
            continue
        body = row["b"] if isinstance(row["b"], dict) else json.loads(row["b"])
        if row["t"] == "hearing/line" and body.get("words"):
            began.setdefault(body["line"], row["at"])
        elif row["t"] == "call/verdict" and body.get("settled"):
            taken[body["line"]] = bool((body.get("called") or {}).get("open"))
    return began, taken


def one(said, target, began, taken):
    """Whether the line is taken: None where it can't be told. `again` counts from its first asking."""
    mine, before = said[target], said[target - 1] if target else None
    if not mine.get("from") or not mine.get("to"):
        return None
    # First words come within some seconds of the voice's beginning, and never before it.
    within = [line for line, at in began.items() if mine["from"] <= at <= mine["to"] + 4000]
    if within:
        return any(taken.get(line, False) for line in within)
    # Nothing begun there: it ran together with what was said before, if that line was still open, or it wasn't heard.
    joined = before and any(before["from"] <= at < mine["from"] for at in began.values())
    return None if joined else False


def read(folder, plan):
    began, taken = heard(folder)
    out = []
    for case in of(folder, "cases.jsonl"):
        want = plan.get(case.get("id"))
        if not want or not case.get("said") or len(case["said"]) <= want["target"]:
            continue
        got = one(case["said"], want["target"], began, taken)
        if want["kind"] == "again" and not got:
            first = one(case["said"], want["target"] - 1, began, taken)
            got = True if first else got
        out.append((want["kind"], case["id"], got))
    return out


def counted(play):
    return {kind: (sum(got is True for k, _, got in play if k == kind), sum(got is not None for k, _, got in play if k == kind)) for kind in KINDS}


def verdict(old, new):
    old, new = counted(old), counted(new)
    if min(n for side in (old, new) for _, n in side.values()) < 8:
        return "NO VERDICT: fewer than eight usable of a kind"
    if old["murmur"][0] < 4:
        return "NO VERDICT: the build without it takes fewer than four, so the list doesn't show the fault"
    if 2 * new["murmur"][0] * old["murmur"][1] > old["murmur"][0] * new["murmur"][1]:
        return "MISSED: more than half of the murmurs are still taken"
    lost = [kind for kind in KINDS[1:] if new[kind][0] * old[kind][1] < old[kind][0] * new[kind][1]]
    return "MISSED: fewer taken of " + ", ".join(lost) if lost else "HELD"


def show(name, play):
    print(f"\n{name}\n| | taken | usable |\n|---|---:|---:|")
    for kind, (taken, usable) in counted(play).items():
        print(f"| {kind} | {taken} | {usable} |")


def test():
    def play(murmur, first=9, answer=9, again=9, usable=10):
        return [(kind, f"{kind}-{n}", n < taken if n < usable else None) for kind, taken in zip(KINDS, (murmur, first, answer, again)) for n in range(10)]
    for old, new, end in ((play(6), play(3), "HELD"), (play(6), play(6), "MISSED: more"), (play(6), play(4), "MISSED: more"), (play(6), play(0, first=8), "MISSED: fewer taken of first"),
                          (play(6), play(2, again=8), "MISSED: fewer taken of again"), (play(3), play(0), "NO VERDICT"), (play(6), play(2, usable=7), "NO VERDICT")):
        assert verdict(old, new).startswith(end), (end, verdict(old, new))
    said = [{"from": 1000, "to": 2000}, {"from": 9000, "to": 9500}]
    for began, taken, got in (({"a": 1200, "b": 9400}, {"a": True}, False), ({"a": 1200, "b": 9400}, {"b": True}, True), ({"a": 1200}, {"a": True}, None), ({}, {}, False)):
        assert one(said, 1, began, taken) is got, (began, taken)
    cases = json.loads(pathlib.Path(__file__).with_name("whose-40.json").read_text())
    assert [sum(case["kind"] == kind for case in cases) for kind in KINDS] == [10] * 4
    calls = [case["say"][0][1] for case in cases if case["kind"] == "murmur"]
    assert sum(call in ("Hey Lamp.", "Hey Lamp, set a timer.") for call in calls) == 5
    assert all(len(case["say"]) == len(case["voices"]) and case["target"] == len(case["say"]) - 1 for case in cases)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    plan = {case["id"]: case for case in json.loads(pathlib.Path(__file__).with_name("whose-40.json").read_text())}
    if len(argv) == 3 and argv[0] == "--beside":
        plays = [read(folder, plan) for folder in argv[1:]]
        for name, play in zip(("without", "with"), plays):
            show(name, play)
        print("\n" + verdict(*plays))
    elif len(argv) == 1 and not argv[0].startswith("-"):
        play = read(argv[0], plan)
        for kind, name, got in play:
            print(name, {True: "taken", False: "let go", None: "can't be told"}[got])
        show("this play", play)
    else:
        raise SystemExit(__doc__)
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
