#!/usr/bin/env python3
"""If memory kept what happened (`world/state`'s `happened.entries`) for good, how much room would it take? Numbers alone: no word, no name, no id.

    python3 -B -I what_happened_costs.py RECORD...        a record with `world/state`, plain, gz or xz, `{"t","at","b"}` a row or as `pai-bus record` has it
    python3 -B -I what_happened_costs.py --test

Each entry has a number of its own (`n`) and is told again in every picture, often with more in it than at first (whom a line was for, how an act went). So each is taken once, as it last stood.
By kind: how many, their bytes as they stand, and how many of those are words (`text`, `words`, `said`, `what`, and the like: any string of more than 24 letters or with a blank in it). Packed: gzip over all of a
day's entries one behind the other, which is about what a file of them would take. Room a year is this record's hours carried on, by day as by night; a record of a quiet night says too little, one of a busy day too much.
Lines said to the lamp and its answers stand in memory's database already (`exchange`), so lines and the lamp's own words are told apart: the rest would be new, and the lines
it took no part in. Of a `pai-world` that began anew with its numbers from the front the same
entry isn't counted twice: it goes by kind, time and number."""
import base64, collections, gzip, json, lzma, os, re, sys, tempfile

HAS_ALREADY = ("heard", "said")
AT = re.compile(rb'"at(?:_unix_ms)?":\s*(\d{12,})')
EVERY_MS = 5_000        # A day of pictures is over a gigabyte. The list holds 64 entries, far more than come in so long.


def opened(path):
    with open(path, "rb") as file:
        first = file.read(6)
    return (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open)(path, "rb")


def states(path):
    """(ms, the state) of `world/state`, one in EVERY_MS."""
    last = None
    with opened(path) as rows:
        for row in rows:
            if b'"world/state"' not in row[:900]:
                continue
            when = AT.search(row[:900])
            if when:
                if last is not None and 0 <= int(when[1]) - last < EVERY_MS:
                    continue
                last = int(when[1])
            try:
                one = json.loads(row)
                if "header" in one:
                    if one["header"].get("topic") == "world/state":
                        yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                elif one.get("t") == "world/state" and "b" in one:
                    yield one["at"], one["b"]
            except (ValueError, KeyError):
                continue


def words(value):
    """The bytes of the strings in it that are words, and not a name of a thing or an id."""
    if isinstance(value, dict):
        return sum(words(one) for one in value.values())
    if isinstance(value, list):
        return sum(words(one) for one in value)
    return len(value.encode()) if isinstance(value, str) and (" " in value or len(value) > 24) and "-line-" not in value else 0


def counted(paths):
    """({(kind, time, number): its bytes as they last stood}, hours recorded); a gap of over a minute counts as none."""
    kept, ms = {}, 0
    for path in paths:
        last = None
        for at, state in states(path):
            if last is not None and 0 < at - last <= 60_000:
                ms += at - last
            last = at
            for entry in (state.get("happened") or {}).get("entries") or []:
                kept[entry.get("kind"), entry.get("at_us"), entry.get("n")] = json.dumps(entry, separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode()
    return kept, ms / 3_600_000


def told(kept, hours, out=print):
    rows = collections.defaultdict(lambda: [0, 0, 0])
    for (kind, *_), raw in kept.items():
        row = rows[str(kind)]
        row[0], row[1], row[2] = row[0] + 1, row[1] + len(raw), row[2] + words(json.loads(raw))
    many, size = sum(row[0] for row in rows.values()), sum(row[1] for row in rows.values())
    if not many or hours <= 0:
        out("NO VERDICT: no entry in it, or no time")
        return None
    out(f"{many} entries in {hours:.1f} h\n\n| kind | how many | an hour | KB | bytes each | of these words |\n|---|---:|---:|---:|---:|---:|")
    for kind, (n, all_, text) in sorted(rows.items(), key=lambda row: -row[1][1]):
        out(f"| {kind} | {n} | {n / hours:.1f} | {all_ / 1000:.0f} | {all_ / n:.0f} | {100 * text / all_:.0f} % |")
    packed = lambda some: len(gzip.compress(b"\n".join(raw for _, raw in sorted(some, key=lambda one: one[0][1] or 0)), 6))
    new = [one for one in kept.items() if one[0][0] not in HAS_ALREADY]
    year = 24 * 365 / hours / 1e6
    out("\n| | KB in this record | packed, KB | MB a year | packed, MB a year |\n|---|---:|---:|---:|---:|")
    result = {}
    for name, some in (("all of it", list(kept.items())), ("without lines and its own words, which memory has", new)):
        plain, small = sum(len(raw) for _, raw in some), packed(some) if some else 0
        result[name] = (len(some), plain, small)
        out(f"| {name} | {plain / 1000:.0f} | {small / 1000:.0f} | {plain * year:.0f} | {small * year:.0f} |")
    return result


def test():
    def state(entries):
        return {"seq": 1, "happened": {"entries": entries}}
    heard = {"n": 1, "kind": "heard", "at_us": 10, "ref": "h-1"}
    act = {"n": 2, "kind": "outcome", "at_us": 20, "what": "waved to somebody"}
    rows = [(0, state([heard])), (30_000, state([{**heard, "heard": {"words": "where is my cup"}}, act])), (60_000, state([act])), (600_000, state([act])), (630_000, state([{**act, "n": 1, "at_us": 99}]))]
    with tempfile.TemporaryDirectory() as folder:
        plain, packed = os.path.join(folder, "a.jsonl"), os.path.join(folder, "b.jsonl.gz")
        with open(plain, "w") as file:
            file.writelines(json.dumps({"t": "world/state", "at": at, "b": body}) + "\n" for at, body in rows)
        with gzip.open(packed, "wt") as file:
            file.writelines(json.dumps({"header": {"topic": "world/state", "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n" for at, body in rows)
        kept, hours = counted([plain])
        assert len(kept) == 3 and abs(hours - 90 / 3600) < 1e-9, (kept, hours)      # the gap of nine minutes isn't counted
        assert b"where is my cup" in kept["heard", 10, 1]                             # as it last stood
        assert counted([packed]) == (kept, hours)
        lines = []
        result = told(kept, hours, lines.append)
        text = "\n".join(lines)
        assert [value[0] for value in result.values()] == [3, 2], result
        assert "cup" not in text and "waved" not in text and "h-1" not in text, text
        assert told({}, 1, lines.append) is None
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] and not sys.argv[1].startswith("-"):
        told(*counted(sys.argv[1:]))
    else:
        sys.exit(__doc__)
