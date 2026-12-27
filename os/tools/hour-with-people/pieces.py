#!/usr/bin/env python3
"""The recording of the hour with people, out of its pieces: one file for `hour.py --count`.

    pieces.py steps.json OUT.jsonl PIECE...     each PIECE a folder of one file a topic, packed (.gz) or not

Only the counter's topics, from two minutes before the first step to ten after the last, by the lamp's clock, nothing twice.
It says what it can't vouch for: a topic without a file, messages missing by their own numbers, a stretch between two pieces."""
import collections, glob, gzip, json, os, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hour  # noqa: E402

# What the counter reads, by its own list: a topic left out here is one it goes without, and says nothing of.
TOPICS = sorted(hour.TOPICS)
# Said at least once a second for as long as the lamp runs.
EVERY_SECOND = ("world/state", "gate/senses", "gate/muted")


def main(steps, out, *pieces):
    if os.path.exists(out):
        sys.exit(f"{out} is there already: take another name, nothing is overwritten")
    with open(steps, encoding="utf-8") as at:
        began = [one["at"] for one in json.load(at)["log"]]
    since, until = min(began) - 120_000, max(began) + 600_000
    rows, seen, bad, spans = [], set(), 0, []
    clock = lambda at: time.strftime("%H:%M:%S", time.localtime(at / 1000))
    for piece in pieces:
        ats, ends = [], {}
        for topic in TOPICS:
            name = os.path.join(piece, topic.replace("/", "_") + ".jsonl")
            files = [one for one in (name, name + ".gz") if os.path.exists(one)]
            if not files:
                print(f"no file of {topic} in {os.path.basename(piece)}: nothing said on it, or it wasn't recorded")
                continue
            with (gzip.open if files[0].endswith(".gz") else open)(files[0], "rt", encoding="utf-8") as lines:
                for line in lines:
                    try:
                        head = json.loads(line)["header"]
                        at, key = head["at_unix_ms"], (head.get("boot"), head["topic"], head["seq"], head["at_us"])
                    except (ValueError, KeyError, TypeError):
                        bad += 1
                        continue
                    ats.append(at)
                    ends[topic] = max(at, ends.get(topic, at))
                    if since <= at <= until and key not in seen:
                        seen.add(key)
                        rows.append((at, head["topic"], (head.get("boot"), head["seq"]), line.rstrip("\n")))
        # A file of the recorder's stops growing at its limit, and says so only in its own log.
        for topic in EVERY_SECOND:
            if ats and ends.get(topic, 0) < max(ats) - 30_000:
                print(f"{topic} STOPS in {os.path.basename(piece)} at {clock(ends[topic]) if topic in ends else 'its beginning'}, "
                      f"the piece goes on to {clock(max(ats))}: was the file full?")
        if ats:
            spans.append((min(ats), max(ats), os.path.basename(piece)))
    rows.sort(key=lambda row: row[0])
    with open(out, "x", encoding="utf-8") as to:
        to.writelines(row[3] + "\n" for row in rows)
    many = collections.Counter(row[1] for row in rows)
    for topic in TOPICS:
        senders = collections.defaultdict(list)  # several programs may say one topic, each with numbers of its own
        for row in rows:
            if row[1] == topic:
                senders[row[2][0]].append(row[2][1])
        gaps = sum(max(numbers) - min(numbers) + 1 - len(set(numbers)) for numbers in senders.values())
        print(f"{topic}: {many[topic]} messages" + (f", {gaps} MISSING between them" if gaps else ""))
    spans.sort()
    for (_, end, one), (start, _, other) in zip(spans, spans[1:]):
        if start > end:
            print(f"between {one} and {other}: {(start - end) / 1000:.1f} s with nothing ({clock(end)} to {clock(start)})")
    if not spans or spans[0][0] > min(began) or spans[-1][1] < max(began):
        print("THE PIECES DON'T COVER THE HOUR")
    print(f"{len(rows)} messages, {bad} lines that are none (notices, a cut last line)")


if __name__ == "__main__":
    main(*sys.argv[1:]) if len(sys.argv) > 3 else sys.exit(__doc__)
