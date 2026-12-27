#!/usr/bin/env python3
"""Whether the ring showed what the lamp said each case of feels24 with: a check of a film against `feels24-ring-right.json`,
written before the film. It needs numpy, and ffmpeg for a film.

    feels24_ring.py --film RING.mp4 --events FEELS24.json --crop X0,Y0,X1,Y1
    feels24_ring.py --drawn RING.csv      each feeling as the ring's own code draws it: does the check know it?

Of each case it reads four things, and none of them by eye:
  1. the feeling its words were said with: the talk's last `feel` before the last word (the bus);
  2. the colour, while it talks and after it: amber, pale or cool, beside the ring at rest in the same film;
  3. the motion after its last word, for one breath of that feeling: how often it gets bright, and whether one side does;
  4. that the ring is plain again from two seconds after that breath on, unless the thinking feels something of its own.
A case is right when 2 and 3 are that feeling's, and 4 holds. Whether a *person* can name it is another count, by readers
who see the pictures alone.
"""
import argparse
import collections
import json
import pathlib
import subprocess
import sys

import numpy as np

HERE = pathlib.Path(__file__).parent
RIGHT = json.loads((HERE / "feels24-ring-right.json").read_text())
SECTORS = 8


def drawn(path):
    """Rows of `name, 32 pixels of r, g, b`, ten a second: per name frames x sectors x 3."""
    rows = collections.defaultdict(list)
    for line in pathlib.Path(path).read_text().splitlines():
        name, *values = line.split(",")
        rows[name].append([int(v) for v in values if v.strip()])
    return {n: np.array(v, float).reshape(-1, SECTORS, 32 // SECTORS, 3).mean(2) for n, v in rows.items()}


def filmed(path, crop):
    """The film's frames x sectors x 3 in the ring's light, and its frames a second."""
    x0, y0, x1, y1 = crop
    ask = ["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=r_frame_rate", "-of", "csv=p=0", path]
    num, den = subprocess.run(ask, capture_output=True, text=True, check=True).stdout.strip().split("/")
    ask = ["ffmpeg", "-v", "error", "-i", path, "-vf", f"crop={x1 - x0}:{y1 - y0}:{x0}:{y0}:exact=1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    raw = subprocess.run(ask, capture_output=True, check=True).stdout
    frames = np.frombuffer(raw, np.uint8).reshape(-1, y1 - y0, x1 - x0, 3)
    some = frames[::30].astype(float)
    # Where the light changes and the picture isn't burnt out: the shade around the ring and the disc inside it.
    lit = some.std(0).mean(-1)
    here = (lit > np.percentile(lit, 80)) & (np.median(some, 0).max(-1) < 250)
    ys, xs = np.nonzero(here)
    cy, cx = (ys.min() + ys.max()) / 2, (xs.min() + xs.max()) / 2
    turn = np.arctan2((xs - cx) / max(np.ptp(xs), 1), -(ys - cy) / max(np.ptp(ys), 1))
    sector = ((turn / (2 * np.pi)) % 1 * SECTORS).astype(int) % SECTORS
    out = np.stack([frames[:, ys[sector == s], xs[sector == s]].mean(1) for s in range(SECTORS)], 1)
    return out, float(num) / float(den)


def blue(x):
    """How blue it is: blue beside red."""
    return x[..., 2].mean() / max(x[..., 0].mean(), 0.1)


def colour(x, pale, cool):
    share = blue(x)
    return "cool" if share > cool else "pale" if share > pale else "amber"


def motion(x, hz, plain=None):
    """How often it gets bright, and how much brighter its brightest side is than the other: standing, and wherever it is."""
    light = x.sum(2)
    if plain is not None:
        # The film has a brighter side of its own.
        light = light / np.maximum(plain.sum(2).mean(0), 1e-6)
    whole = light.mean(1)
    wide = max(1, round(hz * 0.15))
    whole = np.convolve(np.pad(whole, wide, "edge"), np.ones(wide) / wide, "same")[wide:-wide]
    least = 0.35 * max(np.ptp(whole), 1e-6)
    peaks, low, top, rising = 0, whole[0], whole[0], True
    for v in whole:
        if rising:
            top = max(top, v)
            if top - v > least:
                peaks, rising, low = peaks + (top - low > least), False, v
        else:
            low = min(low, v)
            if v - low > least:
                rising, top = True, v
    peaks += rising and top - low > least
    # The longest time it stays down, as a share of it all: a laugh has its beats and then rests.
    down, longest = 0, 0
    for v in whole:
        down = down + 1 if v < whole.min() + 0.2 * np.ptp(whole) else 0
        longest = max(longest, down)
    at = np.exp(2j * np.pi * np.arange(SECTORS) / SECTORS)
    side = (light * at).sum(1) / np.maximum(light.sum(1), 1e-6)
    return {"peaks": int(peaks), "rests": longest / len(whole), "swing": float(np.ptp(whole) / max(whole.mean(), 1e-6)),
            "stands": float(abs(side.mean())), "goes": float(abs(side).mean() - abs(side.mean()))}


def fits(kind, tint, seen, over_own, side_least):
    """What of `kind`'s sign is missing in what was seen. Over a light the lamp chose, the colour is that light's. In a film
    a side counts only where it is the whole sign: the camera sees one half of the ring better."""
    sign = RIGHT["signs"][kind]
    missing = []
    if not over_own and tint not in sign["colour"]:
        missing.append(f"colour {tint}, not {'/'.join(sign['colour'])}")
    least, most = sign["peaks"]
    if not least <= seen["peaks"] <= most:
        missing.append(f"bright {seen['peaks']} times, not {least} to {most}")
    if sign["swing"] and seen["swing"] < RIGHT["moves"]:
        missing.append("hardly moves")
    if sign.get("rests") is not None and sign["rests"] != (seen["rests"] > RIGHT["rests"]):
        missing.append("doesn't rest after its beats" if sign["rests"] else "rests, as a laugh does")
    for side in ("stands", "goes"):
        if sign["side"] == side and seen[side] < side_least:
            missing.append({"stands": "no side of its own", "goes": "nothing goes round"}[side])
    return missing


def check_drawn(path):
    all_, bad = drawn(path), 0
    for told, x in all_.items():
        x = x[20: 20 + int(RIGHT["signs"][told]["breath_s"] * 10)]
        seen, tint = motion(x, 10), colour(x, RIGHT["drawn"]["pale"], RIGHT["drawn"]["cool"])
        taken = [k for k in RIGHT["signs"] if not fits(k, tint, seen, False, RIGHT["drawn"]["side"])]
        bad += told not in taken
        print(f"{told:10} {tint:6} {json.dumps({k: round(v, 2) for k, v in seen.items()})}  fits {', '.join(taken) or 'none'}")
    return bad


def said(case):
    """When it speaks its answer, and the feelings and lights that were asked for."""
    speaks = [(t, v.get("state") == "speaking") for t, top, v in case["events"] if top == "voice/state"]
    first = next((t for t, on in speaks if on), None)
    if first is None:
        return None
    # Its first answer, breaks and all: until the voice rests.
    rests = (t for t, top, v in case["events"] if top == "voice/state" and v.get("state") == "resting" and t > first)
    last = next(rests, case["events"][-1][0])
    felt, own, lights, theirs = [], [], [], None
    for t, top, v in case["events"]:
        if top == "thought/step":
            lights += [(t, act["what"], act.get("args", {})) for act in v.get("actions", []) if act["kind"] == "light"]
        if top == "light/state" and t <= last:
            theirs = f"{v['colour']} {v['level']}" if v["on"] else "off"
        if top != "act/request":
            continue
        act = v["action"]
        if act["kind"] == "feel":
            (felt if v.get("from") == "talk" else own).append((t, act["what"]))
        elif act["kind"] == "light" and v.get("from") == "talk":
            lights.append((t, act["what"], act.get("args", {})))
    return first, last, felt, own, lights, theirs


def lasts(args):
    """How long a light was asked for, in seconds; one with no time is a moment's."""
    return args.get("seconds") or args.get("lasts_ms", 2000) / 1000


def check_film(film, events, crop):
    x, hz = filmed(film, crop)
    cases = json.loads(pathlib.Path(events).read_text())
    shown = 0
    for case in cases:
        name, at = case["id"], case["said"][0]["at_s"]
        frame = lambda t: int((case["film_s"] + t - at) * hz)  # noqa: E731
        told = said(case)
        if told is None:
            print(f"{name:12} no answer")
            continue
        first, last, felt, own, lights, theirs = told
        kind = next((k for t, k in reversed(felt) if t <= last), "calm")
        if kind not in RIGHT["signs"]:
            print(f"{name:12} said with {kind}: no sign of a feeling, not shown")
            continue
        breath = RIGHT["signs"][kind]["breath_s"]
        # The ring at rest in this case's own quiet: amber by definition, as the light was set to warm.
        rest = x[frame(last + breath + 3): frame(last + 16)]
        after = x[frame(last + 1): frame(last + 1 + breath)]
        if len(rest) < hz * 2 or len(after) < hz * breath * 0.9:
            print(f"{name:12} {kind}: not in the film")
            continue
        base = blue(rest)
        covers = [(what, args) for t, what, args in lights if t - 1 < last + breath and t + lasts(args) > last + 1]
        seen, tint = motion(after, hz, rest), colour(after, base * RIGHT["filmed"]["pale"], base * RIGHT["filmed"]["cool"])
        missing = fits(kind, tint, seen, bool(covers), RIGHT["filmed"]["side"])
        if RIGHT["signs"][kind]["swing"]:
            missing = [what for what in missing if what != "no side of its own" and what != "nothing goes round"]
        others = [k for t, k in own if last + breath < t < last + 16 and k != "calm"]
        quiet = motion(rest, hz, rest)
        if quiet["swing"] > max(seen["swing"], RIGHT["moves"]) and not others:
            missing.append("goes on after its breath")
        if theirs != RIGHT["light"]:
            missing.append(f"their light was {theirs}, not {RIGHT['light']}")
        good = next(c for c in RIGHT["cases"] if c["id"] == name)
        shown += not missing
        words = colour(x[frame(first + 1): frame(last)], base * RIGHT["filmed"]["pale"], base * RIGHT["filmed"]["cool"])
        print(f"{name:12} {kind}{'' if kind in good['meets'] else ' (does not fit)'} | words {words} | after {tint} "
              f"{json.dumps({k: round(v, 2) for k, v in seen.items()})} | over {covers[-1][0] if covers else '-'} | {'; '.join(missing) or 'SHOWN'}")
    print(f"shown as built: {shown} of {len(cases)}")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--film")
    args.add_argument("--events")
    args.add_argument("--crop", type=lambda s: [int(v) for v in s.split(",")])
    args.add_argument("--drawn")
    args = args.parse_args()
    return check_drawn(args.drawn) if args.drawn else check_film(args.film, args.events, args.crop)


if __name__ == "__main__":
    sys.exit(main())
