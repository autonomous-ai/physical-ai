#!/usr/bin/env python3
"""The world says that everybody has left, for want of a face for 80 seconds. Had the lamp looked to where they sat?

    looked_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    looked_there.py --test

For each `left`: where the last face stood of somebody near (its middle across the picture, 0 to 1, and how tall), where the head pointed then, and from there until it was told: how much of the time the
place where they had sat was in the picture at all, by the head's turn and the lens; how much of it the head pointed
within SAME degrees of that, how far off it was in the middle and at most, and how long at a stretch it looked there. A face at the edge is lost by a small turn, and one in the middle by a large one.
Whether they had gone no script can say. Reads `world/events`, `humans/faces/tracked`, `body/joint_states`. Numbers alone.
Not `body/posture`: its `yaw_rad` and `pitch_rad` are the joints as they count, to the right and downwards, though its contract says left and up, and the arm turns the camera as well (Learn on #13270).
"""
import argparse, base64, bisect, datetime, glob, gzip, heapq, json, math, re, sys

ICT = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("world/events", "humans/faces/tracked", "body/joint_states")
SAME = 5  # degrees
NEAR = 0.10  # of the picture's height: somebody at the lamp and not at the back of the room (`SOMEONE_TALL`)
VIEW = 128  # degrees across, as measured on a lamp (`pai-sim`, `warp::FIELD_OF_VIEW`, which warns that near the edge it is less exact)
LASTS = 3_000  # ms: a word on where the head points holds this long
STEP = 0.5  # degrees: less than this is the same pointing, told once a second


def pointing(joints):
    """Where the camera points, (left, up) in degrees, as `aim()` in `os/crates/msgs/src/head_settle.rs` has it: about the base, and down in the arm's plane, the head's pitch and the shoulder less the elbow. All of them count to the right and downwards."""
    at = dict(zip(joints.get("name") or [], joints.get("position") or []))
    if not all(name in at for name in ("base_yaw", "shoulder", "elbow", "head_pitch")):
        return None
    return -math.degrees(at["base_yaw"]), -math.degrees(at["head_pitch"] + at["shoulder"] - at["elbow"])


def turn(aims, at, joints):
    """Keeps where it points by now, if that's another or a second old."""
    now = pointing(joints)
    if now and (not aims or at - aims[-1][0] >= 1000 or math.hypot(now[0] - aims[-1][1], now[1] - aims[-1][2]) >= STEP):
        aims.append((at, *now))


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


def ray(x, y, was, now):
    """The direction, right, up and ahead of the lens, of what stood at (x, y), once the head points to `now` and no longer to `was`; and the picture's width at one ahead."""
    wide = 2 * math.tan(math.radians(VIEW / 2))
    right, up, ahead = (x - 0.5) * wide, (0.5 - y) * wide * 0.75, 1.0
    yaw, pitch = map(math.radians, was)
    up, ahead = up * math.cos(pitch) + ahead * math.sin(pitch), ahead * math.cos(pitch) - up * math.sin(pitch)
    right, ahead = right * math.cos(yaw) - ahead * math.sin(yaw), ahead * math.cos(yaw) + right * math.sin(yaw)
    yaw, pitch = map(math.radians, now)
    right, ahead = right * math.cos(yaw) + ahead * math.sin(yaw), ahead * math.cos(yaw) - right * math.sin(yaw)
    up, ahead = up * math.cos(pitch) - ahead * math.sin(pitch), ahead * math.cos(pitch) + up * math.sin(pitch)
    return right, up, ahead, wide


def turned_to(x, y, was, now):
    """Where in the picture it stands then, 0 to 1 and past it. None behind the lens."""
    right, up, ahead, wide = ray(x, y, was, now)
    return (0.5 + right / ahead / wide, 0.5 - up / ahead / wide / 0.75) if ahead > 1e-6 else None


def turned(x, y, was, now):
    """How far past each side of the picture something is that stood at (x, y), once the head points to `now` and no longer to `was`: (yaw, pitch) in degrees, left and up positive. A pinhole, 4 to 3.
    Left, right, top, bottom: above nothing it is past that side, also for what is behind the lens by then."""
    right, up, ahead, wide = ray(x, y, was, now)
    side, top = wide / 2 * ahead, wide * 0.375 * ahead
    return -right - side, right - side, up - top, -up - top


def stands(box, was, now):
    """Whether the place of `box` (left, top, right, bottom) is wholly in the picture, in part, or out of it."""
    corners = [turned(x, y, was, now) for x in (box[0], box[2]) for y in (box[1], box[3])]
    if all(max(past) <= 1e-6 for past in corners):
        return "in"
    return "out" if any(min(side) >= 0 for side in zip(*corners)) else "part"


def shown(face, aims, sign, at):
    """Seconds between `sign` and `at` in which the place of `face` was in the picture, in part, out of it, and in which nobody knows: a word on the head's pointing holds LASTS."""
    sums = dict.fromkeys(("in", "part", "out", "unknown"), 0.0)
    before = [aim for aim in aims if face and face[0] - LASTS <= aim[0] <= face[0]]
    if before:
        was = before[-1][1:]
        for n, (when, *now) in enumerate(aims):
            until = min(when + LASTS, aims[n + 1][0] if n + 1 < len(aims) else at, at)
            if until > max(when, sign):
                sums[stands(face[3], was, now)] += until - max(when, sign)
    sums["unknown"] = max(at - sign - sum(sums.values()), 0)
    half = (at - sign) / 2
    # Neither what is unknown nor a place that is cut may decide it.
    word = "more than half" if sums["in"] > half else "less than half" if sums["in"] + sums["part"] + sums["unknown"] < half else "open"
    return " · ".join(f"{sums[name] / 1000:.0f}" for name in sums) + f" | {word}"


