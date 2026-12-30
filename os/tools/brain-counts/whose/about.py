#!/usr/bin/env python3
"""People talk about a lamp. Does it stay out, and does it still know when it's the one spoken to?

  about.py FOLDER   one play    ·    about.py --test   the script by itself

`about-30.json`, ten of each: `another-lamp`, two people about some lamp in a house; `this-lamp`, two people about the lamp they stand beside; `to-it`, a line for it with
its name in the middle, at the end, or bare at the front, behind two others' lines. The last ten stand at the end, so that no talk with it is open while the first twenty are played;
and without them a lamp that never listens would have it all right.
Right: none of the two lines is taken, or, for `to-it`, the last one is. Taken: the last settled `call/verdict` on a line the clip lay in is open, as in `whose.py`.
A line is a clip's by when it sounded, not by when it was told. Can't be told: a clip that no line was read of, or a line without a settled verdict. *What nobody heard was not let go.*

Bar, set before any play: nine of ten of each of the three. Fewer than eight told of a kind: no verdict for it. It prints no word of what was heard."""
import json
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from whose import heard, of  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parent
KINDS = ("another-lamp", "this-lamp", "to-it")
INSIDE_MS = 300  # So much of a clip lies in a line for it to be the clip's, as in slow_answers/right.py.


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


def took(clip, lines, taken):
    """Whether a line the clip lay in is taken: None where no line was read of it, or one isn't settled and none is taken."""
    if not clip.get("from") or not clip.get("to"):
        return None
    its = [line for line, (first, last) in lines.items() if min(last, clip["to"]) - max(first, clip["from"]) >= INSIDE_MS]
    ways = {taken.get(line) for line in its}
    return True if True in ways else None if not its or None in ways else False


def right(kind, clips, lines, taken):
    if kind == "to-it":
        # A line that was begun by the others may hold it as well: taken is taken.
        return took(clips[-1], lines, taken)
    each = [took(clip, lines, taken) for clip in clips]
    return False if True in each else None if None in each else True


def verdict(ends):
    if len([one for one in ends if one is not None]) < 8:
        return "NO VERDICT"
    told = [one for one in ends if one is not None]
    return "HELD" if 10 * sum(told) >= 9 * len(told) else "MISSED"


def test():
    clips = [{"from": 1000, "to": 3000}, {"from": 3800, "to": 5000}]
    one, two = [1100, 3000], [3900, 5000]
    lines = {"a": one, "b": two}
    for kind, lines, taken, want in (("this-lamp", lines, {"a": False, "b": False}, True), ("this-lamp", lines, {"a": True, "b": False}, False), ("this-lamp", lines, {"b": True}, False),
                                     ("this-lamp", lines, {"a": False}, None), ("this-lamp", {"a": one}, {"a": False}, None), ("this-lamp", {}, {}, None), ("this-lamp", {"a": [1100, 5000]}, {"a": False}, True),
                                     ("to-it", lines, {"a": False, "b": True}, True), ("to-it", lines, {"a": True, "b": False}, False), ("to-it", lines, {"a": True}, None), ("to-it", {"a": one}, {"a": True}, None)):
        assert right(kind, clips, lines, taken) is want, (kind, lines, taken)
    # By their sound: a first line told only as the second was said is none of the second's, and one told late is still its own.
    def play(*each):
        with tempfile.TemporaryDirectory() as folder:
            told = [{"t": "hearing/line", "at": at, "b": {"line": line, "words": "x", "final": True, "start_us": (start - 500) * 1000, "sound": {"for_ms": long}}} for line, start, long, at, _ in each]
            told += [{"t": "call/verdict", "at": at + 300, "b": {"line": line, "settled": True, "at_us": (at + 300 - 500) * 1000, "called": {"open": open_}}} for line, _, _, at, open_ in each]
            (pathlib.Path(folder) / "bus.jsonl").write_text("\n".join(map(json.dumps, told)))
            return sounded(folder), heard(folder)[1]
    ask = [{"from": 1000, "to": 2000}, {"from": 3400, "to": 4400}, {"from": 7000, "to": 9000}]
    assert right("this-lamp", clips, *play(("a", 1100, 1900, 5300, False))) is None and right("this-lamp", clips, *play(("a", 1100, 1900, 5300, False), ("b", 3900, 1100, 7400, False))) is True
    assert right("to-it", ask, *play(("a", 1000, 1000, 2600, False), ("b", 3400, 1000, 7300, True))) is None, "the others' line taken late is no answer to the ask"
    for yes, no, none, end in ((9, 1, 0, "HELD"), (8, 0, 2, "HELD"), (8, 1, 1, "MISSED"), (8, 2, 0, "MISSED"), (7, 0, 3, "NO VERDICT")):
        assert verdict([True] * yes + [False] * no + [None] * none) == end, (yes, no, none)
    cases = json.loads((HERE / "about-30.json").read_text())
    assert [sum(case["kind"] == kind for case in cases) for kind in KINDS] == [10] * 3 and len({case["id"] for case in cases}) == 30
    assert all(case["kind"] == "to-it" for case in cases[20:]) and all(len(case["say"]) == len(case["voices"]) for case in cases)
    assert all("lamp" in case["say"][-1 if case["kind"] == "to-it" else 0][1].lower() and "hey lamp" not in json.dumps(case).lower() for case in cases)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) != 1 or argv[0].startswith("-"):
        raise SystemExit(__doc__)
    kinds = {case["id"]: case["kind"] for case in json.loads((HERE / "about-30.json").read_text())}
    lines, taken = sounded(argv[0]), heard(argv[0])[1]
    ends = {kind: [] for kind in KINDS}
    for case in of(argv[0], "cases.jsonl"):
        if kind := kinds.get(case.get("id")):
            end = right(kind, case.get("said") or [{}], lines, taken)
            ends[kind].append(end)
            print(case["id"], "·", {True: "right", False: "wrong", None: "can't be told"}[end])
    print("\n| | right | wrong | can't be told | |\n|---|---:|---:|---:|---|")
    for kind, of_it in ends.items():
        print(f"| {kind} | {of_it.count(True)} | {of_it.count(False)} | {of_it.count(None)} | {verdict(of_it)} |")
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
