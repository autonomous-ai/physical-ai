#!/usr/bin/env python3
"""feels24's film cut into sheets for blind readers, and their answers against what was written down before the film.

    feels24_sheets.py cut --film FILM --events EVENTS.json --ring X0,Y0,X1,Y1 --out FOLDER [--readers abc]
    feels24_sheets.py score --out FOLDER --answers ANSWERS.json      {"a": ["sad", ...], ...}, in each reader's own order

Each case is one sheet: the ring while the lamp talks, four stills a second, and then from its last word on: six a second for
six seconds, as the quickest feeling beats twice in one, and then three. A case in which an
act of the head was *played* after the last word has a second sheet with the whole picture, as an act drowns what the ring says
(#13006, 8121797048): `acts.json` says which. An act that was asked for and didn't play (`not_there`) is no act.
It needs numpy, Pillow and ffmpeg. The film is private: the sheets stay beside it, and nothing of it goes into the repository.
"""
import argparse
import collections
import json
import pathlib
import random

import numpy as np
from PIL import Image, ImageDraw

import feels24_ring as ring

STILLS = 4  # a second, while it talks
MOST_S = {"talk": 8, "after": 14}
WIDE = 12
GLAD = {"happy", "excited", "amused", "playful"}
ASIDE = {"curious", "confused"}


def acts_played(case):
    """(name, from, to) of each act that the body really made for some time. An act begins as its first ask goes out, so one whose
    move the body refused (`not_there`: it is off or folded) counts as none, also where its own end isn't in the events."""
    begun, played, refused = {}, [], set()
    for t, top, v in case["events"]:
        if top != "act/progress" or v.get("kind") != "move":
            continue
        if v.get("what") == "move.drawn":
            if v["status"] == "stopped" and not v.get("began", True):
                refused.add(v.get("cause"))
        elif v["status"] == "started":
            begun[v["id"]] = (v["what"].removeprefix("act."), t)
        elif v["id"] in begun and v["status"] in ("done", "stopped"):
            what, since = begun.pop(v["id"])
            if t - since > 0.5 and v["id"] not in refused:
                played.append((what, since, t))
    end = case["events"][-1][0]
    return played + [(what, since, end) for one, (what, since) in begun.items() if one not in refused]


