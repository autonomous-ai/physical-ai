#!/usr/bin/env python3
"""One name more that a thought may wait for, "a thing that moves" (`record.md`, `waits.rs`): does our Qwen take it, and not each time? A thing that moved begins a thought only where the last one said that it waits for that (the PM's 8249251965 and 8249385500 on #13331,
31 December). Taken nearly always, each look would begin a thought again, and all of the gathering were undone by it; taken never, it's no name.

    URL=… KEY=… python3 -B a_thing_that_moves.py RECORD --part "2026-12-31 13:30" "2026-12-31 14:30" --part "2026-12-31 09:45" "2026-12-31 10:45"     forty moments, three ways: 120 calls, four at once, some two minutes
    python3 -B a_thing_that_moves.py RECORD --part … --check     which moments, asks nobody
    python3 -B a_thing_that_moves.py --test

Whole thoughts of the lamp's own day, twenty with somebody in view and twenty with nobody there, spread evenly, each with the very text it was given: `today` and `again` as it was sent, `name` with the one name more. No word of a moment is printed.

**Bars, before any call:**
| | |
|---|---|
| it takes the name | in 1 of the forty at least, and in 20 at most |
| the other names: what `name` and `today` have in common | no less than `again` and `today`, but for 5 of 100 |
| it wishes to do something | no more than 4 of the forty apart from `today`, or as far as `again` is |
| the line is there, read whole, and says when it looks up again | 38 |
*It can't show* whether it waits for it at the right moment, nor pictures: the texts say that some are attached, and none is."""
import concurrent.futures
import datetime
import os
import pathlib
import statistics
import sys

import waits_for as w

NAME, WAS = "a thing that moves", "the light, music, the room. What you leave out"
NOW = WAS.replace("music, the room", f"music, {NAME}, the room")
WAYS, EACH = ("today", "again", "name"), 20
OTHERS = w.NAMES
w.NAMES = (*OTHERS[:-1], NAME, OTHERS[-1])
RECORD = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought/record.md"


def with_name(system):
    """The opening as it was sent, with the one name more; None where it had no such line."""
    return system.replace(WAS, NOW) if system.count(WAS) == 1 else None


def asks(one, way):
    first, *rest = one[2]
    return [{"role": first["role"], "content": with_name(first["content"])}, *rest] if way == "name" else one[2]


def run(picked, ask):
    def of(job):
        n, way = job
        try:
            return n, way, ask(asks(picked[n], way), 1.0, 1_000)[1]
        except w.FAULTS as why:
            print(f"moment {n + 1}, {way}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
            return n, way, None
    got = {}
    with concurrent.futures.ThreadPoolExecutor(4) as many:
        for n, way, text in many.map(of, [(n, way) for n in range(len(picked)) for way in WAYS[n % 3:] + WAYS[:n % 3]]):
            got.setdefault(n, {})[way] = text
    return [(picked[n][1], its) for n, its in sorted(got.items()) if all(its.get(way) for way in WAYS)]


def verdict(rows):
    if min(sum(there == kind for there, _ in rows) for kind in (True, False)) < 0.8 * EACH:
        print("\n**no verdict: too few moments of a kind**")
        return None
    said = [{way: w.read(w.field(texts[way], "waits for")) for way in WAYS} for _, texts in rows]
    print("| | names, today | with the name |\n|---|---|---|")
    for (there, _), its in zip(rows, said):
        print(f"| {'somebody there' if there else 'nobody'} | {', '.join(its['today']['for']) or '-'} | {', '.join(its['name']['for']) or '-'} |")
    others = lambda one: [name for name in one["for"] if name != NAME]  # noqa: E731
    same = {way: statistics.mean(w.alike(others(one["today"]), others(one[way])) for one in said) for way in ("again", "name")}
    does = {way: sum(w.wishes(texts[way]) for _, texts in rows) for way in WAYS}
    takes, whole = sum(NAME in one["name"]["for"] for one in said), sum(one["name"]["again"] is not None and not one["name"]["odd"] for one in said)
    by = {kind: sum(NAME in one["name"]["for"] for (there, _), one in zip(rows, said) if there == kind) for kind in (True, False)}
    n = len(rows)
    out = {
        f"it takes the name in {takes} of {n} (somebody there {by[True]}, nobody {by[False]})": 1 <= takes <= n / 2,
        f"the other names in common with today {100 * same['name']:.0f} of 100, asked again {100 * same['again']:.0f}": same["name"] >= same["again"] - 0.05,
        f"wishes to do something {does['name']}, today {does['today']}, asked again {does['again']}": abs(does["name"] - does["today"]) <= max(4, abs(does["again"] - does["today"])),
        f"the line whole, with when it looks up again: {whole} of {n}": whole >= n - 2,
    }
    print("\n| set before the run | |\n|---|---|")
    for what, held in out.items():
        print(f"| {what} | {'held' if held else '**missed**'} |")
    return list(out.values())


def test():
    page = RECORD.read_text(encoding="utf-8")
    assert page.count(NOW) == 1, "this checkout's record hasn't got the name"
    was = page.replace(NOW, WAS)
    assert with_name(was) == page and with_name(page) is None
    assert w.read(f"{NAME}, the air; again in 5")["for"] == [NAME, "the air"] and w.read(f"no more {NAME}")["over"] == [NAME]
    picked = [(n, n % 2 == 0, [{"role": "system", "content": was}, {"role": "user", "content": f"moment {n}"}], "") for n in range(40)]
    record = "\n".join(f"{label}: x" for label in w.LABELS)

    def play(takes, others="the air", again="; again in 10", act="none"):
        def ask(messages, *_):
            n, has = int(messages[1]["content"].split()[1]), NOW in messages[0]["content"]
            line = ", ".join([*([NAME] if has and n < takes else []), others if has else "the air"]) + (again if has else "; again in 10")
            return 1.0, f"{record}\nwaits for: {line}\nactions:" + (f"\n- act: {act}" if has and act != "none" else " none")
        return verdict(run(picked, ask))
    good = [True] * 4
    assert play(8) == good and play(20) == good and play(21) == [False, *good[1:]] and play(0) == [False, *good[1:]]
    assert play(8, others="music") == [True, False, True, True] and play(8, act="lean") == [True, True, False, True] and play(8, again="") == [True, True, True, False]
    assert verdict(run(picked[:10], lambda *_: (1.0, "x"))) is None
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    if len(sys.argv) < 5 or "--part" not in sys.argv:
        sys.exit(__doc__)
    ms = lambda text: int(datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=datetime.timezone(datetime.timedelta(hours=7))).timestamp() * 1_000)  # noqa: E731
    parts = [(ms(sys.argv[n + 1]), ms(sys.argv[n + 2])) for n, word in enumerate(sys.argv) if word == "--part"]
    w.with_line, w.EACH = with_name, EACH
    picked = w.chosen(sorted(w.moments(sys.argv[1], parts), key=lambda one: one[0]))
    there = sum(one[1] for one in picked)
    print(f"{len(picked)} moments, {there} with somebody in view; {3 * len(picked)} calls")
    if "--check" in sys.argv:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return verdict(run(picked, w.call)) and None


if __name__ == "__main__":
    main()
