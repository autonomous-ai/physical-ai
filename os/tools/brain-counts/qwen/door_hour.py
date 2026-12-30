#!/usr/bin/env python3
"""The door's first row, by the page of 30 Dec (8218945541 on #13196): whole thoughts, all asks of our Qwen and their tokens in an hour, the build with the door beside the one before it, each over as many hours as it had.

    door_hour.py --old SHA FROM TO RECORD JOURNAL... [--old ...] --new SHA FROM TO RECORD JOURNAL... [--new ...]
    door_hour.py --test

Each window is read by `meter.py`, with what it says of them: whole or not, how many thoughts failed. No model, no word printed.
**In good time,** as there: without what lies behind a failed thought, so that a lamp that fails doesn't seem to save. Beside it by the clock, and how much of the time was good.
**Bars (the PM's, set before the door was built), in a good hour of the new one: 80 thoughts, 500 asks in all, 1.5 M tokens read, or fewer.** All of its windows together make the number; each alone is shown, as one may be an empty room.
- An ask whose tokens nobody told is no saving. It's reckoned as dear as the dearest kind told in that window: does the bar hold even so, it holds. Else it's "not known"
- A window that isn't whole, or has less than half of its time good, gives no verdict
**What it can't say:** whether the lamp still notices, and is as alive. Without those rows this one says nothing: a lamp that never asks holds all three."""
import argparse
import collections
import pathlib
import sys
import tempfile

import meter
import picture_meter

BARS = (("thoughts", 80), ("asks", 500), ("tokens", 1_500_000))
STEP = "a step"


def window(side):
    """The counts of one window in good time and by the clock, as they are and not by the hour."""
    fair, good = side["fair"], side["fair"]["hours"]
    begun = {what: (n or 0) * good for what, n in fair["begun"].items()}
    told = [mean for mean in fair["mean"].values() if mean is not None]
    out = {"sha": side["sha"], "hours": side["hours"], "good": good, "failed": fair["failed"], "steps": fair["steps"], "wrong": side["wrong"], "thoughts": begun.get(STEP, 0), "asks": sum(begun.values()),
           "tokens": sum(n * fair["mean"][what] for what, n in begun.items() if fair["mean"][what] is not None),
           "untold": sum(n for what, n in begun.items() if fair["mean"][what] is None), "dearest": max(told, default=None), "clock": side["all"]["begun"] * side["hours"], "kinds": begun}
    if out["untold"] and out["dearest"] is None:
        out["most"] = None
    else:
        out["most"] = out["tokens"] + out["untold"] * (out["dearest"] or 0)
    return out


def pooled(windows):
    out = {key: sum(one[key] for one in windows) for key in ("hours", "good", "failed", "steps", "thoughts", "asks", "tokens", "untold", "clock")}
    out["most"] = None if any(one["most"] is None for one in windows) else sum(one["most"] for one in windows)
    out["wrong"] = [f"window {n}: {what}" for n, one in enumerate(windows, 1) for what in one["wrong"]] + [f"window {n}: under half of its time was good" for n, one in enumerate(windows, 1) if 2 * one["good"] < one["hours"]]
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
    tokens = lambda one: ("≥ " if one["untold"] >= 0.5 else "") + show(one["tokens"], one["good"])  # noqa: E731
    print("| | build | min, of them good | thoughts failed | **thoughts, a good hour** | **asks, a good hour** | **tokens read, a good hour** | asks, by the clock |\n|---|---|---:|---:|---:|---:|---:|---:|")
    totals = []
    for name, windows in (("before", olds), ("door", news)):
        for one in windows:
            print(f"| {name} | {one['sha'][:10]} | {60 * one['hours']:.0f}, {60 * one['good']:.0f} | {one['failed']} of {one['steps']} | {show(one['thoughts'], one['good'])} | {show(one['asks'], one['good'])} | {tokens(one)} | {show(one['clock'], one['hours'])} |")
        all_ = pooled(windows)
        totals.append(all_)
        print(f"| **{name}, together** | | {60 * all_['hours']:.0f}, {60 * all_['good']:.0f} | {all_['failed']} of {all_['steps']} | **{show(all_['thoughts'], all_['good'])}** | **{show(all_['asks'], all_['good'])}** | **{tokens(all_)}** | {show(all_['clock'], all_['hours'])} |")
    old, new = totals
    print("\n| asks, a good hour, by kind | before | door |\n|---|---:|---:|")
    for what in sorted(set(old["kinds"]) | set(new["kinds"]), key=lambda what: -max(old["kinds"][what], new["kinds"][what])):
        print(f"| {what} | {show(old['kinds'][what], old['good'])} | {show(new['kinds'][what], new['good'])} |")
    for name, one in (("before", old), ("door", new)):
        for what in one["wrong"]:
            print(f"\n- **{name}, {what}**")
        if one["untold"] >= 0.5:
            print(f"\n- {name}: {one['untold']:.0f} asks didn't tell their tokens; with the dearest kind's for each it's " + ("not known" if one["most"] is None else f"{show(one['most'], one['good'])} a good hour at the most"))
    said = verdict(new)
    print("\n" + " · ".join(f"{name}, {most:,} or fewer: **{'held' if said[name] else 'not known' if said[name] is None else 'MISSED'}**" for name, most in BARS))
    return said


