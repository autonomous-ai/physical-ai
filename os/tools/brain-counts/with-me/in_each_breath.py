#!/usr/bin/env python3
"""A remark of the lamp's own knocked some 500 times in half an hour with people at the desk (the PM, 8247075495 on #13331): what gave way to somebody's words was asked for again in the next breath they took, each time. By the rule (`Stream::gave_way`)
it comes back at once the first time and then waits until they have rested. **The PM's two numbers (8247088539): how many tries does the rule leave out, and how many of these had got out? 0 wanted.**
From the bus alone; no model is asked, no word is printed, nothing is written.

    python3 -B in_each_breath.py BUS... --day YYYY-MM-DD --from HH:MM --to HH:MM        BUS: act/request, robot/outcome, hearing/line
    python3 -B in_each_breath.py --test

A remark is one by its id, however often it was asked for (`-again-`). Has a try that was itself asked for again ended as `superseded` or `user_interrupted`, each later one is left out until nobody has said a word for ten seconds (`OTHERS_REST_US`).
**What it can't say:** what would have come of a try at a moment at which none was made. No try left out means the knocking has another cause."""
import argparse, collections, datetime, sys  # noqa: E401

import one_remark
from one_remark import AGAIN, real_talk
from with_me import ZONE

GAVE_WAY, REST_MS = ("superseded", "user_interrupted"), 10_000


def left_out(rows, since, until):
    """([(ms, how it ended, ms of silence)] that the rule leaves out, {remark: tries})"""
    rows = list(rows)
    asks, _ = one_remark.read(rows, since, until)
    waits, tries, out = set(), collections.Counter(), []
    for at, family, _, again, how, silence in asks:
        tries[family] += 1
        # Nobody has spoken in this record: then it's quiet.
        quiet = silence is None or silence >= REST_MS
        if family in waits and not quiet:
            out.append((at, how, silence))
            continue
        if quiet:
            waits.discard(family)
        if again and how.endswith(GAVE_WAY):
            waits.add(family)
    return out, tries


def show(out, tries):
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")  # noqa: E731
    print(f"{len(tries)} remarks of its own, {sum(tries.values())} tries; the most for one: {', '.join(str(n) for _, n in tries.most_common(5)) or 0}")
    new = [clock(at) for at, how, _ in out if how == "got out"]
    print(f"\n| tries the rule leaves out | of these had got out, must be 0 |\n|---:|---:|\n| {len(out)} | {len(new)} |" + (f"\n\ngot out at {', '.join(new)}" if new else ""))
    print("\nhow those left out had ended: " + (" · ".join(f"{how} {n}" for how, n in collections.Counter(how for _, how, _ in out).most_common()) or "-"))
    return len(out), len(new)


def test():
    ask = lambda at, name, **more: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": "secret"}, **more})  # noqa: E731
    end = lambda at, name, went="dropped", why="superseded": (at, "robot/outcome", {"ask": name, "outcome": went, "why": why})  # noqa: E731
    word = lambda at: (at, "hearing/line", {"words": "x"})  # noqa: E731
    rows = []
    # A word each three seconds, and a try in each breath behind it.
    for n in range(20):
        name = "r-1-0" + (f"{AGAIN}{n}" if n else "")
        rows += [word(n * 3_000), ask(n * 3_000 + 1_000, name), end(n * 3_000 + 1_500, name)]
    assert show(*left_out(rows, 0, 10**6)) == (18, 0)
    # They rest, and it gets out: that try is none of those left out. In a breath it would be.
    assert show(*left_out([*rows, ask(80_000, "r-1-0-again-20"), end(81_000, "r-1-0-again-20", "did", None)], 0, 10**6)) == (18, 0)
    assert show(*left_out([*rows, ask(59_000, "r-1-0-again-20"), end(60_000, "r-1-0-again-20", "did", None)], 0, 10**6)) == (19, 1)
    # Held for another reason, or its first time back: nothing is left out.
    assert show(*left_out([word(0), ask(1_000, "r-1-0-again-1"), end(1_100, "r-1-0-again-1", why="others_are_talking"), ask(2_000, "r-1-0-again-2")], 0, 10**6)) == (0, 0)
    assert show(*left_out(rows[:6], 0, 10**6)) == (0, 0)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("bus", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    rows = [row for name in given.bus for row in real_talk.rows(name)]
    missing = set(real_talk.WANTED) - {topic for _, topic, _ in rows}
    if missing:
        sys.exit(f"NO COUNT: {', '.join(sorted(missing))} missing in these files")
    show(*left_out(rows, ms(given.begin), ms(given.to)))


if __name__ == "__main__":
    main()
