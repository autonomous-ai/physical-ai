#!/usr/bin/env python3
"""The world says that everybody has left, for want of a face for 80 seconds. Had the lamp looked to where they sat?

    looked_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    looked_there.py --test

For each `left`: where the last face stood in the picture (its middle across, 0 to 1, and how tall), where the head pointed then, and from there until it was told: how much of the time the head pointed
within SAME degrees of that, how far off it was in the middle and at most, and how long at a stretch it looked there. A face at the edge is lost by a small turn, and one in the middle by a large one.
Whether they had gone no script can say. Reads `world/events`, `humans/faces/tracked`, `body/posture`. Numbers alone.
"""
import argparse, base64, bisect, datetime, glob, gzip, heapq, json, math, sys

ICT = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("world/events", "humans/faces/tracked", "body/posture")
SAME = 5  # degrees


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


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def count(rows, start, end):
    ways, faces, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == TOPICS[0] and body.get("kind") in ("left", "arrived"):
            ways.append((at, body["kind"], (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
        elif topic == TOPICS[1] and body.get("faces"):
            one = max(body["faces"], key=lambda face: face["ymax"] - face["ymin"])
            faces.append((at, (one["xmin"] + one["xmax"]) / 2, one["ymax"] - one["ymin"]))
        elif topic == TOPICS[2] and body.get("aim"):
            aims.append((at, math.degrees(body["aim"]["yaw_rad"]), math.degrees(body["aim"]["pitch_rad"])))
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ICT).strftime("%H:%M:%S")
    last = lambda rows, at: rows[bisect.bisect_right([row[0] for row in rows], at) - 1] if rows and rows[0][0] <= at else None
    out = ["| last sign | told | the last face, across, tall | s before the sign | the head stayed there, in 100 | longest at a stretch, s | off by, middle · most, degrees | the next came, s on |", "|---|---|---|---:|---:|---:|---|---:|"]
    for k, (at, kind, ago) in enumerate(ways):
        if kind != "left" or at < start:
            continue
        sign = at - ago
        face = last(faces, sign + 1_000)
        aim = last(aims, face[0] if face else sign)
        off = [(when, math.hypot(yaw - aim[1], pitch - aim[2])) for when, yaw, pitch in aims if aim and sign <= when < at]
        stretch = longest = 0
        for (one, angle), (two, _) in zip(off, off[1:]):
            stretch = stretch + two - one if angle <= SAME else 0
            longest = max(longest, stretch)
        there = f"{round(100 * sum(angle <= SAME for _, angle in off) / len(off))} | {longest / 1000:.0f} | {middle([angle for _, angle in off]):.0f} · {max(angle for _, angle in off):.0f}" if off else "– | – | –"
        seen = f"{face[1]:.2f}, {face[2]:.2f} | {(sign - face[0]) / 1000:.0f}" if face else "none | –"
        later = next((f"{(when - at) / 1000:.0f}" for when, what, _ in ways[k + 1:] if what == "arrived"), "–")
        out.append(f"| {clock(sign)} | {clock(at)} | {seen} | {there} | {later} |")
    return "\n".join(out)


def test():
    t0, rows = 1_798_600_000_000, []
    for second in range(0, 200):
        turned = 50 <= second < 90
        rows.append((t0 + second * 1000, TOPICS[2], {"aim": {"yaw_rad": math.radians(30 if turned else 0), "pitch_rad": 0.0}}))
        rows.append((t0 + second * 1000 + 1, TOPICS[1], {"faces": [{"xmin": 0.4, "xmax": 0.6, "ymin": 0.1, "ymax": 0.4}] if second <= 40 else []}))
    rows += [(t0 + 120_000, TOPICS[0], {"kind": "left", "at_us": 120_000_000, "since_us": 40_000_000}), (t0 + 125_000, TOPICS[0], {"kind": "arrived", "at_us": 125_000_000, "since_us": 125_000_000})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 200_000)
    assert "| 0.50, 0.30 | -0 | 50 | 29 | 30 · 30 | 5 |" in told or "| 0.50, 0.30 | 0 | 50 | 29 | 30 · 30 | 5 |" in told, told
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
