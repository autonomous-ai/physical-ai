#!/usr/bin/env python3
"""The door's first row, by the page of 30 Dec (8218945541 on #13196): whole thoughts, all asks of our Qwen and their tokens in an hour, the build with the door beside the one before it, each over as many hours as it had.

    door_hour.py --old SHA FROM TO RECORD JOURNAL... [--old ...] --new SHA FROM TO RECORD JOURNAL... [--new ...]
    door_hour.py --test

Each window is read by `meter.py`, with what it says of them: whole or not, how many thoughts failed. No model, no word printed.
**In good time,** as there: without what lies behind a failed thought, so that a lamp that fails doesn't seem to save. Beside it by the clock, and how much of the time was good.
**No bar since 30 December, 21:27** (the product owner: "less, but don't lose anything"; 8224008194): what decides is what the lamp knew and did. This says by how much less, and beside it stand the marks of 18:10, 80 thoughts, 500 asks and 1.5 M tokens read in a good hour, told and no more. All of its windows together make the number; each alone is shown, as one may be an empty room.
- *thoughts* are those begun, as in the page's own 435 and 682 an hour (prints 4300, 4360): one that was cut has cost its asking. How many came whole, were cut, or have no end in the record stands beside
- *tokens* are those told for each answered ask. One let go is reckoned at the mean of its kind, as in `meter.py`. **An ask that didn't tell its own is no saving:** it's reckoned as many as it had bytes, which no text can be over. With a picture there is no such bound: then the bar is missed if what's known is over it already, and else "not known" (dev.sh, 8219091242)
- A window that isn't whole, or has less than half of its time good, says nothing
- *asked for each answer*: a question that's let go is asked again, so a kind may cost three asks for one answer with no thought more (Reviewer 5, 8219576842). 1.0 is one for one
**What it can't say:** whether the lamp still notices, and is as alive. Without those rows this one says nothing: a lamp that never asks holds all three."""
import argparse
import collections
import gzip
import lzma
import pathlib
import sys
import tempfile

import meter
import picture_meter

BARS = (("thoughts", 80), ("asks", 500), ("tokens", 1_500_000))
STEP = "a step"


def ends(record, since, until, spans):
    """{how it ended: how many} of the thoughts begun in good time."""
    begun, ended = {}, {}
    for row in meter.changes.with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("by") != "stream" or not name or facts.get("round", 1) != 1:
            continue
        if row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until and not any(a <= row["at_ms"] < b for a, b in spans):
            begun[name] = True
        elif row.get("what") == "answered":
            ended[name] = facts.get("ended")
    return collections.Counter("whole" if ended.get(name) == "whole" else "no end told" if not ended.get(name) else "cut" for name in begun)


def window(side, how=None):
    """The counts of one window in good time and by the clock, as they are and not by the hour."""
    fair, good = side["fair"], side["fair"]["hours"]
    begun = {what: (n or 0) * good for what, n in fair["begun"].items()}
    known, bound, untold, open_ = 0, 0, 0, 0
    for what, n in begun.items():
        told = [read for read, _ in fair["read"][what] if read is not None]
        known += sum(told)
        missing = [most for read, most in fair["read"][what] if read is None]
        gone = max(0, round(n) - len(fair["read"][what]))
        if told:
            known += gone * sum(told) / len(told)
        else:
            # Not one of its kind told: each by its own size, and those the journal hasn't are open.
            sizes = fair["let_go"][what][:gone]
            missing += sizes + [None] * (gone - len(sizes))
        untold += len(missing)
        open_ += sum(most is None for most in missing)
        bound += sum(most or 0 for most in missing)
    how = how or collections.Counter()
    return {"sha": side["sha"], "hours": side["hours"], "good": good, "failed": fair["failed"], "steps": fair["steps"], "wrong": side["wrong"], "thoughts": begun.get(STEP, 0), "asks": sum(begun.values()),
            "tokens": known, "untold": untold, "open": open_, "most": None if open_ else known + bound, "clock": side["all"]["begun"] * side["hours"], "kinds": begun, "answered": {what: len(fair["read"][what]) for what in begun}, "ends": how}


