#!/usr/bin/env python3
"""Which question could stand at a pause and at the end? #13122, 8187189028.

    pause_question.py DAY.jsonl[.gz] ... [--from "2026-12-30 08:00"] [--to "2026-12-30 12:00"]
    pause_question.py --test

One lamp, ordered day bus (hearing/line and world/state, including happened).
ICT, [from,to) by first final. No model, no output of words or IDs.

Replay for_me::waits at bdf4432363 on the last recorded world at each report.
A switch between TALKS_ON and ANSWERS is invisible to Room.waits: both are Some.
This gives candidates, not proof of a request, reuse, or an error. The bus doesn't
give the exact read time, pending playout (so_far), stop/overlap suppression, or
all the other Room checks. Count conversation_open changes even without history.
"""
import argparse
from collections import Counter
from datetime import datetime, timedelta, timezone
import gzip
import json
from pathlib import Path
import sys

LASTS_MS = 3000  # WorldState::LASTS
ZONE = timezone(timedelta(hours=7))
TOPICS = ("world/state", "hearing/line")
TALK, ASK, NONE = "TALKS_ON", "ANSWERS", "neither"


def words(text):
    """aloud::same_words compares tokens. A question mark remains a token."""
    out = []
    for c in text:
        if c in "'’":
            continue
        if c in "?？؟":
            out.append(" ? ")
        elif c in '.,!…"“”。，、！،':
            out.append(" ")
        else:
            out.append(c.lower())
    return "".join(out).split()


def which(entries, line, start, opened):
    """All entries precede the captured state. Return kind and source event."""
    if not isinstance(entries, list) or any("part" in e or "n" not in e or "at_us" not in e for e in entries):
        return None
    to = {e.get("ref"): e["said_to"] for e in entries if e.get("said_to")}

    def theirs(e):
        ref = e.get("ref")
        return (ref != line and (e.get("heard") or {}).get("words") is not None
                and to.get(ref) not in ("own", "nobody"))

    def whole(s):
        return not s.get("cut") and s.get("ended") is None

    last = next((e for e in reversed(entries) if e.get("said")), None)
    if last is None:
        return NONE, None
    said = last["said"]
    if not whole(said) or any(last["at_us"] <= e.get("since_us", e["at_us"]) < start
                              and theirs(e) for e in entries):
        return NONE, None
    if opened:
        for e in reversed(entries):
            if e["at_us"] > last["at_us"]:
                continue
            if theirs(e):
                break
            answer = e.get("said") or {}
            key = answer.get("answers")
            if key is None:
                continue
            original = next((x["heard"] for x in entries if x.get("ref") == key and x.get("heard")), {})
            if whole(answer) and answer.get("text") and original.get("words") is not None:
                return TALK, e["n"]
            break
    if said["text"].rstrip().endswith(("?", "？", "؟")):
        return ASK, last["n"]
    return NONE, None


def rows(paths, counts, topics=TOPICS):
    for path in paths:
        path = Path(path)
        if path.is_dir():
            path = path / ("bus.jsonl" if (path / "bus.jsonl").exists() else "bus.jsonl.gz")
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt", encoding="utf-8") as stream:
            for raw in stream:
                if not any(t in raw for t in topics):
                    continue
                try:
                    row = json.loads(raw)
                except ValueError:
                    counts["bad rows"] += 1
                    continue
                topic = row.get("t", row.get("topic"))
                if topic not in topics:
                    continue
                at = row.get("at", row.get("at_unix_ms"))
                body = row.get("b", row.get("body"))
                if not isinstance(at, (int, float)) or not isinstance(body, dict):
                    counts["bad rows"] += 1
                    continue
                yield at / 1000 if at > 1e14 else at, topic, body


def context(world, at, line):
    when, view = world
    if when is None or at - when > LASTS_MS or not isinstance(view.get("conversation_open"), bool):
        return None, None
    opened = view["conversation_open"]
    entries = (view.get("happened") or {}).get("entries")
    try:
        return opened, which(entries, line["line"], line["start_us"], opened)
    except (TypeError, AttributeError, KeyError):
        return opened, None


def count(events, counts, begin=0, end=float("inf")):
    pending, done = {}, set()
    world, previous = (None, {}), 0
    for at, topic, b in events:
        if at < previous:
            raise ValueError("bus out of order")
        previous = at
        if at >= end:
            break
        if topic == "world/state":
            world = at, b
            counts["worlds"] += 1
            continue
        key = b.get("line")
        if not key or b.get("since_name"):
            continue
        if key in done:
            if b.get("final"):
                counts["further finals"] += 1
            continue
        if b.get("care") or b.get("harm"):
            pending.pop(key, None)
            done.add(key)
            counts["private"] += 1
            continue
        if not b.get("final"):
            until = b.get("until_us")
            if until is None:
                continue
            old = pending.get(key)
            # call::paused leaves the original in place for a repeat unless it is the better reading.
            if not old or old[0] != until or b.get("again") == "better":
                pending[key] = until, b.get("words"), context(world, at, b)
            continue
        done.add(key)
        pause = pending.pop(key, None)
        if at < begin:
            continue
        counts["first finals"] += 1
        if pause is None:
            counts["no pause"] += 1
            continue
        _, before, (was, then) = pause
        if not before or not b.get("words"):
            counts["missing words"] += 1
            continue
        if words(before) != words(b["words"]):
            counts["different words"] += 1
            continue
        counts["same words"] += 1
        now, last = context(world, at, b)
        if was is None or now is None:
            counts["no fresh state"] += 1
            continue
        if was != now:
            counts["closed" if was else "opened"] += 1
        if then is None or last is None:
            counts["no history"] += 1
            continue
        counts["comparable"] += 1
        counts[then[0], last[0]] += 1
        if {then[0], last[0]} == {TALK, ASK}:
            counts["switch"] += 1
            counts["open changed" if was != now else "open unchanged"] += 1
        if then[0] == last[0] and then[1] != last[1]:
            counts["same kind new source"] += 1
    return counts


