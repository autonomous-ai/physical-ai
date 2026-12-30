#!/usr/bin/env python3
"""The world says that everybody has left, and two readers of the pictures say at which of these times somebody sat there all the while. What else knew it?

    still_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    still_there.py --test

For each `left`, from the last sign until it was told and until the next `arrived`: what the picture model said they were doing (`humans/doing_now`, every five seconds), how often a face was in view and how
tall the tallest was, how many lines were heard. Then the same of all the time in which somebody was there, and of all in which nobody was, *to say what each is worth at all.*
Reads `world/events`, `humans/doing_now`, `humans/faces/tracked`, `hearing/line`. No word, no name, no id is printed.
"""
import argparse, base64, collections, datetime, glob, gzip, heapq, json, re, sys

ICT = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("world/events", "humans/doing_now", "humans/faces/tracked", "hearing/line")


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


def tell(spans, doing, faces, said):
    """What was so within `spans`: the doings with their share and sureness, faces in 100 looks and the tallest in the middle, lines."""
    within = lambda at: any(start <= at < end for start, end in spans)
    kinds = collections.defaultdict(list)
    for at, what, sure in doing:
        if within(at):
            kinds[what].append(sure)
    n = sum(map(len, kinds.values()))
    did = ", ".join(f"{what} {round(100 * len(sures) / n)} ({middle(sures):.2f})" for what, sures in sorted(kinds.items(), key=lambda kind: -len(kind[1]))) or "nobody says"
    looks = [tall for at, tall in faces if within(at)]
    seen = [tall for tall in looks if tall]
    face = f"{round(100 * len(seen) / len(looks))} of 100, {middle(seen):.2f} tall" if seen else "none" if looks else "–"
    return f"{sum(end - start for start, end in spans) / 1000:.0f} | {n} | {did} | {face} | {sum(map(within, said))}"


def count(rows, start, end, clocks=False):
    ways, doing, faces, said, n = [], [], [], [], 0
    for at, topic, body in rows:
        if not start <= at <= end:
            continue
        n += 1
        if topic == "world/events" and body.get("kind") in ("left", "arrived"):
            ways.append((at, body["kind"], (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
        elif topic == "humans/doing_now":
            doing.append((at, body.get("doing") or "none", body.get("confidence") or 0))
        elif topic == "humans/faces/tracked":
            faces.append((at, max((one["ymax"] - one["ymin"] for one in body.get("faces") or []), default=0)))
        elif topic == "hearing/line" and body.get("final"):
            said.append(at)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    # Prints are public: when somebody sat at a desk and when they left it stays beside the record. `--clock` is for whoever has that before them.
    lefts = [at - ago for at, kind, ago in ways if kind == "left" and at >= start]

    def clock(at):
        if clocks:
            return datetime.datetime.fromtimestamp(at / 1000, ICT).strftime("%H:%M:%S")
        since = [sign for sign in lefts if sign <= at]
        return f"no. {len(since)}" + (f" and {(at - since[-1]) / 1000:.0f} s" if at > since[-1] else "")
    out = ["| when | seconds | answers | doing, in 100 (how sure in the middle) | a face in view | lines |", "|---|---:|---:|---|---|---:|"]
    here, away, since = [], [], start
    first = ways[0][1] if ways else None
    was = first != "arrived"  # Before the first of them the other was so.
    for k, (at, kind, ago) in enumerate(ways):
        sign = at - ago if kind == "left" else at
        (here if was else away).append((since, sign))
        since, was = sign, kind == "arrived"
        if kind == "left":
            later = next((when for when, what, _ in ways[k + 1:] if what == "arrived"), end)
            out.append(f"| **last sign {clock(sign)}, until told {clock(at)}** | {tell([(sign, at)], doing, faces, said)} |")
            out.append(f"| from there until the next came, {clock(later)} | {tell([(at, later)], doing, faces, said)} |")
    (here if was else away).append((since, end))
    out.append(f"| all the time somebody was there | {tell(here, doing, faces, said)} |")
    out.append(f"| all the time nobody was, by the world | {tell(away, doing, faces, said)} |")
    return "\n".join(out)


def test():
    t0, rows = 1_798_600_000_000, []
    for second in range(0, 400, 5):
        there = second < 100 or second >= 300
        rows.append((t0 + second * 1000, TOPICS[1], {"doing": "working" if second < 200 or there else "none", "confidence": 0.8}))
        rows.append((t0 + second * 1000 + 1, TOPICS[2], {"faces": [{"ymin": 0.1, "ymax": 0.4}] if there else []}))
    rows += [(t0 + 180_000, TOPICS[0], {"kind": "left", "at_us": 180_000_000, "since_us": 100_000_000}), (t0 + 300_000, TOPICS[0], {"kind": "arrived", "at_us": 300_000_000, "since_us": 300_000_000}),
             (t0 + 150_000, TOPICS[3], {"final": True})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 400_000)
    assert "| 80 | 16 | working 100 (0.80) | none | 1 |" in told, told
    assert "| 120 | 24 | none 83 (0.80), working 17 (0.80) | none | 0 |" in told, told
    assert "somebody was there | 200 | 40 | working 100 (0.80) | 100 of 100, 0.30 tall | 0 |" in told, told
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
