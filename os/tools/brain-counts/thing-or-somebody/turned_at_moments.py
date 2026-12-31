#!/usr/bin/env python3
"""At the moments in which somebody really smiled or looked at the lamp: what did the eyes say of those near? `moves/face-not-away` asks nothing of whoever is seen turned away, and the hour of 13:30 held too few smiles to
show what that loses (#13331).

    python3 -B turned_at_moments.py --day 2026-12-30 TIMES --bus FILE...     TIMES: a file, HH:MM:SS a line, whatever stands behind it isn't read; bus: world/state of those hours
    python3 -B turned_at_moments.py --test

A question comes once in ten seconds, so each moment is looked at from its second until ten behind it, by the rule word for word (`faces_left_out.seen`):
- **may be asked:** at some time in it somebody near isn't seen turned away;
- **left out:** everybody near is seen turned away all the while. That one the rule would lose;
- **nobody near:** no face is asked of then, today neither;
- **not known:** no `world/state` in it. With one of them there is no 0.
Bar: none left out. It prints the time of each that is, and no word."""
import argparse, collections, datetime, pathlib, re, sys, tempfile  # noqa: E401

import faces_left_out as rule

BEHIND_MS = 10_000


def said(at, worlds):
    views = [rule.seen(view) for when, view in worlds if at <= when < at + BEHIND_MS]
    if not views:
        return "not known"
    near = {one for one in views if one}
    return "nobody near" if not near else "left out" if near == {"away"} else "may be asked"


def show(moments, worlds):
    its = [(at, said(at, worlds)) for at in moments]
    count = collections.Counter(what for _, what in its)
    print("| | moments |\n|---|---:|\n" + "\n".join(f"| {what} | {count[what]} |" for what in ("may be asked", "left out", "nobody near", "not known")) + f"\n| all | {len(its)} |")
    for at, what in its:
        if what == "left out":
            print(f"- left out: {datetime.datetime.fromtimestamp(at / 1_000, rule.faces.ZONE):%H:%M:%S}")
    judged = count["may be asked"] + count["left out"]
    verdict = f"{count['left out']} LEFT OUT" if count["left out"] else "no verdict: the world is missing" if count["not known"] else "0 LEFT OUT" if judged else "no verdict: nobody was near at any of them"
    print(f"\n**{verdict}, of {judged} with somebody near**")
    return verdict


def moments(text, day):
    found = [re.match(r"\s*(\d{1,2}:\d{2}:\d{2})\b", line) for line in text.splitlines() if line.strip()]
    if not all(found):
        sys.exit("a line that doesn't begin with HH:MM:SS")
    return [int(datetime.datetime.strptime(f"{day} {one[1]}", "%Y-%m-%d %H:%M:%S").replace(tzinfo=rule.faces.ZONE).timestamp() * 1_000) for one in found]


def test():
    one = lambda turned, near=True: {"people": [{"near": near, "turned": turned}]}
    worlds = [(1_000, one("away")), (5_000, one("away")), (20_000, one("away")), (24_000, one(None)), (40_000, one("to", False)), (60_000, one("to")), (70_000, one("away"))]
    assert [said(at, worlds) for at in (1_000, 20_000, 40_000, 60_000, 90_000)] == ["left out", "may be asked", "nobody near", "may be asked", "not known"]
    assert show([1_000, 20_000], worlds) == "1 LEFT OUT" and show([20_000, 60_000], worlds) == "0 LEFT OUT"
    assert show([20_000, 90_000], worlds).startswith("no verdict") and show([40_000], worlds).startswith("no verdict")
    # Ten seconds and no more: what the eyes say behind them came too late.
    assert said(10_500, worlds) == "left out" and said(10_000, [(20_000, one("to"))]) == "not known"
    assert moments("10:00:01 smiles\n\n 9:05:00\n", "2026-12-30")[0] - moments("9:05:00", "2026-12-30")[0] == 3_301_000
    with tempfile.TemporaryDirectory() as folder:
        name = pathlib.Path(folder) / "t"
        name.write_text("smiles\n")
        try:
            moments(name.read_text(), "2026-12-30")
        except SystemExit:
            pass
        else:
            raise AssertionError("took a line with no time")
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("times", nargs="?")
    given.add_argument("--bus", nargs="+", default=[])
    given.add_argument("--day")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    worlds = rule.read(given.bus)
    if not worlds:
        sys.exit("no world/state in what --bus names")
    show(moments(pathlib.Path(given.times).read_text(encoding="utf-8"), given.day), worlds)


if __name__ == "__main__":
    main()
