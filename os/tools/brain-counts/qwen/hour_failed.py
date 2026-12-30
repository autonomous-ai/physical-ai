"""How many of an hour's thoughts failed, and what that took: the table of 30 December (#13196), for any hours of a day's record.

  hour_failed.py NAME=HH:MM-HH:MM[@YYYY-MM-DD] ... -- FILE ...     each hour one column; the files may be gzip or not, whatever they are called
  hour_failed.py --test

Bars, set before: failed at most 4 of 100, and the minutes behind failed ones at most a tenth of the hour's. Compare hours of one day only. Prints no words."""
import collections
import datetime
import gzip
import json
import sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def rows(files):
    seen = set()
    for name in files:
        with open(name, "rb") as raw:
            opener = gzip.open if raw.read(2) == b"\x1f\x8b" else open
        try:
            with opener(name, "rt", errors="replace") as text:
                for line in text:
                    if '"stream"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        continue
                    if row.get("by") != "stream" or row.get("what") not in ("asked", "answered") or str(row.get("id", "")).count("-") != 2:
                        continue
                    facts = row.get("facts") or {}
                    key = (row["id"], row["what"])
                    if facts.get("round", 1) == 1 and key not in seen:
                        seen.add(key)
                        yield row["id"], row["what"], row["at_ms"], facts
        except EOFError:
            print(f"(the end of {name.rsplit('/', 1)[-1]} is cut off)", file=sys.stderr)


def at(values, share):
    values = sorted(values)
    return round(values[min(len(values) - 1, int(share * len(values)))] / 1000, 1) if values else None


def hour(all_rows, start, end):
    asked = {i: (ms, facts) for i, what, ms, facts in all_rows if what == "asked" and start <= ms < end}
    ended = {i: facts for i, what, _, facts in all_rows if what == "answered"}
    how = collections.Counter((ended.get(i) or {}).get("ended", "no end in the record") for i in asked)
    order = sorted((ms, i) for i, (ms, _) in asked.items())
    # From a failed one's start until it had an answer again, over any that failed behind it.
    behind, since = 0, None
    for ms, i in order:
        if since is not None:
            behind += ms - since
            since = None
        if (ended.get(i) or {}).get("ended") == "failed":
            since = ms
    if since is not None:
        behind += end - since
    known = [ended[i] for i in asked if i in ended]
    failed = [facts for facts in known if facts.get("ended") == "failed"]
    whole = [facts for facts in known if facts.get("ended") == "whole"]
    n, minutes = len(asked), (end - start) / 6e4
    share, lost = 100 * len(failed) / max(n, 1), behind / 6e4
    word = "NO VERDICT: under 20 thoughts" if n < 20 else "NO VERDICT: ends missing" if how["no end in the record"] > n / 50 + 1 else \
        "HELD" if share <= 4 and lost <= minutes / 10 else "MISSED"
    return [("thoughts", n), ("an hour", round(60 * n / minutes)), ("whole", len(whole)), ("failed", len(failed)), ("failed, of 100", round(share, 1)),
            ("cut or other", n - len(whole) - len(failed) - how["no end in the record"]), ("no end in the record", how["no end in the record"]),
            ("minutes behind failed ones", round(lost, 1)), ("of 100 minutes", round(100 * lost / minutes, 1)),
            ("failed while writing", sum(bool(facts.get("first_ms")) for facts in failed)),
            ("first word, middle s", at([f["first_ms"] for f in whole if f.get("first_ms")], .5)), ("nine in ten", at([f["first_ms"] for f in whole if f.get("first_ms")], .9)),
            ("whole answer, middle s", at([f["took_ms"] for f in whole if f.get("took_ms")], .5)), ("nine in ten ", at([f["took_ms"] for f in whole if f.get("took_ms")], .9)),
            ("failed by the bars", word)]


def test():
    def row(n, ms, ended):
        return [(f"a-1-{n}", "asked", ms, {}), (f"a-1-{n}", "answered", ms + 900, {"ended": ended, "first_ms": 500, "took_ms": 900})]
    day = [one for n in range(60) for one in row(n, n * 60_000, "failed" if n in (3, 4) else "whole")]
    got = dict(hour(day, 0, 3_600_000))
    assert (got["thoughts"], got["failed"], got["minutes behind failed ones"], got["failed by the bars"]) == (60, 2, 2.0, "HELD"), got
    day = [one for n in range(60) for one in row(n, n * 60_000, "failed" if n % 10 == 3 else "whole")]
    assert dict(hour(day, 0, 3_600_000))["failed by the bars"] == "MISSED"
    # Few fail, and each takes ten minutes.
    slow = [one for n in range(58) for one in row(n, n * 30_000, "failed" if n == 57 else "whole")]
    assert dict(hour(slow, 0, 3_600_000))["failed by the bars"] == "MISSED"
    assert dict(hour(day[:20], 0, 3_600_000))["failed by the bars"].startswith("NO VERDICT: under")
    assert dict(hour([r for r in day if r[1] == "asked"], 0, 3_600_000))["failed by the bars"].startswith("NO VERDICT: ends")
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if "--" not in argv or argv.index("--") in (0, len(argv) - 1):
        raise SystemExit(__doc__)
    cut = argv.index("--")
    day = list(rows(argv[cut + 1:]))
    if not day:
        raise SystemExit("no thought found in these files")
    table = []
    for given in argv[:cut]:
        name, span = given.split("=")
        span, _, date = span.partition("@")
        date = date or datetime.datetime.fromtimestamp(max(r[2] for r in day) / 1000, ZONE).strftime("%Y-%m-%d")
        start, end = (datetime.datetime.fromisoformat(f"{date}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000 for clock in span.split("-"))
        table.append((name, hour(day, start, end)))
    print("| | " + " | ".join(name for name, _ in table) + " |\n|---|" + "---:|" * len(table))
    for n, (label, _) in enumerate(table[0][1]):
        print(f"| {label.strip()} | " + " | ".join(str(column[n][1]) for _, column in table) + " |")


main(sys.argv[1:])
