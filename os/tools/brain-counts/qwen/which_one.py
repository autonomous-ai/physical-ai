#!/usr/bin/env python3
"""With each thought the lamp asks where the thing is that its eyes are on: some words and the newest picture (`find.rs`, `where.md`). Once the head has turned, "the small white object" can be another white thing. Does it know which one was meant if it's shown where that was?

    URL=… KEY=… python3 -B which_one.py [--rounds 1]     # ten free photos, four cases, two ways: 80 calls, two minutes or so, on a Mac (`sips`)
    python3 -B which_one.py --dry FOLDER     # fetches the photos and writes the pictures there, asks nobody
    python3 -B which_one.py --test

Each photo of a room (`see-count`, by checksum) stands for the room; the lamp's picture is a window in it, 800 by 600, and a turn of the head moves the window to the right. A small white box is what it looked at; a white cup is the other white thing.
| case | what the picture of now shows | right |
|---|---|---|
| *turned* | the box, elsewhere in it | the box |
| *two* | the box and the cup | the box |
| *gone from view* | the cup alone, the box is out of the picture | null |
| *moved* | the head hasn't turned, the box lies elsewhere | the box |
`today`: the words and the picture of now. `shown`: before it a small picture of then, and the place it had there.
**Bars, before any run,** for `shown`: *gone from view* right in 9 of 10, *two* in 9 of 10, and in *turned* and *moved* together no more than one of 20 fewer than `today`. **If `today` misses neither *two* nor *gone from view* in more than 1 of 20, the question isn't the fault and nothing is built.**
**Read, 29 Dec 06:07,** right of 10, today and shown: *turned* 10, 9 · *two* **2, 9** · *gone from view* **0, 0**, nine times the cup each · *moved* 8, 8. So shown it knows which one, and never says that it isn't there: while the head has turned away from the thing the program doesn't ask (`First::is_out_of`).
*It can't show* the lamp's own camera, nor things that lie half hidden; both things are drawn."""
import argparse
import base64
import collections
import json
import os
import pathlib
import sys
import tempfile
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me"), str(HERE.parents[1] / "see-count")]
import pictures  # noqa: E402
import with_me  # noqa: E402

NAME = "the small white object"
TODAY = (with_me.LAMP / "thought/where.md").read_text(encoding="utf-8").strip()
SHOWN = ('Two pictures from one camera. In the first, taken earlier, THING was at {place}, each 0 to 1000 of the picture, from the top left. The second is of now, and the camera may have turned since, so there may be others like it. '
         'Where is that same one in the second picture? Answer only {{"x": .., "y": ..}}: its middle. If that one is not in the second picture answer {{"x": null, "y": null}}.')
WIDE, HIGH, TOP, TURN = 800, 600, 250, 480
FAR = 0.08      # of the picture's width: the box is as wide as that
# In the whole room of 1280 by 960: where the box stood then and stands now, whether the cup is there, how far the window went.
CASES = {"turned": ((640, 560), (640, 560), False, TURN), "two": ((640, 560), (640, 560), True, TURN), "gone from view": ((200, 560), (200, 560), True, TURN), "moved": ((250, 560), (560, 600), False, 0)}
CUP = (1060, 540)