def pooled(windows):
    out = {key: sum(one[key] for one in windows) for key in ("hours", "good", "failed", "steps", "thoughts", "asks", "tokens", "untold", "open", "clock")}
    out["most"] = None if any(one["most"] is None for one in windows) else sum(one["most"] for one in windows)
    out["wrong"] = [f"window {n}: {what}" for n, one in enumerate(windows, 1) for what in one["wrong"]] + [f"window {n}: under half of its time was good" for n, one in enumerate(windows, 1) if 2 * one["good"] < one["hours"]]
    out["ends"] = sum((collections.Counter(one["ends"]) for one in windows), collections.Counter())
    out["answered"] = sum((collections.Counter(one["answered"]) for one in windows), collections.Counter())
    out["kinds"] = sum((collections.Counter(one["kinds"]) for one in windows), collections.Counter())
    return out


def verdict(new):
    """{bar: True, False or None for not known}"""
    if new["wrong"] or not new["good"]:
        return dict.fromkeys((name for name, _ in BARS), None)
    out = {name: new[name] / new["good"] <= most for name, most in BARS}
    if out["tokens"] and (new["most"] is None or new["most"] / new["good"] > BARS[2][1]):
        out["tokens"] = None
    return out


def tell(olds, news):
    show = lambda n, hours: f"{n / hours:,.0f}" if hours else "–"  # noqa: E731
    tokens = lambda one: ("≥ " if one["untold"] else "") + show(one["tokens"], one["good"])  # noqa: E731
    print("| | build | min, of them good | thoughts failed | **thoughts begun, a good hour** | whole · cut · no end told | **asks, a good hour** | **tokens read, a good hour** | asks, by the clock |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    totals, how = [], lambda one: " · ".join(str(one["ends"].get(name, 0)) for name in ("whole", "cut", "no end told"))
    for name, windows in (("before", olds), ("door", news)):
        for one in windows:
            print(f"| {name} | {one['sha'][:10]} | {60 * one['hours']:.0f}, {60 * one['good']:.0f} | {one['failed']} of {one['steps']} | {show(one['thoughts'], one['good'])} | {how(one)} | {show(one['asks'], one['good'])} | {tokens(one)} | {show(one['clock'], one['hours'])} |")
        all_ = pooled(windows)
        totals.append(all_)
        print(f"| **{name}, together** | | {60 * all_['hours']:.0f}, {60 * all_['good']:.0f} | {all_['failed']} of {all_['steps']} | **{show(all_['thoughts'], all_['good'])}** | {how(all_)} | **{show(all_['asks'], all_['good'])}** | **{tokens(all_)}** | {show(all_['clock'], all_['hours'])} |")
    old, new = totals
    print("\n| asks, a good hour, by kind | before | door | asked for each answer, before · door |\n|---|---:|---:|---:|")
    each = lambda one, what: f"{one['kinds'][what] / one['answered'][what]:.1f}" if one["answered"][what] else "–"  # noqa: E731
    for what in sorted(set(old["kinds"]) | set(new["kinds"]), key=lambda what: -max(old["kinds"][what], new["kinds"][what])):
        print(f"| {what} | {show(old['kinds'][what], old['good'])} | {show(new['kinds'][what], new['good'])} | {each(old, what)} · {each(new, what)} |")
    for name, one in (("before", old), ("door", new)):
        for what in one["wrong"]:
            print(f"\n- **{name}, {what}**")
        if one["untold"]:
            print(f"\n- {name}: {one['untold']} asks didn't tell their tokens; " + (f"{one['open']} of them with a picture or without a size, so there is no bound" if one["most"] is None else f"by their bytes it's {show(one['most'], one['good'])} a good hour at the most"))
    said = verdict(new)
    if old["good"] and new["good"] and not old["wrong"] and not new["wrong"]:
        less = {name: 1 - (new[name] / new["good"]) / (old[name] / old["good"]) for name, _ in BARS if old[name]}
        sure = "" if not (old["untold"] or new["untold"]) else "at least "
        if sure and "tokens" in less:
            # What nobody told can only have been more before; now it's at most what its bytes allow.
            less.pop("tokens")
            if new["most"] is not None:
                less["tokens"] = 1 - (new["most"] / new["good"]) / (old["tokens"] / old["good"])
        print("\n**A good hour, less than before by:** " + " · ".join(f"{name} {sure if name == 'tokens' else ''}{100 * less[name]:.0f} of 100" if name in less else f"{name} not known" for name, _ in BARS))
    else:
        print("\n**One side isn't whole, or had too little good time: nothing is compared**")
    print("\nThe marks of 18:10, no bar any more: " + " · ".join(f"{name}, {most:,} or fewer: {'yes' if said[name] else 'not known' if said[name] is None else 'no'}" for name, most in BARS))
    return said


def test():
    def made(**more):
        return {"sha": "x" * 40, "hours": 1.0, "good": 1.0, "failed": 0, "steps": 50, "wrong": [], "thoughts": 50, "asks": 300, "tokens": 700_000, "untold": 0, "open": 0, "clock": 300, "most": 700_000, "kinds": {STEP: 50, "what it sees": 250}, "answered": {STEP: 50, "what it sees": 100}, "ends": {"whole": 50}, **more}
    before = made(thoughts=560, asks=1_600, tokens=8_300_000, most=8_300_000, steps=600, clock=1_600, kinds={STEP: 560, "what it sees": 1_040})
    held = dict.fromkeys(("thoughts", "asks", "tokens"), True)
    assert tell([before], [made()]) == held and verdict(pooled([before])) == dict.fromkeys(held, False)
    # Two hours are held together: 120 and 30 thoughts are 75 an hour. Good time counts, and not the clock.
    assert verdict(pooled([made(thoughts=120), made(thoughts=30)])) == held and not verdict(pooled([made(thoughts=60, good=0.6)]))["thoughts"]
    assert verdict(pooled([made(untold=6, most=1_420_000)])) == held and verdict(pooled([made(untold=8, most=1_660_000)]))["tokens"] is None and verdict(pooled([made(untold=5, open=5, most=None)]))["tokens"] is None
    assert verdict(pooled([made(tokens=1_600_000, untold=5, open=5, most=None)]))["tokens"] is False
    for bad in (made(wrong=["a hole"]), made(good=0.4), made(good=0.0)):
        assert set(verdict(pooled([made(), bad])).values()) == {None}
    # And through the meter itself, by hours as the lamp writes them.
    import json
    base = 1_798_000_200_000 // 3_600_000 * 3_600_000

    def play(name, every, tokens=lambda n: "12000", ended=lambda n: "whole", also=(), looks=(), pack=False):
        """An hour with a thought each `every` s; `also`: (question, its sizes, what it says of its tokens, how often)."""
        folder = pathlib.Path(top) / name
        folder.mkdir()
        rows, lines = [{"by": "world", "at_ms": base - 1}, {"by": "world", "at_ms": base + 3_600_000}], []
        say = lambda at, what, sizes, read: lines.append(f"{at / 1000:.3f} lamp x[1]: pai-mind: an ask: {what}, {sizes}; {read}; headers at 9 ms, begun at 9 ms\n")  # noqa: E731
        usage = lambda n: f"{n} tokens, 0 known from before, 100 in the answer" if n else "tokens not told"  # noqa: E731
        for n, s in enumerate(range(0, 3_600, every)):
            at, how = base + s * 1_000, ended(n)
            rows.append({"by": "stream", "what": "asked", "id": f"s{s}", "at_ms": at, "facts": {"round": 1, "cause": "change", "model": "qwen", "pictures_kb": 1}})
            if how:
                rows.append({"by": "stream", "what": "answered", "id": f"s{s}", "at_ms": at + 3_000, "facts": {"round": 1, "ended": how}})
            if how == "whole":
                say(at + 3_000, STEP, "told 40000 bytes, functions 0, lines 9000", usage(tokens(n)))
            for look in looks:
                rows.append({"by": "stream", "what": "asked", "id": f"s{s}-{look}", "at_ms": at + 500, "facts": {"round": 1, "cause": look, "model": "qwen", "pictures_kb": 1}})
                rows.append({"by": "stream", "what": "answered", "id": f"s{s}-{look}", "at_ms": at + 900, "facts": {"round": 1, "ended": "whole"}})
            for what, sizes, told, each in also:
                if n % each == 0 and told == "given up":
                    lines.append(f"{at / 1000 + 1:.3f} lamp x[1]: pai-mind: an ask was given up at 900 ms: {what}, {sizes}\n")
                elif n % each == 0:
                    say(at + 1_000, what, sizes, usage(told))
        # Packed under a plain name, as the lamp's files may be.
        for file, text in (("day.1.jsonl", "\n".join(map(json.dumps, rows))), ("j.txt", "".join(lines))):
            (folder / file).write_bytes(pack(text.encode()) if pack else text.encode())
        return read(name, base, base + 3_600_000, folder, [folder / "j.txt"])
    small = "told 900 bytes, functions 0, lines 100"
    with tempfile.TemporaryDirectory() as top:
        # One question tells no tokens, and by its bytes it can't matter.
        old, new = play("a", 10), play("b", 60, also=[("the day so far", small, None, 60)])
        assert (round(old["thoughts"]), round(new["thoughts"]), new["tokens"], new["most"]) == (360, 60, 720_000, 721_000) and tell([old], [new]) == held, new
        # The door writes its looks into the record too: the same hour, whole, and each look once.
        both = [play(name, 60, also=[("what it sees", small, 500, 1)], looks=looks) for name, looks in (("g", ()), ("h", ("look", "face")))]
        assert not both[1]["wrong"] and [both[1][key] for key in ("asks", "tokens", "thoughts")] == [both[0][key] for key in ("asks", "tokens", "thoughts")] == [120, 750_000, 60], both
        for name, pack in (("k", gzip.compress), ("xz", lzma.compress)):
            packed = play(name, 60, also=[("what it sees", small, 500, 1)], looks=("look", "face"), pack=pack)
            assert {**packed, "sha": 0} == {**both[1], "sha": 0}, packed
        # By its own name in the journal it counts as a look does, whatever is told of its tokens (dev.sh).
        for told in (500, None, "given up"):
            seems, sees = (play(f"{what}-{told}", 60, also=[(what, small, told, 1)]) for what in ("how somebody seems", "what it sees"))
            assert seems["asks"] == 120 and all(seems[key] == sees[key] for key in seems if key not in ("sha", "kinds", "answered")), (told, seems, sees)
        import contextlib, io  # noqa: E401
        with contextlib.redirect_stdout(io.StringIO()) as said:
            tell([old], [new])
            tell([old], [play("i", 60, tokens=lambda n: 9_000 if n else None)])
        assert "tokens at least 83 of 100" in said.getvalue() and "tokens not known" in said.getvalue(), said.getvalue()
        # dev.sh's first: a start every 40 s, every third interrupted. All 90 were asked; 60 came whole, and that's shown.
        cut = play("c", 40, ended=lambda n: "interrupted" if n % 3 == 2 else "whole")
        assert (round(cut["thoughts"]), cut["ends"]) == (90, {"whole": 60, "cut": 30}) and cut["answered"][STEP] == 60 and verdict(pooled([cut]))["thoughts"] is False, cut
        assert play("d", 60, ended=lambda n: None if n == 5 else "whole")["ends"] == {"whole": 59, "no end told": 1}
        # His second: 59 thoughts told 30,000 each, and one didn't.
        dear = play("e", 60, tokens=lambda n: 30_000 if n else None, also=[("what it sees", small, 500, 1)])
        assert dear["tokens"] == 59 * 30_000 + 60 * 500 and dear["open"] == 1 and verdict(pooled([dear]))["tokens"] is False, dear
        tell([old], [dear])
        # The same, and cheap: a picture went along, so nobody knows.
        assert verdict(pooled([play("f", 60, tokens=lambda n: 9_000 if n else None)])) == {"thoughts": True, "asks": True, "tokens": None}
    print("\ntest: green")


def read(sha, since, until, record, names):
    side = meter.side(sha, since, until, record, names)
    return window(side, ends(record, since, until, meter.behind_failed(record, since, until)[0]))


def main():
    if "--test" in sys.argv:
        return test()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("old", "new"):
        parser.add_argument("--" + name, nargs="+", action="append", required=True, metavar="SHA FROM TO RECORD JOURNAL...")
    args = parser.parse_args()
    sides = []
    for given in (args.old, args.new):
        if any(len(one) < 5 for one in given):
            parser.error("each window is SHA FROM TO RECORD JOURNAL...")
        sides.append([read(sha, picture_meter.time_ms(since), picture_meter.time_ms(until), record, names) for sha, since, until, record, *names in given])
    tell(*sides)


if __name__ == "__main__":
    main()
