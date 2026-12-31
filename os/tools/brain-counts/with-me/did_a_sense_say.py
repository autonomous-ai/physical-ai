#!/usr/bin/env python3
"""Somebody laughs, yawns, cheers, and no thought came of it: had a sense of the lamp said it at all? From a real lamp's record, no model, no word printed.

    did_a_sense_say.py [--day 2026-12-30] --from HH:MM --to HH:MM [--marks FILE] BUS...
    did_a_sense_say.py --test
    topics: world/events world/state ears/classes

MARKS is the readers' list of what really happened, one a line, `<unix ms> <kind> <words>`, as the replay's `--found` takes it. The kinds judged here are `laugh`, `yawn`, `stretch` and
`cheer`; every other is counted as "no sense of its own". The words behind the kind are never printed.

A thought can begin of itself only by what a program says: `laughed` on `world/events`, and the times of the last yawn, stretch and cheer in `world/state`. So a marked laugh is one of:
  told           the world said it within 5 s of the mark
  under the mark the ear heard the window and gave laughter 0.05 or less (`LAUGHTER_ABOVE`); its highest is printed
  its own voice  the ear gave more, but only in windows with the lamp's own voice in them (`present`), which the world passes over
  apart          the ear gave more in a window not known to hold its voice (`unknown`; it hardly ever says `clear`), and the world said nothing: the lamp wasn't
                 quiet just then, a second laugh within 3 s of the last, or a fault
  no window      nothing of the ear in the record
And the other way: how often each is told an hour, which is what a thought for each would cost, and how many of these have no mark near them. That's no fault by itself: the readers go by
pictures and lines, and may have missed it.

**Bars, set before any run (30 Dec 2026):** a kind may begin a thought by the sense alone if at least 8 of 10 of its marks were told; from ten marks on, under that "too few".
It can't say whether a laugh was one: the readers' mark is taken as it stands."""
import argparse, gzip, json, lzma, re, time  # noqa: E401

TOPICS = ("world/events", "world/state", "ears/classes")
KINDS = ("laugh", "yawn", "stretch", "cheer")
FIELD = {"yawn": "yawned_us", "stretch": "stretched_us", "cheer": "celebrated_us"}
SEEN = {kind: re.compile(rf'"{field}"\s*:\s*(\d+)') for kind, field in FIELD.items()}
NEAR_S, ABOVE, FEW = 5, 0.05, 10


def opened(path):
    """`path`'s lines, however it is packed, told by what is in it and not by its name. One packed in a way that isn't known here is said: read as plain
    text it would be an empty hour, and an empty hour looks like a lamp that did nothing."""
    with open(path, "rb") as plain:
        first = plain.read(6)
    way = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open
    if way is open and first and first[:1] not in b"{[ \t\r\n":
        raise ValueError(f"{path}: packed in a way this doesn't know; unpack it first")
    return way(path, "rt", encoding="utf-8", errors="replace")


def rows(path):
    """(arrival in seconds, topic, its body as text)."""
    read, marks = json.JSONDecoder(), [f'"{topic}"' for topic in TOPICS]
    with opened(path) as lines:
        for line in lines:
            if not any(mark in line[:900] for mark in marks):
                continue
            try:
                if line.startswith("{"):
                    row = json.loads(line)
                    at, topic, body = row["at"], row["t"], json.dumps(row["b"])
                else:
                    at, _, rest = line.partition(" ")
                    header, end = read.raw_decode(rest.lstrip())
                    topic, body = header.get("topic"), rest.lstrip()[end:]
                if topic in TOPICS:
                    yield int(at) / 1000, topic, body
            except (ValueError, AttributeError, KeyError, TypeError):
                continue


def facts(told):
    """({kind: [when it was told]}, [(when, laughter, whether it isn't known to hold the lamp's own voice)])."""
    out, windows, last = {kind: [] for kind in KINDS}, [], {}
    for at, topic, text in told:
        if topic == "world/state":
            for kind, seen in SEEN.items():
                found = [int(one) for one in seen.findall(text)]
                # The first state of the record tells of one before it.
                if kind in last and found and max(found) > last[kind]:
                    out[kind].append(at)
                last[kind] = max(found + [last.get(kind, 0)])
            continue
        try:
            body = json.loads(text)
        except ValueError:
            continue
        if topic == "world/events" and body.get("kind") == "laughed":
            out["laugh"].append(at)
        elif topic == "ears/classes" and isinstance(body.get("scores"), dict):
            windows.append((at, float(body["scores"].get("laughter") or 0), body.get("own_voice") != "present"))
    return out, windows


