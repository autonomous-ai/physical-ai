"""How old is what the lamp says it saw: once a second, and at each line that was for it. Numbers alone, no word of anybody.

The talk is told "What you saw so long ago" from `world/state`'s `signals.mind.saw`, whose time is that of the picture the last thought
was shown. Fewer thoughts make it older, though the picture may be the same all the while (#13196, 30 December).

    saw_how_old.py BUS [BUS ...] --day 2026-12-30 --from 12:40 --to 13:11
    saw_how_old.py --test

BUS is a recording of the bus, a file or a folder with some, packed or not. Of it `world/state`, `call/verdict` and `hearing/line` are read.
"""
import argparse
import bz2
import datetime
import gzip
import json
import lzma
import pathlib
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

MIDDLE, NINE_IN_TEN = 8.0, 16.0  # Bar, set before the count (Quiet 2 on #13196): not older than on the builds before.


def opened(path):
    """Row by row, as an hour of the bus is some gigabytes: plain, gzip or xz, told by its first bytes. Packed another way it ends the count: passed over, it would be an hour with nothing seen."""
    with open(path, "rb") as file:
        first = file.read(6)
    if first[:2] == b"\x1f\x8b":
        return gzip.open(path)
    if first == b"\xfd7zXZ\0":
        return lzma.open(path)
    if first and first[:1] != b"{":
        sys.exit(f"{path}: packed in a way this doesn't know: NOT COUNTED")
    return open(path, "rb")


def messages(path):
    with opened(path) as lines:
        try:
            for line in lines:
                if b'"world/state"' in line or b'"call/verdict"' in line or b'"hearing/line"' in line:
                    try:
                        yield json.loads(line)
                    except ValueError:
                        continue
        except EOFError:
            print(f"{path}: ends in the middle", file=sys.stderr)


def files(paths):
    for path in map(pathlib.Path, paths):
        yield from with_me.once(p for p in path.iterdir() if ".jsonl" in p.name) if path.is_dir() else [path]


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


def test():
    world = lambda at: {"t": "world/state", "at": at * 1000, "b": {"at_ms": at * 1000, "signals": {"mind": {"thinking": True, "saw": {"at_us": (at - 3) * 1_000_000}}}}}
    text = lambda *ats: "".join(json.dumps(world(at)) + "\n" for at in ats).encode()
    with tempfile.TemporaryDirectory() as folder:
        for name, data in (("bus.1.jsonl", text(10)), ("bus.2.jsonl.xz", lzma.compress(text(11))), ("bus.2.jsonl.gz", gzip.compress(text(11))), ("bus.3.jsonl.gz", gzip.compress(text(12)))):
            pathlib.Path(folder, name).write_bytes(data)
        each, *_ = count((m for path in files([folder]) for m in messages(path)), 0, 1 << 62)
        assert each == [3.0, 3.0, 3.0], each
        for unknown in (bz2.compress(text(10)), b"\x28\xb5\x2f\xfd" + text(10)):
            pathlib.Path(folder, "bus.1.jsonl").write_bytes(unknown)
            try:
                list(messages(pathlib.Path(folder, "bus.1.jsonl")))
            except SystemExit:
                continue
            raise AssertionError("a bus it can't read passed for an empty one")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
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