def fill(rows, inside, corners, colour):
    (left, top), (right, bottom) = corners
    for y in range(max(top, 0), min(bottom, len(rows))):
        for x in range(max(left, 0), min(right, len(rows[0]) // 3)):
            if inside(x, y):
                rows[y][3 * x:3 * x + 3] = bytes(colour)


def box(rows, at):
    x, y = at
    fill(rows, lambda *_: True, ((x - 32, y - 20), (x + 32, y + 30)), (232, 234, 236))
    fill(rows, lambda *_: True, ((x - 35, y - 30), (x + 35, y - 18)), (250, 250, 250))
    fill(rows, lambda *_: True, ((x - 35, y - 18), (x + 35, y - 16)), (150, 152, 155))
    fill(rows, lambda *_: True, ((x + 24, y - 16), (x + 32, y + 30)), (196, 198, 200))


def cup(rows, at):
    x, y = at
    fill(rows, lambda a, b: 100 < (a - x - 28) ** 2 + (b - y) ** 2 < 260, ((x + 20, y - 18), (x + 48, y + 18)), (225, 226, 228))
    fill(rows, lambda a, b: abs(a - x) <= 26 - max(b - y, 0) // 5, ((x - 28, y - 28), (x + 28, y + 28)), (244, 245, 246))
    fill(rows, lambda a, b: ((a - x) / 26) ** 2 + ((b - y + 28) / 7) ** 2 <= 1, ((x - 28, y - 36), (x + 28, y - 20)), (120, 110, 105))


def window(rows, left):
    return [bytes(row[3 * left:3 * (left + WIDE)]) for row in rows[TOP:TOP + HIGH]]


def seen(at, left):
    x, y = (at[0] - left) / WIDE, (at[1] - TOP) / HIGH
    return (x, y) if 0.03 < x < 0.97 and 0 < y < 1 else None


def jpeg(rows, longest, folder, name):
    plain, ready = folder / f"{name}.bmp", folder / f"{name}.jpg"
    small = [bytes(row) for row in pictures._shrunk(len(rows[0]) // 3, len(rows), rows, {"at": (0.5, 0.5), "share": 1.0}, longest)] if longest < WIDE else rows
    pictures._write_bmp(plain, small)
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", pictures.QUALITY, plain, "--out", ready)
    plain.unlink()
    return base64.b64encode(ready.read_bytes()).decode()


def made(room, folder, name):
    """Of each case: the picture of then, small, the place in it, the picture of now, and where the box is in it."""
    out = {}
    for case, (then, now, other, turn) in CASES.items():
        before, after = [bytearray(row) for row in room], [bytearray(row) for row in room]
        box(before, then)
        box(after, now)
        if other:
            cup(before, CUP)
            cup(after, CUP)
        tag = f"{name}-{case.replace(' ', '-')}"
        out[case] = (jpeg(window(before, 0), 320, folder, tag + "-then"), seen(then, 0), jpeg(window(after, turn), WIDE, folder, tag + "-now"), seen(now, turn))
    return out


def asked(way, one):
    old, place, new, _ = one
    url = lambda data: {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + data}}
    if way == "today":
        return [{"role": "user", "content": [{"type": "text", "text": TODAY.replace("THING", NAME)}, url(new)]}]
    text = SHOWN.format(place=json.dumps({"x": round(1000 * place[0]), "y": round(1000 * place[1])})).replace("THING", NAME)
    return [{"role": "user", "content": [{"type": "text", "text": text}, url(old), url(new)]}]


def read(answer):
    """The place, None for not in it, "?" for no answer to it."""
    try:
        found = json.loads(answer[answer.index("{"):answer.rindex("}") + 1])
        return None if found["x"] is None or found["y"] is None else (float(found["x"]) / 1000, float(found["y"]) / 1000)
    except (ValueError, KeyError, TypeError):
        return "?"


def right(got, want):
    return got is None if want is None else isinstance(got, tuple) and abs(got[0] - want[0]) <= FAR and abs(got[1] - want[1]) <= FAR * WIDE / HIGH


def tell(sums, took):
    print("| case | today | shown where it was |\n|---|---:|---:|")
    for case in CASES:
        if sums["today", case, "of"]:
            print(f"| {case} | " + " | ".join(f"{sums[way, case, 'right']} of {sums[way, case, 'of']}" + (f", {sums[way, case, 'cup']} the cup" if sums[way, case, "cup"] else "") for way in ("today", "shown")) + " |")
    print(" · ".join(f"{way}: {sorted(took[way])[len(took[way]) // 2]:.2f} s in the middle" for way in took))
    return sums


def run(all_of, rounds, ask=with_me.call):
    sums, took, late = collections.Counter(), collections.defaultdict(list), 0
    for turn in range(rounds):
        for n, (name, cases) in enumerate(all_of.items()):
            for case, one in cases.items():
                for way in ("today", "shown") if (n + turn) % 2 else ("shown", "today"):
                    began = time.monotonic()
                    try:
                        got = read(ask(asked(way, one), None))
                        late = 0
                    except (OSError, ValueError, KeyError) as why:
                        late += 1
                        print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                        if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                            return tell(sums, took)
                        time.sleep(20)
                        continue
                    took[way].append(time.monotonic() - began)
                    sums[way, case, "of"] += 1
                    sums[way, case, "right"] += right(got, one[3])
                    there = seen(CUP, CASES[case][3]) if CASES[case][2] else None
                    sums[way, case, "cup"] += there is not None and right(got, there)
                    if not right(got, one[3]):
                        print(f"{name} · {case} · {way}: {got} for {one[3]}", flush=True)
    return tell(sums, took)


def test():
    room = [bytearray(b"\x40\x50\x60" * 1280) for _ in range(960)]
    with tempfile.TemporaryDirectory() as folder:
        cases = made(room, pathlib.Path(folder), "x")
    assert cases["gone from view"][3] is None and abs(cases["turned"][3][0] - 0.2) < 1e-9 and cases["moved"][1] != cases["moved"][3]
    assert "THING" not in asked("shown", cases["two"])[0]["content"][0]["text"] and len(asked("shown", cases["two"])[0]["content"]) == 3
    assert read('```{"x": null, "y": null}```') is None and read("no") == "?" and read('{"x": 200, "y": 517}') == (0.2, 0.517)
    sums = run({"x": cases}, 1, lambda messages, _: '{"x": 725, "y": 483}' if len(messages[0]["content"]) == 2 else '{"x": 200, "y": 517}')
    assert (sums["today", "gone from view", "cup"], sums["shown", "two", "right"], sums["shown", "gone from view", "right"]) == (1, 1, 0), sums
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--dry")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    folder = pathlib.Path(given.dry or tempfile.mkdtemp(prefix="which-one-"))
    folder.mkdir(exist_ok=True)
    photos = [one for one in json.loads((HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "where"][:10]
    all_of = {}
    for one in photos:
        source, plain = pictures.fetched(one["picture"], folder), folder / "room.bmp"
        pictures._sips("-s", "format", "bmp", source, "--out", plain)
        room = pictures._shrunk(*pictures._read_bmp(plain), one["cut"], 1280)
        plain.unlink()
        all_of[one["id"]] = made(room, folder, one["id"])
    print(f"{len(all_of)} rooms, {4 * len(all_of)} pairs", flush=True)
    if given.dry:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(all_of, given.rounds)


if __name__ == "__main__":
    main()
