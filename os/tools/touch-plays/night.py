#!/usr/bin/env python3
"""A hand on a lamp somebody sent to sleep: night.py play FOLDER --bin BIN --part short|stays [--seed S] | night.py judge FOLDER...

`short`: six short touches with nobody speaking, two with a line for the lamp after them, one with people's talk to each other,
two that push it. `stays`: five hands that stay a second, three presses of the button. The lamp is that of row.py. Between two
that wake it, a hand that stays three seconds puts it to sleep again."""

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
        for _ in range(5):
            at, off = lamp.tap()
            lamp.case("a short touch, and nobody speaks", 12, at=at, off=off)
        for _ in range(2):
            at = lamp.pads(*row.HEAD[:2])
            time.sleep(0.25)
            lamp.sim("push", lamp.folder)
            time.sleep(1.5)
            lamp.case("a hand that turns it", 9, at=at, off=lamp.pads())
            time.sleep(4)  # the body lies limp for some seconds after a push, and feels no second one
        for _ in range(2):
            at, off = lamp.tap()
            time.sleep(1.5)
            lamp.ask("What time is it?")
            lamp.case("a short touch, and they speak to it", 8, at=at, off=off)
            sleeps(lamp)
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
        name, at, end = case["name"], case["at"], case["end"] - 200
        off = case.get("off", at)
        mine = [r for r in rows if at <= r[0] < end]
        on = lambda topic: [(t, b) for t, k, b in mine if k == topic and b]
        asleep = [bool(b.get("muted")) and b.get("reason") == "sleep" for _, b in on("gate/muted")]
        ears = [t for t, b in on("gate/senses") if b.get("open")]
        shut = [t for t, b in on("gate/senses") if not b.get("open") and ears and t > ears[-1]]
        acts = [b["action"].get("what") for _, b in on("act/request") if (b.get("action") or {}).get("kind") == "act"]
        moves = [b.get("what") for _, b in on("act/progress") if b.get("kind") == "move" and b.get("what") != "move.yield"]
        said = [t for t, b in on("voice/state") if b.get("state") == "speaking"]
        lit = [t for t, b in on("act/request") if (b.get("action") or {}).get("kind") == "light" and b.get("cause") in ("touched", "called")]
        stand = {b.get("stand") for _, b in on("body/posture")}
        lost = [s.get("fault") for _, b in on("controls/touch_state") for s in b.get("sources") or [] if s.get("fault")]
        bad = []
        if name.endswith("nobody speaks") or name.startswith("a hand that turns"):
            bad += ["the sleep ended"] * (not all(asleep)) + [f"acts {acts}"] * bool(acts) + [f"moves {moves}"] * bool(moves)
            bad += ["it spoke"] * bool(said) + [f"it stood up: {stand}"] * bool(stand & {"rising", "standing"})
        if name.endswith("nobody speaks"):
            bad += ["its ears stayed shut"] * (not ears) + ["no light"] * (not lit) + ["its ears stayed open"] * (bool(ears) and not shut)
        if name.startswith("a hand that turns"):
            bad += ["its ears opened"] * bool(ears)
        if name.endswith("speak to it"):
            bad += ["it slept on"] * (not asleep or asleep[-1]) + ["no answer"] * (not said) + ["a waking act"] * ("waking" in acts)
        if name in ("a hand that stays", "the button"):
            # Only the button wakes it with a sound (27 Dec, in the evening).
            wakes = ["waking"] if name == "the button" else []
            bad += ["it slept on"] * (not asleep or asleep[-1]) + [f"acts {acts}"] * (acts != wakes) + ["it spoke"] * bool(said)
        ms = lambda t: f"{t - off:.0f} ms"
        seen = {"ears open": ms(ears[0]) if ears else None, "shut again": ms(shut[0]) if shut else None, "light": ms(lit[0]) if lit else None,
                "answer": ms(said[0]) if said else None, "acts": acts, "stand": sorted(map(str, stand))}
        out.append((name, None if lost or rows[-1][0] < end - 300 else bad, seen))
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
    row.show_felt(args.folder)


if __name__ == "__main__":
    main()
