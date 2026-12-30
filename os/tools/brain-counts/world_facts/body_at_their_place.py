#!/usr/bin/env python3
"""The world says that everybody has left, for want of a face for 80 seconds, and the eyes had a body in view meanwhile. Did it stand where they had sat, or somewhere else?

    body_at_their_place.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    body_at_their_place.py --test

`who_sat_there.py` asked how wide the body was, and that parts nobody from somebody turned aside. This asks where its head was. The box of the last near face is turned by the arm's pose and the lens to
where it would be in each look (`looked_there.turned_to`); a body is at their place if the middle of its head, by nose, eyes and ears, is in that box with a face's size more on each side. For each `left`:
from the last sign until it was told, and from there until the next came; and beside it how often a body was at the *mirrored* place, across the picture, *to say what chance gives.*
Whether they had gone no script can say. Reads `humans/bodies/tracked`, `humans/faces/tracked`, `body/posture`, `world/events`. Numbers alone.
"""
import argparse, base64, bisect, datetime, glob, gzip, heapq, json, math, re, sys

from looked_there import ICT, LASTS, NEAR, middle, turned_to

TOPICS = ("humans/bodies/tracked", "humans/faces/tracked", "body/posture", "world/events")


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


def head(body):
    points = body["keypoints"][:5]
    sure = sum(point["score"] for point in points)
    return tuple(sum(point[name] * point["score"] for point in points) / sure for name in "xy") if sure > 0 else None


def stretch(looks, aims, face, was, start, end):
    """Looks for a body in which their place was in the picture, a body in 100 of them, one at their place, one at the mirrored one, and how far off the nearest was in the middle, in shares of the picture."""
    whens = [aim[0] for aim in aims]
    n = found = there = across = 0
    off = []
    for at, bodies in looks:
        if not start <= at < end:
            continue
        k = bisect.bisect_right(whens, at) - 1
        if k < 0 or at - whens[k] > LASTS:
            continue
        spot = turned_to((face[0] + face[2]) / 2, (face[1] + face[3]) / 2, was, aims[k][1:])
        if spot is None or not (0 <= spot[0] <= 1 and 0 <= spot[1] <= 1):
            continue
        n += 1
        heads = [one for one in map(head, bodies) if one]
        found += bool(heads)
        wide, tall = (face[2] - face[0]) * 1.5, (face[3] - face[1]) * 1.5
        at_it = lambda x: any(abs(one[0] - x) <= wide and abs(one[1] - spot[1]) <= tall for one in heads)
        there += at_it(spot[0])
        # Within a face of the middle the mirrored place is their own.
        across += abs(spot[0] - 0.5) > wide and at_it(1 - spot[0])
        off += [min(math.hypot(one[0] - spot[0], one[1] - spot[1]) for one in heads)] if heads else []
    share = lambda part: round(100 * part / n) if n else "–"
    return f"{n} | {share(found)} | **{share(there)}** | {share(across)} | " + (f"{middle(off):.2f}" if off else "–")


