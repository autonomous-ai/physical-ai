#!/usr/bin/env python3
"""What begins the lamp's thoughts, and what comes of them? In the hour among people of 31 December 59 of 89 were begun by the small look alone, and only 18 of these as it had found something: the other 41 as its head pointed at a place it kept no
older picture of ("a place"). From the lamp's own record; no model is asked, and no word is printed.

    what_began.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" [--without FROM TO]...
    what_began.py --test

One row for each word the lamp has for it (`new`), the most frequent first. **Did something:** any action. **Spoke:** a `talk` among them. **Moved itself:** a `look`, `body`, `act` or `skill` among them, each of which may turn its head.
**By its own move:** the thought before this one had moved itself, and was answered at most 30 s before this one was asked. So the lamp may have given itself the occasion; whether it did, the record can't say.

**Bars, set before any run (Quiet 2, 31 December, 11:05), for "a place" alone:** it is worth a look at when it may begin a thought if it begins a fifth of all thoughts and more, *and* at most a quarter of those speak or do anything but move itself.
**It goes round** if half of them and more come by its own move. Under twenty such thoughts: no verdict."""
import collections, json, pathlib, sys, tempfile  # noqa: E401

import only_moved
import what_it_sees as sees

MOVES, NEAR_MS, FEW, PLACE = {"look", "body", "act", "skill"}, 30_000, 20, "a place"
COLUMNS = ("thoughts", "somebody there", "did something", "spoke", "moved itself", "did anything but move", "by its own move")


def count(thoughts, inside):
    """{what began it: {column: how many}}"""
    out, moved_at = collections.defaultdict(collections.Counter), None
    for (at, _, _, _, world, text, took), why in thoughts:
        did, ended = set(only_moved.acts(text)), at + took
        own = moved_at is not None and 0 <= at - moved_at <= NEAR_MS
        moved_at = ended if did & MOVES else None
        if not inside(at):
            continue
        there = (world.get("people_in_view") or 0) > 0 or (world.get("here") or {}).get("someone") is not False
        out[why or "not said"].update(dict(zip(COLUMNS, (1, there, bool(did), "talk" in did, bool(did & MOVES), bool(did - MOVES), own))))
    return out


def tell(out):
    all_ = sum((counted for counted in out.values()), collections.Counter())
    print("| what began it | " + " | ".join(COLUMNS) + " |\n|---|" + "---:|" * len(COLUMNS))
    for why, counted in [*sorted(out.items(), key=lambda one: (-one[1]["thoughts"], one[0])), ("**all**", all_)]:
        print(f"| {why} | " + " | ".join(str(counted[column]) for column in COLUMNS) + " |")
    place, whole = out.get(PLACE, collections.Counter()), all_["thoughts"]
    n = place["thoughts"]
    words = ("no verdict, too few",) * 2 if n < FEW else ("WORTH A LOOK" if n * 5 >= whole and place["did anything but move"] * 4 <= n else "leave it", "IT GOES ROUND" if place["by its own move"] * 2 >= n else "it doesn't go round")
    print(f"\n**\"{PLACE}\" began {n} of {whole}; {place['did anything but move']} of them spoke or did anything but move itself: {words[0]}. {place['by its own move']} came by its own move: {words[1]}**")
    return words


def test():
    def play(steps, inside=lambda at: True):
        """Steps of (second it is asked, what began it, its actions, somebody there); each is answered a second later."""
        rows = []
        for n, (at, why, does, there) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}"}
            rows += [{**base, "at_ms": at * 1_000, "what": "facts", "words": {"world": {"people_in_view": int(there), "here": {"someone": there}}}}, {**base, "at_ms": at * 1_000, "what": "asked", "facts": {"round": 1, "cause": "clock", "new": why}, "words": {"messages": []}},
                     {**base, "at_ms": at * 1_000 + 1_000, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: a desk\nactions:{does}"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(sees.thoughts_and_why(folder, 0, 10**13), inside)

    look, talk, none = "\n- look: left", "\n- talk: hi\n- body: lean", " none"
    out = play([(100, "line", look, True), (131, PLACE, look, False), (163, PLACE, talk, True), (170, "looked", none, True), (180, PLACE, "\n- light: warm", True)])
    assert dict(out[PLACE]) == dict(zip(COLUMNS, (3, 2, 3, 1, 2, 2, 1))), out[PLACE]        # 131 is 30 s behind the answer of 101; 163 is 31 behind that of 132.
    assert out["looked"]["by its own move"] == 1 and out["line"]["by its own move"] == 0
    assert play([(100, "line", look, True), (110, PLACE, none, True)], lambda at: at >= 105_000)[PLACE]["by its own move"] == 1, "what lies before the hour is known, and not counted"
    rows = lambda n, since, does, every=60: [(since + i * every, PLACE, does, True) for i in range(n)]  # noqa: E731
    others = [(100_000 + i * 60, "line", talk, True) for i in range(80)]
    assert tell(play([*rows(20, 100, none), *others])) == ("WORTH A LOOK", "it doesn't go round") and tell(play([*rows(20, 100, look, 20), *others])) == ("WORTH A LOOK", "IT GOES ROUND")
    assert tell(play([*rows(20, 100, talk), *others]))[0] == "leave it" and tell(play([*rows(20, 100, none), *others, (200_000, "line", none, True)]))[0] == "leave it", "a fifth, and a quarter"
    assert tell(play([*rows(15, 100, none), *rows(5, 5_000, talk), *others]))[0] == "WORTH A LOOK" and tell(play(rows(19, 100, none))) == ("no verdict, too few",) * 2
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 6 or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    without = [tuple(sees.moment_of(one) for one in sys.argv[n + 1:n + 3]) for n, word in enumerate(sys.argv) if word == "--without"]
    out = count(sees.thoughts_and_why(sys.argv[1], since - 600_000, until), lambda at: since <= at < until and not any(a <= at < b for a, b in without))
    if not out:
        raise SystemExit("NO RESULT: not one whole thought in that time")
    tell(out)


if __name__ == "__main__":
    main()