def marks_of(path):
    out = []
    for line in open(path, encoding="utf-8"):
        at, _, rest = line.strip().partition(" ")
        if at.isdigit() and rest:
            out.append((int(at) / 1000, rest.split()[0].lower()))
    return out


def near(at, times):
    return any(abs(at - one) <= NEAR_S for one in times)


def why(at, kind, told, windows):
    if near(at, told[kind]):
        return "told", None
    if kind != "laugh":
        return "not told", None
    beside = [(score, clear) for when, score, clear in windows if abs(at - when) <= NEAR_S]
    clear = max((score for score, clear in beside if clear), default=None)
    most = max((score for score, _ in beside), default=None)
    if most is None:
        return "no window", None
    if clear is not None and clear > ABOVE:
        return "apart", clear
    return ("its own voice", most) if most > ABOVE else ("under the mark", most)


def show(told, windows, marks, hours):
    loud = [clear for _, score, clear in windows if score > ABOVE]
    clock = lambda at: time.strftime("%H:%M:%S", time.localtime(at))  # noqa: E731
    print(f"{hours:.2f} hours; windows of the ear {len(windows)}, of them not known to hold its own voice {sum(clear for *_, clear in windows)}")
    print(f"laughter over {ABOVE}: {sum(loud)} windows not known to hold its own voice, {len(loud) - sum(loud)} with its own voice in them\n")
    print("| | told | an hour | marked | of the marks told | the bar, 8 of 10 | told with no mark near |\n|---|---:|---:|---:|---:|---|---:|")
    for kind in KINDS:
        mine = [at for at, what in marks if what == kind]
        had = sum(near(at, told[kind]) for at in mine)
        verdict = "too few" if len(mine) < FEW else "held" if had * 10 >= len(mine) * 8 else "MISSED"
        alone = sum(not near(at, mine) for at in told[kind])
        print(f"| {kind} | {len(told[kind])} | {len(told[kind]) / hours:.1f} | {len(mine)} | {had} | {verdict} | {alone if marks else '-'} |")
    others = sum(what not in KINDS for _, what in marks)
    print(f"\n{len(marks)} marks, {others} of them of a kind with no sense of its own here\n")
    for at, what in sorted(marks):
        if what in KINDS:
            reason, score = why(at, what, told, windows)
            print(f"{clock(at)}  {what:8} {reason}" + (f", {score:.2f}" if score is not None else ""))


def test():
    event = lambda at: (at, "world/events", '{"kind": "laughed"}')  # noqa: E731
    ear = lambda at, score, voice="unknown": (at, "ears/classes", json.dumps({"scores": {"laughter": score}, "own_voice": voice}))  # noqa: E731
    state = lambda at, **more: (at, "world/state", json.dumps({"signals": {"desk": {"seen_more": more}}}))  # noqa: E731
    told, windows = facts([state(1, yawned_us=5), event(10), ear(10, 0.4), ear(100, 0.03), ear(200, 0.5, "present"), ear(300, 0.6), state(400, yawned_us=5), state(401, yawned_us=9), state(402, yawned_us=9), state(403, celebrated_us=7)])
    assert told == {"laugh": [10], "yawn": [401], "stretch": [], "cheer": [403]}, told
    got = [why(at, "laugh", told, windows) for at in (12, 101, 203, 300, 900)]
    assert got == [("told", None), ("under the mark", 0.03), ("its own voice", 0.5), ("apart", 0.6), ("no window", None)], got
    assert why(404, "yawn", told, windows)[0] == "told" and why(500, "yawn", told, windows)[0] == "not told"
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--day")
    args.add_argument("--from", dest="begin", default="00:00")
    args.add_argument("--to", dest="end", default="24:00")
    args.add_argument("--marks")
    args.add_argument("--test", action="store_true")
    args.add_argument("bus", nargs="*")
    args = args.parse_args()
    if args.test:
        return test()
    if not args.bus:
        raise SystemExit("did_a_sense_say.py: which record?")

    def inside(at):
        when = time.localtime(at)
        return args.begin <= time.strftime("%H:%M", when) < args.end and args.day in (None, time.strftime("%Y-%m-%d", when))

    told = sorted((row for path in args.bus for row in rows(path) if inside(row[0])), key=lambda row: row[0])
    if not told:
        raise SystemExit("did_a_sense_say.py: nothing of these topics in that time")
    marks = [one for one in marks_of(args.marks) if inside(one[0])] if args.marks else []
    show(*facts(told), marks, max((told[-1][0] - told[0][0]) / 3600, 1 / 3600))


if __name__ == "__main__":
    main()