def test():
    def made(**more):
        return {"sha": "x" * 40, "hours": 1.0, "good": 1.0, "failed": 0, "steps": 50, "wrong": [], "thoughts": 50, "asks": 300, "tokens": 700_000, "untold": 0, "dearest": 12_000, "clock": 300, "most": 700_000, "kinds": {STEP: 50, "what it sees": 250}, **more}
    before = made(thoughts=560, asks=1_600, tokens=8_300_000, most=8_300_000, steps=600, clock=1_600, kinds={STEP: 560, "what it sees": 1_040})
    held = dict.fromkeys(("thoughts", "asks", "tokens"), True)
    assert tell([before], [made()]) == held and verdict(pooled([before])) == dict.fromkeys(held, False)
    # Two hours are held together: 120 and 30 thoughts are 75 an hour. Good time counts, and not the clock.
    assert verdict(pooled([made(thoughts=120), made(thoughts=30)])) == held and not verdict(pooled([made(thoughts=60, good=0.6)]))["thoughts"]
    # Not told, and dear: 60 at 12,000 are 720,000 more, still under; 80 aren't. Nothing told at all, not known.
    assert verdict(pooled([made(untold=60, most=1_420_000)])) == held and verdict(pooled([made(untold=80, most=1_660_000)]))["tokens"] is None and verdict(pooled([made(untold=5, most=None)]))["tokens"] is None
    assert verdict(pooled([made(tokens=1_600_000, untold=5, most=None)]))["tokens"] is False
    for bad in (made(wrong=["a hole"]), made(good=0.4), made(good=0.0)):
        assert set(verdict(pooled([made(), bad])).values()) == {None}
    # And through the meter itself, by an hour as the lamp writes it: one question tells no tokens.
    import json
    base = 1_798_000_200_000 // 3_600_000 * 3_600_000
    with tempfile.TemporaryDirectory() as top:
        sides = []
        for name, every in (("a", 10), ("b", 60)):
            folder = pathlib.Path(top) / name
            folder.mkdir()
            rows, lines = [{"by": "world", "at_ms": base - 1}, {"by": "world", "at_ms": base + 3_600_000}], []
            for s in range(0, 3_600, every):
                at = base + s * 1_000
                rows += [{"by": "stream", "what": "asked", "id": f"s{s}", "at_ms": at, "facts": {"round": 1, "cause": "change", "model": "qwen", "pictures_kb": 1}},
                         {"by": "stream", "what": "answered", "id": f"s{s}", "at_ms": at + 3_000, "facts": {"round": 1, "ended": "whole"}}]
                lines.append(f"{(at + 3_000) / 1000:.3f} lamp x[1]: pai-mind: an ask: a step, told 1 bytes, functions 0, lines 1; 12000 tokens, 0 known from before, 100 in the answer; headers at 9 ms, begun at 9 ms\n")
            lines.append(f"{base / 1000 + 9:.3f} lamp x[1]: pai-mind: an ask: what it sees, told 1 bytes, functions 0, lines 1; tokens not told; headers at 9 ms, begun at 9 ms\n")
            (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            (folder / "j.txt").write_text("".join(sorted(lines)))
            sides.append(window(meter.side(name, base, base + 3_600_000, folder, [folder / "j.txt"])))
        assert (round(sides[0]["thoughts"]), round(sides[1]["thoughts"]), round(sides[1]["untold"]), round(sides[1]["most"])) == (360, 60, 1, 61 * 12_000), sides
        assert tell(sides[:1], sides[1:]) == held
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("old", "new"):
        parser.add_argument("--" + name, nargs="+", action="append", required=True, metavar="SHA FROM TO RECORD JOURNAL...")
    args = parser.parse_args()
    read = []
    for given in (args.old, args.new):
        if any(len(one) < 5 for one in given):
            parser.error("each window is SHA FROM TO RECORD JOURNAL...")
        read.append([window(meter.side(sha, picture_meter.time_ms(since), picture_meter.time_ms(until), record, names)) for sha, since, until, record, *names in given])
    tell(*read)


if __name__ == "__main__":
    main()
