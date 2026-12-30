#!/usr/bin/env python3
"""The second look at `different_spot.py`'s fourth way: with somebody moving, and with a head that turned further.

    python3 -B different_spot_moving.py --six SIX --none NONE --films FILMS       # SIX and NONE as there; FILMS is fetched if it's empty, some two minutes
    python3 -B different_spot_moving.py --test

The first set had photos in which nobody moves, and the way was chosen after seeing them. So here **the line is taken over from it as it is** (the one with 2 of the 40 wrong), and nothing is chosen anew: the small encoder's places after layer 4, the large one's beside it.
**Somebody moves** (Echo, 8218350082): four free films whose camera stands still, those of `six_changes.json` and `looks_beside_clips.json`, eight other seconds of each. Every picture is held against the 1, 3 or 6 before and after it that are nearest in time, *as the design's rule 16 has it: unlike everything understood of that spot*: each place counts by the nearest it finds in any of them. Once as it is, and once with a thing drawn in beside them that wasn't there.
- `moves only`: how many pictures are called a change, though somebody only moves. *It isn't wrong: something does look different. But each would be a look.*
- `and a thing`: how many with the thing are, and in how many the place that's most different is the thing's.
- `less its habit`: each place less what it has been different by among the kept ones themselves. A spot that always moves has to do more than always.
**The head turned** (Moves, 8218642583): photos cut twice, the second cut 5, 10 and 25 of 100 of the picture aside; as it is, and with a thing in the second.

**Read, 30 Dec, 18:22, small:** moves only, called a change, held against 1, 3 and 6: 23, 17 and 12 of 32; with a thing 31, 30, 30, at its place 14, 23, 27. Less its habit: 17 and 13, so nothing gained.
Turned by 5, 10, 25: 1, 1, 0 of 19, with a thing 19, 17, 19. *Some of the six are later than the picture itself, and a lamp has only earlier ones: more helps, but that isn't its number.*
*It can't show* a face, a whole body at a desk, or a real turn: these are hands at work from near, a chess board whose camera isn't quite still, and cuts of photos. The things are drawn."""
import argparse
import json
import pathlib
import re
import statistics
import sys
import time
import urllib.request

import different_spot as first

LAYER = 4
KEPT = (1, 3, 6)
SECONDS = {"Olivetti": (3, 9, 14, 24, 28, 38, 42, 51), "part_1": (190, 194, 212, 216, 220, 224, 228, 232), "part_2": (80, 84, 88, 92, 240, 244, 248, 252), "chess": (4, 9, 14, 20, 24, 29, 34, 39)}
TURNS = (5, 10, 25)
AT = {"Olivetti": (0.9, 0.25), "part_1": (0.14, 0.2), "part_2": (0.14, 0.2), "chess": (0.12, 0.8)}


def fetch(folder):
    import six_changes
    folder.mkdir(exist_ok=True)
    pages = {}
    for name in ("six_changes.json", "looks_beside_clips.json"):
        for one in json.loads((six_changes.HERE / name).read_text(encoding="utf-8")):
            pages.setdefault(one["page"], one["pictures"][0]["url"])
    for page, url in pages.items():
        film = next(name for name in SECONDS if name in page)
        for second in SECONDS[film]:
            kept = folder / f"{film}-{second:03}.jpg"
            if not kept.exists():
                asked = urllib.request.Request(re.sub(r"seek%3D\d+", f"seek%3D{second}", url), headers={"User-Agent": "lamp-count/1"})
                with urllib.request.urlopen(asked, timeout=60) as answer:
                    kept.write_bytes(answer.read(4_000_000))
                time.sleep(3)


def four_by_three(picture):
    from PIL import Image
    wide, high = picture.size
    w = min(wide, high * 4 / 3)
    h = w * 3 / 4
    return picture.crop((round((wide - w) / 2), round((high - h) / 2), round((wide + w) / 2), round((high + h) / 2))).resize((800, 600), Image.BICUBIC)


