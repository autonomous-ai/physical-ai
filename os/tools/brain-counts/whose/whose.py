#!/usr/bin/env python3
"""Two people talk beside the lamp, and one more line comes. Did the lamp take that one for itself?

  whose.py FOLDER              one play: each case, and the kinds
  whose.py --beside OLD NEW    two plays, the build without `the judge is told whom each line before was for` and the one with it: the bars
  whose.py --test              the script by itself

`whose-40.json`, ten of each: `murmur`, "yeah" behind half a minute of two others, the lamp's last word before that, in every other case a question of its own that nobody answered; `first`, a question to a lamp nobody has
called; `answer`, to what the lamp has just asked; `again`, a question asked twice, 7 s apart. A case is right where the line is taken, but for `murmur`,
where it is let go. Taken: the last settled `call/verdict` on the line is open, whatever opened it.

Bars, set before (Builder 4 on #13196, 30 Dec): `murmur` wrongly taken at most half of the build without it, and none fewer right of the other three.
Fewer than four taken there: the list doesn't show the fault and says nothing. A line is a clip's by when it sounded, not by when it was told (Reviewer 6). One that still holds the call before it can't be told and is left out, a clip nobody read a line of too, and so is an answer to a question the lamp hadn't asked yet;
only cases that can be told on both builds count, and fewer than eight of them of a kind: no verdict. It prints no word that isn't the list's own, and none at all of what was heard."""
import gzip
import json
import pathlib
import sys

TOLD = {True: "taken", False: "let go", None: "can't be told"}
KINDS = ("murmur", "first", "answer", "again")
INSIDE_MS = 300  # So much of a clip lies in a line for it to be the clip's, as in slow_answers/right.py.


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
    """Each line as [its first words, its end], whether its last settled verdict is open, and when the lamp began to speak."""
    lines, taken, spoke = {}, {}, []
    for row in of(folder, "bus.jsonl"):
        if row.get("t") not in ("hearing/line", "call/verdict", "voice/state"):
            continue
        body = row["b"] if isinstance(row["b"], dict) else json.loads(row["b"])
        if row["t"] == "voice/state":
            if body.get("state") == "speaking":
                spoke.append(row["at"])
        elif row["t"] == "call/verdict":
            if body.get("settled"):
                taken[body["line"]] = bool((body.get("called") or {}).get("open"))
        elif body.get("words"):
            line = lines.setdefault(body["line"], [row["at"], row["at"], False])
            if not line[2]:
                line[1:] = row["at"], bool(body.get("final"))
    return lines, taken, spoke


