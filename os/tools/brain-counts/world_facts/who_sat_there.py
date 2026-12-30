#!/usr/bin/env python3
"""The world says that everybody has left. What did the eyes see of a body meanwhile, and what was there right before it and once somebody "arrived" again?

    who_sat_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    who_sat_there.py --test

A sure body holds somebody whose face is lost: both shoulders seen at 0.3 and more, and 0.15 of the picture apart (`Bodies::sure`). Whoever sits there sideways has narrower ones, and a coat
on a chair may have none. For each `left`, over the half minute before the last sign, from there until it is told, and over the half minute behind the next `arrived`: in how many of the
body's looks one was found and a sure one, its shoulders' width and score in the middle, and where it stood. Whether they had gone no script can say: that a person has to.
Reads `humans/bodies/tracked`, `world/events`, `body/now`. Numbers alone.
"""
import argparse, base64, datetime, glob, gzip, heapq, json, re, sys

ICT = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("humans/bodies/tracked", "world/events", "body/now")
APART, SEEN = 0.15, 0.3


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


def shoulders(body):
    a, b = body["keypoints"][5], body["keypoints"][6]
    return abs(a["x"] - b["x"]), min(a["score"], b["score"]), (a["x"] + b["x"]) / 2


def stretch(looks, start, end):
    """looks, found in 100, sure in 100, width, score, where."""
    mine = [found for at, found in looks if start <= at < end]
    seen = [shoulders(max(found, key=lambda one: one["score"])) for found in mine if found]
    sure = sum(any(width >= APART and score >= SEEN for width, score, _ in map(shoulders, found)) for found in mine)
    share = lambda n: round(100 * n / len(mine)) if mine else None
    width, score, where = (middle([one[n] for one in seen]) for n in range(3))
    tell = lambda value: "–" if value is None else f"{value:.2f}"
    return f"{len(mine)} | {share(len(seen))} | {share(sure)} | {tell(width)} | {tell(score)} | {tell(where)}"


def count(rows, start, end, clocks=False):
    looks, events, moves, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end + 60_000:
            continue
        n += 1
        if topic == TOPICS[0]:
            looks.append((at, body.get("bodies") or []))
        elif topic == TOPICS[1] and body.get("kind") in ("left", "arrived"):
            events.append((at, body["kind"], (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
        elif topic == TOPICS[2] and (body.get("ask") or body.get("reflex")):
            moves.append(at)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    # Prints are public: when somebody sat at a desk and when they left it stays beside the record. `--clock` is for whoever has that before them.
    lefts = [at - ago for at, kind, ago in events if kind == "left" and at >= start]

    def clock(at):
        if clocks:
            return datetime.datetime.fromtimestamp(at / 1000, ICT).strftime("%H:%M:%S")
        since = [sign for sign in lefts if sign <= at]
        return f"no. {len(since)}" + (f" and {(at - since[-1]) / 1000:.0f} s" if at > since[-1] else "")
    out = [f"{len(looks)} looks for a body, {sum(kind == 'left' for _, kind, _ in events)} times everybody left", "",
           "| left, last sign | | looks | a body in 100 | a sure one in 100 | shoulders apart | seen at | where, 0 to 1 |", "|---|---|---:|---:|---:|---:|---:|---:|"]
    for n, (at, kind, ago) in enumerate(events):
        if kind != "left" or not start <= at <= end:
            continue
        sign = at - ago
        later = next((when for when, what, _ in events[n + 1:] if what == "arrived"), None)
        moved = sum(sign <= one < at for one in moves)
        out.append(f"| {clock(sign)} | half a minute before | {stretch(looks, sign - 30_000, sign)} |")
        out.append(f"| | **until it was told, {clock(at)}**{', its own head moved' if moved else ''} | {stretch(looks, sign, at)} |")
        if later:
            out.append(f"| | behind the next, {clock(later)}, {(later - at) / 1000:.0f} s on | {stretch(looks, later, later + 30_000)} |")
    return "\n".join(out)


def test():
    t0 = 1_798_600_000_000
    body = lambda apart, score=0.8, x=0.5: {"score": 0.6, "keypoints": [{"x": x, "y": 0.4, "score": 0.5}] * 5 + [{"x": x - apart / 2, "y": 0.6, "score": score}, {"x": x + apart / 2, "y": 0.6, "score": score}]}
    rows = []
    for second in range(200):
        # In front of it, then turned aside where they sit, then in front again.
        rows.append((t0 + second * 1000, TOPICS[0], {"bodies": [body(0.3 if second < 40 or second >= 130 else 0.1)] if second != 60 else []}))
    rows += [(t0 + 120_000, TOPICS[1], {"kind": "left", "at_us": 120_000_000, "since_us": 40_000_000}), (t0 + 130_000, TOPICS[1], {"kind": "arrived", "at_us": 130_000_000, "since_us": 130_000_000}),
             (t0 + 50_000, TOPICS[2], {"ask": "x"})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 200_000)
    assert "1 times everybody left" in told and "half a minute before | 30 | 100 | 100 | 0.30 | 0.80 | 0.50 |" in told, told
    assert "its own head moved | 80 | 99 | 0 | 0.10 | 0.80 | 0.50 |" in told and "10 s on | 30 | 100 | 100 | 0.30" in told, told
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