def with_thing(picture, at, thing="a red box"):
    """The picture of 800 by 600 with one of `looks_beside`'s things drawn into it."""
    import looks_beside
    from PIL import Image
    plain = picture.convert("RGB").tobytes("raw", "BGR")
    rows = [bytearray(plain[y * 2400:(y + 1) * 2400]) for y in range(600)]
    looks_beside.draw(rows, at, thing)
    return Image.frombytes("RGB", (800, 600), b"".join(map(bytes, rows)), "raw", "BGR")


def small(picture):
    """As the lamp's look has it: 320 across, through a JPEG."""
    import io
    from PIL import Image
    kept = io.BytesIO()
    picture.resize((320, 240), Image.BOX).save(kept, "JPEG", quality=80)
    return Image.open(io.BytesIO(kept.getvalue())).convert("RGB")


def apart(before, now, reach):
    """{place of now: how different}, laid over as `different_spot.laid_over` does, with the places kept."""
    import torch
    grid = first.GRID
    before, now, fits = before.view(grid, grid, -1), now.view(grid, grid, -1), []
    for down in range(-reach // 2, reach // 2 + 1):
        for right in range(-reach, reach + 1):
            a = before[max(0, down):grid + min(0, down), max(0, right):grid + min(0, right)]
            b = now[max(0, -down):grid + min(0, -down), max(0, -right):grid + min(0, -right)]
            fits.append((float((a * b).sum(-1).median()), down, right))
    _, down, right = max(fits)
    out = {}
    for y in range(grid):
        for x in range(grid):
            y0, x0 = y + down, x + right
            if 0 <= y0 < grid and 0 <= x0 < grid:
                near = before[max(0, y0 - 1):y0 + 2, max(0, x0 - 1):x0 + 2].reshape(-1, before.shape[-1])
                out[y, x] = 1 - float((near @ now[y, x]).max())
    assert torch.is_tensor(now) and out
    return out


def nearest(kept, now, reach=first.REACH):
    """Each place by the nearest it finds in any of the kept ones."""
    out = {}
    for one in kept:
        for place, far in apart(one, now, reach).items():
            out[place] = min(far, out.get(place, 9))
    return out


def habit(kept):
    """What each place has been different by among the kept ones themselves: 0 with one alone."""
    out = {}
    for n, one in enumerate(kept):
        others = kept[:n] + kept[n + 1:]
        if others:
            for place, far in nearest(others, one).items():
                out[place] = max(far, out.get(place, 0))
    return out


def told(places):
    """(how different, the place that's most so)"""
    return first.most(list(places.values())), max(places, key=places.get)


def is_there(place, at):
    """Whether this place lies on the thing, or right beside it."""
    y, x = place
    return abs((x + 0.5) / first.GRID - at[0]) < 0.12 and -0.12 < (y + 0.5) / first.GRID - at[1] < 0.2


def moving(films, read, line):
    pictures = {name: [four_by_three(first.opened(file)) for file in sorted(films.glob(f"{name}-*.jpg"))] for name in SECONDS}
    if any(len(some) != 8 for some in pictures.values()):
        sys.exit("not all the seconds are there")
    plain = {name: [read(small(one)) for one in some] for name, some in pictures.items()}
    drawn = {name: [read(small(with_thing(one, AT[name]))) for one in some] for name, some in pictures.items()}
    for kept in KEPT:
        for less in ((False, True) if kept > 1 else (False,)):
            only, both, right, by = 0, 0, 0, {}
            for name in SECONDS:
                for n in range(8):
                    others = sorted((at for at in range(8) if at != n), key=lambda at: abs(at - n))[:kept]
                    known = [plain[name][at] for at in others]
                    usual = habit(known) if less else {}
                    rows = [{place: far - usual.get(place, 0) for place, far in nearest(known, now).items()} for now in (plain[name][n], drawn[name][n])]
                    (calm, _), (more, where) = map(told, rows)
                    only += calm > line
                    by[name] = by.get(name, 0) + (calm > line)
                    both += more > line
                    right += more > line and is_there(where, AT[name])
            print(f"| held against {kept}{', less its habit' if less else ''} | {only} of 32 | {both} of 32 | {right} of 32 | " + " · ".join(f"{name} {by[name]}" for name in SECONDS) + " |", flush=True)


def turned(none, read, line):
    from PIL import Image
    files = sorted(none.glob("*-0-now-800.jpg"))
    for share in TURNS:
        calm = found = right = 0
        for file in files:
            whole = first.opened(file)
            w, h, off = 560, 420, round(share / 100 * 560)
            before, now = (whole.crop((x, 180, x + w, 180 + h)).resize((800, 600), Image.BICUBIC) for x in (0, off))
            at = 0.35, 0.6
            a, b, c = (read(small(one)) for one in (before, now, with_thing(now, at)))
            calm += told(apart(a, b, 8))[0] > line
            more, where = told(apart(a, c, 8))
            found += more > line
            right += more > line and is_there(where, at)
        print(f"| {share} of 100 aside | {calm} of {len(files)} | {found} of {len(files)} | {right} of {len(files)} |", flush=True)


def run(given):
    fetch(given.films)
    still, changes = first.calm(given.none), first.six(given.six)
    for name in given.encoders:
        whole = first.places(name)

        def read(picture):
            return whole(picture)[LAYER]
        line = first.line([first.most(first.laid_over(read(a), read(b))) for a, b in still], 2)
        again = sum(first.most(first.laid_over(read(a), read(b))) > line for _, a, b in changes)
        print(f"\n**{name}, after layer {LAYER}**, the line of the first set, {line:.3f} ({again} of its {len(changes)} changes are above it)\n\n| somebody moves | moves only: called a change | and a thing: called a change | and it's the thing's place | moves only, by film, of 8 |\n|---|---:|---:|---:|---|")
        moving(given.films, read, line)
        print("\n| the head turned | nothing new: called a change | and a thing: called a change | and it's the thing's place |\n|---|---:|---:|---:|")
        turned(given.none, read, line)


def test():
    assert is_there((11, 1), (0.12, 0.72)) and not is_there((2, 12), (0.12, 0.72))
    try:
        import torch
    except ImportError:
        return print("ok, but for what needs torch")
    dice = torch.Generator().manual_seed(1)

    def some():
        return torch.nn.functional.normalize(torch.randn(256, 32, generator=dice), dim=-1)
    room = some()
    waves = [room.clone() for _ in range(5)]
    for one in waves:
        one[100:103] = some()[:3]
    # One place always moves: held against what's kept it's a change each time, less its habit it's none; and what's new beside it is one.
    assert told(nearest(waves[:4], waves[4]))[0] > 0.3 and told({place: far - habit(waves[:4]).get(place, 0) for place, far in nearest(waves[:4], waves[4]).items()})[0] < 0.2
    beside = waves[4].clone()
    beside[200:203] = some()[:3]
    far, where = told({place: far - habit(waves[:4]).get(place, 0) for place, far in nearest(waves[:4], beside).items()})
    assert far > 0.4 and where[0] == 200 // 16
    # Seen once before, it isn't new.
    assert told(nearest([room, beside], beside))[0] < 1e-5 and statistics.median(habit([room]).values() or [0]) == 0
    return print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--six", type=pathlib.Path)
    given.add_argument("--none", type=pathlib.Path)
    given.add_argument("--films", type=pathlib.Path)
    given.add_argument("--encoders", nargs="+", choices=first.ENCODERS, default=["small", "large"])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.six and given.none and given.films):
        sys.exit("--six, --none and --films say where the pictures are")
    return run(given)


if __name__ == "__main__":
    main()
