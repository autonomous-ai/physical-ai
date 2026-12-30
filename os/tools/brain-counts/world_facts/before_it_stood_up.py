#!/usr/bin/env python3
"""The eyes say that somebody stood up, `room/stood_up`, and they sit there again a moment later. Did the lamp's own head do it?

    before_it_stood_up.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    before_it_stood_up.py --test

The judge (`standing()` in `os/crates/eyes/src/activity.rs`) holds a face's first look of its last WITHIN seconds against its last one: risen by half its height, or 0.6 as tall. It isn't told where the
head pointed. So for each, by its number: how far the head turned between those two looks, how far the face rose in its own heights, **how far it would have risen by the head alone had the person sat
still**, how tall it was at last against the first, whether it was cut by the picture's edge, and after how long a near face was there again. The judge's own bar is the only one here.
And beside it every other time that a near face was lost for WITHIN seconds and no word came: without that nobody can say whether the head moves more before a wrong word than before any loss.
Reads `room/stood_up`, `humans/faces/tracked`, `body/joint_states`. Numbers alone, no clock times: prints are public.
Its last line is a test of itself: at the other losses with the head turned, a face that sits still goes the way the head sends it, so most of them have to go that way. *The first print of this had them the wrong way round.*
"""
import argparse, base64, bisect, datetime, glob, gzip, heapq, json, math, re, sys

from looked_there import ICT, LASTS, NEAR, joints, middle, turn, turned_to

TOPICS = ("room/stood_up", "humans/faces/tracked", "body/joint_states")
WITHIN = 2_000  # ms: `STOOD_WITHIN_US` and `STOOD_GONE_US`
RISE, AWAY = 0.5, 0.6  # `STOOD_RISE`, `STOOD_AWAY`
SAID = 5_000  # ms: the word comes at the first look 2 s behind the loss
EDGE = 0.01


