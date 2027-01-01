#!/usr/bin/env python3
"""A first look at a place, in two lines: what they do, and what else is there. Since an older picture goes with each new number of an unknown face, up to 57 of 194 looks at a lively film have none (Reviewer 6 on #13392, 2 January), and their page has no line for what somebody does. Does the new one cost the things?

    URL=… KEY=… python3 -B first_look_tells.py          240 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B first_look_tells.py --from PRINT
    python3 -B first_look_tells.py --test

`was`: the page before (`describe_was.md`), told to 300 letters. `tells`: `describe.md` as it is here, told to 480, what they do before what there is, as `describe.rs` joins them. Pictures, things and words as in `first_look.py`.
**Bars, before any call, by what the thinking is told:**
- things, both rounds: at least 95 of 100 that `was` tells · told by `was` both times and by `tells` neither time: at most 3 of the 148
- somebody, where somebody sits and talks: at least as often, less one of 40 · what they do in at least 38 of 40
- somebody named in a picture of the forty rooms: no oftener, and one of 80 more at most
- more than 3 of 240 without an answer, or unread: no verdict
**What it can't show:** whether what it says they do is right, and whether it's what one would want to know. That's for readers, over the looks of a film."""
import argparse, collections, os, pathlib, sys, tempfile  # noqa: E401

import first_look
import in_fields
from first_look import OS, ROUNDS, SOMEBODY, named

WAYS = {"was": (in_fields.HERE / "describe_was.md", 300), "tells": (OS / "deploy/robots/lamp/thought/describe.md", 480)}


def told(answer, way):
    """(what the thinking is told, what they do), or None without a line `seen` and with nobody doing anything: all of it behind `doing:` is an answer, as `describe.rs` takes it (print 4753: 5 of 40)."""
    lines = in_fields.read(answer)
    seen, doing = lines.get("seen"), (lines.get("doing") or "").strip()
    doing = "" if doing.strip(' ."*').lower() in ("no", "nobody", "none") else doing
    if not seen and not doing:
        return None
    return "; ".join(filter(None, (doing, seen)))[:WAYS[way][1]], doing


def verdict(got, every):
    """`got`: {(kind, name, way, n): the answer}."""
    has, does, long, unread = {}, collections.Counter(), collections.defaultdict(list), 0
    things = {(kind, name): its for kind, name, _, its in every}
    for (kind, name, way, n), answer in got.items():
        line = told(answer, way)
        if not line:
            unread += 1
            continue
        has[kind, name, way, n] = set(named(line[0], things[kind, name]))
        does[kind, way] += bool(line[1])
        does["a person in a room", way] += kind == "things" and bool(SOMEBODY.search(line[0]))
        long[way].append(len(line[0]))
    both = lambda way, name, how: how(*(has.get(("things", name, way, n), set()) for n in range(ROUNDS)))  # noqa: E731
    lost = [f"{name}: {what}" for kind, name in things if kind == "things" for what in sorted(both("was", name, set.intersection) - both("tells", name, set.union))]
    count = {(kind, way): sum(len(value) for key, value in has.items() if key[0] == kind and key[2] == way) for kind in ("things", "somebody") for way in WAYS}
    print("\n| | was | tells |\n|---|---:|---:|")
    for what, value in (("things told", lambda way: count["things", way]), ("somebody told, of 40", lambda way: count["somebody", way]), ("what they do in a line of its own, of 40", lambda way: does["somebody", way]),
                        ("somebody named in a room, of 80", lambda way: does["a person in a room", way]), ("letters told, middle", lambda way: sorted(long[way] or [0])[len(long[way]) // 2]), ("cut off at the end", lambda way: sum(one == WAYS[way][1] for one in long[way]))):
        print(f"| {what} | {value('was')} | {value('tells')} |")
    print(f"\nTold by `was` both times and by `tells` neither time: {len(lost)}" + (": " + ", ".join(lost) if lost else ""))
    missing = len(every) * len(WAYS) * ROUNDS - len(got) + unread
    if missing > 3:
        out = f"no verdict: {missing} without an answer or unread"
    else:
        misses = [what for what, missed in ((f"things: {count['things', 'tells']} for {count['things', 'was']}", count["things", "tells"] < .95 * count["things", "was"]), (f"{len(lost)} things lost", len(lost) > 3),
                                            ("somebody told less often", count["somebody", "tells"] < count["somebody", "was"] - 1), (f"what they do in {does['somebody', 'tells']} of 40", does["somebody", "tells"] < 38),
                                            ("somebody in rooms", does["a person in a room", "tells"] > does["a person in a room", "was"] + 1)) if missed]
        out = "MISSED: " + "; ".join(misses) if misses else "HELD"
    print(f"\n**{out}**")
    return out


def run(every, asks):
    """Every picture by both pages, twice, in turns. An answer stands in one line of the print, so that it can be read again."""
    import concurrent.futures
    import json
    import time
    import urllib.error
    pages, ended, got = {way: page.read_text(encoding="utf-8").strip() for way, (page, _) in WAYS.items()}, [], {}
    jobs = [(one, way, n) for n in range(ROUNDS) for at, one in enumerate(every) for way in (list(WAYS) if (n + at) % 2 else list(WAYS)[::-1])]

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return asks(pages[job[1]], job[0][2])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for ((kind, name, *_), way, n), answer in zip(jobs, many.map(one, jobs)):
            if answer:
                got[kind, name, way, n] = answer
                print(json.dumps([kind, name, way, n, answer], ensure_ascii=False), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return got


def test():
    assert told("doing: they type\nseen: a cup", "tells") == ("they type; a cup", "they type") and told("doing: no\nseen: a cup", "tells") == ("a cup", "") and told("doing: they type", "tells") == ("they type", "they type") and told("doing: no", "tells") is None
    assert len(told("seen: " + "x" * 400, "was")[0]) == 300 and len(told("seen: " + "x" * 500, "tells")[0]) == 480
    every = [("things", f"t{n}", f"t{n}", [["a mug", "mug|cup"], ["a plant", "plant"]]) for n in range(40)] + [("somebody", str(n), f"s{n}", None) for n in range(20)]

    def lamp(fault=""):
        def ask(page, picture):
            tells, room = page.startswith("You are") and "two lines" in page, picture[0] == "t"
            if not tells:
                return "seen: A cup, a plant." if room else "seen: Somebody talks."
            if room:
                return f"doing: {'somebody sits' if fault == 'dreams' and picture in ('t1', 't2') else 'no'}\nseen: A cup" + ("." if fault == "loses" and picture in ("t1", "t2", "t3", "t4") else ", a plant.")
            return "seen: Somebody talks." if fault == "silent" else "" if fault == "mute" else "doing: Somebody talks, hands folded\nseen: A wall."
        return ask
    import contextlib
    import io
    for fault, word in (("", "HELD"), ("loses", "4 things lost"), ("dreams", "somebody in rooms"), ("silent", "what they do in 0"), ("mute", "no verdict")):
        with contextlib.redirect_stdout(io.StringIO()):
            out = verdict(run(every, lamp(fault)), every)
        assert word in out and (out == "HELD") == (not fault), (fault, out)
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.printed and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        every = first_look.shown(pathlib.Path(made))
    if given.printed:
        import json
        rows = [json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("[")]
        return verdict({tuple(row[:4]): row[4] for row in rows}, every)
    verdict(run(every, first_look.asked), every)


if __name__ == "__main__":
    main()