def sounded(folder):
    """{a line with words: (ms its speech began, ms it ended)}, by its own beginning and length. When it is told says little: a line that was held, or read late, comes seconds behind its sound, and then
    looked like the one after it (Reviewer 6, #13196)."""
    clocks, spans = [], {}
    for row in of(folder, "bus.jsonl"):
        if row.get("t") not in ("hearing/line", "call/verdict"):
            continue
        body = row["b"] if isinstance(row["b"], dict) else json.loads(row["b"])
        if row["t"] == "call/verdict" and body.get("at_us"):
            clocks.append(row["at"] * 1000 - body["at_us"])
        elif row["t"] == "hearing/line" and body.get("words") and body.get("start_us") and (body.get("sound") or {}).get("for_ms"):
            spans[body["line"]] = body["start_us"], body["sound"]["for_ms"]
    if not clocks:
        return {}
    clock = sorted(clocks)[len(clocks) // 2]
    return {line: ((start + clock) / 1000, (start + clock) / 1000 + long) for line, (start, long) in spans.items()}


def lies_in(clip, lines):
    # A bare "Yes." is shorter than that: half of such a line is enough.
    return [line for line, (first, last) in lines.items() if min(last, clip["to"]) - max(first, clip["from"]) >= min(INSIDE_MS, (last - first) / 2)]


def one(said, target, lines, taken, called=None):
    """Whether a line the clip lay in is taken: None where it can't be told, and that's also where no line was read of it or none is settled: *what nobody heard was not let go.*
    A murmur that was read on the build without the change and not on the one with it would else look like one spared. `called`: the clip before it that was said to the lamp."""
    mine = said[target]
    if not mine.get("from") or not mine.get("to"):
        return None
    its = lies_in(mine, lines)
    # A line that still holds the call before it is taken for that one, and says nothing of this.
    if called is not None and any(lines[line][0] < said[called]["to"] - INSIDE_MS for line in its):
        return None
    ways = {taken.get(line) for line in its}
    return True if True in ways else None if not its or None in ways else False


def read(folder, plan):
    lines, (_, taken, spoke) = sounded(folder), heard(folder)
    out = []
    for case in of(folder, "cases.jsonl"):
        want = plan.get(case.get("id"))
        said = case.get("said") or []
        if not want or len(said) <= want["target"]:
            continue
        kind, target = want["kind"], want["target"]
        got = one(said, target, lines, taken, {"murmur": 0, "answer": target - 1}.get(kind))
        if kind == "again" and not got:
            before = one(said, target - 1, lines, taken)
            got = True if before else before if got is None else got
        # Nothing can answer a question that the lamp hadn't asked yet.
        if kind == "answer" and got is not None and not any(said[target - 1]["to"] <= at <= said[target]["from"] for at in spoke):
            got = None
        out.append((kind, case["id"], got))
    return out


def counted(play):
    return {kind: (sum(got is True for k, _, got in play if k == kind), sum(got is not None for k, _, got in play if k == kind)) for kind in KINDS}


def in_both(old, new):
    """Only the cases that can be told on both: one left out on one build alone would look like one taken fewer."""
    told = [{name for _, name, got in play if got is not None} for play in (old, new)]
    return [[case for case in play if case[1] in told[0] & told[1]] for play in (old, new)]


def verdict(old, new):
    old, new = map(counted, in_both(old, new))
    if min(n for side in (old, new) for _, n in side.values()) < 8:
        return "NO VERDICT: fewer than eight usable of a kind"
    if old["murmur"][0] < 4:
        return "NO VERDICT: the build without it takes fewer than four, so the list doesn't show the fault"
    if 2 * new["murmur"][0] > old["murmur"][0]:
        return "MISSED: more than half of the murmurs are still taken"
    lost = [kind for kind in KINDS[1:] if new[kind][0] < old[kind][0]]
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
    # `first-9` is taken without it and can't be told with it: that's no case lost.
    assert verdict(play(6, first=10), [case for case in play(3, first=9) if case[1] != "first-9"] + [("first", "first-9", None)]) == "HELD"
    said = [{"from": 1000, "to": 2000}, {"from": 9000, "to": 9500}]
    before, mine, both = [1100, 2000], [9000, 9500], [1100, 9500]
    for lines, taken, called, got in (({"a": before, "b": mine}, {"a": True, "b": False}, None, False), ({"a": before, "b": mine}, {"a": True}, None, None), ({"a": before, "b": mine}, {"b": True}, None, True), ({"a": both}, {"a": True}, None, True),
                                      ({"a": both}, {"a": True}, 0, None), ({"a": both, "b": mine}, {"a": True}, None, True), ({}, {}, None, None),
                                      ({"a": before}, {"a": True}, None, None)):
        assert one(said, 1, lines, taken, called) is got, (lines, taken, called)
    # A bare "Yes." of 200 ms in its clip, one that only touches it, and a long line that does.
    clip = {"from": 9000, "to": 12000}
    assert [lies_in(clip, {"a": span}) for span in ([11400, 11600], [8850, 9050], [8000, 9250], [8000, 9300])] == [["a"], [], [], ["a"]]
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
        for name, old, new in sorted((name, dict((c[1], c[2]) for c in plays[0]).get(name), got) for _, name, got in plays[1]):
            if old != new:
                print(name, "·", TOLD[old], "->", TOLD[new])
        print("\n" + verdict(*plays))
    elif len(argv) == 1 and not argv[0].startswith("-"):
        play = read(argv[0], plan)
        for kind, name, got in play:
            print(name, TOLD[got])
        show("this play", play)
    else:
        raise SystemExit(__doc__)
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
