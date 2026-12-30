"""How old is what the lamp says it saw: once a second, and at each line that was for it. Numbers alone, no word of anybody.

The talk is told "What you saw so long ago" from `world/state`'s `signals.mind.saw`, whose time is that of the picture the last thought
was shown. Fewer thoughts make it older, though the picture may be the same all the while (#13196, 30 December).

    saw_how_old.py BUS [BUS ...] --day 2026-12-30 --from 12:40 --to 13:11

BUS is a recording of the bus, a file or a folder with some, packed or not. Of it `world/state`, `call/verdict` and `hearing/line` are read.
"""
import argparse
import datetime
import gzip
import json
import pathlib
import sys

MIDDLE, NINE_IN_TEN = 8.0, 16.0  # Bar, set before the count (Quiet 2 on #13196): not older than on the builds before.


def messages(path):
    opened = gzip.open if path.suffix == ".gz" else open
    with opened(path, "rt", errors="replace") as lines:
        try:
            for line in lines:
                if '"world/state"' in line or '"call/verdict"' in line or '"hearing/line"' in line:
                    try:
                        yield json.loads(line)
                    except ValueError:
                        continue
        except EOFError:
            print(f"{path.name}: ends in the middle", file=sys.stderr)


def files(paths):
    for path in map(pathlib.Path, paths):
        yield from sorted(p for p in path.iterdir() if ".jsonl" in p.name) if path.is_dir() else [path]


def count(found, begin_ms, end_ms):
    """Ages in seconds each second and at each line for the lamp, and how often it had seen nothing or couldn't think."""
    each, lines, nothing, off = [], {}, 0, 0
    saw_us, second, thinking = None, None, False
    for message in found:
        at_ms, body = message.get("at"), message.get("b")
        if not isinstance(at_ms, int) or not isinstance(body, dict) or not begin_ms <= at_ms < end_ms:
            continue
        topic = message.get("t")
        if topic == "world/state":
            mind = (body.get("signals") or {}).get("mind") or {}
            thinking, saw_us = mind.get("thinking") is True, (mind.get("saw") or {}).get("at_us")
            if at_ms // 1000 == second:
                continue
            second = at_ms // 1000
            if not thinking:
                off += 1
            elif saw_us is None:
                nothing += 1
            else:
                each.append(max(0.0, body["at_ms"] / 1e3 - saw_us / 1e6))
        elif body.get("line") not in lines and (body.get("called") or {}).get("open") is True:
            # A verdict says when it was told; a typed line, which has none, when it began.
            now_us = body.get("at_us") if topic == "call/verdict" else body.get("start_us") if body.get("opened") == "typed" else None
            if now_us and thinking:
                lines[body["line"]] = None if saw_us is None else max(0.0, (now_us - saw_us) / 1e6)
    return each, lines, nothing, off


def told(ages):
    ages = sorted(ages)
    at = lambda part: ages[min(len(ages) - 1, int(part * len(ages)))]
    over = sum(age > 60 for age in ages)
    return f"the middle {at(.5):.1f} s, nine in ten within {at(.9):.1f} s, the oldest {ages[-1]:.0f} s, over a minute {over} of {len(ages)}", at


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("bus", nargs="+")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="begin", default="00:00")
    ask.add_argument("--to", dest="end", default="23:59")
    args = ask.parse_args()
    begin, end = 0, 1 << 62
    if args.day:
        begin, end = (int(datetime.datetime.fromisoformat(f"{args.day}T{at}").timestamp() * 1000) for at in (args.begin, args.end))
    each, lines, nothing, off = count((m for path in files(args.bus) for m in messages(path)), begin, end)
    print(f"seconds: {len(each)} with something seen, {nothing} with nothing seen, {off} in which it couldn't think (asleep, offline)")
    if not each:
        return print("NOT KNOWN: no second in which it had seen anything")
    words, at = told(each)
    print("once a second:", words)
    held = at(.5) <= MIDDLE and at(.9) <= NINE_IN_TEN
    print(f"BAR the middle at most {MIDDLE:.0f} s, nine in ten {NINE_IN_TEN:.0f} s: {'held' if held else 'MISSED'}")
    ages = [age for age in lines.values() if age is not None]
    print(f"lines for the lamp: {len(lines)}, of them {len(lines) - len(ages)} with nothing seen")
    if ages:
        print("at such a line:", told(ages)[0], "" if len(ages) >= 10 else "(under ten: no verdict)")


if __name__ == "__main__":
    main()
