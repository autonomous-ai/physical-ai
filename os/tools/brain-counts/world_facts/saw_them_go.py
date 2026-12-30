#!/usr/bin/env python3
"""The world says that everybody has left, for want of a face for 80 seconds. The eyes have a word of their own for somebody who goes, `room/stood_up`: the face rose, grew smaller and was lost. Had they said it?

    saw_them_go.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    saw_them_go.py --test

For each `left`, by its number: whether `room/stood_up` came from BEFORE seconds ahead of the last sign until it was told. And the other way round: of all it said, after how many a near face was there again
within SOON seconds, so that they can't have gone far, and after how many `left` was told. Whether they had gone no script can say; that word stands beside the numbers, and not here.
Reads `world/events`, `room/stood_up`, `humans/faces/tracked`. Numbers alone, no clock times: prints are public.
"""
import argparse, base64, datetime, glob, gzip, heapq, json, re, sys

from looked_there import ICT, NEAR, middle

TOPICS = ("world/events", "room/stood_up", "humans/faces/tracked")
BEFORE, SOON = 10, 20  # seconds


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


def count(rows, start, end):
    lefts, ups, faces, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == TOPICS[0] and body.get("kind") == "left" and at >= start:
            lefts.append((at - (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000, at))
        elif topic == TOPICS[1]:
            ups.append((at, body.get("sitting_s", 0), body.get("side") or "middle"))
        elif topic == TOPICS[2] and any(one["ymax"] - one["ymin"] >= NEAR for one in body.get("faces") or []):
            faces.append(at)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    out = ["| everybody left | they were seen to go | s from the last sign | by the |", "|---|---|---:|---|"]
    of_it = set()
    for k, (sign, told) in enumerate(lefts, 1):
        mine = [up for up in ups if sign - BEFORE * 1000 <= up[0] <= told]
        of_it.update(up[0] for up in mine)
        out.append(f"| no. {k} | " + (f"**yes** | {(mine[-1][0] - sign) / 1000:.0f} | {mine[-1][2]} |" if mine else "no | – | – |"))
    back = [next((at - up[0] for at in faces if at > up[0]), None) for up in ups]
    soon = sum(one is not None and one <= SOON * 1000 for one in back)
    out += ["", f"`room/stood_up` said {len(ups)} times; a near face again within {SOON} s: {soon}; told as `left`: {len(of_it)}"]
    if ups:
        out.append(f"They had sat {middle([up[1] for up in ups])} s in the middle")
    return "\n".join(out)


def test():
    t0 = 1_798_600_000_000
    face = lambda s: (t0 + s * 1000, TOPICS[2], {"faces": [{"ymin": 0.2, "ymax": 0.4}]})
    left = lambda sign: (t0 + (sign + 80) * 1000, TOPICS[0], {"kind": "left", "at_us": (sign + 80) * 1_000_000, "since_us": sign * 1_000_000})
    rows = [face(s) for s in [*range(0, 100), *range(300, 400), *range(405, 500)]]
    rows += [left(99), (t0 + 102_000, TOPICS[1], {"sitting_s": 90, "side": "left"}), (t0 + 401_000, TOPICS[1], {"sitting_s": 60}), left(499)]
    # At the back of the room somebody else is no near face.
    rows.append((t0 + 105_000, TOPICS[2], {"faces": [{"ymin": 0.2, "ymax": 0.24}]}))
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 600_000)
    assert "| no. 1 | **yes** | 3 | left |" in told and "| no. 2 | no |" in told, told
    assert "said 2 times; a near face again within 20 s: 1; told as `left`: 1" in told, told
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
