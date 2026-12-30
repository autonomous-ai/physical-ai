"""Did its ears shut, and was the question whether they want that answered or cut off? Counts, codes and times; no word of anybody's.
What the lamp said to it is read by hand: `--own` prints the lamp's own sentences beside each case.
usage: python3 -I shut.py [--own] FOLDER      (cases.jsonl.gz, bus.jsonl.gz and journal.txt.gz of the list)
       python3 -I shut.py --test"""
import calendar
import gzip
import json
import re
import sys
import time

ASKED = re.compile(r"line (\S+): they want not to be heard: (yes|no|nobody can tell), known after (\d+) ms")
STAMP = re.compile(r"^(\w{3} +\d+ \d\d:\d\d:\d\d)\.(\d+)")
ICT_S = 7 * 3600


def at_ms(line, year):
    """The clock at the front of a journal's line, which is Vietnam's."""
    found = STAMP.match(line)
    if not found:
        return None
    clock = calendar.timegm(time.strptime(f"{year} {found[1]}", "%Y %b %d %H:%M:%S")) - ICT_S
    return clock * 1000 + int(found[2][:3])


def read(cases, bus, journal):
    """One row a case: what the question came to, whether its ears shut behind the last word, who asked for that."""
    rows = []
    for at, case in enumerate(cases):
        begins = case["said"][0]["from"] if case["said"] else case["a"]
        wished = case["said"][-1]["to"] if case["said"] else case["e"]
        ends = cases[at + 1]["a"] if at + 1 < len(cases) else case["z"]
        ends = min(ends, case["z"] + 5000)
        inside = [m for m in bus if begins <= m["at"] < ends]
        # As the first word began: a name in the wish itself pricks up a sleeping lamp's ears, and they close again without any wish.
        gates = [m["b"] for m in bus if m["t"] == "gate/senses" and m["at"] <= begins]
        year = time.gmtime(begins / 1000 + ICT_S).tm_year
        asked = []
        for line in journal:
            clock = at_ms(line, year)
            found = ASKED.search(line) if clock is not None and begins <= clock < ends else None
            if found:
                asked.append((found[2], int(found[3])))
        shut = [m for m in inside if m["t"] == "gate/senses" and m["b"].get("open") is False and m["at"] >= wished]
        rows.append(
            {
                "id": case["id"],
                "open_before": gates[-1].get("open") is True and gates[-1].get("why") != "like_its_name" if gates else None,
                "asked": asked,
                "shut_ms": shut[0]["at"] - wished if shut else None,
                "own": [m["b"].get("said") for m in inside if m["t"] == "mind/decision" and m["b"].get("said")],
            }
        )
    return rows


def told(rows, own):
    for row in rows:
        asked = ", ".join(f"{word} {ms} ms" for word, ms in row["asked"]) or "never asked"
        shut = "OPEN" if row["shut_ms"] is None else f"shut after {row['shut_ms'] / 1000:.1f} s"
        asleep = "" if row["open_before"] is not False else " · asleep already, counts for nothing"
        print(f"{row['id']}  {shut}{asleep} · the question: {asked}")
        if own:
            for said in row["own"]:
                print(f"            it said: {said}")
    counted = [row for row in rows if row["open_before"] is not False]
    shut = sum(row["shut_ms"] is not None for row in counted)
    cut = sum(any(word == "nobody can tell" for word, _ in row["asked"]) for row in counted)
    print(f"ears shut {shut} of {len(counted)} · a question cut off in {cut} of {len(counted)}")
    if shut < len(counted) and not own:
        print("where they stayed open: read with --own whether it said that it doesn't hear")


def test():
    began = 1_798_600_000_000
    said = lambda at: [{"from": at + 1000, "to": at + 3000}]
    cases = [{"id": f"c-{n}", "a": began + n * 60_000, "e": 0, "z": began + n * 60_000 + 30_000, "said": said(began + n * 60_000)} for n in range(5)]
    gate = lambda at, open_: {"t": "gate/senses", "at": at, "b": {"open": open_}}
    bus = [
        gate(began, True),
        gate(began + 9_000, False),  # the first: shut 6 s behind the wish
        gate(began + 55_000, True),
        gate(began + 60_000 + 2_000, False),  # the second: shut before the wish was over, and open again since
        gate(began + 60_000 + 2_500, True),
        {"t": "mind/decision", "at": began + 60_000 + 8_000, "b": {"acts": [{"verb": "say"}], "said": "Okay."}},
        gate(began + 119_000, False),  # the third: asleep as it began
    ]
    # The fifth: asleep, its ears pricked up by the name in the wish, and closed again. That is no wish it followed.
    bus += [
        gate(began + 239_000, False),
        {"t": "gate/senses", "at": began + 242_000, "b": {"open": True, "why": "like_its_name"}},
        gate(began + 245_000, False),
    ]
    clock = lambda ms: time.strftime("%b %d %H:%M:%S", time.gmtime(ms / 1000 + ICT_S)) + f".{ms % 1000:03}000"
    line = lambda ms, what: f"{clock(ms)} lamp pai-mind[1]: pai-mind: line l-1: they want not to be heard: {what}"
    journal = [
        line(began + 5_000, "yes, known after 900 ms"),
        line(began + 60_000 + 6_000, "nobody can tell, known after 3001 ms"),
        "no clock here",
    ]
    rows = read(cases, bus, journal)
    assert rows[0]["shut_ms"] == 6_000 and rows[0]["asked"] == [("yes", 900)], rows[0]
    assert rows[1]["shut_ms"] is None and rows[1]["asked"] == [("nobody can tell", 3001)], rows[1]
    assert rows[1]["own"] == ["Okay."], rows[1]
    assert rows[2]["open_before"] is False, rows[2]
    # A gate that says nothing more behind the wish isn't taken for a shut one.
    assert rows[3]["shut_ms"] is None and rows[3]["asked"] == [], rows[3]
    assert rows[4]["open_before"] is False and rows[4]["shut_ms"] == 2_000, rows[4]
    print("ok")


def main(args):
    if args == ["--test"]:
        return test()
    own = "--own" in args
    folder = next(arg for arg in args if arg != "--own")
    rows = lambda name: [json.loads(line) for line in gzip.open(f"{folder}/{name}", "rt") if line.strip()]
    keep = ('"gate/senses"', '"mind/decision"')
    bus = [json.loads(line) for line in gzip.open(f"{folder}/bus.jsonl.gz", "rt") if any(k in line[:80] for k in keep)]
    journal = [line for line in gzip.open(f"{folder}/journal.txt.gz", "rt", errors="replace") if "not to be heard" in line]
    if not any(m["t"] == "gate/senses" for m in bus):
        sys.exit("no gate/senses in this record: nothing can be said")
    told(read(rows("cases.jsonl.gz"), bus, journal), own)


if __name__ == "__main__":
    main(sys.argv[1:])
