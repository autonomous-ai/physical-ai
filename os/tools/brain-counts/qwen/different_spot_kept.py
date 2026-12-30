#!/usr/bin/env python3
"""Does `different_spot_stream.py` go blind the more it has kept? (Light, 8219674183, 1)

    python3 -B different_spot_kept.py --films FILMS          # torch, timm, pillow and av; fetches ten free films into FILMS once, 150 MB and more, and keeps no frame
    python3 -B different_spot_kept.py --test

Each place is held against the nearest in all the kept ones, so after a day of sleeves and hands over a desk little might still be new.
**The films:** the first ten of `thing-or-somebody/all.json` on `quiet-2/same-result` that are 150 s long or longer, below by name: somebody sits and speaks, the camera stands. Passed over on the way: nine that are shorter, one without a small version; none by eye.
**Kept:** 1, 10, 40 and 100 of one picture a second, spread evenly over 100 s. **Then** ten later ones, three seconds apart, each as it is and with a box of 6 of 100 of the width at three places.
**Found:** called a change, and the box's place is among the three named. Somebody who moves sets it off without a box, too, so that alone proves nothing.
**Light's bar, before any run:** of those found with 1 kept, 9 of 10 are found with 100.

**Read, 30 Dec, 18:51:** 261 of 262, passed.

| kept | 1 | 10 | 40 | 100 |
|---|---:|---:|---:|---:|
| box, upper corner, of 100 | 89 | 97 | 99 | 99 |
| box, desk at the side | 93 | 94 | 95 | 98 |
| box, middle low down, where the hands are | 80 | 84 | 84 | 84 |
| no box, called a change | 51 | 20 | 17 | 14 |

By its own way, keeping only what was another, it called 117 of the first 1,000 another.
*It can't show* a day: a hundred out of 100 s are less varied. Nor a thing in the colours of what moves there: the box is red."""
import argparse
import collections
import io
import json
import pathlib
import sys
import time
import urllib.parse
import urllib.request

import different_spot_stream as stream

KEPT = (1, 10, 40, 100)
WIDE, BOX = 800, 48
PLACES = {"box, upper corner": (0.70, 0.12), "box, desk at the side": (0.12, 0.80), "box, middle low down": (0.47, 0.80)}
FROM, AFTER, EVERY, LATER = 12, 102, 3, 10
FILMS = (
    "WIKITONGUES-_Gerard_speaking_Bildts.webm",
    "WIKITONGUES-_Hanbid_speaking_Korean.webm",
    "WIKITONGUES-_Jacopo_speaking_Lombard.webm",
    "WIKITONGUES-_John_speaking_Armenian.webm",
    "WIKITONGUES-_Martin_speaking_Twents.webm",
    "WIKITONGUES-_Matteo_speaking_Lombard.webm",
    "Dr_Luv_speaking_English_(Wikitongues_and_AfroCrowd).webm",
    "WIKITONGUES-Temwa_Speaking_Tumbuka_-_free_to_use_file_under_Wikipedia_policies.webm",
    "WIKITONGUES-_Karl_speaking_Filipino.webm",
    "WIKITONGUES-_Donyashel_speaking_Khoibu.webm",
)


def fetch(folder):
    """The small version of each film, by Commons' own list of them."""
    folder.mkdir(exist_ok=True)

    def get(url):
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "lamp-count/1"}), timeout=120) as answer:
            return answer.read(80_000_000)      # one is longer than that; its first minutes are enough
    for n, title in enumerate(FILMS):
        if (folder / f"{n}.film").exists():
            continue
        about = json.loads(get("https://commons.wikimedia.org/w/api.php?action=query&format=json&prop=videoinfo&viprop=derivatives&titles=" + urllib.parse.quote("File:" + title)))
        some = next(iter(about["query"]["pages"].values()))["videoinfo"][0]["derivatives"]
        small = min((one for one in some if one.get("height") and 340 <= min(one["height"], one["width"]) <= 500), key=lambda one: one.get("bandwidth", 9e9))
        (folder / f"{n}.film").write_bytes(get(small["src"]))
        time.sleep(20)       # Commons turns away whoever asks faster


def seconds(film):
    """One picture a second, 800 wide, from the twelfth second on."""
    import av
    want, out = FROM, []
    with av.open(str(film)) as opened:
        for frame in opened.decode(video=0):
            if frame.time is not None and frame.time >= want:
                picture = frame.to_image().convert("RGB")
                out.append(picture.resize((WIDE, round(WIDE * picture.height / picture.width))))
                want += 1
                if len(out) == AFTER + EVERY * LATER:
                    return out
    sys.exit(f"{film}: only {len(out)} seconds")


