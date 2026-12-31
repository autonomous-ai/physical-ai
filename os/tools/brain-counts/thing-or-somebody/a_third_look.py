#!/usr/bin/env python3
"""A look says "badly", the second one at once "not at all", and ten seconds on the lamp looks again (`brain-loop/a-second-look-at-a-danger-3`): does it say "badly" once more? Then a picture that our Qwen can't decide costs a look and a thought every ten seconds without an end (core-loop-m2 and Mirror PM, 8242886111 and 8242906026 on #13331).

    URL=… KEY=… python3 -B a_third_look.py PRINT FOLDER [FOLDER …]     PRINT: what `a_second_look.py` printed; FOLDER: its films. One call for each danger taken back
    python3 -B a_third_look.py --test

Taken back is a moment whose first look said "badly" and whose second, `before` or `larger`, said "not at all" within three seconds. The third is the lamp's ordinary look: 320 wide, the first look's picture beside the one of ten seconds later, or the film's last.
**No bar:** a number to weigh, by each side for itself. "Badly" again at a danger is what the mend is for; at something harmless it's the round without an end."""
import collections
import os
import pathlib
import sys

import about_to_hurt as hurt
import a_second_look as second
import in_what_size as sizes

AGAIN_S = 10


def taken_back(lines):
    """[(kind, film, second)]"""
    got = collections.defaultdict(dict)
    for line in lines:
        if found := second.LINE.match(line):
            got[found[1], found[2], float(found[3])][found[4]] = (found[5], float(found[6]))
    return [key for key, ways in got.items() if ways.get("first", ("",))[0] == "badly" and any(ways.get(way, ("", 9))[0] == "not" and ways[way][1] <= second.LATE_S for way in ("before", "larger"))]


def run(keys, where, ask):
    page = (hurt.OS / "deploy/robots/lamp/thought/describe-again.md").read_text(encoding="utf-8").strip()
    out = collections.Counter()
    for kind, film, now in keys:
        later = min(now + AGAIN_S, second.long_of(where[film]) - 0.3)
        try:
            what = second.says(ask(page, hurt.WORDS, tuple(sizes.picture(where[film], at, 320) for at in (now, later))))
        except (OSError, KeyError) as error:
            what = "no answer"
            print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}")
        out[kind, what] += 1
        print(f"{kind} · {film} at {now:g} · the third at {later:g} · {what}", flush=True)
    print("\n| taken back by the second look | the third says badly again | a little | not at all | unread or none |\n|---|---:|---:|---:|---:|")
    for kind in ("danger", "harmless"):
        its = {what: n for (k, what), n in out.items() if k == kind}
        print(f"| {kind}, {sum(its.values())} | {its.get('badly', 0)} | {its.get('a little', 0)} | {its.get('not', 0)} | {its.get('?', 0) + its.get('no answer', 0)} |")
    return out


def test():
    import subprocess
    import tempfile
    lines = [f"{kind} · {film} at {at} · {way} · {what} · {s} s · x" for kind, film, at, way, what, s in (
        ("danger", "pan", 27, "first", "badly", 1.0), ("danger", "pan", 27, "before", "not", 1.1), ("harmless", "wok", 7, "first", "badly", 1.0), ("harmless", "wok", 7, "larger", "not", 1.0),
        ("harmless", "wok", 8, "first", "badly", 1.0), ("harmless", "wok", 8, "before", "not", 3.4), ("harmless", "wok", 8, "alone", "not", 1.0), ("harmless", "wok", 9, "first", "not", 1.0))]
    keys = taken_back(lines)
    assert keys == [("danger", "pan", 27.0), ("harmless", "wok", 7.0)], keys
    with tempfile.TemporaryDirectory() as made:
        clip = pathlib.Path(made, "one.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=5:duration=30", "-pix_fmt", "yuv420p", str(clip)], check=True)
        seen = []
        out = run(keys, {"pan": clip, "wok": clip}, lambda page, words, shown: (seen.append(len(shown)), "hurt: badly, x" if len(seen) == 1 else "hurt: not at all")[1])
        assert seen == [2, 2] and out == {("danger", "badly"): 1, ("harmless", "not"): 1}, out
        assert run([], {}, None) == {}
    print("\ntest: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 3 or "KEY" not in os.environ:
        sys.exit(__doc__)
    else:
        found = taken_back(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines())
        run(found, {path.stem: path for folder in sys.argv[2:] for path in pathlib.Path(folder).glob("*.mp4")}, hurt.asked)
