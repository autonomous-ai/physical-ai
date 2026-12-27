#!/usr/bin/env python3
"""Why were the eyes of most faces never read? (#13006: 1,915 of 24,708 faces on 24 December.) On recordings, by what the code asks for.

`looking` is said of the largest face alone, once two gazes were read within a second (`eyes/src/gaze.rs`, `Votes`). Each unread one is put to the first
of these that explains it:
  hot, warm   `pai-npu` allows one crop each second warm and each 4 s hot, so two within a second never come
  seldom      fewer than three looks with a face within the last second and a bit: two gazes need three looks
  small       its box is narrower than SMALL of the picture: about 12 px between the eyes, under which none is read
  else        none of them: a crop that wasn't answered, one offered too late, a face turned aside, a new face
And of those read: how the head stood, by whether the eyes were read as at the lamp.

  eyes_read.py RECORDING [RECORDING ...]   a `rec.jsonl`, or a folder of `pai-bus record`. It only reads, and prints counts: no word, no id.
  eyes_read.py test                        made looks
"""
import base64
import collections
import json
import pathlib
import statistics
import sys

S = 1_000_000
FACES, HEAT = "humans/faces/tracked", "board/heat"
# Twenty free photos: a box is 2.1 to 2.5 times as wide as its eyes are apart in a face turned to the camera. 12 px of 320, times 2.2.
SMALL = 12 * 2.2 / 320
WHY = ("hot", "warm", "seldom", "small", "else")


def messages(path):
    path = pathlib.Path(path)
    for file in sorted(path.rglob("*.jsonl")) if path.is_dir() else [path]:
        with file.open() as rows:
            for row in rows:
                if FACES not in row and HEAT not in row:
                    continue
                try:
                    row = json.loads(row)
                    head = row["header"]
                    if head["topic"] in (FACES, HEAT):
                        yield head["at_us"], head["topic"], json.loads(base64.b64decode(row["payload_b64"]))
                except (ValueError, KeyError, TypeError):
                    continue


def count(rows):
    table, heat, looks = collections.Counter(), None, collections.deque()
    widths, heads = [], collections.defaultdict(list)
    for at, topic, said in sorted(rows, key=lambda one: one[0]):
        if topic == HEAT:
            heat = (at, said.get("level"))
            table["heat", heat[1]] += 1
            continue
        faces = said.get("faces") or []
        table["faces"] += len(faces)
        if not faces:
            continue
        looks.append(at)
        while at - looks[0] > 1.25 * S:
            looks.popleft()
        face = max(faces, key=lambda one: one["ymax"] - one["ymin"])
        table["largest"] += 1
        wide = face["xmax"] - face["xmin"]
        widths.append(wide)
        if face.get("looking") is not None:
            table["read"] += 1
            where = "at the lamp" if face["looking"] else "elsewhere"
            heads[where].append((face.get("facing"), face.get("yaw"), face.get("pitch")))
            table["read", "small" if wide < SMALL else "large"] += 1
            continue
        level = heat[1] if heat and at - heat[0] <= 15 * S else None
        why = level if level in ("hot", "warm") else "seldom" if len(looks) < 3 else "small" if wide < SMALL else "else"
        table["unread", why] += 1
        table["alone", "small"] += wide < SMALL
        table["alone", "seldom"] += len(looks) < 3
    return table, widths, heads


def told(table, widths, heads):
    largest = table["largest"] or 1
    print(f"faces {table['faces']}, the largest of a look {table['largest']}, of these read {table['read']}")
    print("| why the largest one's eyes weren't read | looks | share |\n|---|---:|---:|")
    for why in WHY:
        print(f"| {why} | {table['unread', why]} | {table['unread', why] / largest:.0%} |")
    print(f"by itself, whatever else held: small {table['alone', 'small']}, seldom {table['alone', 'seldom']}")
    print("heat reports: " + (", ".join(f"{level} {table['heat', level]}" for level in ("ok", "warm", "hot")) if any(k[0] == "heat" for k in table if isinstance(k, tuple)) else "none in the recording"))
    if widths:
        cuts = statistics.quantiles(widths, n=10) if len(widths) > 1 else widths * 9
        print("the largest box's width, share of the picture (tenth, quarter by eye, half, nine tenths): " + ", ".join(f"{cuts[n]:.3f}" for n in (0, 2, 4, 8)) + f"; the bound is {SMALL:.3f}")
    print("| eyes read as | looks | head called facing | middle head yaw | middle head pitch |\n|---|---:|---:|---:|---:|")
    for where in ("at the lamp", "elsewhere"):
        rows = heads[where]
        middle = lambda n: (lambda some: f"{statistics.median(some):.0f}" if some else "-")([row[n] for row in rows if row[n] is not None])
        print(f"| {where} | {len(rows)} | {sum(bool(row[0]) for row in rows)} | {middle(1)} | {middle(2)} |")


def test():
    def look(at, wide=0.2, **more):
        return at, FACES, {"faces": [{"xmin": 0.1, "xmax": 0.1 + wide, "ymin": 0.1, "ymax": 0.4, "facing": True, **more}]}
    quarter = S // 4
    rows = [(0, HEAT, {"level": "ok"})] + [look(n * quarter) for n in range(1, 5)] + [look(5 * quarter, looking=True, yaw=3.0)]
    rows += [look(n * quarter, 0.05) for n in range(6, 9)] + [(10 * S, HEAT, {"level": "warm"})] + [look(10 * S + n * quarter) for n in range(1, 4)]
    table, *_ = count(rows)
    got = {why: table["unread", why] for why in WHY}
    assert got == {"hot": 0, "warm": 3, "seldom": 2, "small": 3, "else": 2} and table["read"] == 1, got
    print("the made looks: right")


if __name__ == "__main__":
    if sys.argv[1:] == ["test"]:
        test()
    elif len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        print(__doc__)
    else:
        told(*count(row for path in sys.argv[1:] for row in messages(path)))
