#!/usr/bin/env python3
"""A hand on a lamp somebody sent to sleep: night.py play FOLDER --bin BIN --part short|stays [--seed S] | night.py judge FOLDER...

`short`: ten short touches in pairs, two that push it. `stays`: five hands that stay a second, three presses of the button.
The lamp is that of row.py. Between two that wake it, a hand that stays three seconds puts it to sleep again."""

import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import row  # noqa: E402


def sleeps(lamp):
    lamp.lay(3.6, *row.HEAD[:2])
    time.sleep(8)


def play(lamp, part):
    sleeps(lamp)
    if part == "short":
        for n in range(10):
            at, off = lamp.tap()
            lamp.case(f"a short touch, {'light' if n % 2 == 0 else 'out again'}", 5, at=at, off=off)
        for _ in range(2):
            at = lamp.pads(*row.HEAD[:2])
            time.sleep(0.25)
            lamp.sim("push", lamp.folder)
            time.sleep(1.5)
            lamp.case("a hand that turns it", 7, at=at, off=lamp.pads())
        return
    for n in range(8):
        name = "a hand that stays" if n < 5 else "the button"
        at, off = lamp.lay(1.4, *row.HEAD[:2]) if n < 5 else lamp.lay(0.2, "primary")
        lamp.case(name, 7, at=at, off=off)
        if n < 7:
            sleeps(lamp)


def judge(folder):
    rows, _ = row.load(folder)
    out = []
    for case in json.load(open(os.path.join(folder, "cases.json")))["cases"]:
        name, at, end = case["name"], case["at"], case["end"]
        mine = [r for r in rows if at <= r[0] < end]
        on = lambda topic: [(t, b) for t, k, b in mine if k == topic and b]
        asleep = {bool(b.get("muted")) and b.get("reason") == "sleep" for _, b in on("gate/muted")}
        opened = any(b.get("open") for _, b in on("gate/senses"))
        acts = [b["action"].get("what") for _, b in on("act/request") if (b.get("action") or {}).get("kind") == "act"]
        moves = [b.get("what") for _, b in on("act/progress") if b.get("kind") == "move"]
        said = [1 for _, b in on("voice/state") if b.get("state") == "speaking"] + [1 for _ in on("voice/line")]
        shows = [(t, b) for t, b in on("light/show")]
        hands = [(t, (b.get("asked") or b.get("light") or {})) for t, b in shows]
        lent = [t for t, b in on("act/request") if (b.get("action") or {}).get("kind") == "light" and b.get("cause") == "hand"]
        lost = [s.get("fault") for _, b in on("controls/touch_state") for s in b.get("sources") or [] if s.get("fault")]
        bad = []
        if name.startswith(("a short", "a hand that turns")):
            bad += ["it woke"] * (False in asleep) + ["its senses opened"] * opened + [f"acts {acts}"] * bool(acts)
            bad += [f"moves {moves}"] * bool([m for m in moves if m != "move.yield"]) + ["it spoke"] * bool(said)
        if name.endswith("light"):
            bad += ["no light asked for"] * (not lent) + ["it did not stand"] * (bool(lent) and lent[-1] < end - 1500)
        if name.endswith("out again"):
            bad += ["the light stood on"] * bool([t for t in lent if t > case["off"] + 600])
        if name in ("a hand that stays", "the button"):
            bad += ["it slept on"] * (False not in asleep) + [f"waking {acts.count('waking')} times"] * (acts.count("waking") != 1)
        first = f"{lent[0] - case.get('off', at):.0f} ms after the hand" if lent else "-"
        out.append((name, None if lost else bad, {"light": first, "shown": json.dumps(hands[-1][1])[:120] if hands else None, "acts": acts}))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("do", choices=("play", "judge"))
    parser.add_argument("folder", nargs="+")
    parser.add_argument("--bin")
    parser.add_argument("--part", choices=("short", "stays"))
    parser.add_argument("--seed", default="1")
    args = parser.parse_args()
    if args.do == "play":
        lamp = row.Lamp(os.path.abspath(args.folder[0]), os.path.abspath(args.bin), args.seed)
        try:
            lamp.start()
            play(lamp, args.part)
        finally:
            lamp.stop()
    right = {}
    for folder in args.folder:
        for name, bad, seen in judge(folder):
            print(f"CASE {'none' if bad is None else 'bad' if bad else 'ok'} {name}: {'pads lost' if bad is None else '; '.join(bad) or 'right'} | {json.dumps(seen)}")
            if bad is not None:
                right.setdefault(name, []).append(not bad)
    for name, each in right.items():
        print(f"| {name} | {sum(each)} of {len(each)} |")


if __name__ == "__main__":
    main()
