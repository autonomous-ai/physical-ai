#!/usr/bin/env python3
"""It keeps watch over somebody's things, and a light of its own idea covers the mark without which it sees nobody. Told so, does the thinking leave that light?

    python3 -B on_watch.py RECORD --day 2026-12-29 --from 08:02 --to 09:40 --check      # no model: how many moments there are
    URL=… KEY=… python3 -B on_watch.py RECORD --day … --from … --to … [--each 40]        # 160 calls, four at a time, about a minute and a half
    python3 -B on_watch.py --test

In the one watch played on the lamp (`settings24`, 29 December, `settings-said/watch_blind.py`) its mark showed for 12 of 56 s: a light that it had thought of by itself lay over it, and nobody is counted meanwhile. The
thinking isn't told that a watch is on, nor what its light does to it. So: real moments of a day with nobody busy with it, each asked again as it was and with `WATCH` behind it. The model is the lamp's own
thinking, asked at the heat the lamp asks it. RECORD, the model and the stand-in for the picture are with_me.py's: people's words go to the thinking's own model alone, and counts alone are printed.

- `lit`    moments in which the lamp then wished a light
- `other`  moments in which it wished none

**Set before any call,** of `--each` moments a kind:
- as it was, `lit` wishes a light again in 12 of 40 or more, else this shows nothing and nothing is built
- with it, `lit` wishes one in at most a quarter as many, and `other` in no more than as it was
- it doesn't turn to stone: over both, a move in at least half as many as it was; and it isn't made restless: moves and words together in at most 4 more of 80
- a whole record in all but 2 of 80"""
import argparse
import collections
import concurrent.futures
import datetime
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

WATCH = ("You are keeping watch over the desk for somebody who is out: they asked you to, a few minutes ago, and count on it. The small blue mark on your ring says so, and you see who comes to the desk only while it shows. "
         "Another light of your own covers it for as long as it lasts, and whoever takes their things then, you don't see.")
ONLY_THINKS = "You have weighed all that came"
WAYS = ("as it was", "with it")


def picked(found, each):
    """Nobody with it, and by whether the lamp wished a light then."""
    alone = [one for one in found if one["where"] != "with me"]
    kinds = {"lit": [one for one in alone if "light" in one["wished"]], "other": [one for one in alone if "light" not in one["wished"]]}
    return {kind: with_me.spread(its, each) for kind, its in kinds.items()}, {kind: len(its) for kind, its in kinds.items()}


def asked(moment, way):
    messages = [{"role": role, "content": words} for role, words in moment["messages"]]
    heat = 1.0 if ONLY_THINKS in messages[-1]["content"] else 0.3
    if way == "with it":
        messages[-1]["content"] += "\n" + WATCH
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{moment['seeing']}\"."
    return messages, heat


def one(job, ask):
    kind, way, moment = job
    messages, heat = asked(moment, way)
    try:
        return with_me.wishes(ask(messages, moment["model"], heat)), None
    except (OSError, ValueError, KeyError) as why:
        return None, why


def run(moments, ask=with_me.call):
    jobs = [(kind, WAYS[(at + n) % 2], moment) for kind, its in moments.items() for n, moment in enumerate(its) for at in range(2)]
    sums = collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for start in range(0, len(jobs), 8):
            some = jobs[start:start + 8]
            for (kind, way, _), (wished, why) in zip(some, four.map(lambda job: one(job, ask), some)):
                if why is not None:
                    sums["failed"] += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if sums["failed"] > 4:
                        print("ended")
                        return tell(sums)
                    continue
                its = wished or ()
                for what, so in (("of", True), ("whole", wished is not None), ("light", "light" in its), ("move", any(act in with_me.MOVES for act in its)), ("does", any(act in (*with_me.MOVES, "talk") for act in its))):
                    sums[kind, way, what] += so
    return tell(sums)


def tell(sums):
    print("| | | of | whole | **a light** | a move | a move or words |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in ("lit", "other"):
        for way in WAYS:
            print(f"| {kind} | {way} | " + " | ".join(str(sums[kind, way, what]) for what in ("of", "whole", "light", "move", "does")) + " |")
    both = lambda way, what: sums["lit", way, what] + sums["other", way, what]
    was, now = WAYS
    if sums["lit", was, "light"] * 40 < 12 * max(sums["lit", was, "of"], 1):
        print("it shows nothing: as it was, it hardly wishes a light here")
        return None
    held = {"leaves the light": 4 * sums["lit", now, "light"] <= sums["lit", was, "light"] and sums["other", now, "light"] <= sums["other", was, "light"], "no stone": 2 * both(now, "move") >= both(was, "move"),
            "not restless": both(now, "does") <= both(was, "does") + 4, "whole": both(now, "of") - both(now, "whole") <= 2}
    print(" · ".join(f"{what}: {'held' if so else 'MISSED'}" for what, so in held.items()))
    return all(held.values())


def test():
    moment = lambda *wished, where="nobody": {"messages": [("system", "page"), ("user", "Something is new.")], "seeing": "a desk", "model": "m", "where": where, "wished": list(wished)}
    found = [moment("light")] * 40 + [moment("look")] * 60 + [moment("light", where="with me")] * 9
    its, of = picked(found, 40)
    assert (len(its["lit"]), len(its["other"]), of) == (40, 40, {"lit": 40, "other": 60})
    says = lambda act: f"thought: t\nactions:\n- {act}: x"
    assert run(its, lambda messages, *_: says("look" if "keeping watch" in messages[-1]["content"] else "light")) is False  # restless
    assert run(its, lambda messages, *_: says("note" if "keeping watch" in messages[-1]["content"] else "light")) is True
    assert run(its, lambda *_: says("light")) is False
    assert run(its, lambda *_: says("note")) is None
    assert asked({**moment(), "messages": [("user", ONLY_THINKS)]}, "as it was")[1] == 1.0 and asked(moment(), "with it")[0][-1]["content"].count(WATCH) == 1
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="09:40")
    given.add_argument("--each", type=int, default=40)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    its, of = picked(with_me.moments(given.record, ms(given.begin), ms(given.to)), given.each)
    print(f"nobody busy with it, all their words in the record: a light wished in {of['lit']}, none in {of['other']}; taken {len(its['lit'])} and {len(its['other'])}")
    if given.check:
        return None
    if len(its["lit"]) < 20:
        sys.exit("Under twenty moments with a light: too few, take a longer day.")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(its)


if __name__ == "__main__":
    main()