def lines(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as rows:
        try:
            for row in rows:
                if not any(f'"{topic}"' in row[:600] or f'"{topic}"' in row[-300:] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(row)
                except ValueError:
                    continue
                if "header" in one and "payload_b64" in one:
                    topic, at, body = one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                elif "b" in one and "at" in one:
                    topic, at, body = one["t"], one["at"], one["b"]
                else:
                    continue
                if topic in TOPICS:
                    yield at, topic, body
        except EOFError:
            pass


def before(looks, k, aims):
    """What the judge had before it as the face of `looks[k]` was lost, and what the head did meanwhile."""
    lost, (left, top, right, bottom) = looks[k][0], max(looks[k][1], key=lambda box: box[3] - box[1])
    x, y, tall = (left + right) / 2, (top + bottom) / 2, bottom - top
    cut = min(left, top, 1 - right, 1 - bottom) <= EDGE
    first = (lost, x, y, tall)
    # Back along the same face, the nearest in each look, as nobody else's may be taken for it.
    for at, boxes in reversed(looks[max(0, k - 200):k]):
        if at < lost - WITHIN:
            break
        a, b, c, d = min(boxes, key=lambda box: math.hypot((box[0] + box[2]) / 2 - first[1], (box[1] + box[3]) / 2 - first[2]))
        first = (at, (a + c) / 2, (b + d) / 2, d - b)
    times = [aim[0] for aim in aims]
    one, two = (aims[at] if at >= 0 else None for at in (bisect.bisect_right(times, when) - 1 for when in (first[0], lost)))
    known = one and two and first[0] - one[0] <= LASTS and lost - two[0] <= LASTS
    there = turned_to(first[1], first[2], one[1:], two[1:]) if known else None
    return {
        "looked": (lost - first[0]) / 1000,
        "head": math.hypot(two[1] - one[1], two[2] - one[2]) if known else None,
        "rose": (first[2] - y) / first[3],
        "by_head": (first[2] - there[1]) / first[3] if there else None,
        "as_tall": tall / first[3],
        "cut": cut,
    }


def count(rows, start, end):
    ups, looks, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == TOPICS[0] and at >= start:
            ups.append(at)
        elif topic == TOPICS[1]:
            near = [(one["xmin"], one["ymin"], one["xmax"], one["ymax"]) for one in body.get("faces") or [] if one["ymax"] - one["ymin"] >= NEAR]
            if near:
                looks.append((at, near))
        elif topic == TOPICS[2]:
            turn(aims, at, body)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    out = ["| stood up | s looked at | the head turned, degrees | the face rose, of its height | **by the head alone** | as tall as at first | cut by the edge | a near face again, s on |", "|---|---:|---:|---:|---:|---:|---|---:|"]
    of_a_word, word = set(), lambda value, form: "–" if value is None else format(value, form)
    head_did = known = 0
    mine = []
    times = [at for at, _ in looks]
    for number, at in enumerate(ups, 1):
        # The last look before a gap of WITHIN, as the word needs one.
        k = bisect.bisect_right(times, at) - 1
        while k > 0 and at - times[k] < WITHIN:
            k -= 1
        if k < 0 or at - times[k] > SAID:
            out.append(f"| no. {number} | no near face in the {SAID // 1000} s before | – | – | – | – | – | – |")
            continue
        of_a_word.add(k)
        had = before(looks, k, aims)
        again = next(((when - times[k]) / 1000 for when in times[k + 1:k + 2]), None)
        if had["by_head"] is not None:
            mine.append(had)
            known, head_did = known + 1, head_did + (had["by_head"] >= RISE)
        out.append(f"| no. {number} | {had['looked']:.1f} | {word(had['head'], '.0f')} | {had['rose']:.2f} | {word(had['by_head'], '.2f')} | {had['as_tall']:.2f} | {'yes' if had['cut'] else 'no'} | {word(again, '.0f')} |")
    others = [before(looks, k, aims) for k in range(len(looks)) if looks[k][0] >= start and k not in of_a_word and (looks[k + 1][0] if k + 1 < len(looks) else end) - looks[k][0] >= WITHIN]
    said = [had for had in others if had["by_head"] is not None]
    clear = [had for had in said if abs(had["by_head"]) >= 0.1]
    turned = middle([had["head"] for had in said])
    out += ["", f"By the head alone the face would have risen by {RISE} of its height or more at **{head_did} of {known}** of these",
            f"and at {sum(had['by_head'] >= RISE for had in said)} of {len(said)} other losses of a near face, without the word; there the head had turned {word(turned, '.0f')} degrees in the middle",
            f"Without the head's part, by the judge's own two bars: {sum(had['rose'] - had['by_head'] >= RISE or had['as_tall'] <= AWAY for had in mine)} of {known} would still be told as stood up, {sum(had['rose'] - had['by_head'] >= RISE for had in mine)} of them as risen",
            f"No aim known: {len(ups) - known} of these, {len(others) - len(said)} of the others",
            f"The test of the sign: the other losses where the head alone makes a tenth of a height or more, {len(clear)}; the face went the same way at {sum(had['rose'] * had['by_head'] > 0 for had in clear)} of them, and at {sum(had['rose'] * had['by_head'] > 0 for had in mine)} of these {known}"]
    return "\n".join(out)


def test():
    t0 = 1_798_600_000_000
    look = lambda s, y, tall=0.2: (t0 + int(s * 1000), TOPICS[1], {"faces": [{"xmin": 0.4, "xmax": 0.55, "ymin": y - tall / 2, "ymax": y + tall / 2}]})
    aim = lambda s, pitch: (t0 + int(s * 1000), TOPICS[2], joints(0, pitch))
    up = lambda s: (t0 + int(s * 1000), TOPICS[0], {"sitting_s": 90})
    tenths = lambda start, end: [n / 10 for n in range(start * 10, end * 10)]
    # One: the head sinks by 20 degrees in a second and they sit still. Two: they rise, and the head rests. Three: lost, and no word.
    rows = [look(s, 0.5) for s in tenths(0, 9)] + [aim(s, 0) for s in range(0, 9)]
    rows += [aim(9 + n / 10, -2 * n) for n in range(11)] + [look(9 + n / 10, turned_to(0.475, 0.5, (0, 0), (0, -2 * n))[1]) for n in range(10)] + [up(12.5)]
    rows += [aim(s, -20) for s in range(11, 60)] + [look(s, 0.6) for s in tenths(15, 29)] + [look(29 + n / 10, 0.6 - 0.02 * n) for n in range(10)] + [up(32.5)]
    rows += [look(s, 0.6) for s in tenths(40, 45)] + [look(s, 0.6) for s in tenths(50, 60)]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 60_000)
    first, second = (line.split(" | ") for line in told.splitlines()[2:4])
    assert float(first[2]) == 18 and first[3] == first[4] and float(first[4]) >= RISE, told
    assert second[2] == "0" and float(second[3]) == 0.9 and float(second[4]) == 0, told
    assert "**1 of 2**" in told and "at 0 of 1 other" in told, told
    # A word with nobody near before it, and a head of which nothing is known.
    assert "no near face" in count([up(30)], t0, t0 + 60_000)
    told = count([row for row in sorted(rows, key=lambda row: row[0]) if row[1] != TOPICS[2]], t0, t0 + 60_000)
    assert "**0 of 0**" in told and "No aim known: 2 of these, 1 of the others" in told, told
    assert not re.search(r"\d\d:\d\d", told)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    print(count(heapq.merge(*map(lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
