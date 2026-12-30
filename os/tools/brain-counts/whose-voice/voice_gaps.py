#!/usr/bin/env python3
"""Compare successive numbered lines of the other lamp in the same recording.

    python3 -B voice_gaps.py FILE... --day 2026-12-30 --from 06:05 --to 07:05
    python3 -B voice_gaps.py --test

Uses Echo's labels, length cut and final voice corrections. The gap goes from
the last speech of one line to the start of the next (hear/src/line.rs, sound),
never from the time a transcript arrived. Another final line in between, even
a short or unnumbered one, means this is not evidence of an uninterrupted gap.
No claim about acoustic silence. Only counts and relative durations leave here.
"""
import argparse
import base64
import collections
import datetime
import gzip
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import the_other_lamp as echo


def rows(files, since, until):
    for name in files:
        with open(name, "rb") as file:
            packed = file.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as file:
            for text in file:
                if echo.LINE not in text:
                    continue
                try:
                    obj = json.loads(text)
                    head = obj.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (obj["t"], obj["at"])
                    if topic == echo.LINE and since <= at <= until:
                        yield json.loads(base64.b64decode(obj["payload_b64"])) if head else obj["b"]
                except (ValueError, KeyError, TypeError):
                    continue


def collect(bodies):
    lines, corrected = {}, {}
    for body in bodies:
        for change in body.get("voices") or ():
            corrected[change["of"]] = change.get("voice")
        if not body.get("final"):
            continue
        key = body["line"]
        sound = body.get("sound") or {}
        start = body.get("start_us")
        if not start:
            raise SystemExit("No speech start on a final line. Cannot order the recording.")
        line = lines.setdefault(key, dict(start=start, ms=0, voice=None, whose="unknown"))
        if body.get("words") and sound.get("for_ms"):
            line.update(start=start, ms=sound["for_ms"], whose=echo.whose(body["words"]))
            if sound.get("voice") is not None:
                line["voice"] = sound["voice"]
    for key, line in lines.items():
        if key in corrected:
            line["voice"] = corrected[key]
    return sorted(lines.values(), key=lambda x: x["start"])


def pairs(lines):
    prior, seen = None, set()
    for i, line in enumerate(lines):
        voice = line["voice"]
        if line["whose"] != "its" or line["ms"] < echo.LONG_MS or voice is None:
            continue
        if prior is not None:
            prev = lines[prior]
            gap = (line["start"] - prev["start"]) / 1000 - prev["ms"]
            change = "same" if voice == prev["voice"] else "return" if voice in seen else "first"
            yield gap, i != prior + 1, change
        prior = i
        seen.add(voice)


def show(lines):
    from statistics import median
    voices = collections.Counter(x["voice"] for x in lines
                                 if x["whose"] == "its" and x["ms"] >= echo.LONG_MS and x["voice"] is not None)
    print("Numbered lines / most frequent / distinct:", sum(voices.values()), max(voices.values(), default=0), len(voices))
    transitions = list(pairs(lines))
    print("| Other final line between | Gap | Same | Changed | First seen here | Return |")
    print("|---|---|---:|---:|---:|---:|")
    for between in (False, True):
        these = [(gap, change) for gap, mid, change in transitions if mid == between]
        label = "yes" if between else "no"
        lower = -float("inf")
        for upper, title in [(0, "overlap or touching"), (1000, "to 1 s"), (2000, "1 to 2 s"),
                             (5000, "2 to 5 s"), (10000, "5 to 10 s"), (30000, "10 to 30 s"),
                             (float("inf"), "over 30 s")]:
            c = collections.Counter(change for gap, change in these if lower < gap <= upper)
            print(f"| {label} | {title} | {c['same']} | {c['first'] + c['return']} | {c['first']} | {c['return']} |")
            lower = upper
    print("\n| Other final line between | Number | Pairs | Min gap ms | Median ms | Max gap ms |")
    print("|---|---|---:|---:|---:|---:|")
    for between in (False, True):
        for what in ("same", "changed"):
            gaps = [g for g, mid, change in transitions if mid == between and (change == "same") == (what == "same")]
            if gaps:
                print(f"| {'yes' if between else 'no'} | {what} | {len(gaps)} | {min(gaps):.1f} | {median(gaps):.1f} | {max(gaps):.1f} |")


def test():
    import contextlib
    import io
    import tempfile
    from test_the_other_lamp import AT, ITS, day
    for header in (True, False):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "made.gz"
            data = day(header=header)
            with gzip.open(path, "wt") as file:
                for i, row in enumerate(data):
                    body = json.loads(base64.b64decode(row["payload_b64"])) if header else row["b"]
                    body["start_us"] = 1_000_000 + 3_000_000 * i
                    if header:
                        row["payload_b64"] = base64.b64encode(json.dumps(body).encode()).decode()
                    print(json.dumps(row), file=file)
            merged = collect(rows([path], AT, AT + 10_000_000))
            assert [(x["whose"], x["voice"]) for x in merged] == [(x["whose"], x["voice"]) for x in echo.lines([path])]
            assert list(pairs(merged)) == [(500, False, "same")] * 29
            assert len(collect(rows([path], AT, AT + 60_000))) == 2

    def line(i, start, voice, ms=1200):
        return dict(final=True, line=str(i), start_us=start * 1000, words=ITS, sound=dict(for_ms=ms, voice=voice))

    a, b = line(1, 10, 789123), line(2, 1210, 789123)
    data = [b, a, a, line(3, 3410, 789123), line(4, 5000, None, 100),
            line(5, 34610, 789123), dict(final=False, voices=[dict(of="3", voice=987456)])]
    got = collect(data)
    assert list(pairs(got)) == [(0, False, "same"), (1000, False, "first"), (30000, True, "return")]
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show(got)
        show([])
    assert "| no | to 1 s | 0 | 1 | 1 | 0 |" in out.getvalue()
    assert not any(x in out.getvalue() for x in ("987456", "789123", ITS))
    print("ok")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*")
    parser.add_argument("--day", default="2026-12-30")
    parser.add_argument("--from", dest="since", default="06:05")
    parser.add_argument("--to", dest="until", default="07:05")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.files:
        parser.error("need the same recording as the_other_lamp.py")

    def stamp(t):
        start = datetime.datetime.fromisoformat(f"{args.day} {t}")
        return int(start.replace(tzinfo=echo.ZONE).timestamp() * 1000)

    show(collect(rows(args.files, stamp(args.since), stamp(args.until))))


if __name__ == "__main__":
    main()
