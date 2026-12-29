#!/usr/bin/env python3
"""When have people fallen silent, by their own measure: longer than any pause this talk of theirs has had?

    own_pauses.py --test
    own_pauses.py BUS.jsonl[.gz] [MORE …] [--from "2026-12-29 08:02"] [--to "2026-12-29 12:00"]     # no model, seconds; numbers alone, no word

`talk_apart.py`, 29 December, 12:49: by the words alone our Qwen knew each of 26 real waits ("I'll go and see."), but asked whether two or nine seconds are a breath it said "silent". How long a pause means nothing by itself, and a number of
ours in its place would be a rule. A talk brings its own measure: people who leave four seconds between their lines aren't through after four, and after twenty they are.

From the record: the lines that weren't said to the lamp (`hearing/line`, final), with words, or without a word where the ears are sure of a person (`person_sure` over 50), each from its first speech to its last. A talk is three lines or more with less than two minutes between them. In each pause after the third line the measure
is the longest pause of this talk before it. As the pause gets longer than that, the talk is *taken for over*.

**Bars, set before the first run:**
- taken for over, and somebody goes on within the next five seconds: at most 1 in 10. That's when the lamp would have spoken into them
- of the talks that did end, taken for over within thirty seconds of the last word: 8 in 10. Later, and it's no better than today
Beside it, with no bar, the same for a fixed wait of 5, 10, 15 and 20 s: whether their own measure is worth more than a number. What nobody heard (a talk out of the microphones' reach) isn't in it."""
import argparse
import collections
import datetime
import gzip
import json
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
APART, GOES_ON, SOON = 120_000, 5_000, 30_000


def lines_of(paths, since, until):
    """`(from, to)` of each line said to somebody else, in ms, by the clock."""
    out = {}
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as rows:
            for row in rows:
                if "hearing/line" not in row:
                    continue
                try:
                    one = json.loads(row)
                except ValueError:
                    continue
                at, body = one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if one.get("t", one.get("topic")) != "hearing/line" or at is None or not isinstance(body, dict) or not body.get("final") or (body.get("called") or {}).get("open"):
                    continue
                # A person who wasn't understood has spoken all the same (Reviewer 5): 130 of 923 lines this morning had no word.
                if not body.get("words") and not (body.get("person_sure") or 0) > 50:
                    continue
                at = at / 1000 if at > 1e14 else at
                heard = (body.get("sound") or {}).get("for_ms")
                if since <= at < until and isinstance(heard, (int, float)):
                    # It is told some moments after the last word; the same moments for each, so the pauses between them stay right.
                    out[body.get("line")] = (at - heard, at)
    return sorted(out.values())


def talks_of(lines):
    talks = []
    for line in lines:
        if talks and line[0] - max(to for _, to in talks[-1]) < APART:
            talks[-1].append(line)
        else:
            talks.append([line])
    return [talk for talk in talks if len(talk) >= 3]


def pauses_of(talk):
    """The pause before each line but the first, nought where two spoke at once."""
    until, out = talk[0][1], []
    for begun, to in talk[1:]:
        out.append(max(0, begun - until))
        until = max(until, to)
    return out


def judge(talks, wait=None):
    """How often it takes a talk for over, how often they go on right then, and how soon it knows of a real end. `wait`: a fixed number in place of their own measure."""
    sums, took = collections.Counter(), []
    for talk in talks:
        pauses = pauses_of(talk)
        for n in range(2, len(pauses)):
            measure = wait if wait is not None else max(pauses[:n])
            sums["pauses"] += 1
            if pauses[n] > measure:
                sums["over"] += 1
                sums["they go on"] += pauses[n] - measure < GOES_ON
        end = wait if wait is not None else max(pauses)
        sums["ends"] += 1
        sums["known soon"] += end <= SOON
        took.append(end)
        sums["over"] += 1
    return sums, sorted(took)


def tell(talks):
    if not talks:
        raise SystemExit("No talk of three lines or more in this time.")
    print(f"{len(talks)} talks, {sum(map(len, talks))} lines\n\n| over after | taken for over | they go on within 5 s | an end known within 30 s | in the middle after |\n|---|---:|---:|---:|---:|")
    first = None
    for name, wait in (("**their own longest pause**", None), ("5 s", 5_000), ("10 s", 10_000), ("15 s", 15_000), ("20 s", 20_000)):
        sums, took = judge(talks, wait)
        first = first or sums
        print(f"| {name} | {sums['over']} | {sums['they go on']} ({100 * sums['they go on'] / sums['over']:.0f} of 100) | {sums['known soon']} of {sums['ends']} | {took[len(took) // 2] / 1000:.0f} s |")
    polite, soon = 10 * first["they go on"] <= first["over"], 10 * first["known soon"] >= 8 * first["ends"]
    print(f"\ngoes into them: {'held' if polite else 'MISSED'} · knows an end: {'held' if soon else 'MISSED'}" + (" · under twenty talks: only shown" if len(talks) < 20 else ""))
    return polite, soon


def test():
    row = lambda name, begun, to, **more: json.dumps({"t": "hearing/line", "at": to, "b": {"line": name, "final": True, "words": "x", "sound": {"for_ms": to - begun}, **more}}) + "\n"
    text = (row("a", 0, 2_000) + row("b", 5_000, 7_000) + row("c", 11_000, 13_000) + row("d", 16_000, 18_000, words=None, person_sure=99) + row("e", 24_000, 25_000) + row("lamp", 30_000, 31_000, called={"open": True}) + row("chair", 26_000, 26_400, words=None, person_sure=4)
            + row("f", 300_000, 301_000) + row("g", 302_000, 303_000))
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write(text)
        file.flush()
        talks = talks_of(lines_of([file.name], 0, float("inf")))
    assert len(talks) == 1 and pauses_of(talks[0]) == [3_000, 4_000, 3_000, 6_000], talks
    # The third pause is within their measure of 4 s; the fourth passes it, and two seconds later somebody goes on.
    sums, took = judge(talks)
    assert (sums["pauses"], sums["over"], sums["they go on"], sums["known soon"], took) == (2, 2, 1, 1, [6_000]), sums
    assert tell(talks) == (False, True)
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("days", nargs="*")
    parser.add_argument("--from", dest="begin")
    parser.add_argument("--to")
    args = parser.parse_args()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000
    if args.test:
        test()
    elif not args.days:
        sys.exit("which day?")
    else:
        tell(talks_of(lines_of(args.days, ms(args.begin) if args.begin else 0, ms(args.to) if args.to else float("inf"))))
