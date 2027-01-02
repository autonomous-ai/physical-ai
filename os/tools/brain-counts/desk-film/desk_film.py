#!/usr/bin/env python3
"""A quiet desk, and three lamps beside it at once: how does each look to somebody who works there? The acts are the library's own, run on the simulated 3D lamp at the times a count gave them.

    python desk_film.py TIMES OUT.mp4 --stretch 1 --from 5:00 --until 9:00 [--speed 4] [--film DESK.mp4 --film-begins 5:00] [--acts FOLDER ...] [--seed 7]
    ... --sheet SHEET.tsv in place of --film: no person in it, and a line of what they do at that moment
    python desk_film.py --test
    Python: the one that os/tools/mujoco/acts/setup.sh makes. It needs ffmpeg.

TIMES is the count's list: "[Stretch 1, lamp A]", and under it "mm:ss name", a light or an act. The film puts the lamps in another order for each stretch and calls them 1, 2 and 3; which is which stands in OUT.key.json alone.

**What is as on the lamp:** each act's own file, its moves and its light; the head's breath at rest, 1.7 degrees over 5.2 s (`alive.md`), for all three alike; "warmer" is one step from the light there is (`pai-light`'s jobs.rs).
**What isn't:** the list doesn't say how long a light was asked for, so each holds `LIGHT_S`. The arm goes where it's asked, without weight or motors. Chance within an act (left or right) is drawn once for each time. An act asked while another still plays waits for its end."""
import argparse
import json
import math
import pathlib
import random
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "mujoco/acts"))

FPS, LIGHT_S, BREATH_S, BREATH = 25, 60, 5.2, 20
WARMTH = ("white", "warm", "orange")
LIGHTS = {*WARMTH, "warmer", "cooler", "brighter", "dimmer", "yellow", "red", "pink", "purple", "blue", "cyan", "green", "off"}
LOOKS = {"look up": {"nod": 150}, "look down": {"nod": -130}, "look left": {"turn": -230}, "look right": {"turn": 230}}
AXES = ("nod", "tilt", "turn", "shoulder", "elbow")


def seconds(text):
    minute, second = text.split(":")
    return int(minute) * 60 + int(second)


def times(text):
    """{(stretch, lamp): [(s, name)]}"""
    out, its = {}, None
    for line in text.splitlines():
        if match := re.match(r"\[Stretch (\d+), lamp (\w+)\]", line.strip()):
            its = out.setdefault((int(match[1]), match[2]), [])
        elif its is not None and (match := re.match(r"(\d+:\d\d)\s+(\S.*)$", line.strip())):
            its.append((seconds(match[1]), match[2].strip()))
    return out


def doing(sheet, t, least=4):
    """What the one at the desk does at `t`, by a sheet somebody made by eye: from, till, kind, what."""
    its = [what for since, until, what in sheet if since <= t < max(until + 1, since + least)]
    return its[-1] if its else "sits at the table"


def ease(k):
    return .5 - .5 * math.cos(math.pi * min(1, max(0, k)))


class Look:
    """A turn of the head that a `look` asks for: there, a moment, and back."""
    long = 6.0
    lights = ()

    def __init__(self, way):
        self.to = [LOOKS[way].get(axis, 0) for axis in AXES]

    def counts(self, t):
        return [there * (ease(t / 1.2) - ease((t - 4.4) / 1.6)) for there in self.to]