def report(c):
    for group in (
        ("first finals", "no pause", "missing words", "different words", "same words"),
        ("comparable", "no fresh state", "no history"),
        ("closed", "opened"),
        ("switch", "open changed", "open unchanged", "same kind new source"),
        ("worlds", "bad rows", "further finals", "private"),
    ):
        print(" | ".join(f"{name}: {c[name]}" for name in group))
    labels = (TALK, ASK, NONE)
    print("| pause / first final | " + " | ".join(labels) + " |")
    print("|---|---:|---:|---:|")
    for a in labels:
        print(f"| {a} | " + " | ".join(str(c[a, b]) for b in labels) + " |")
    if c["comparable"]:
        print(f'Question switches: {c["switch"]}/{c["comparable"]} comparable, '
              f'{c["same words"] - c["comparable"]} same-word pairs unknown')
    else:
        print("No comparable pairs. The rate is unknown.")


def test():
    if not __debug__:
        sys.exit("Run controls without -O")
    assert words("It’s HERE…") == words("it's here.")
    assert words("Think so?") == words("think so؟") != words("Think so!")
    original = dict(n=1, at_us=10, ref="one", heard={"words": "An example."})
    reply = dict(n=2, at_us=20, ref="two", said={"answers": "one", "text": "Another?"})
    history = [original, reply]

    def world(at, opened, entries=history):
        return at, "world/state", dict(conversation_open=opened, happened={"entries": entries})

    def line(at, final=False, **kw):
        b = dict(line="test", start_us=40, final=final, words="Go on.")
        if not final:
            b["until_us"] = 45
        b.update(kw)
        return at, "hearing/line", b

    def pair(one, two, *between):
        return count([one, line(100), *between, two, line(300, True), line(310, True)], Counter())

    opened = world(90, True)
    closed = world(90, False)
    assert pair(opened, world(250, False))[TALK, ASK] == 1
    assert pair(closed, world(250, True))[ASK, TALK] == 1
    assert pair(opened, world(250, True))[TALK, TALK] == 1
    assert pair(opened, world(250, False, None))["no history"] == 1
    assert pair(opened, world(250, False), line(150, since_name=True, words="Different"))["switch"] == 1
    assert pair(opened, world(250, False), line(150, words="Different"))["switch"] == 1
    assert pair(opened, world(250, False), line(150, words="Different", again="better"))["different words"] == 1
    assert pair(opened, world(250, False), line(150, until_us=50, words="Different"))["different words"] == 1
    assert pair(opened, world(250, False), line(150, until_us=50, words=None))["missing words"] == 1
    assert count([opened, line(100), line(5000, True)], Counter())["no fresh state"] == 1
    assert count([opened, line(100), line(200, True), line(210, True)], Counter())["same words"] == 1
    assert pair(opened, world(250, True, [reply]))["open unchanged"] == 1
    cut = dict(reply, said=dict(reply["said"], cut=True))
    assert pair(opened, world(250, False, [original, cut]))[TALK, NONE] == 1
    other = dict(n=3, ref="other", at_us=30, heard={"words": "Another line."})
    ignored = dict(n=4, ref="other", at_us=31, said_to="own")
    assert pair(opened, world(250, True, history+[other]))[TALK, NONE] == 1
    assert pair(opened, world(250, True, history+[other, ignored]))[TALK, TALK] == 1
    assert pair(opened, world(250, True, history+[dict(other, ref="test")]))[TALK, TALK] == 1
    assert pair(opened, world(250, True, history+[dict(other, at_us=50, since_us=50)]))[TALK, TALK] == 1
    print("OK: pause, final, question, coverage and history controls")


def moment(value):
    return datetime.strptime(value, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", nargs="*")
    parser.add_argument("--from", dest="begin", type=moment, default=0)
    parser.add_argument("--to", dest="end", type=moment, default=float("inf"))
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.bus or args.begin >= args.end:
        parser.error("give a sorted bus and an increasing time range")
    c = Counter()
    try:
        count(rows(args.bus, c), c, args.begin, args.end)
    except (ValueError, TypeError, AttributeError, OSError, EOFError):
        sys.exit("Unreadable or unordered input. Use one lamp's sorted day bus.")
    report(c)
    if not c["first finals"] or not c["worlds"]:
        sys.exit("Missing first finals or world states. Check the topics and interval.")


if __name__ == "__main__":
    main()
