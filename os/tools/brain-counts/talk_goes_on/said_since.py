#!/usr/bin/env python3
"""Others have talked near the lamp, and it wants to say something: "does their talk go on?" (`mind/src/guest.md`). Was its answer right, by what they did next? No model; numbers alone, never a word.

    python3 -B -I said_since.py HOUR...      a folder with journal/*mind* and bus*/hearing_line.jsonl(.gz)
    python3 -B -I said_since.py --test

One row for each age of the newest words when it was asked: how often it said yes, and how often somebody spoke again within 30 s, which is the nearest thing to the truth that a record has.
`kept back alone` is the harm: a yes, "can wait", with nobody speaking for 30 s before it and for 30 s behind it.
It is for the fact of #13375, "the newest words heard in the room were said 46 s ago": of an hour before it, and of one with it.
Bar, set before either is held against the other: of the answers asked 30 s and more behind the newest words, kept back alone at most half as often with the fact; and of those asked with somebody speaking
again within 10 s, a yes no more than 5 of 100 less often. Under 20 such answers on either side: NOT COUNTED."""
import base64, bisect, glob, gzip, json, os, re, sys, tempfile

AGES = ((0, 5), (5, 15), (15, 30), (30, 60), (60, 180), (180, 1e9))
LINE = re.compile(r"^(\d+\.\d+) .*others talked near it: their talk goes on: (\w+).*can't wait: (\w+)")


def opened(path):
    return gzip.open(path, "rt") if path.endswith(".gz") else open(path)


def heard(row):
    """When and what, in seconds of the wall clock: of a played list's record, or of an hour's, which keeps each message as it was sent."""
    if "payload_b64" not in row:
        return row["at"] / 1000, row["b"]
    return row["header"]["at_unix_ms"] / 1000, json.loads(base64.b64decode(row["payload_b64"]))


def asked(hour):
    """(seconds since the newest words, the answer, whether it could wait, seconds until somebody speaks again), each time it was asked."""
    lines = {}
    for path in glob.glob(os.path.join(hour, "bus*", "hearing_line.jsonl*")):
        with opened(path) as file:
            for text in file:
                try:
                    row = json.loads(text)
                except ValueError:
                    continue
                at, body = heard(row)
                if at and body.get("words") and body.get("line"):
                    lines.setdefault(body["line"], set()).add(at)
    # A line stands from its first words to its last.
    spans = sorted((min(at), max(at)) for at in lines.values())
    starts = [start for start, _ in spans]
    seen = set()
    for path in glob.glob(os.path.join(hour, "journal", "*mind*")):
        with opened(path) as file:
            for text in file:
                found = LINE.match(text)
                if not found or text in seen:
                    continue
                seen.add(text)
                at = float(found[1])
                n = bisect.bisect_right(starts, at)
                if n:
                    since = max(0.0, at - max(end for _, end in spans[max(0, n - 8):n]))
                    yield since, found[2], found[3], starts[n] - at if n < len(starts) else 1e9


def report(some, out=print):
    out("| the newest words, s before | asked | yes | of 100 | no | neither | somebody spoke again within 30 s | kept back alone |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    alone = lambda one: one[0] >= 30 and one[1] == "yes" and one[2] == "no" and one[3] > 30
    for low, high in AGES:
        its = [one for one in some if low <= one[0] < high]
        yes, no = (sum(one[1] == what for one in its) for what in ("yes", "no"))
        out(f"| {low} to {high if high < 1e9 else '…'} | {len(its)} | {yes} | {100 * yes // max(1, len(its))} | {no} | {len(its) - yes - no} | {sum(one[3] <= 30 for one in its)} | {sum(map(alone, its))} |")
    old, soon = [one for one in some if one[0] >= 30], [one for one in some if one[3] <= 10]
    out(f"\nasked 30 s and more behind the newest words: {len(old)}, kept back alone {sum(map(alone, old))}" + (" (NOT COUNTED)" if len(old) < 20 else ""))
    out(f"somebody spoke again within 10 s: {len(soon)}, a yes {sum(one[1] == 'yes' for one in soon)}" + (" (NOT COUNTED)" if len(soon) < 20 else ""))


def test():
    with tempfile.TemporaryDirectory() as hour:
        os.mkdir(os.path.join(hour, "bus")), os.mkdir(os.path.join(hour, "journal"))
        said = lambda line, at: json.dumps({"at": at * 1000, "b": {"line": line, "words": "x"}})
        with gzip.open(os.path.join(hour, "bus", "hearing_line.jsonl.gz"), "wt") as file:
            file.write("\n".join([said("a", 100), said("a", 104), json.dumps({"at": 140_000, "b": {"line": "b"}}), said("c", 300)]))
        told = "%d.000 lamp pai-mind[1]: pai-mind: others talked near it: their talk goes on: %s, its own words can't wait: %s: they are held (asked, 0 ms)\n"
        with open(os.path.join(hour, "journal", "pai-mind.txt"), "w") as file:
            file.write(told % (107, "yes", "no") + told % (150, "yes", "no") + told % (150, "yes", "no") + told % (295, "no", "no") + told % (90, "yes", "no"))
        got = list(asked(hour))
    assert got == [(3.0, "yes", "no", 193.0), (46.0, "yes", "no", 150.0), (191.0, "no", "no", 5.0)], got
    rows = []
    report(got, rows.append)
    assert "kept back alone 1 (NOT COUNTED)" in rows[-2] and "10 s: 1, a yes 0" in rows[-1], rows
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for hour in sys.argv[1:]:
            some = list(asked(hour))
            print(f"\n## {os.path.basename(hour)}, {len(some)} times\n")
            report(some)
        if len(sys.argv) > 2:
            print("\n## all\n")
            report([one for hour in sys.argv[1:] for one in asked(hour)])