class Lamp:
    """What one lamp does, second by second of the desk's film."""

    def __init__(self, asked, play):
        self.acts, self.lights, free = [], [], -1e9
        for at, name in asked:
            if name in LIGHTS:
                self.lights.append((at, name))
                continue
            one = Look(name) if name in LOOKS else play(name, at)
            at = max(at, free)
            free = at + one.long
            self.acts.append((at, one))

    def resting(self, t):
        """(colour, level, since when, what it was before) of the light at rest."""
        now = before = ("warm", 2)
        since = -1e9
        for at, name in self.lights:
            if at > t:
                break
            old = now if t and at < since + LIGHT_S else ("warm", 2)
            colour, level = old
            if name in ("warmer", "cooler"):
                place = WARMTH.index(colour) if colour in WARMTH else 1
                colour = WARMTH[min(2, max(0, place + (1 if name == "warmer" else -1)))]
            elif name in ("brighter", "dimmer"):
                level = min(5, max(1, level + (1 if name == "brighter" else -1)))
            else:
                colour = name
            before, now, since = old, (colour, level), at
        if t >= since + LIGHT_S:
            return ("warm", 2), now, since + LIGHT_S
        return now, before, since

    def at(self, t, strip):
        """(counts of the five joints, the ring's 32 colours)"""
        plays = next(((at, one) for at, one in self.acts if at <= t < at + one.long), None)
        now, before, since = self.resting(t)
        shade = lambda one: [tuple(c * one[1] / 5 for c in strip.TINTS[one[0]])] * 32  # noqa: E731
        k = min(1, (t - since) / 1.5)
        ring = [tuple(a + (b - a) * k for a, b in zip(x, y)) for x, y in zip(shade(before), shade(now))]
        breath = BREATH * (.5 - .5 * math.cos(math.tau * t / BREATH_S))
        if not plays:
            # It comes in and goes out over a third of a second, as on the lamp.
            near = min([1, *((t - at - one.long) / .35 for at, one in self.acts if t >= at + one.long), *((at - t) / .35 for at, one in self.acts if at > t)])
            return [breath * max(0, near), 0, 0, 0, 0], ring
        at, one = plays
        if one.lights:
            into, out = min(1, (t - at) / .4), min(1, (at + one.long - t) / .6)
            ring = [tuple(a + (b - a) * min(into, out) for a, b in zip(x, y)) for x, y in zip(ring, one.ring(t - at))]
        return one.counts(t - at), ring


def order(stretch, lamps, seed):
    return random.Random(f"{seed}-{stretch}").sample(lamps, len(lamps))


