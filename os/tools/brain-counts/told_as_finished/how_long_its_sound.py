#!/usr/bin/env python3
"""How long "how it sounded" takes: the mind is told a pause's line with `sound.finished` when Smart Turn had answered by then, without when not.

    python3 -B -I how_long_its_sound.py BUS ...      no model, no word and no clock time printed
    python3 -B -I how_long_its_sound.py --test

Topic: hearing/line, the first message of each pause (`until_us`) with words and 0.2 s of speech or more (shorter ones are never asked).
Smart Turn is asked 200 ms after the last speech (`until_us`). Where a record has the bus's own clock (`header.at_us`, the same as until_us),
the time is how long after that question the line was told. Where it has only the day's clock, the offset between the two isn't known:
the time is then over the soonest such line of the same start of the lamp, and is short by that line's own.
The share that has it among the lines told by then says how far Smart Turn had got: half of them have it about where its middle time is.
No bar: the numbers are for the choice between waiting for the melody and not. The worst time isn't in the record (that takes a journal line)."""
import argparse, base64, gzip, json, os, sys

TOPIC = "hearing/line"
EDGES = [0, 25, 50, 75, 100, 125, 150, 200, 300, 500, float("inf")]


def rows(name):
    """(at_us or None, at_unix_ms, body) of each hearing/line: a bus record, or a day of the lamp's own recorder."""
    files = [name]
    if os.path.isdir(name):
        ends = ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")
        files = [path for path in (os.path.join(name, one) for one in ends) if os.path.exists(path)][:1]
        files = files or [path for path in (os.path.join(name, "hearing_line" + end) for end in (".jsonl", ".jsonl.gz")) if os.path.exists(path)]
    for file in files:
        with (gzip.open(file, "rt", errors="replace") if file.endswith(".gz") else open(file, errors="replace")) as lines:
            try:
                for text in lines:
                    if TOPIC not in text[:600]:
                        continue
                    try:
                        one = json.loads(text)
                        if "header" in one:
                            head = one["header"]
                            if head["topic"] != TOPIC:
                                continue
                            yield head.get("at_us"), head.get("at_unix_ms"), json.loads(base64.b64decode(one["payload_b64"]))
                        elif one["t"] == TOPIC:
                            yield one.get("at_us"), one["at"], one["b"]
                    except (ValueError, KeyError, TypeError):
                        continue
            except EOFError:
                pass


def pauses(records):
    """(reader, ms, has it) of each pause asked, and whether the ms are after the question (else over the soonest line)."""
    starts, seen, last = [[]], set(), 0
    for at_us, at_ms, body in records:
        pause = body.get("until_us") if isinstance(body, dict) else None
        sound = (body.get("sound") or {}) if pause else {}
        if not pause or body.get("since_name") or not body.get("words") or (body.get("line"), pause) in seen:
            continue
        seen.add((body.get("line"), pause))
        # The lamp's clock began again: another start of it.
        if pause + 60_000_000 < last:
            starts.append([])
        last = pause
        if (sound.get("for_ms") or 0) >= 200 and (at_us or at_ms):
            starts[-1].append((sound.get("heard_by") or "not told", at_us, at_ms, pause, sound.get("finished") is not None))
    out = []
    for start in filter(None, starts):
        own = all(row[1] for row in start)
        over = [(row[1] - row[3]) / 1000 - 200 if own else row[2] - row[3] / 1000 for row in start]
        soonest = 0 if own else min(over)
        out += [(row[0], ms - soonest, row[4], own) for row, ms in zip(start, over)]
    return out


def report(got, out=print):
    for own, by in sorted({(row[3], row[0]) for row in got}):
        its = [row for row in got if row[3] == own and row[0] == by]
        ms = sorted(row[1] for row in its)
        clock = "after the question" if own else "over the soonest line"
        out(f"\n{by}: {len(its)} pauses, {sum(row[2] for row in its)} told with it. Told, ms {clock}: middle {ms[len(ms) // 2]:.0f}, 9 in 10 by {ms[len(ms) * 9 // 10]:.0f}")
        out(f"\n| told, ms {clock} | pauses | with it | of 100 |\n|---|---:|---:|---:|")
        for low, high in zip([float("-inf")] + EDGES[1:-1], EDGES[1:]):
            some = [row[2] for row in its if low <= row[1] < high]
            if some:
                name = f"under {high}" if low == float("-inf") else f"{low} and more" if high == float("inf") else f"{low} to {high}"
                out(f"| {name} | {len(some)} | {sum(some)} | {100 * sum(some) / len(some):.0f} |")
    if not got:
        out("no pause that Smart Turn is asked of")


def test():
    line = lambda name, pause, after, done, **more: ((pause + 200_000 + after * 1000) if after is not None else None, 1_000_000 + pause // 1000 + 500, {"line": name, "until_us": pause, "words": "a secret", "sound": {"for_ms": 900, "heard_by": "nova", **({} if done is None else {"finished": done})}, **more})
    got = pauses([line("a", 5_000_000, 40, None), line("a", 5_000_000, 90, 3), line("b", 9_000_000, 220, 80), line("c", 12_000_000, 10, 1, since_name=True)])
    assert got == [("nova", 40.0, False, True), ("nova", 220.0, True, True)], got
    said = []
    report(got, said.append)
    assert "| 25 to 50 | 1 | 0 | 0 |" in said and "| 200 to 300 | 1 | 1 | 100 |" in said and "secret" not in "".join(said), said
    day = pauses([line("a", 5_000_000, None, 1), line("b", 9_000_000, None, None)])
    assert day == [("nova", 0.0, True, False), ("nova", 0.0, False, False)], day
    again = pauses([line("a", 500_000_000, None, 1), line("b", 9_000_000, None, 1)])
    assert [row[1] for row in again] == [0.0, 0.0], again
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    for name in given.bus:
        print(f"\n## {os.path.basename(name.rstrip('/'))}")
        report(pauses(rows(name)))


if __name__ == "__main__":
    main()