def frames_of(path, box=None):
    import subprocess
    ask = ["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=r_frame_rate,width,height", "-of", "json", path]
    said = json.loads(subprocess.run(ask, capture_output=True, text=True, check=True).stdout)["streams"][0]
    x0, y0, x1, y1 = box or (0, 0, said["width"], said["height"])
    num, den = said["r_frame_rate"].split("/")
    ask = ["ffmpeg", "-v", "error", "-i", path, "-vf", f"crop={x1 - x0}:{y1 - y0}:{x0}:{y0}:exact=1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    raw = subprocess.run(ask, capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, y1 - y0, x1 - x0, 3), float(num) / float(den)


def sheet(frames, hz, parts):
    high, wide = frames.shape[1:3]
    small = (118, round(118 * high / wide))
    rows = sum(-(-len(times) // WIDE) for _, times in parts)
    out = Image.new("RGB", (WIDE * (small[0] + 3), rows * (small[1] + 3) + 18 * len(parts)), (24, 24, 24))
    draw, y = ImageDraw.Draw(out), 0
    for name, times in parts:
        draw.text((4, y + 3), name, fill="white")
        y += 18
        for n, t in enumerate(times):
            still = Image.fromarray(frames[min(int(t * hz), len(frames) - 1)]).resize(small)
            out.paste(still, (n % WIDE * (small[0] + 3), y + n // WIDE * (small[1] + 3)))
        y += -(-len(times) // WIDE) * (small[1] + 3)
    return out


def cut(args):
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    lamp, hz = frames_of(args.film, args.ring)
    whole, _ = frames_of(args.film)
    cases, seen, told = json.loads(pathlib.Path(args.events).read_text()), [], {}
    for case in cases:
        name, said = case["id"], ring.said(case)
        if said is None:
            told[name] = {"left": "no answer"}
            continue
        first, last, felt, own, lights, theirs = said
        at = lambda t: case["film_s"] + t - case["said"][0]["at_s"]  # noqa: B023, E731
        # To the next case's first word, or the film's end.
        next_ = next((c["film_s"] for c in cases if c["film_s"] > case["film_s"]), len(lamp) / hz)
        after = min(MOST_S["after"], next_ - at(last), len(lamp) / hz - at(last))
        kind = next((k for t, k in reversed(felt) if t <= last), "calm")
        acts = [(what, round(a - last, 1), round(b - last, 1)) for what, a, b in acts_played(case) if b > last and a < last + after]
        told[name] = {"felt": kind, "light": theirs, "after_s": round(after, 1), "acts": acts,
                      "own": [(round(t - last, 1), k) for t, k in own if t > last]}
        if after < 6:
            told[name]["left"] = "too little of it in the film"
            continue
        pace = np.concatenate([np.arange(0, 6, 1 / 6), np.arange(6, MOST_S["after"], 1 / 3)])
        talk = np.arange(at(first) + 0.5, min(at(last), at(first) + 0.5 + MOST_S["talk"]), 1 / STILLS)
        parts = [("while it talks", talk), ("from its last word on: six stills a second, and after six seconds three", at(last) + pace[pace < after])]
        sheet(lamp, hz, parts).save(out / f"{name}-ring.png")
        seen.append(f"{name}-ring")
        if acts:
            sheet(whole, hz, parts).save(out / f"{name}-whole.png")
            seen.append(f"{name}-whole")
    (out / "acts.json").write_text(json.dumps(told, indent=1))
    orders = {}
    for reader in args.readers:
        order = random.Random("feels24long" + reader).sample(seen, len(seen))
        (out / reader).mkdir(exist_ok=True)
        for n, one in enumerate(order, 1):
            (out / reader / f"film-{n:02}.png").write_bytes((out / f"{one}.png").read_bytes())
        orders[reader] = order
    (out / "orders.json").write_text(json.dumps(orders))
    print(f"{len(seen)} sheets for each of {len(args.readers)} readers; with an act played: "
          f"{sum(bool(one.get('acts')) for one in told.values())}; left out: {[k for k, v in told.items() if 'left' in v]}")


def same(told, answer):
    return told == answer or {told, answer} <= GLAD or {told, answer} <= ASIDE


def score(args):
    out = pathlib.Path(args.out)
    told, orders = (json.loads((out / f"{name}.json").read_text()) for name in ("acts", "orders"))
    said = collections.defaultdict(list)
    for reader, answers in json.loads(pathlib.Path(args.answers).read_text()).items():
        assert len(answers) == len(orders[reader]), reader
        for one, answer in zip(orders[reader], answers):
            said[one].append(answer)
    right = {c["id"]: c for c in ring.RIGHT["cases"]}
    sums = collections.Counter()
    print("| case | said with | meets it | expected | ring alone | whole, with its act | named |\n|---|---|---|---|---|---|---|")
    for name, case in right.items():
        one = told.get(name, {"left": "not played"})
        if "left" in one:
            print(f"| {name} | {one.get('felt', '–')} | | {case['expected']['felt']} | {one['left']} | | no |")
            continue
        felt, answers = one["felt"], said[f"{name}-ring"]
        named = felt != "calm" and sum(same(felt, a) for a in answers) * 3 >= 2 * len(answers)
        meets = felt in case["meets"]
        acts = ", ".join(f"{what} {a} to {b} s" for what, a, b in one["acts"])
        sums.update(seen=1, meets=meets, named=named, both=named and meets, guess=named == case["expected"]["named"])
        sums.update({f"named {'with' if acts else 'without'} an act": named, f"{'with' if acts else 'without'} an act": 1})
        print(f"| {name} | {felt} | {'yes' if meets else 'no'} | {case['expected']['felt']} | {', '.join(answers)} "
              f"| {', '.join(said.get(f'{name}-whole', []))} {f'({acts})' if acts else ''} | {'**yes**' if named else 'no'} |")
    print(dict(sums))


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("do", choices=("cut", "score"))
    for name in ("film", "events", "out", "answers"):
        args.add_argument(f"--{name}")
    args.add_argument("--ring", type=lambda s: [int(v) for v in s.split(",")])
    args.add_argument("--readers", default="abc")
    args = args.parse_args()
    {"cut": cut, "score": score}[args.do](args)


if __name__ == "__main__":
    main()