def small(picture):
    """As the lamp's look has it: a JPEG 320 across."""
    from PIL import Image
    kept = io.BytesIO()
    picture.resize((320, round(320 * picture.height / picture.width)), Image.BOX).save(kept, "JPEG", quality=80)
    return kept.getvalue()


def boxed(picture, at):
    from PIL import ImageDraw
    out = picture.copy()
    draw, x, y = ImageDraw.Draw(out), round(at[0] * WIDE), round(at[1] * picture.height)
    draw.rectangle((x, y, x + BOX, y + BOX), fill=(176, 30, 34))
    draw.rectangle((x + 16, y, x + 24, y + BOX), fill=(240, 220, 190))
    return out, (x, y)


def touches(place, corner, high):
    """Whether that place of 16 by 16 touches the box."""
    row, column = place[0] * high / stream.GRID, place[1] * WIDE / stream.GRID
    return column < corner[0] + BOX and column + WIDE / stream.GRID > corner[0] and row < corner[1] + BOX and row + high / stream.GRID > corner[1]


def spread(rows, count):
    """So many of them, evenly, and always the last."""
    return [rows[len(rows) - 1 - round(n * (len(rows) - 1) / max(1, count - 1))] for n in range(count)]


def found(said, corner, high):
    return bool(said["another"]) and (corner is None or any(touches(place, corner, high) for place in said["places"]))


def told(kept, now):
    known = stream.Known(len(kept) + 1)
    known.rows, known.used = list(kept), [0] * len(kept)
    return known.told(now)


def run(folder):
    fetch(folder)
    read, hits, another = stream.encoder(), collections.defaultdict(list), 0
    for n in range(len(FILMS)):
        pictures = seconds(folder / f"{n}.film")
        rows = [read(small(one)) for one in pictures[:max(KEPT)]]
        for picture in pictures[AFTER::EVERY]:
            shown = {"no box, called a change": (picture, None), **{name: boxed(picture, at) for name, at in PLACES.items()}}
            for name, (one, corner) in shown.items():
                now = read(small(one))
                for count in KEPT:
                    hits[name, count].append(found(told(spread(rows, count), now), corner, picture.height))
        own = stream.Known(len(rows))
        another += sum(own.told(one)["another"] for one in rows)
        print(f"film {n + 1} of {len(FILMS)}", file=sys.stderr, flush=True)
    print("| | " + " | ".join(f"{count} kept" for count in KEPT) + " | of those with 1, still with 100 |\n|---|" + "---:|" * (len(KEPT) + 1))
    for name in (*PLACES, "no box, called a change"):
        first, last = hits[name, KEPT[0]], hits[name, KEPT[-1]]
        print(f"| {name} | " + " | ".join(f"{sum(hits[name, count])} of {len(first)}" for count in KEPT) + f" | {sum(a and b for a, b in zip(first, last))} of {sum(first)} |")
    print(f"\nBy its own way of keeping: {another} of the first {max(KEPT) * len(FILMS)} called another.")


def test():
    assert spread(list(range(100)), 1) == [99] and spread(list(range(100)), 100) == list(range(99, -1, -1)) and spread(list(range(100)), 10)[-1] == 0 and len(set(spread(list(range(100)), 40))) == 40
    corner = round(0.12 * WIDE), round(0.80 * 450)
    assert touches((13, 2), corner, 450) and not touches((13, 5), corner, 450) and not touches((2, 2), corner, 450)
    here, there = [13, 2, 0.9], [2, 9, 0.9]
    assert found({"another": 1, "places": [there, here]}, corner, 450) and not found({"another": 1, "places": [there]}, corner, 450) and not found({"another": 0, "places": [here]}, corner, 450)
    assert found({"another": 1, "places": [there]}, None, 450) and len(set(FILMS)) == 10
    try:
        import torch
    except ImportError:
        return print("ok, but for what needs torch")
    room = torch.nn.functional.normalize(torch.randn(256, 32, generator=torch.Generator().manual_seed(1)), dim=-1)
    other, kept = room.clone(), [room, room]
    other[100:104] *= -1
    assert told(kept, room)["another"] == 0 and told(kept, other)["another"] and len(kept) == 2
    return print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--films", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.films:
        sys.exit("--films says where the films lie, or go")
    import torch
    torch.set_num_threads(1)
    return run(given.films)


if __name__ == "__main__":
    main()