def whole(args):
    import strip
    from PIL import Image, ImageDraw, ImageFont
    import numpy as np
    folders = [pathlib.Path(one) for one in args.acts] + [strip.REPO / "os/acts"]

    def play(name, at):
        folder = next((one for one in folders if (one / "acts" / f"{name}.py").exists()), None)
        if not folder:
            sys.exit(f"no drawing of {name}: --acts FOLDER, with acts/{name}.py in it")
        return strip.Played(folder, name, args.seed * 100_003 + at, {})
    begins, ends = seconds(getattr(args, "from")), seconds(args.until)
    asked = {lamp: its for (stretch, lamp), its in times(pathlib.Path(args.times).read_text()).items() if stretch == args.stretch}
    places = order(args.stretch, sorted(asked), args.seed)
    lamps = [Lamp([(at, name) for at, name in asked[lamp] if at < ends], play) for lamp in places]
    wide, high, film = 424, 372, (512, 384)
    strip.Room.WIDE, strip.Room.HIGH, strip.AZIMUTH = wide, high, args.azimuth
    room, font, small = strip.Room(), ImageFont.load_default(24), ImageFont.load_default(18)
    room.camera.distance, room.camera.lookat[2], room.camera.elevation = .6, .2, -8
    size = (1280, 800)
    source = None
    sheet = [(seconds(one[0]), seconds(one[1]), one[3]) for one in (line.split("\t") for line in pathlib.Path(args.sheet).read_text().splitlines()) if len(one) == 4] if args.sheet else None
    words = ImageFont.load_default(30)
    if args.film:
        skip = begins - seconds(args.film_begins)
        source = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-ss", str(skip), "-t", str(ends - begins), "-i", args.film, "-vf", f"setpts=PTS/{args.speed},fps={FPS},scale={film[0]}:{film[1]}:force_original_aspect_ratio=decrease,pad={film[0]}:{film[1]}:(ow-iw)/2:(oh-ih)/2",
                                   "-an", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
    to = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{size[0]}x{size[1]}", "-r", str(FPS), "-i", "-", "-pix_fmt", "yuv420p", "-crf", "21", "-movflags", "+faststart", args.out], stdin=subprocess.PIPE)
    last = np.zeros((film[1], film[0], 3), np.uint8) + 40
    for n in range(round((ends - begins) / args.speed * FPS)):
        t = begins + n * args.speed / FPS
        page = Image.new("RGB", size, (24, 26, 30))
        if source:
            raw = source.stdout.read(film[0] * film[1] * 3)
            last = np.frombuffer(raw, np.uint8).reshape(film[1], film[0], 3) if len(raw) == film[0] * film[1] * 3 else last
        draw = ImageDraw.Draw(page)
        if sheet is None:
            page.paste(Image.fromarray(last), ((size[0] - film[0]) // 2, 10))
        else:
            draw.text((size[0] // 2, 180), "Somebody at a desk, among others who talk", fill=(130, 136, 146), font=small, anchor="mm")
            draw.text((size[0] // 2, 224), doing(sheet, t), fill="white", font=words, anchor="mm")
        for place, lamp in enumerate(lamps):
            x = place * (wide + 4)
            page.paste(Image.fromarray(room.picture(*lamp.at(t, strip))), (x, size[1] - high))
            draw.text((x + 12, size[1] - high + 8), str(place + 1), fill="white", font=font)
        draw.text((16, 14), f"{int(t) // 60}:{int(t) % 60:02}", fill="white", font=font)
        draw.text((16, 46), "as it was" if args.speed == 1 else f"{args.speed:g} times as fast", fill=(170, 175, 185), font=small)
        if args.credit:
            draw.text((size[0] - 372, 14), args.credit, fill=(150, 155, 165), font=ImageFont.load_default(13))
        to.stdin.write(page.tobytes())
    to.stdin.close()
    if to.wait():
        sys.exit("ffmpeg failed")
    key = pathlib.Path(args.out).with_suffix(".key.json")
    key.write_text(json.dumps({"stretch": args.stretch, **{str(place + 1): f"lamp {lamp}" for place, lamp in enumerate(places)}}, indent=1))


def test():
    its = times("# x\n[Stretch 1, lamp A]\n05:11 nod\n05:11 warmer\n\n[Stretch 2, lamp B]\n24:44 look up\n")
    assert its == {(1, "A"): [(311, "nod"), (311, "warmer")], (2, "B"): [(1484, "look up")]}

    class Act:
        long, lights = 10, ()

        def counts(self, t):
            return [t, 0, 0, 0, 0]
    lamp = Lamp([(100, "nod"), (100, "warmer"), (104, "lean"), (130, "warmer"), (300, "white"), (305, "look up")], lambda name, at: Act())
    assert [at for at, _ in lamp.acts] == [100, 110, 305], "what is asked while another plays waits for its end"
    assert lamp.resting(99)[0] == ("warm", 2) and lamp.resting(101)[0] == ("orange", 2) and lamp.resting(131)[0] == ("orange", 2), "no warmer than the warmest"
    assert lamp.resting(189)[0] == ("orange", 2) and lamp.resting(190)[0] == ("warm", 2), "the second one holds it on, and then it's as before"
    assert lamp.resting(301)[0] == ("white", 2)

    class Strip:
        TINTS = {"warm": (1, .5, 0), "orange": (1, .3, 0), "white": (1, .9, .7)}
    counts, ring = lamp.at(103, Strip)
    assert counts[0] == 3 and len(ring) == 32
    assert abs(lamp.at(200 + 2.6 - 200 % 5.2, Strip)[0][0] - BREATH) < .1 and lamp.at(120.0001, Strip)[0][0] < .1, "it breathes at rest, and comes back to it softly"
    assert lamp.at(308, Strip)[0][0] == 150 and abs(lamp.at(310.99, Strip)[0][0]) < 1
    assert sorted(order(1, ["A", "B", "C"], 7)) == ["A", "B", "C"] and order(1, ["A", "B", "C"], 7) == order(1, ["A", "B", "C"], 7)
    sheet = [(10, 10, "smiles"), (20, 40, "looks down")]
    assert [doing(sheet, t) for t in (9, 10, 13, 14, 40, 41)] == ["sits at the table", "smiles", "smiles", "sits at the table", "looks down", "sits at the table"]
    print("the test holds")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        sys.exit(test())
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("times"); ap.add_argument("out"); ap.add_argument("--stretch", type=int, required=True)
    ap.add_argument("--from", required=True); ap.add_argument("--until", required=True); ap.add_argument("--speed", type=float, default=4)
    ap.add_argument("--film"); ap.add_argument("--sheet"); ap.add_argument("--film-begins", default="0:00"); ap.add_argument("--credit"); ap.add_argument("--acts", nargs="*", default=[])
    ap.add_argument("--seed", type=int, default=7); ap.add_argument("--azimuth", type=float, default=165)
    whole(ap.parse_args())