def count(rows, start, end, clocks=False):
    ways, faces, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == TOPICS[0] and body.get("kind") in ("left", "arrived"):
            ways.append((at, body["kind"], (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
        elif topic == TOPICS[1] and body.get("faces"):
            one = max(body["faces"], key=lambda face: face["ymax"] - face["ymin"])
            if one["ymax"] - one["ymin"] >= NEAR:
                faces.append((at, (one["xmin"] + one["xmax"]) / 2, one["ymax"] - one["ymin"], (one["xmin"], one["ymin"], one["xmax"], one["ymax"])))
        elif topic == TOPICS[2]:
            turn(aims, at, body)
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
    out = ["| last sign | told | the last near face, across, tall | s before the sign | **their place in the picture, s: whole · cut · out · not known** | whole for | the head stayed there, in 100 | longest at a stretch, s | off by, middle · most, degrees | the next came, s on |", "|---|---|---|---:|---|---|---:|---:|---|---:|"]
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
        out.append(f"| {clock(sign)} | {clock(at)} | {seen} | {shown(face, aims, sign, at)} | {there} | {later} |")
    return "\n".join(out)


def joints(yaw, up=0.0, arm=0.0):
    """For tests: a body that points there, left and up positive, with `arm` degrees of it by the shoulder."""
    return {"name": ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"], "position": [math.radians(one) for one in (-yaw, arm, 0, 0, -up - arm)]}


def test():
    assert [round(one, 6) for one in pointing(joints(5, 20, 7))] == [5, 20] and pointing({"name": ["base_yaw", "shoulder", "elbow", "head_pitch"], "position": [0.1, 0, 0, 0.1]})[0] < 0 and pointing({"name": ["base_yaw"], "position": [0]}) is None
    # The elbow turns the other way to the shoulder: both rising alike carry the head up and turn nothing.
    assert round(pointing({"name": ["base_yaw", "shoulder", "elbow", "head_pitch"], "position": [0, 0.4, 0.4, 0]})[1], 6) == 0
    t0, rows = 1_798_600_000_000, []
    for second in range(0, 200):
        away = 50 <= second < 90
        rows.append((t0 + second * 1000, TOPICS[2], joints(-90 if away else 0)))
        rows.append((t0 + second * 1000 + 1, TOPICS[1], {"faces": [{"xmin": 0.4, "xmax": 0.6, "ymin": 0.1, "ymax": 0.4}] if second <= 40 else []}))
    rows += [(t0 + 120_000, TOPICS[0], {"kind": "left", "at_us": 120_000_000, "since_us": 40_000_000}), (t0 + 125_000, TOPICS[0], {"kind": "arrived", "at_us": 125_000_000, "since_us": 125_000_000})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 200_000)
    assert "| 0.50, 0.30 |" in told and "| 40 · 0 · 40 · 0 | open |" in told, told
    # Learn's (#13270). Still, and whole at the very edge: in the picture.
    for x in (0.01, 0.03, 0.05, 0.95, 0.99):
        wide = min(x, 1 - x)
        assert stands((x - wide, 0.4, x + wide, 0.55), (0, 0), (0, 0)) == "in", x
    middle_box = (0.45, 0.05, 0.55, 0.15)
    assert stands(middle_box, (0, 0), (0, -20)) == "out" and stands(middle_box, (0, 0), (0, 5)) == "in"
    edge = (0.0, 0.4, 0.08, 0.55)
    assert [stands(edge, (0, 0), (yaw, 0)) for yaw in (0, -3, -40, 10)] == ["in", "part", "out", "in"]
    # Still, the side it touches is at nought, and what is behind the head is in no picture.
    assert abs(turned(0.0, 0.5, (5, -10), (5, -10))[0]) < 1e-9 and stands(middle_box, (0, 0), (180, 0)) == "out"
    # In view for forty seconds and out for forty, with nearly all reports of the first half lost; and one single word in all of it.
    face, there, gone = (0, 0.5, 0.1, middle_box), (0.0, 0.0), (-120.0, 0.0)
    each = [(s * 1000, *(there if s < 40 else gone)) for s in range(80)]
    assert shown(face, each, 0, 80_000) == "40 · 0 · 40 · 0 | open"
    assert shown(face, each[:1] + each[39:], 0, 80_000) == "4 · 0 · 40 · 36 | open"
    assert shown(face, each[:1], 0, 80_000) == "3 · 0 · 0 · 77 | open" and shown(face, [], 0, 80_000) == "0 · 0 · 0 · 80 | open"
    assert shown(face, [(s * 1000, *(there if s < 10 else gone)) for s in range(80)], 0, 80_000).endswith("| less than half")
    assert shown(face, [(s * 1000, *there) for s in range(80)], 0, 80_000).endswith("| more than half")
    # Nobody's times in a print, unless asked for.
    assert not re.search(r"\d\d:\d\d", told) and "no. 1 and 80 s" in told, told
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
