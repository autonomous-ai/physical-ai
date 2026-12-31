#!/usr/bin/env python3
"""When was the room empty, by what the room itself says? (The PM on #13331, 31 December: an hour without a voice, a step or a door is empty.) For counts whose bar is "with nobody there".

    empty_stretches.py OUT.json [--least MINUTES] BUS...      one lamp's `ears/classes`, `hearing/line`, `humans/faces/tracked`, `controls/touch`, plain, .gz or .xz
    empty_stretches.py --both OUT.json ONE.json OTHER.json    where two lamps in one room both say so
    empty_stretches.py --test

A sign of somebody: speech, laughter, steps or a door by the sound model at 0.5 and more while the lamp itself doesn't speak · a line with words, if the sound model heard speech within BESIDE of it · a face the eyes are sure of · a hand on the lamp. Where the ears said nothing for 5 s nobody knows, so that breaks a stretch as well.
*A line alone counts for nobody:* in the night of 31 December, in the hour from 5:00 that was known to be empty, the reader of lines wrote words three times over half a second in which nobody spoke (tests-9674). Who speaks so softly that only that reader hears them is missed by it.
**No sign for an hour is no proof:** somebody can sit there and read. Whom the lamp's own look sees is left out here on purpose, as that's what such a stretch is to judge.
OUT.json has the stretches by the wall's clock, in ms: it stays beside the record. Printed are lengths and what broke them, no clock times: prints are public.
"""
import argparse, bisect, collections, json, sys

import a_loudspeakers_line as bus

TOPICS = ("ears/classes", "hearing/line", "humans/faces/tracked", "controls/touch")
HEARS, SURE, BESIDE = 5_000, 0.5, 3_000  # ms: `ears/classes` comes every half a second; a line is told once its words are read


def signs(rows):
    """(when in ms, what), and (when, None) where the ears heard and nobody was there. `rows` by their time."""
    rows = list(rows)
    spoken = [at for at, topic, body in rows if topic == "ears/classes" and body.get("status") == "scored" and body.get("own_voice") != "present" and body["scores"].get("speech", 0) >= SURE]
    for at, topic, body in rows:
        if topic == "ears/classes":
            if body.get("status") != "scored":
                continue
            loud = [what for what in ("speech", "laughter", "footsteps", "door") if body["scores"].get(what, 0) >= SURE] if body.get("own_voice") != "present" else []
            yield at, {"speech": "a voice", "laughter": "a voice", "footsteps": "steps", "door": "a door"}[loud[0]] if loud else None
        elif topic == "hearing/line" and body.get("words") and body.get("sound"):
            near = bisect.bisect_left(spoken, at - BESIDE)
            if near == len(spoken) or spoken[near] > at + BESIDE:
                continue
            yield at, "a voice"
        elif topic == "humans/faces/tracked" and any(one["confidence"] >= 0.7 or one["ymax"] - one["ymin"] >= 0.10 for one in body.get("faces") or []):
            yield at, "a face"
        elif topic == "controls/touch":
            yield at, "a hand"


def stretches(found, least):
    out, broke, began, heard = [], collections.Counter(), None, None

    def over(until, why):
        if began is not None and until - began >= least:
            out.append([began, until])
            broke[why] += 1

    for at, what in found:
        if what is None:
            if heard is not None and at - heard > HEARS:
                over(heard, "the ears said nothing")
                began = None
            began, heard = at if began is None else began, at
        else:
            over(at, what)
            began = None
    if heard is not None:
        over(heard, "the record ends")
    return out, broke


def both(one, other, least):
    met = [[max(a[0], b[0]), min(a[1], b[1])] for a in one for b in other]
    return sorted(part for part in met if part[1] - part[0] >= least)


def show(found, broke=None):
    minutes = [round((until - began) / 60_000) for began, until in found]
    lines = [f"stretches with nobody by the room: {len(found)}, {sum(minutes) / 60:.1f} hours; each in minutes: {' · '.join(map(str, minutes)) or '–'}"]
    return "\n".join(lines + ([f"broken by: {' · '.join(f'{what} {many}' for what, many in broke.most_common())}"] if broke else []))


def read(paths):
    import json as j, base64
    for path in paths:
        with (bus.gzip.open if path.endswith(".gz") else bus.lzma.open if path.endswith(".xz") else open)(path, "rt", errors="replace") as lines:
            for line in lines:
                if not any(f'"{topic}"' in line[:600] or f'"{topic}"' in line[-300:] for topic in TOPICS):
                    continue
                try:
                    row = j.loads(line)
                except ValueError:
                    continue
                if "payload_b64" in row and row["header"]["topic"] in TOPICS:
                    yield row["header"]["at_unix_ms"], row["header"]["topic"], j.loads(base64.b64decode(row["payload_b64"]))


def test():
    m = 60_000
    ears = lambda at, own="clear", **scores: (at, "ears/classes", {"status": "scored", "own_voice": own, "scores": {"speech": 0.1, **scores}})
    rows = [ears(at) for at in range(0, 300 * m, 1000)]
    rows += [ears(70 * m + 500, footsteps=0.8), ears(75 * m + 500, own="present", speech=0.9), (150 * m + 500, "humans/faces/tracked", {"faces": [{"confidence": 0.3, "ymin": 0.1, "ymax": 0.15}]}),
             (200 * m + 500, "humans/faces/tracked", {"faces": [{"confidence": 0.9, "ymin": 0.1, "ymax": 0.15}]}), (230 * m, "hearing/line", {"words": None, "sound": {}}), (240 * m, "hearing/line", {"words": "made up", "sound": {}})]
    rows = [row for row in rows if not 270 * m < row[0] < 271 * m]
    found, broke = stretches(signs(sorted(rows, key=lambda row: row[0])), 60 * m)
    assert [(round(began / m), round(until / m)) for began, until in found] == [(0, 70), (70, 200), (200, 270)], found
    assert dict(broke) == {"steps": 1, "a face": 1, "the ears said nothing": 1}, broke
    assert show(found, broke).startswith("stretches with nobody by the room: 3, 4.5 hours; each in minutes: 70 · 130 · 70")
    # With speech beside it a line is somebody, though the speech itself says so already, and a little before it.
    soft = [ears(at) for at in range(0, 130 * m, 1000)] + [ears(65 * m + 500, speech=0.6), (65 * m + 2_000, "hearing/line", {"words": "Hello", "sound": {}})]
    assert [round(until / m) for _, until in stretches(signs(sorted(soft, key=lambda row: row[0])), 60 * m)[0]] == [65, 130]
    assert both([[0, 100 * m]], [[30 * m, 95 * m], [96 * m, 200 * m]], 60 * m) == [[30 * m, 95 * m]]
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    parser.add_argument("--least", type=float, default=60)
    parser.add_argument("--both", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if len(args.files) < 2 or args.both and len(args.files) != 3:
        parser.error("OUT.json and what to read, please")
    out, *paths = args.files
    if not out.endswith(".json"):
        parser.error("OUT.json comes first")
    if args.both:
        found, broke = both(*(json.load(open(path)) for path in paths), args.least * 60_000), None
    else:
        rows = sorted(read(paths), key=lambda row: row[0])
        if not any(topic == "ears/classes" for _, topic, _ in rows):
            sys.exit("NOTHING READ: no ears/classes")
        found, broke = stretches(signs(rows), args.least * 60_000)
    with open(out, "w") as file:
        json.dump(found, file)
    print(show(found, broke))


if __name__ == "__main__":
    main()