def count(rows, start, end, clocks=False):
    looks, faces, aims, ways, n = [], [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == TOPICS[0]:
            looks.append((at, body.get("bodies") or []))
        elif topic == TOPICS[1] and body.get("faces"):
            one = max(body["faces"], key=lambda face: face["ymax"] - face["ymin"])
            if one["ymax"] - one["ymin"] >= NEAR:
                faces.append((at, (one["xmin"], one["ymin"], one["xmax"], one["ymax"])))
        elif topic == TOPICS[2] and body.get("aim"):
            aims.append((at, math.degrees(body["aim"]["yaw_rad"]), math.degrees(body["aim"]["pitch_rad"])))
        elif topic == TOPICS[3] and body.get("kind") in ("left", "arrived"):
            ways.append((at, body["kind"], (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    # Prints are public: when somebody sat at a desk and when they left it stays beside the record. `--clock` is for whoever has that before them.
    lefts = [at - ago for at, kind, ago in ways if kind == "left" and at >= start]

    def clock(at):
        if clocks:
            return datetime.datetime.fromtimestamp(at / 1000, ICT).strftime("%H:%M:%S")
        since = [sign for sign in lefts if sign <= at]
        return f"no. {len(since)}" + (f" and {(at - since[-1]) / 1000:.0f} s" if at > since[-1] else "")
    last = lambda rows, at: rows[bisect.bisect_right([row[0] for row in rows], at) - 1] if rows and rows[0][0] <= at else None
    out = ["| last sign | the last near face, s before | | looks | a body in 100 | **at their place** | at the mirrored one | nearest off by |", "|---|---:|---|---:|---:|---:|---:|---:|"]
    for k, (at, kind, ago) in enumerate(ways):
        if kind != "left" or at < start:
            continue
        sign = at - ago
        face = last(faces, sign + 1_000)
        aim = last(aims, face[0]) if face else None
        if not aim or face[0] - aim[0] > LASTS:
            out.append(f"| {clock(sign)} | none, or nobody knows where the head pointed | | | | | | |")
            continue
        later = next((when for when, what, _ in ways[k + 1:] if what == "arrived"), end)
        out.append(f"| {clock(sign)} | {max(sign - face[0], 0) / 1000:.0f} | until told, {clock(at)} | {stretch(looks, aims, face[1], aim[1:], sign, at)} |")
        out.append(f"| | | until the next came, {clock(later)} | {stretch(looks, aims, face[1], aim[1:], at, later)} |")
    return "\n".join(out)


def test():
    t0 = 1_798_600_000_000
    body = lambda x, y=0.45: {"score": 0.4, "keypoints": [{"x": x, "y": y, "score": 0.4}] * 5 + [{"x": x, "y": y + 0.2, "score": 0.3}] * 12}
    x, y = turned_to(0.2, 0.45, (0, 0), (20, 0))
    assert x > 0.2 and abs(turned_to(0.2, 0.45, (3, 4), (3, 4))[0] - 0.2) < 1e-9 and turned_to(0.5, 0.5, (0, 0), (180, 0)) is None

    def told(where):
        rows = []
        for second in range(200):
            yaw = 20 if second >= 60 else 0
            rows.append((t0 + second * 1000, TOPICS[2], {"aim": {"yaw_rad": math.radians(yaw), "pitch_rad": 0.0}}))
            rows.append((t0 + second * 1000 + 1, TOPICS[1], {"faces": [{"xmin": 0.16, "xmax": 0.24, "ymin": 0.375, "ymax": 0.525}] if second <= 40 else []}))
            rows.append((t0 + second * 1000 + 2, TOPICS[0], {"bodies": [body(*where(yaw))] if where(yaw) else []}))
        rows += [(t0 + 120_000, TOPICS[3], {"kind": "left", "at_us": 120_000_000, "since_us": 40_000_000}), (t0 + 150_000, TOPICS[3], {"kind": "arrived", "at_us": 150_000_000, "since_us": 150_000_000})]
        return count(sorted(rows, key=lambda row: row[0]), t0, t0 + 200_000)
    # They sit there with their head turned, and the lamp turns its own.
    sat = told(lambda yaw: (x, y) if yaw else (0.2, 0.45))
    assert "| 80 | 100 | **100** | 0 | 0.00 |" in sat and "| 30 | 100 | **100** | 0 | 0.00 |" in sat, sat
    # Something in the middle of every picture is a body to the eyes; and one that stays where it was in the picture while the head turns is nobody who sits in the room.
    assert "| 80 | 100 | **0** | 0 |" in told(lambda yaw: (0.5, 0.45)), told(lambda yaw: (0.5, 0.45))
    assert "| 80 | 100 | **25** | 0 |" in told(lambda yaw: (0.2, 0.45)), told(lambda yaw: (0.2, 0.45))
    assert "| 80 | 0 | **0** | 0 | – |" in told(lambda yaw: None)
    # Nobody's times in a print, unless asked for.
    assert not re.search(r"\d\d:\d\d", sat) and "no. 1 and 80 s" in sat, sat
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--clock", action="store_true", help="the clock times in place of numbers; not for a print that others can read")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    print(count(heapq.merge(*map(lines, paths), key=lambda row: row[0]), start, end, args.clock))


if __name__ == "__main__":
    main()
